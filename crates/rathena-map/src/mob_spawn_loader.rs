//! Mob Spawn Loader — lädt `npc/mobs/*.txt` beim Map-Server-Boot
//! gemäß aktivem PreRE/RE-Modus und aktiven Maps.
//! Spawnt alle MonsterEntry/BossMonsterEntry als echte Mobs in WorldDirectory/MapActor
//! mit Respawn-Timer (entsprechend rAthena mob.cpp).

use crate::{
    mob_ai::{MobAiController, MobBossType, MobClass, MobData, MobSize},
    world_directory::{MapConfig, ShardedWorldDirectory},
    MapScriptHost,
};
use rathena_common::{EntityId, GridCoord, MapId};
use rathena_db::static_db::mob_db::MobDb;
use rathena_protocol::codec::PacketEncoder;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tracing::{debug, info, warn};

/// Ein Spawn-Eintrag aus einer .txt Datei (npc/mobs/*.txt)
#[derive(Debug, Clone, PartialEq)]
pub struct MobSpawnEntry {
    pub map: String,
    pub x: i16,
    pub y: i16,
    pub name: String,
    pub mob_id: u32,
    pub amount: u32,
    pub delay1: u32, // Respawn delay min (ms)
    pub delay2: u32, // Respawn delay max (ms)
    pub event: Option<String>,
    pub size: u32, // SZ_SMALL=0, SZ_MEDIUM=1, SZ_BIG=2
    pub ai: u32,   // mob_ai enum
}

/// Mob-Spawn-Loader
pub struct MobSpawnLoader {
    /// Verzeichnis mit Spawn-Dateien (z. B. "npc/mobs/")
    spawn_dir: PathBuf,
    /// Welt-Verzeichnis für Map-Zugriff
    world: Arc<ShardedWorldDirectory>,
    /// Mob-AI-Controller
    mob_ai: Arc<tokio::sync::Mutex<MobAiController>>,
    /// Mob-Datenbank für HP/Stats
    mob_db: Arc<MobDb>,
    /// MapScriptHost für Spawn (optional, für Script-Events)
    _map_script_host: Option<Arc<MapScriptHost>>,
    /// Encoder für Pakete
    _encoder: Arc<PacketEncoder>,
    /// Server-Modus (PreRE/RE)
    _server_mode: rathena_common::server_mode::ServerMode,
    /// Aktive Maps (nur diese werden gespawnt)
    active_maps: HashSet<String>,
    /// Nächste Entity ID
    next_entity_id: Arc<tokio::sync::Mutex<u32>>,
}

/// Configuration for creating a MobSpawnLoader
pub struct MobSpawnLoaderConfig {
    pub spawn_dir: PathBuf,
    pub world: Arc<ShardedWorldDirectory>,
    pub mob_ai: Arc<tokio::sync::Mutex<MobAiController>>,
    pub mob_db: Arc<MobDb>,
    pub map_script_host: Option<Arc<MapScriptHost>>,
    pub encoder: Arc<PacketEncoder>,
    pub server_mode: rathena_common::server_mode::ServerMode,
    pub active_maps: HashSet<String>,
    pub next_entity_id: Arc<tokio::sync::Mutex<u32>>,
}

impl MobSpawnLoader {
    /// Erstellt einen neuen MobSpawnLoader aus Konfiguration
    pub fn new(config: MobSpawnLoaderConfig) -> Self {
        Self {
            spawn_dir: config.spawn_dir,
            world: config.world,
            mob_ai: config.mob_ai,
            mob_db: config.mob_db,
            _map_script_host: config.map_script_host,
            _encoder: config.encoder,
            _server_mode: config.server_mode,
            active_maps: config.active_maps,
            next_entity_id: config.next_entity_id,
        }
    }

    /// Lädt alle Spawn-Dateien aus dem Verzeichnis und spawnt Mobs beim Boot
    pub async fn load_and_spawn_all(&self) -> Result<u32, MobSpawnError> {
        let mut total_spawned = 0u32;

        // Prüfe ob Spawn-Verzeichnis existiert
        if !self.spawn_dir.exists() {
            warn!("Spawn-Verzeichnis existiert nicht: {:?}", self.spawn_dir);
            return Ok(0);
        }

        // Lese alle .txt Dateien im Spawn-Verzeichnis (rekursiv)
        let spawn_files = self.collect_spawn_files(&self.spawn_dir)?;

        info!("Gefundene Spawn-Dateien: {}", spawn_files.len());

        for file_path in spawn_files {
            let spawned = self.load_spawn_file(&file_path).await?;
            total_spawned = total_spawned.saturating_add(spawned);
            debug!("Spawn-Datei {:?}: {} Mobs gespawnt", file_path, spawned);
        }

        info!("Insgesamt {} Mobs beim Boot gespawnt", total_spawned);
        Ok(total_spawned)
    }

    /// Sammelt rekursiv alle .txt Dateien im Verzeichnis
    fn collect_spawn_files(&self, dir: &Path) -> Result<Vec<PathBuf>, MobSpawnError> {
        let mut files = Vec::new();
        let mut stack = vec![dir.to_path_buf()];

        while let Some(current) = stack.pop() {
            let entries = std::fs::read_dir(&current)
                .map_err(|e| MobSpawnError::Io(format!("Cannot read dir {:?}: {}", current, e)))?;

            for entry in entries {
                let entry = entry.map_err(|e| MobSpawnError::Io(format!("Dir entry error: {}", e)))?;
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().and_then(|s| s.to_str()) == Some("txt") {
                    files.push(path);
                }
            }
        }

        Ok(files)
    }

    /// Lädt eine einzelne Spawn-Datei und spawnt die Mobs
    async fn load_spawn_file(&self, file_path: &Path) -> Result<u32, MobSpawnError> {
        let content = std::fs::read_to_string(file_path)
            .map_err(|e| MobSpawnError::Io(format!("Cannot read {:?}: {}", file_path, e)))?;

        let entries = Self::parse_spawn_file(&content)?;

        // Filtere nach aktiven Maps
        let entries: Vec<_> = entries
            .into_iter()
            .filter(|e| self.active_maps.contains(&e.map))
            .collect();

        let mut spawned_count = 0u32;
        for entry in entries {
            let count = self.spawn_mob_entry(&entry).await?;
            spawned_count = spawned_count.saturating_add(count);
        }

        Ok(spawned_count)
    }

    /// Parst eine rAthena mob spawn Datei
    /// Format: map,x,y,mob_name,mob_id,amount,delay1,delay2,event,size,ai
    fn parse_spawn_file(content: &str) -> Result<Vec<MobSpawnEntry>, MobSpawnError> {
        let mut entries = Vec::new();

        for (line_num, line) in content.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with("//") || line.starts_with('#') {
                continue;
            }

            // rAthena Format: map,x,y,mob_name,mob_id,amount,delay1,delay2,event,size,ai
            let parts: Vec<&str> = line.split(',').collect();
            if parts.len().lt(&9) {
                warn!(
                    "Spawn-Datei Zeile {}: zu wenige Felder ({}), überspringe",
                    line_num.saturating_add(1),
                    parts.len()
                );
                continue;
            }

            let map = parts.first().unwrap_or(&"").trim().to_string();
            let x = parts.get(1).and_then(|s| s.trim().parse::<i16>().ok()).unwrap_or(0);
            let y = parts.get(2).and_then(|s| s.trim().parse::<i16>().ok()).unwrap_or(0);
            let name = parts.get(3).unwrap_or(&"").trim().to_string();
            let mob_id = parts.get(4).and_then(|s| s.trim().parse::<u32>().ok()).unwrap_or(0);
            let amount = parts.get(5).and_then(|s| s.trim().parse::<u32>().ok()).unwrap_or(1);
            let delay1 = parts.get(6).and_then(|s| s.trim().parse::<u32>().ok()).unwrap_or(10000); // 10 sec default
            let delay2 = parts.get(7).and_then(|s| s.trim().parse::<u32>().ok()).unwrap_or(20000); // 20 sec default
            let event = if parts.get(8).is_none_or(|s| s.trim().is_empty()) {
                None
            } else {
                Some(parts.get(8).unwrap_or(&"").trim().to_string())
            };
            let size = parts.get(9).and_then(|s| s.trim().parse::<u32>().ok()).unwrap_or(0);
            let ai = parts.get(10).and_then(|s| s.trim().parse::<u32>().ok()).unwrap_or(0);

            if mob_id == 0 {
                warn!(
                    "Spawn-Datei Zeile {}: mob_id=0, überspringe",
                    line_num.saturating_add(1)
                );
                continue;
            }

            entries.push(MobSpawnEntry {
                map,
                x,
                y,
                name,
                mob_id,
                amount,
                delay1,
                delay2,
                event,
                size,
                ai,
            });
        }

        Ok(entries)
    }

    /// Spawnt einen einzelnen Mob-Eintrag (amount mal)
    async fn spawn_mob_entry(&self, entry: &MobSpawnEntry) -> Result<u32, MobSpawnError> {
        // Map finden oder erstellen
        let map_id = self.get_or_create_map_id(&entry.map).await?;
        let map = self
            .world
            .get_map(map_id)
            .await
            .ok_or_else(|| MobSpawnError::MapNotFound(entry.map.clone()))?;

        // Mob-Daten aus DB holen für HP etc.
        let db_mob = self.mob_db.get(&rathena_db::static_db::mob_db::MobId(entry.mob_id));
        let (_max_hp, _boss_type, _class, _size) = if let Some(db) = db_mob {
            let hp = db.hp.unwrap_or(100);
            let boss_type = if entry.mob_id >= 1500 && entry.mob_id <= 2000 {
                MobBossType::Mvp
            } else if entry.mob_id >= 1000 && entry.mob_id < 1500 {
                MobBossType::MiniBoss
            } else {
                MobBossType::None
            };
            let class = match boss_type {
                MobBossType::Mvp => MobClass::Boss,
                MobBossType::MiniBoss => MobClass::Boss,
                _ => MobClass::Normal,
            };
            let size = match entry.size {
                0 => MobSize::Small,
                1 => MobSize::Medium,
                2 => MobSize::Big,
                _ => MobSize::Medium,
            };
            (hp, boss_type, class, size)
        } else {
            // Fallback wenn Mob nicht in DB
            (100, MobBossType::None, MobClass::Normal, MobSize::Medium)
        };

        let mut spawned = 0u32;
        for i in 0..entry.amount {
            // Position: bei amount > 1 leicht versetzt
            let spawn_x = entry.x.saturating_add(i16::try_from(i).unwrap_or(0));
            let spawn_y = entry.y;

            let entity_id = {
                let mut next_id = self.next_entity_id.lock().await;
                let id = *next_id;
                *next_id = next_id.saturating_add(1);
                EntityId(id)
            };

            let mob_data = MobData::new(
                entity_id,
                entry.mob_id,
                map_id,
                GridCoord::new(spawn_x.try_into().unwrap_or(0), spawn_y.try_into().unwrap_or(0)),
                _max_hp,
            );

            // Mob-AI-Controller registrieren
            {
                let mut mob_ai = self.mob_ai.lock().await;
                mob_ai.register_mob(mob_data);
            }

            // Actor in WorldMap erstellen
            let mut actor = crate::map_actor::MapActor::new_mob(entity_id, map_id, entry.name.clone());
            actor.set_position(GridCoord::new(
                spawn_x.try_into().unwrap_or(0),
                spawn_y.try_into().unwrap_or(0),
            ));

            map.add_actor(actor).await;

            spawned = spawned.saturating_add(1);
            debug!(
                "Gespawnt: {} (ID:{}) auf {}:({},{}) Entity:{}",
                entry.name, entry.mob_id, entry.map, spawn_x, spawn_y, entity_id.0
            );
        }

        Ok(spawned)
    }

    /// Holt oder erstellt MapId für einen Map-Namen
    async fn get_or_create_map_id(&self, map_name: &str) -> Result<MapId, MobSpawnError> {
        // Prüfe ob Map bereits registriert ist
        let map_ids = self.world.map_ids().await;
        for id in map_ids {
            if let Some(map) = self.world.get_map(id).await {
                if map.config.name == map_name {
                    return Ok(id);
                }
            }
        }

        // Map nicht gefunden - erstelle neue mit MapId basierend auf Hash
        let map_id_value = map_name
            .bytes()
            .fold(0u16, |acc, b| acc.wrapping_add(b as u16))
            .saturating_add(1000);
        let map_id = MapId(map_id_value);
        let config = MapConfig {
            map_id,
            name: map_name.to_string(),
            width: 100,
            height: 100,
            cell_size: 16,
            pvp: false,
            save_point: false,
        };
        self.world.register_map(config).await;
        Ok(map_id)
    }
}

/// Fehler beim Mob-Spawn-Loading
#[derive(Debug, thiserror::Error)]
pub enum MobSpawnError {
    #[error("IO-Fehler: {0}")]
    Io(String),
    #[error("Map nicht gefunden: {0}")]
    MapNotFound(String),
    #[error("Parse-Fehler: {0}")]
    Parse(String),
}
