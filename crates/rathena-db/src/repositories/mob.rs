//! Mob repository for loading mob combat statistics from mob_db.yml.
//!
//! Vendor-Referenz: vendor/rathena-ref/db/re/mob_db.yml
//!
//! Dieses Repository lädt Mob-Daten aus der YAML-Datenbank und stellt
//! Kampfwerte für das Combat-System bereit.

use crate::error::{DbError, DbResult};
use crate::static_db::mob_db::{MobData, MobDb, MobId};
use crate::static_db::mob_skill_db::{
    MobSkillCondition, MobSkillDb, MobSkillEntry, MobSkillId, MobSkillState, MobSkillTarget,
};
use crate::static_db::FromYamlValue;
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
    /// HIT (Trefferchance) — abgeleitet aus Dex (mob_db.yml), siehe
    /// vendor/rathena-ref/src/map/status.cpp:2634 (status_set_base baut hit
    /// aus der Basis-Dex auf).
    pub hit: u32,
    /// LUK (Glück) — benötigt für Crit-Würfelung (rAthena battle.cpp:3017:
    /// cri -= tstatus->luk * 3 für Mob-Ziele). MobData liefert aktuell kein
    /// Luk-Feld → 0 als Platzhalter, später aus mob_db.yml befüllen.
    pub luk: u32,
    /// FLEE2 (Lucky Dodge rate, per mille 0-1000) — benötigt für Lucky Dodge
    /// (rAthena battle.cpp:5424). MobData liefert aktuell kein Flee2-Feld → 0.
    pub flee2: u32,
    pub size: String,
    pub race: String,
    pub element: String,
}

/// Ein Mob-Skill-Eintrag für das Combat-System.
///
/// Vendor-Referenz: vendor/rathena-ref/db/re/mob_skill_db.txt
/// Struktur: MobID,Dummy,State,SkillID,SkillLv,Rate,CastTime,Delay,Cancelable,Target,Condition,...
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MobSkill {
    pub mob_id: u32,
    pub desc: Option<String>,
    pub state: MobSkillState,
    pub skill_id: u32,
    pub skill_lv: u32,
    pub rate: u32,
    pub cast_time: u32,
    pub delay: u32,
    pub cancelable: bool,
    pub target: MobSkillTarget,
    pub condition: MobSkillCondition,
    pub condition_value: i32,
    pub val1: i32,
    pub val2: i32,
    pub val3: i32,
    pub val4: i32,
    pub val5: i32,
    pub emotion: u32,
    pub chat: Option<String>,
}

/// Repository für Mob-Daten aus mob_db.yml und mob_skill_db.yml.
pub struct MobRepository {
    db: Arc<RwLock<Option<Arc<MobDb>>>>,
    skill_db: Arc<RwLock<Option<Arc<MobSkillDb>>>>,
    cache: Arc<RwLock<HashMap<u32, MobCombatStats>>>,
    skill_cache: Arc<RwLock<HashMap<u32, Vec<MobSkill>>>>,
}

impl MobRepository {
    /// Erstellt ein neues, leeres MobRepository.
    pub fn new() -> Self {
        Self {
            db: Arc::new(RwLock::new(None)),
            skill_db: Arc::new(RwLock::new(None)),
            cache: Arc::new(RwLock::new(HashMap::new())),
            skill_cache: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Bindet bereits geladene Datenbanken an das Repository (vermeidet
    /// doppelte Speicherung, wenn `MobDb`/`MobSkillDb` bereits zentral
    /// in `MapState` vorgehalten werden).
    pub fn with_db(db: Arc<MobDb>, skill_db: Arc<MobSkillDb>) -> Self {
        Self {
            db: Arc::new(RwLock::new(Some(db))),
            skill_db: Arc::new(RwLock::new(Some(skill_db))),
            cache: Arc::new(RwLock::new(HashMap::new())),
            skill_cache: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Lädt die Mob-Datenbank und Mob-Skill-Datenbank aus YAML-Verzeichnissen.
    ///
    /// # Arguments
    /// * `db_root` - Pfad zum Wurzelverzeichnis der Datenbank
    /// * `config` - Konfiguration für das Laden (Layer, etc.)
    ///
    /// # Returns
    /// * `Ok(())` wenn erfolgreich geladen
    /// * `Err(DbError)` wenn Laden fehlschlägt
    pub fn load(&self, db_root: impl Into<PathBuf>, config: YamlDbConfig) -> DbResult<()> {
        let db_root_path = db_root.into();
        let layers = config.layers.clone();
        let _yaml_db = YamlDb::<MobId>::load_named(config, "mob_db.yml")?;
        let new_config = YamlDbConfig::new(db_root_path.clone()).with_layers(layers.clone());
        let mob_db = MobDb::load_named(new_config, "mob_db.yml")?;

        let skill_config = YamlDbConfig::new(db_root_path.clone()).with_layers(layers);
        let _yaml_skill_db = YamlDb::<MobSkillId>::load_named(skill_config.clone(), "mob_skill_db.yml")?;
        let skill_db = MobSkillDb::load_named(skill_config, "mob_skill_db.yml")?;
        let mut db = self
            .db
            .write()
            .map_err(|e| DbError::Serialization(format!("Failed to acquire write lock: {e}")))?;
        *db = Some(Arc::new(mob_db));

        let mut skill_db_lock = self
            .skill_db
            .write()
            .map_err(|e| DbError::Serialization(format!("Failed to acquire write lock: {e}")))?;
        *skill_db_lock = Some(Arc::new(skill_db));

        // Cache leeren, da sich Daten geändert haben
        let mut cache = self
            .cache
            .write()
            .map_err(|e| DbError::Serialization(format!("Failed to acquire cache write lock: {e}")))?;
        cache.clear();

        let mut skill_cache = self
            .skill_cache
            .write()
            .map_err(|e| DbError::Serialization(format!("Failed to acquire cache write lock: {e}")))?;
        skill_cache.clear();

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

    /// Holt die Skills eines Mobs aus mob_skill_db.yml.
    ///
    /// Gibt alle Skills zurück, die auf den Mob angewendet werden können.
    ///
    /// # Arguments
    /// * `mob_id` - Die ID des Mobs
    ///
    /// # Returns
    /// * `Ok(Vec<MobSkill>)` Liste aller zutreffenden Skills (kann leer sein)
    /// * `Err(DbError)` wenn ein Fehler beim Laden auftritt
    pub fn get_mob_skills(&self, mob_id: u32) -> DbResult<Vec<MobSkill>> {
        // Zuerst im Cache suchen
        {
            let cache = self
                .skill_cache
                .read()
                .map_err(|e| DbError::Serialization(format!("Failed to acquire cache read lock: {e}")))?;
            if let Some(skills) = cache.get(&mob_id) {
                return Ok(skills.clone());
            }
        }

        // Skill-Datenbank laden, falls nicht geschehen
        let skill_db_lock = self
            .skill_db
            .read()
            .map_err(|e| DbError::Serialization(format!("Failed to acquire skill_db read lock: {e}")))?;
        let skill_db = skill_db_lock
            .as_ref()
            .ok_or_else(|| DbError::Serialization("MobSkillDb not loaded".to_string()))?;

        // Skills für den Mob aus Datenbank holen
        let skills: Vec<MobSkill> = skill_db
            .entries()
            .filter_map(|(_, v)| {
                let entry = MobSkillEntry::from_yaml_value(v).ok()?;
                if entry.mob_id == mob_id as i32 {
                    Some(Self::convert_to_mob_skill(mob_id, &entry))
                } else {
                    None
                }
            })
            .collect();

        // In Cache speichern
        let mut cache = self
            .skill_cache
            .write()
            .map_err(|e| DbError::Serialization(format!("Failed to acquire cache write lock: {e}")))?;
        cache.insert(mob_id, skills.clone());

        Ok(skills)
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
            hit: data.dx.unwrap_or(0),
            luk: 0,   // MobData hat kein Luk-Feld → 0 (siehe struct-Doku)
            flee2: 0, // MobData hat kein Flee2-Feld → 0 (siehe struct-Doku)
            size: data.size.clone().unwrap_or_else(|| "Small".to_string()),
            race: data.race.clone().unwrap_or_else(|| "Formless".to_string()),
            element: data.element.clone().unwrap_or_else(|| "Neutral".to_string()),
        }
    }

    /// Konvertiert MobSkillEntry zu MobSkill.
    fn convert_to_mob_skill(mob_id: u32, entry: &MobSkillEntry) -> MobSkill {
        MobSkill {
            mob_id,
            desc: entry.desc.clone(),
            state: entry.state,
            skill_id: entry.skill_id,
            skill_lv: entry.skill_lv,
            rate: entry.rate,
            cast_time: entry.cast_time,
            delay: entry.delay,
            cancelable: entry.cancelable,
            target: entry.target,
            condition: entry.condition,
            condition_value: entry.condition_value,
            val1: entry.val1,
            val2: entry.val2,
            val3: entry.val3,
            val4: entry.val4,
            val5: entry.val5,
            emotion: entry.emotion,
            chat: entry.chat.clone(),
        }
    }

    /// Prüft, ob die Datenbank geladen ist.
    pub fn is_loaded(&self) -> bool {
        self.db.read().map(|db| db.is_some()).unwrap_or(false)
    }

    /// Prüft, ob die Skill-Datenbank geladen ist.
    pub fn skill_db_loaded(&self) -> bool {
        self.skill_db.read().map(|db| db.is_some()).unwrap_or(false)
    }

    /// Gibt die Anzahl geladener Mobs zurück.
    pub fn mob_count(&self) -> DbResult<usize> {
        let db = self
            .db
            .read()
            .map_err(|e| DbError::Serialization(format!("Failed to acquire db read lock: {e}")))?;
        Ok(db.as_ref().map(|db| db.len()).unwrap_or(0))
    }

    /// Gibt die Anzahl geladener Mob-Skills zurück.
    pub fn mob_skill_count(&self) -> DbResult<usize> {
        let db = self
            .skill_db
            .read()
            .map_err(|e| DbError::Serialization(format!("Failed to acquire skill_db read lock: {e}")))?;
        Ok(db.as_ref().map(|db| db.len()).unwrap_or(0))
    }
}

impl Default for MobRepository {
    fn default() -> Self {
        Self::new()
    }
}
