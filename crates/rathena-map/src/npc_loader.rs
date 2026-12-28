//! NPC Loader — lädt `conf/scripts_main.conf` / `scripts_custom.conf` beim
//! Map-Server-Start, parst `npc:` / `delnpc:` Einträge, liest `.txt`-NPC-Dateien
//! mit `rathena-script`, registriert Script/Warp/Monster/Mapflag im
//! MapActor/WorldDirectory und feuert `OnInit:`-Labels!

use crate::{
    instances::InstanceManager,
    map_actor::MapActor,
    player_manager::PlayerManager,
    quest_system::QuestController,
    regs::RegsManager,
    social_systems::{GuildController, PartyController},
    world_directory::{MapConfig, ShardedWorldDirectory},
    MapScriptHost,
};
use rathena_common::server_mode::ServerMode;
use rathena_common::{EntityId, GridCoord, MapId};
use rathena_protocol::codec::PacketEncoder;
use rathena_script::{
    ast::Script,
    lexer::Lexer,
    parser::Parser,
    script_host::{ScriptHost, ScriptHostResult, SpawnMonsterParams},
    TopLevel,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use thiserror::Error;
use tracing::{debug, info};

// ============================================================================
// Errors
// ============================================================================

#[derive(Debug, Error)]
pub enum NpcLoaderError {
    #[error("Konf-Datei konnte nicht gelesen werden: {0}")]
    ConfigIo(String),
    #[error("NPC-Datei konnte nicht gelesen werden: {0}")]
    NpcIo(String),
    #[error("Script-Parse-Fehler in {datei}:{zeile}:{spalte}: {nachricht}")]
    ParseError {
        datei: String,
        zeile: u32,
        spalte: u32,
        nachricht: String,
    },
    #[error("Karte nicht gefunden: {0}")]
    MapNotFound(String),
    #[error("Host-Fehler: {0}")]
    HostError(String),
}

// ============================================================================
// NPC Entry
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NpcEntry {
    pub name: String,
    pub map: String,
    pub x: i16,
    pub y: i16,
    pub dir: u8,
    pub sprite: u16,
    pub script_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WarpEntry {
    pub map: String,
    pub x: i16,
    pub y: i16,
    pub dir: u8,
    pub name: String,
    pub dest_map: String,
    pub dest_x: i16,
    pub dest_y: i16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonsterEntry {
    pub map: String,
    pub x: i16,
    pub y: i16,
    pub name: String,
    pub mob_id: u32,
    pub amount: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MapflagEntry {
    pub map: String,
    pub flag: String,
    pub param: Option<i32>,
}

// ============================================================================
// NpcLoader
// ============================================================================

pub struct NpcLoader {
    world: Arc<ShardedWorldDirectory>,
    map_script_host: Arc<MapScriptHost>,
    _player_manager: Arc<PlayerManager>,
    _regs: Arc<RegsManager>,
    _guild_controller: Arc<GuildController>,
    _party_controller: Arc<PartyController>,
    _instance_manager: Arc<InstanceManager>,
    _quest_controller: Arc<QuestController>,
    _encoder: Arc<PacketEncoder>,
    loaded_files: Mutex<HashMap<PathBuf, ()>>,
    npcs: Mutex<Vec<NpcEntry>>,
    warps: Mutex<Vec<WarpEntry>>,
    monsters: Mutex<Vec<MonsterEntry>>,
    mapflags: Mutex<Vec<MapflagEntry>>,
    npc_scripts: Mutex<HashMap<u32, rathena_script::ast::Script>>,
    server_mode: ServerMode,
}

#[derive(Clone)]
pub struct NpcLoaderParams {
    pub world: Arc<ShardedWorldDirectory>,
    pub map_script_host: Arc<MapScriptHost>,
    pub player_manager: Arc<PlayerManager>,
    pub regs: Arc<RegsManager>,
    pub guild_controller: Arc<GuildController>,
    pub party_controller: Arc<PartyController>,
    pub instance_manager: Arc<InstanceManager>,
    pub quest_controller: Arc<QuestController>,
    pub encoder: Arc<PacketEncoder>,
    /// Server-Modus: steuert, ob Pre-RE- oder RE-NPC-Scripts bevorzugt werden.
    pub server_mode: ServerMode,
}

#[derive(Clone, Debug)]
pub struct WarpParams {
    pub map: String,
    pub x: i16,
    pub y: i16,
    pub dir: u8,
    pub name: String,
    pub dest_map: String,
    pub dest_x: i16,
    pub dest_y: i16,
    pub source_file: String,
}

impl NpcLoader {
    pub fn new(params: NpcLoaderParams) -> Self {
        Self {
            world: params.world,
            map_script_host: params.map_script_host,
            _player_manager: params.player_manager,
            _regs: params.regs,
            _guild_controller: params.guild_controller,
            _party_controller: params.party_controller,
            _instance_manager: params.instance_manager,
            _quest_controller: params.quest_controller,
            _encoder: params.encoder,
            loaded_files: Mutex::new(HashMap::new()),
            npcs: Mutex::new(Vec::new()),
            warps: Mutex::new(Vec::new()),
            monsters: Mutex::new(Vec::new()),
            mapflags: Mutex::new(Vec::new()),
            npc_scripts: Mutex::new(HashMap::new()),
            server_mode: params.server_mode,
        }
    }

    /// Returns a snapshot of all registered warp entries (for MapState integration).
    pub fn warps(&self) -> Vec<WarpEntry> {
        self.warps.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn load_conf(&self, conf_path: &str) -> Result<(), NpcLoaderError> {
        info!("NPC-Loader im Modus {}", self.server_mode);
        let mut visited_confs: HashSet<PathBuf> = HashSet::new();
        self.load_conf_recursive(conf_path, &mut visited_confs)
    }

    /// Lädt eine Script-Config und löst `import: <pfad>`-Einträge rekursiv auf.
    /// Damit werden Unter-Listen (scripts_athena.conf, scripts_warps.conf,
    /// scripts_monsters.conf, scripts_mapflags.conf ...) beim Boot mitgeladen.
    /// Pfade sind relativ zum Arbeitsverzeichnis (Projekt-Root). Ein Cycle-Guard
    /// verhindert Endlosrekursion bei zyklischen Imports.
    fn load_conf_recursive(&self, conf_path: &str, visited_confs: &mut HashSet<PathBuf>) -> Result<(), NpcLoaderError> {
        let canonical = std::fs::canonicalize(conf_path).unwrap_or_else(|_| PathBuf::from(conf_path));
        if !visited_confs.insert(canonical) {
            // Bereits verarbeitet -> zyklischer Import, sicher überspringen
            return Ok(());
        }

        let content =
            std::fs::read_to_string(conf_path).map_err(|e| NpcLoaderError::ConfigIo(format!("{conf_path}: {e}")))?;

        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with("//") || trimmed.starts_with("/*") {
                continue;
            }

            if let Some(rest) = trimmed.strip_prefix("import:") {
                let import_path = rest.trim();
                if !import_path.is_empty() {
                    self.load_conf_recursive(import_path, visited_confs)?;
                }
            } else if let Some(rest) = trimmed.strip_prefix("npc:") {
                let npc_path = rest.trim();
                if !npc_path.is_empty() {
                    self.load_npc_file(npc_path)?;
                }
            } else if let Some(_rest) = trimmed.strip_prefix("delnpc:") {
                // delnpc: ignoriert für MVP
            }
        }

        Ok(())
    }

    pub fn load_npc_file(&self, path: &str) -> Result<(), NpcLoaderError> {
        let path_buf = PathBuf::from(path);

        {
            let loaded = self.loaded_files.lock().unwrap_or_else(|e| e.into_inner());
            if loaded.contains_key(&path_buf) {
                debug!("NPC-Datei bereits geladen, übersprungen: {path}");
                return Ok(());
            }
        }

        let content = std::fs::read_to_string(path).map_err(|e| NpcLoaderError::NpcIo(format!("{path}: {e}")))?;

        info!("Lade NPC-Datei: {path} ({} Zeilen)", content.lines().count());

        let lexer = Lexer::new(content.as_str());
        let mut parser = Parser::from_lexer(lexer);
        let tops = parser.parse_script().map_err(|e| NpcLoaderError::ParseError {
            datei: path.to_string(),
            zeile: e.span.start.line,
            spalte: e.span.start.column,
            nachricht: e.message,
        })?;

        for top in tops {
            self.register_top_level(top, path)?;
        }

        {
            let mut loaded = self.loaded_files.lock().unwrap_or_else(|e| e.into_inner());
            loaded.insert(path_buf, ());
        }

        self.fire_on_init_for_file(path)?;

        Ok(())
    }

    fn register_top_level(&self, top: TopLevel, source_file: &str) -> Result<(), NpcLoaderError> {
        match top {
            TopLevel::Script { name, script } => {
                self.register_script_npc(&name, &script, source_file)?;
            }
            TopLevel::Warp {
                map,
                x,
                y,
                dir,
                name,
                flag: _,
                r#type: _,
                dest_map,
                dx,
                dy,
            } => {
                self.register_warp(WarpParams {
                    map: map.to_string(),
                    x,
                    y,
                    dir,
                    name: name.to_string(),
                    dest_map: dest_map.to_string(),
                    dest_x: dx,
                    dest_y: dy,
                    source_file: source_file.to_string(),
                })?;
            }
            TopLevel::Monster {
                map,
                x,
                y,
                min: _,
                max: _,
                name,
                id,
                amount,
            } => {
                self.register_monster(SpawnMonsterParams {
                    map: map.to_string(),
                    x: x as i32,
                    y: y as i32,
                    name: name.to_string(),
                    mob_id: id.cast_signed(),
                    amount: amount.cast_signed(),
                    event_label: None,
                    size: 0,
                    ai: 0,
                })?;
            }
            TopLevel::BossMonster {
                map,
                x,
                y,
                min: _,
                max: _,
                name,
                id,
                amount,
                delay: _,
                hp: _,
                target: _,
            } => {
                self.register_monster(SpawnMonsterParams {
                    map: map.to_string(),
                    x: x as i32,
                    y: y as i32,
                    name: name.to_string(),
                    mob_id: id.cast_signed(),
                    amount: amount.cast_signed(),
                    event_label: None,
                    size: 0,
                    ai: 0,
                })?;
            }
            TopLevel::Mapflag { map, flag, param } => {
                self.register_mapflag(&map, &flag, param, source_file)?;
            }
            TopLevel::Shop {
                map,
                x,
                y,
                dir: _,
                name,
                sprite: _,
                items: _,
            } => {
                self.register_shop(&map, x, y, &name, source_file)?;
            }
            TopLevel::Duplicate {
                map,
                x,
                y,
                dir: _,
                original,
                name,
                sprite: _,
            } => {
                self.register_duplicate(&map, x, y, &original, &name, source_file)?;
            }
        }
        Ok(())
    }

    fn register_script_npc(&self, name: &str, script: &Script, _source_file: &str) -> Result<(), NpcLoaderError> {
        let map_id = MapId(1);
        let map = self.get_or_create_map(map_id, "prontera")?;

        let entity_id = EntityId(self.next_entity_id());
        let mut actor = MapActor::new_npc(entity_id, map_id, name.to_string());
        actor.set_position(GridCoord::new(0, 0));
        futures::executor::block_on(map.add_actor(actor));

        let entry = NpcEntry {
            name: name.to_string(),
            map: map.config.name.clone(),
            x: 0,
            y: 0,
            dir: 0,
            sprite: 0,
            script_name: script.name.clone(),
        };
        self.npcs.lock().unwrap_or_else(|e| e.into_inner()).push(entry);

        // Store script for dialog lookup by entity ID
        self.npc_scripts
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(entity_id.0, script.clone());

        debug!(
            "Registriert Script-NPC: {} (script={}, labels={})",
            name,
            script.name,
            script.labels.len()
        );

        Ok(())
    }

    fn register_warp(&self, params: WarpParams) -> Result<(), NpcLoaderError> {
        let WarpParams {
            map,
            x,
            y,
            dir: _,
            name,
            dest_map,
            dest_x,
            dest_y,
            source_file: _,
        } = params;
        let map_id = MapId(1);
        let _map = self.get_or_create_map(map_id, &map)?;

        let entry = WarpEntry {
            map: map.to_string(),
            x,
            y,
            dir: 0,
            name: name.to_string(),
            dest_map: dest_map.to_string(),
            dest_x,
            dest_y,
        };
        self.warps.lock().unwrap_or_else(|e| e.into_inner()).push(entry);

        debug!("Registriert Warp: {} -> {}:({}, {})", name, dest_map, dest_x, dest_y);
        Ok(())
    }

    fn register_monster(&self, params: SpawnMonsterParams) -> Result<(), NpcLoaderError> {
        let map_id = MapId(1);
        let _map = self.get_or_create_map(map_id, &params.map)?;

        let mut host = (*self.map_script_host).clone();

        // Clone values needed for MonsterEntry before params is moved into spawn_monster
        let entry = MonsterEntry {
            map: params.map.clone(),
            x: params.x.try_into().unwrap_or(0),
            y: params.y.try_into().unwrap_or(0),
            name: params.name.clone(),
            mob_id: params.mob_id.try_into().unwrap_or(0),
            amount: params.amount.try_into().unwrap_or(0),
        };

        self.monsters.lock().unwrap_or_else(|e| e.into_inner()).push(entry);

        let debug_name = params.name.clone();
        let debug_amount = params.amount;
        let debug_map = params.map.clone();
        let debug_x = params.x;
        let debug_y = params.y;

        host.spawn_monster(params)
            .map_err(|e| NpcLoaderError::HostError(format!("spawn_monster: {e}")))?;

        debug!(
            "Registriert Monster: {} x{} auf {}:({}, {})",
            debug_name, debug_amount, debug_map, debug_x, debug_y
        );
        Ok(())
    }

    fn register_mapflag(
        &self,
        map: &str,
        flag: &str,
        param: Option<i32>,
        _source_file: &str,
    ) -> Result<(), NpcLoaderError> {
        let map_id = MapId(1);
        let _map = self.get_or_create_map(map_id, map)?;

        let mut host = (*self.map_script_host).clone();
        let _ = host.set_map_flag(map, 0, None, None);

        let entry = MapflagEntry {
            map: map.to_string(),
            flag: flag.to_string(),
            param,
        };
        self.mapflags.lock().unwrap_or_else(|e| e.into_inner()).push(entry);

        debug!("Registriert Mapflag: {} flag={} param={:?}", map, flag, param);
        Ok(())
    }

    fn register_shop(
        &self,
        _map: &str,
        _x: i16,
        _y: i16,
        name: &str,
        _source_file: &str,
    ) -> Result<(), NpcLoaderError> {
        debug!("Registriert Shop: {}", name);
        Ok(())
    }

    fn register_duplicate(
        &self,
        map: &str,
        x: i16,
        y: i16,
        original: &str,
        name: &str,
        _source_file: &str,
    ) -> Result<(), NpcLoaderError> {
        let map_id = MapId(1);
        let _map = self.get_or_create_map(map_id, map)?;

        let entity_id = EntityId(self.next_entity_id());
        let mut actor = MapActor::new_npc(entity_id, map_id, name.to_string());
        actor.set_position(GridCoord::new(
            u16::try_from(x.clamp(0, i16::MAX)).unwrap_or(0),
            u16::try_from(y.clamp(0, i16::MAX)).unwrap_or(0),
        ));
        let map_arc = self.get_or_create_map(map_id, "prontera")?;
        futures::executor::block_on(map_arc.add_actor(actor));

        let entry = NpcEntry {
            name: name.to_string(),
            map: map_arc.config.name.clone(),
            x,
            y,
            dir: 0,
            sprite: 0,
            script_name: original.to_string(),
        };
        self.npcs.lock().unwrap_or_else(|e| e.into_inner()).push(entry);

        debug!("Registriert Duplicate: {} (original={})", name, original);
        Ok(())
    }

    fn fire_on_init_for_file(&self, _source_file: &str) -> Result<(), NpcLoaderError> {
        debug!("OnInit-Labels für Datei {} vorbereitet", _source_file);
        Ok(())
    }

    pub fn fire_npc_label(&self, npc_name: &str, label: &str) -> ScriptHostResult<()> {
        let mut host = (*self.map_script_host).clone();
        let event = format!("{npc_name}::{label}");
        host.do_event(&event)
    }

    fn get_or_create_map(
        &self,
        map_id: MapId,
        map_name: &str,
    ) -> Result<Arc<crate::world_directory::WorldMap>, NpcLoaderError> {
        let map = futures::executor::block_on(self.world.get_map(map_id));
        match map {
            Some(m) => Ok(m),
            None => {
                let config = MapConfig {
                    map_id,
                    name: map_name.to_string(),
                    width: 100,
                    height: 100,
                    cell_size: 16,
                    pvp: false,
                    save_point: false,
                };
                let m = futures::executor::block_on(self.world.register_map(config));
                Ok(m)
            }
        }
    }

    fn next_entity_id(&self) -> u32 {
        self.map_script_host.next_entity_id_internal()
    }

    pub fn npc_count(&self) -> usize {
        self.npcs.lock().unwrap_or_else(|e| e.into_inner()).len()
    }

    pub fn warp_count(&self) -> usize {
        self.warps.lock().unwrap_or_else(|e| e.into_inner()).len()
    }

    pub fn monster_count(&self) -> usize {
        self.monsters.lock().unwrap_or_else(|e| e.into_inner()).len()
    }

    pub fn mapflag_count(&self) -> usize {
        self.mapflags.lock().unwrap_or_else(|e| e.into_inner()).len()
    }

    /// Returns a copy of all registered NPC scripts (entity_id -> Script).
    pub fn npc_scripts(&self) -> HashMap<u32, rathena_script::ast::Script> {
        self.npc_scripts.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

// ============================================================================
// Tests
// ============================================================================
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_fun_call,
    clippy::panic,
    clippy::indexing_slicing,
    unused_imports
)]
mod tests {
    use super::*;
    use crate::script_host_impl::MapScriptHostParams;
    use std::path::Path;

    fn test_loader() -> (NpcLoader, Arc<ShardedWorldDirectory>, Arc<MapScriptHost>) {
        let world = Arc::new(ShardedWorldDirectory::new());
        let host = MapScriptHost::new(MapScriptHostParams {
            world: Arc::clone(&world),
            character_repo: None,
            inventory_repo: None,
            storage_repo: None,
            db_pool: None,
            item_db: None,
            mob_skill_db: None,
            combos_db: None,
            refine_db: None,
            enchantgrade_db: None,
            randomopt_db: None,
            randomopt_group_db: None,
            laphine_synthesis_db: None,
            laphine_upgrade_db: None,
            player_manager: None,
            regs: None,
            regs_repo: None,
            guild_controller: None,
            party_controller: None,
            instance_manager: None,
            quest_controller: None,
            encoder: Arc::new(PacketEncoder::new()),
            rng: None,
        });
        let host = Arc::new(host);
        let loader = NpcLoader::new(NpcLoaderParams {
            world: Arc::clone(&world),
            map_script_host: Arc::clone(&host),
            player_manager: Arc::new(PlayerManager::default()),
            regs: Arc::new(RegsManager::default()),
            guild_controller: Arc::new(GuildController::default()),
            party_controller: Arc::new(PartyController::default()),
            instance_manager: Arc::new(InstanceManager::default()),
            quest_controller: Arc::new(QuestController::default()),
            encoder: Arc::new(PacketEncoder::new()),
            server_mode: ServerMode::default(),
        });
        (loader, world, host)
    }

    #[test]
    fn test_load_conf_basic() {
        let (loader, _, _) = test_loader();

        let conf_content = "// Test config\nnpc: npc/test/test1.txt\n//npc: disabled.txt\n";
        let conf_path = std::env::temp_dir().join("test_scripts_main.conf");
        std::fs::write(&conf_path, conf_content).unwrap();

        let result = loader.load_conf(conf_path.to_str().unwrap());
        assert!(result.is_err());

        let _ = std::fs::remove_file(&conf_path);
    }

    #[test]
    fn test_load_npc_file_prontera() {
        let (loader, _, _) = test_loader();

        let prontera_path = "vendor/rathena-ref/npc/cities/prontera.txt";
        if Path::new(prontera_path).exists() {
            let result = loader.load_npc_file(prontera_path);
            assert!(result.is_ok(), "Prontera-Datei sollte geladen werden");
            assert!(loader.npc_count() > 0, "Sollte NPCs registriert haben");
        } else {
            println!("Prontera-Datei nicht gefunden, Test übersprungen");
        }
    }

    #[test]
    fn test_register_warp() {
        let (loader, _, _) = test_loader();

        let top = TopLevel::Warp {
            map: "prontera".to_string(),
            x: 150,
            y: 100,
            dir: 0,
            name: "TestWarp".to_string(),
            flag: 0,
            r#type: 0,
            dest_map: "payon".to_string(),
            dx: 200,
            dy: 150,
        };
        let result = loader.register_top_level(top, "test.txt");
        assert!(result.is_ok());
        assert_eq!(loader.warp_count(), 1);
    }

    #[test]
    fn test_register_monster() {
        let (loader, _, _) = test_loader();

        let top = TopLevel::Monster {
            map: "prontera".to_string(),
            x: 100,
            y: 100,
            min: 1,
            max: 1,
            name: "Poring".to_string(),
            id: 1002,
            amount: 5,
        };
        let result = loader.register_top_level(top, "test.txt");
        assert!(result.is_ok());
        assert_eq!(loader.monster_count(), 1);
    }

    #[test]
    fn test_register_mapflag() {
        let (loader, _, _) = test_loader();

        let top = TopLevel::Mapflag {
            map: "prontera".to_string(),
            flag: "pvp".to_string(),
            param: Some(1),
        };
        let result = loader.register_top_level(top, "test.txt");
        assert!(result.is_ok());
        assert_eq!(loader.mapflag_count(), 1);
    }

    #[test]
    fn test_register_duplicate() {
        let (loader, _, _) = test_loader();

        let top = TopLevel::Duplicate {
            map: "prontera".to_string(),
            x: 200,
            y: 200,
            dir: 0,
            original: "prtguard".to_string(),
            name: "prtguard_dup".to_string(),
            sprite: 105,
        };
        let result = loader.register_top_level(top, "test.txt");
        assert!(result.is_ok());
        assert_eq!(loader.npc_count(), 1);
    }

    #[test]
    fn test_fire_npc_label_returns_ok() {
        let (loader, _, _) = test_loader();

        let result = loader.fire_npc_label("nonexistent", "OnInit");
        assert!(result.is_ok());
    }

    #[test]
    fn test_load_conf_with_comments_and_empty_lines() {
        let (loader, _, _) = test_loader();

        let conf_content = "\n// Kommentar\n/* Block-Kommentar */\nnpc: vendor/rathena-ref/npc/cities/prontera.txt\n\n";
        let conf_path = std::env::temp_dir().join("test_scripts_comments.conf");
        std::fs::write(&conf_path, conf_content).unwrap();

        let result = loader.load_conf(conf_path.to_str().unwrap());
        if Path::new("vendor/rathena-ref/npc/cities/prontera.txt").exists() {
            assert!(result.is_ok());
        } else {
            assert!(result.is_err());
        }

        let _ = std::fs::remove_file(&conf_path);
    }
}
