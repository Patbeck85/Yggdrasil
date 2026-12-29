//! Mob repository for loading mob combat statistics from mob_db.yml.
//!
//! Vendor-Referenz: vendor/rathena-ref/db/re/mob_db.yml
//!
//! Dieses Repository lädt Mob-Daten aus der YAML-Datenbank und stellt
//! Kampfwerte für das Combat-System bereit.

use crate::error::{DbError, DbResult};
use crate::static_db::mob_db::{MobData, MobDb, MobId};
use crate::yaml_loader::{YamlDb, YamlDbConfig};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};

/// Kampfwerte eines Mobs (vereinfacht für Combat-System).
#[derive(Debug, Clone, PartialEq)]
pub struct MobCombatStats {
    pub mob_id: u32,
    pub name: String,
    pub level: u32,
    pub hp: u32,
    pub attack: u32,
    pub attack2: u32,
    pub defense: u32,
    pub magic_defense: u32,
    pub attack_range: u32,
    pub size: String,
    pub race: String,
    pub element: String,
}

/// Repository für Mob-Daten aus mob_db.yml.
pub struct MobRepository {
    db: Arc<RwLock<Option<MobDb>>>,
    cache: Arc<RwLock<HashMap<u32, MobCombatStats>>>,
}

impl MobRepository {
    /// Erstellt ein neues MobRepository.
    pub fn new() -> Self {
        Self {
            db: Arc::new(RwLock::new(None)),
            cache: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Lädt die Mob-Datenbank aus einem YAML-Verzeichnis.
    ///
    /// # Arguments
    /// * `db_root` - Pfad zum Wurzelverzeichnis der Datenbank
    /// * `config` - Konfiguration für das Laden (Layer, etc.)
    ///
    /// # Returns
    /// * `Ok(())` wenn erfolgreich geladen
    /// * `Err(DbError)` wenn Laden fehlschlägt
    pub fn load(&self, db_root: impl Into<PathBuf>, config: YamlDbConfig) -> DbResult<()> {
        let layers = config.layers.clone();
        let _yaml_db = YamlDb::<MobId>::load_named(config, "mob_db.yml")?;
        let new_config = YamlDbConfig::new(db_root).with_layers(layers);
        let mob_db = MobDb::load_named(new_config, "mob_db.yml")?;

        let mut db = self
            .db
            .write()
            .map_err(|e| DbError::Serialization(format!("Failed to acquire write lock: {e}")))?;
        *db = Some(mob_db);

        // Cache leeren, da sich Daten geändert haben
        let mut cache = self
            .cache
            .write()
            .map_err(|e| DbError::Serialization(format!("Failed to acquire cache write lock: {e}")))?;
        cache.clear();

        Ok(())
    }

    /// Holt die Kampfwerte eines Mobs.
    ///
    /// # Arguments
    /// * `mob_id` - Die ID des Mobs
    ///
    /// # Returns
    /// * `Ok(Some(MobCombatStats))` wenn der Mob gefunden wurde
    /// * `Ok(None)` wenn der Mob nicht in der Datenbank ist
    /// * `Err(DbError)` wenn ein Fehler beim Laden auftritt
    pub fn get_combat_stats(&self, mob_id: u32) -> DbResult<Option<MobCombatStats>> {
        // Zuerst im Cache suchen
        {
            let cache = self
                .cache
                .read()
                .map_err(|e| DbError::Serialization(format!("Failed to acquire cache read lock: {e}")))?;
            if let Some(stats) = cache.get(&mob_id) {
                return Ok(Some(stats.clone()));
            }
        }

        // Datenbank laden, falls nicht geschehen
        let db_lock = self
            .db
            .read()
            .map_err(|e| DbError::Serialization(format!("Failed to acquire db read lock: {e}")))?;
        let db = db_lock
            .as_ref()
            .ok_or_else(|| DbError::Serialization("MobDb not loaded".to_string()))?;

        // Mob aus Datenbank holen
        let mob_data = db.get(&MobId(mob_id));
        let stats = mob_data.map(|data| self.convert_to_combat_stats(mob_id, &data));

        // In Cache speichern
        if let Some(ref stats) = stats {
            let mut cache = self
                .cache
                .write()
                .map_err(|e| DbError::Serialization(format!("Failed to acquire cache write lock: {e}")))?;
            cache.insert(mob_id, stats.clone());
        }

        Ok(stats)
    }

    /// Konvertiert MobData zu MobCombatStats.
    fn convert_to_combat_stats(&self, mob_id: u32, data: &MobData) -> MobCombatStats {
        MobCombatStats {
            mob_id,
            name: data.name.clone(),
            level: data.level.unwrap_or(1),
            hp: data.hp.unwrap_or(1),
            attack: data.attack.unwrap_or(0),
            attack2: data.attack2.unwrap_or(0),
            defense: data.defense.unwrap_or(0),
            magic_defense: data.magic_defense.unwrap_or(0),
            attack_range: data.attack_range.unwrap_or(1),
            size: data.size.clone().unwrap_or_else(|| "Small".to_string()),
            race: data.race.clone().unwrap_or_else(|| "Formless".to_string()),
            element: data.element.clone().unwrap_or_else(|| "Neutral".to_string()),
        }
    }

    /// Prüft, ob die Datenbank geladen ist.
    pub fn is_loaded(&self) -> bool {
        self.db.read().map(|db| db.is_some()).unwrap_or(false)
    }

    /// Gibt die Anzahl geladener Mobs zurück.
    pub fn mob_count(&self) -> DbResult<usize> {
        let db = self
            .db
            .read()
            .map_err(|e| DbError::Serialization(format!("Failed to acquire db read lock: {e}")))?;
        Ok(db.as_ref().map(|db| db.len()).unwrap_or(0))
    }
}

impl Default for MobRepository {
    fn default() -> Self {
        Self::new()
    }
}
