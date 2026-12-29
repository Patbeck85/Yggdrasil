//! Mob and Status database types (mob_db, status_db).

use crate::error::{DbError, DbResult};
use crate::static_db::{FromYamlValue, StaticDatabase, StaticDb};
use crate::yaml_loader::{YamlDb, YamlDbConfig};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Mob ID.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Ord, PartialOrd, Default)]
pub struct MobId(pub u32);

/// Mob data from mob_db.yml.
///
/// Vendor-Referenz: vendor/rathena-ref/db/re/mob_db.yml
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MobData {
    #[serde(rename = "AegisName")]
    pub aegis_name: Option<String>,
    #[serde(rename = "Name")]
    pub name: String,
    #[serde(default)]
    #[serde(rename = "Level")]
    pub level: Option<u32>,
    #[serde(default)]
    #[serde(rename = "Hp")]
    pub hp: Option<u32>,
    #[serde(default)]
    #[serde(rename = "Sp")]
    pub sp: Option<u32>,
    #[serde(default)]
    #[serde(rename = "BaseExp")]
    pub exp: Option<u32>,
    #[serde(default)]
    #[serde(rename = "JobExp")]
    pub jexp: Option<u32>,
    // --- Kampffelder (Vendor-Referenz: mob_db.yml) ---
    /// Minimum attack (pre-renewal) / base attack (renewal)
    #[serde(default)]
    #[serde(rename = "Attack")]
    pub attack: Option<u32>,
    /// Maximum attack (pre-renewal) / base magic attack (renewal)
    #[serde(default)]
    #[serde(rename = "Attack2")]
    pub attack2: Option<u32>,
    /// Physical defense
    #[serde(default)]
    #[serde(rename = "Defense")]
    pub defense: Option<u32>,
    /// Magic defense
    #[serde(default)]
    #[serde(rename = "MagicDefense")]
    pub magic_defense: Option<u32>,
    /// Strength (affects attack)
    #[serde(default)]
    #[serde(rename = "Str")]
    pub st: Option<u32>,
    /// Agility (affects flee)
    #[serde(default)]
    #[serde(rename = "Agi")]
    pub ag: Option<u32>,
    /// Vitality (affects defense)
    #[serde(default)]
    #[serde(rename = "Vit")]
    pub vi: Option<u32>,
    /// Intelligence (affects magic attack)
    #[serde(default)]
    #[serde(rename = "Int")]
    pub int: Option<u32>,
    /// Dexterity (affects hit rate)
    #[serde(default)]
    #[serde(rename = "Dex")]
    pub dx: Option<u32>,
    /// Luck (affects perfect dodge/lucky flee)
    #[serde(default)]
    #[serde(rename = "Luk")]
    pub lk: Option<u32>,
    /// Attack range
    #[serde(default)]
    #[serde(rename = "AttackRange")]
    pub attack_range: Option<u32>,
    /// Skill range
    #[serde(default)]
    #[serde(rename = "SkillRange")]
    pub skill_range: Option<u32>,
    /// Chase range
    #[serde(default)]
    #[serde(rename = "ChaseRange")]
    pub chase_range: Option<u32>,
    /// Size (Small, Medium, Large)
    #[serde(default)]
    #[serde(rename = "Size")]
    pub size: Option<String>,
    /// Race (Formless, Undead, Plant, etc.)
    #[serde(default)]
    #[serde(rename = "Race")]
    pub race: Option<String>,
    /// Element (Neutral, Water, Earth, etc.)
    #[serde(default)]
    #[serde(rename = "Element")]
    pub element: Option<String>,
    /// Element level
    #[serde(default)]
    #[serde(rename = "ElementLevel")]
    pub element_level: Option<u32>,
    // --- Legacy Range-Felder (für Abwärtskompatibilität) ---
    #[serde(default)]
    #[serde(rename = "Range1")]
    pub range1: Option<u32>,
    #[serde(default)]
    #[serde(rename = "Range2")]
    pub range2: Option<u32>,
    #[serde(default)]
    #[serde(rename = "Range3")]
    pub range3: Option<u32>,
    #[serde(default)]
    #[serde(rename = "Range4")]
    pub range4: Option<u32>,
    /// Drop-Liste (nameid, rate) pro Mob — mirrors rAthena mob_db dropitems
    #[serde(default)]
    #[serde(rename = "Drops")]
    pub dropitem: Option<Vec<MobDrop>>,
    /// MVP-Drops (nameid, rate) — mirrors rAthena mob_db mvpitems
    #[serde(default)]
    #[serde(rename = "MvpDrops")]
    pub mvpitem: Option<Vec<MobDrop>>,
}

/// Ein Drop-Eintrag aus mob_db.yml
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase")]
pub struct MobDrop {
    #[serde(rename = "Item")]
    pub nameid: String,
    #[serde(rename = "Rate")]
    pub rate: u32,
}

/// Mob database wrapper.
#[derive(Debug)]
pub struct MobDb {
    inner: StaticDb<MobId, MobData>,
}

impl MobDb {
    pub fn load(db_root: impl Into<PathBuf>) -> DbResult<Self> {
        StaticDb::<MobId, MobData>::load(db_root).map(|inner| Self { inner })
    }

    /// Lädt eine einzelne benannte Datenbank-Datei (z. B. `mob_db.yml`) aus jedem
    /// Layer-Verzeichnis mit Precedence (letzter Layer gewinnt). Layer, die die
    /// Datei nicht enthalten, werden übersprungen. Andere `mob_*.yml`-Dateien
    /// (z. B. `mob_chat_db.yml` ohne `Id`-Feld) werden nicht mitgeladen.
    pub fn load_named(config: YamlDbConfig, file_name: &str) -> DbResult<Self> {
        let yaml_db = YamlDb::<MobId>::load_named(config, file_name)?;
        let inner: StaticDb<MobId, MobData> = StaticDb::from_yaml_db(yaml_db);
        Ok(Self { inner })
    }

    pub fn header(&self) -> Option<&crate::yaml_loader::YamlHeader> {
        self.inner.header()
    }

    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    pub fn len(&self) -> usize {
        self.inner.len()
    }

    /// Holt einen Mob-Eintrag by ID
    pub fn get(&self, id: &MobId) -> Option<MobData> {
        self.inner
            .entries()
            .find(|(k, _)| *k == id)
            .and_then(|(_, v)| MobData::from_yaml_value(v).ok())
    }

    pub fn entries(&self) -> impl Iterator<Item = (&MobId, &serde_yaml::Value)> {
        self.inner.entries()
    }
}

impl StaticDatabase for MobDb {
    type Id = MobId;
    type Data = MobData;

    fn db_type() -> &'static str {
        "mob_db"
    }

    fn file_name() -> &'static str {
        "mob_db"
    }

    fn load(db_root: impl Into<PathBuf>) -> DbResult<Self>
    where
        Self: Sized,
    {
        Self::load(db_root)
    }

    fn get(&self, _id: &Self::Id) -> Option<&Self::Data> {
        None
    }

    fn entries(&self) -> impl Iterator<Item = (&Self::Id, &Self::Data)> {
        std::iter::empty()
    }

    fn len(&self) -> usize {
        self.inner.len()
    }

    fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }
}

/// Erstellt eine leere MobDb (für den Fall, dass mob_db.yml nicht verfügbar ist).
impl MobDb {
    pub fn empty() -> Self {
        Self {
            inner: StaticDb::new_empty(),
        }
    }
}

impl FromYamlValue for MobData {
    fn from_yaml_value(value: &serde_yaml::Value) -> DbResult<Self> {
        serde_yaml::from_value(value.clone())
            .map_err(|e| DbError::Serialization(format!("Failed to parse MobData: {e}")))
    }
}

// ---------------------------------------------------------------------------
// Status DB
// ---------------------------------------------------------------------------

/// Status ID.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Ord, PartialOrd, Default)]
pub struct StatusId(pub u32);

/// Status data.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StatusData {
    pub name: String,
    #[serde(default)]
    pub type_: Option<String>,
    #[serde(default)]
    pub value: Option<u32>,
}

/// Status database wrapper.
#[derive(Debug)]
pub struct StatusDb {
    inner: StaticDb<StatusId, StatusData>,
}

impl StatusDb {
    pub fn load(db_root: impl Into<PathBuf>) -> DbResult<Self> {
        StaticDb::<StatusId, StatusData>::load(db_root).map(|inner| Self { inner })
    }

    pub fn header(&self) -> Option<&crate::yaml_loader::YamlHeader> {
        self.inner.header()
    }

    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    pub fn len(&self) -> usize {
        self.inner.len()
    }

    pub fn entries(&self) -> impl Iterator<Item = (&StatusId, &serde_yaml::Value)> {
        self.inner.entries()
    }
}

impl StaticDatabase for StatusDb {
    type Id = StatusId;
    type Data = StatusData;

    fn db_type() -> &'static str {
        "status_db"
    }

    fn file_name() -> &'static str {
        "status_db"
    }

    fn load(db_root: impl Into<PathBuf>) -> DbResult<Self>
    where
        Self: Sized,
    {
        Self::load(db_root)
    }

    fn get(&self, _id: &Self::Id) -> Option<&Self::Data> {
        None
    }

    fn entries(&self) -> impl Iterator<Item = (&Self::Id, &Self::Data)> {
        std::iter::empty()
    }

    fn len(&self) -> usize {
        self.inner.len()
    }

    fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }
}

impl FromYamlValue for StatusData {
    fn from_yaml_value(value: &serde_yaml::Value) -> DbResult<Self> {
        serde_yaml::from_value(value.clone())
            .map_err(|e| DbError::Serialization(format!("Failed to parse StatusData: {e}")))
    }
}
