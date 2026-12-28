//! Item database types (item_db, Combos, RandomOpt, EnchantGrade, Reform, Stylist, Barter).

use crate::error::{DbError, DbResult};
use crate::static_db::{FromYamlValue, StaticDatabase, StaticDb};
use crate::yaml_loader::{YamlDb, YamlDbConfig};
use serde::{Deserialize, Deserializer, Serialize};
use std::fmt::Debug;
use std::hash::Hash;
use std::path::PathBuf;

/// Item ID (item_db.yml).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Ord, PartialOrd, Default)]
pub struct ItemId(pub u32);

/// Item data from item_db.yml.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase")]
pub struct ItemData {
    pub name: String,
    #[serde(default)]
    pub look: Option<u32>,
    #[serde(default)]
    pub view: Option<u32>,
    #[serde(default)]
    pub weight: Option<u32>,
    #[serde(default)]
    pub attack: Option<u32>,
    #[serde(default)]
    pub magic_attack: Option<u32>,
    #[serde(default)]
    pub defense: Option<u32>,
    #[serde(default)]
    pub range: Option<u32>,
    #[serde(default)]
    pub slots: Option<u32>,
    #[serde(default)]
    pub weapon_level: Option<u32>,
    #[serde(default)]
    pub armor_level: Option<u32>,
    #[serde(default)]
    pub equip_level: Option<u32>,
    #[serde(default)]
    pub equip_level_min: Option<u32>,
    #[serde(default)]
    pub equip_level_max: Option<u32>,
    #[serde(default)]
    pub buy: Option<u32>,
    #[serde(default)]
    pub sell: Option<u32>,
    #[serde(rename = "Type", default, deserialize_with = "deserialize_item_type")]
    pub type_: Option<u32>,
    #[serde(default)]
    pub subtype: Option<String>,
    #[serde(default)]
    pub flag: Option<Vec<String>>,
    #[serde(default)]
    pub script: Option<String>,
    #[serde(default)]
    pub on_touch_script: Option<String>,
    #[serde(default)]
    pub on_equip_script: Option<String>,
    #[serde(default)]
    pub on_unequip_script: Option<String>,
    #[serde(default)]
    pub locations: Option<serde_yaml::Value>,
    #[serde(default)]
    pub gender: Option<String>,
    #[serde(default)]
    pub jobs: Option<serde_yaml::Value>,
    #[serde(default)]
    pub classes: Option<serde_yaml::Value>,
    #[serde(default)]
    pub refineable: Option<bool>,
    #[serde(default)]
    pub gradable: Option<bool>,
    #[serde(default)]
    pub alias_name: Option<String>,
    #[serde(default)]
    pub stack: Option<u32>,
}

/// Item database wrapper.
#[derive(Debug)]
pub struct ItemDb {
    inner: StaticDb<ItemId, ItemData>,
}

impl ItemDb {
    /// Loads item_db from YAML files.
    pub fn load(db_root: impl Into<PathBuf>) -> DbResult<Self> {
        let inner = StaticDb::<ItemId, ItemData>::load(db_root);
        inner.map(|inner| Self { inner })
    }

    /// Lädt eine einzelne benannte Datenbank-Datei (z. B. `item_db.yml`) aus jedem
    /// Layer-Verzeichnis mit Precedence (letzter Layer gewinnt).
    pub fn load_named(config: YamlDbConfig, file_name: &str) -> DbResult<Self> {
        let yaml_db = YamlDb::<ItemId>::load_named(config, file_name)?;
        let inner: StaticDb<ItemId, ItemData> = StaticDb::from_yaml_db(yaml_db);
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

    pub fn entries(&self) -> impl Iterator<Item = (&ItemId, &serde_yaml::Value)> {
        self.inner.entries()
    }

    /// Returns typed item data by ID.
    pub fn get(&self, id: &ItemId) -> DbResult<Option<ItemData>> {
        let raw = self.inner.entries().find(|(k, _)| *k == id).map(|(_, v)| v);
        match raw {
            Some(value) => Ok(Some(ItemData::from_yaml_value(value)?)),
            None => Ok(None),
        }
    }

    /// Erstellt eine leere ItemDb (für den Fall, dass item_db.yml nicht verfügbar ist).
    pub fn empty() -> Self {
        Self {
            inner: StaticDb::new_empty(),
        }
    }

    /// Lädt alle Item-Datenbank-Dateien (`item_db.yml`, `item_db_etc.yml`,
    /// `item_db_usable.yml`, `item_db_equip.yml`) und fügt sie zu einer ItemDb
    /// zusammen. Damit sind alle Items (inkl. nutzbarer Gegenstände aus
    /// `item_db_usable.yml`) über `ItemDb::get` auffindbar.
    ///
    /// # Errors
    /// Gibt `DbError` zurück, wenn die Datenbank-Root nicht existiert.
    pub fn load_all(db_root: impl Into<PathBuf>) -> DbResult<Self> {
        let config = YamlDbConfig::new(db_root);
        let mut merged = YamlDb::empty();
        for file in [
            "item_db.yml",
            "item_db_etc.yml",
            "item_db_usable.yml",
            "item_db_equip.yml",
        ] {
            if let Ok(part) = YamlDb::load_named(config.clone(), file) {
                merged.extend(part);
            }
        }
        let inner = StaticDb::from_yaml_db(merged);
        Ok(Self { inner })
    }
}

impl StaticDatabase for ItemDb {
    type Id = ItemId;
    type Data = ItemData;

    fn db_type() -> &'static str {
        "item_db"
    }

    fn file_name() -> &'static str {
        "item_db"
    }

    fn load(db_root: impl Into<PathBuf>) -> DbResult<Self>
    where
        Self: Sized,
    {
        Self::load(db_root)
    }

    fn get(&self, _id: &Self::Id) -> Option<&Self::Data> {
        // This is a convenience for the trait; typed access uses DbResult::get above
        None
    }

    fn entries(&self) -> impl Iterator<Item = (&Self::Id, &Self::Data)> {
        // Not implemented for raw iterator; use get() for typed access
        std::iter::empty()
    }

    fn len(&self) -> usize {
        self.inner.len()
    }

    fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }
}

impl FromYamlValue for ItemData {
    fn from_yaml_value(value: &serde_yaml::Value) -> DbResult<Self> {
        serde_yaml::from_value(value.clone())
            .map_err(|e| DbError::Serialization(format!("Failed to parse ItemData: {e}")))
    }
}

// ---------------------------------------------------------------------------
// rAthena item type constants (vendor/rathena-ref/src/common/mmo.hpp e_item_type)
// ---------------------------------------------------------------------------

/// Potion / Nahrung — konsumierbar.
pub const IT_HEALING: u32 = 0;
/// Unbekannt (1).
pub const IT_UNKNOWN: u32 = 1;
/// Gebrauchsgut (Scroll, Flügel, ...) — konsumierbar.
pub const IT_USABLE: u32 = 2;
/// Sonstiges (Materialien, ...) — nicht konsumierbar.
pub const IT_ETC: u32 = 3;
/// Rüstung — nicht konsumierbar (ausrüstbar).
pub const IT_ARMOR: u32 = 4;
/// Waffe — nicht konsumierbar (ausrüstbar).
pub const IT_WEAPON: u32 = 5;
/// Karte — nicht konsumierbar (ausrüstbar).
pub const IT_CARD: u32 = 6;
/// Pet-Ei.
pub const IT_PET_EGG: u32 = 7;
/// Pet-Rüstung.
pub const IT_PET_ARMOR: u32 = 8;
/// Munition.
pub const IT_AMMO: u32 = 10;
/// Verzögerter Verbrauch.
pub const IT_DELAY_CONSUME: u32 = 11;
/// Cash-Item — konsumierbar.
pub const IT_CASH: u32 = 18;

/// Wandelt einen rAthena-Item-Type-String (aus item_db*.yml, z. B. `Healing`)
/// in den numerischen `e_item_type`-Enum-Wert um. Unbekannte Werte werden wie
/// in rAthena `itemdb.cpp` als `IT_ETC` behandelt.
pub fn item_type_from_name(name: &str) -> u32 {
    match name {
        "Healing" => IT_HEALING,
        "Usable" => IT_USABLE,
        "Etc" => IT_ETC,
        "Armor" => IT_ARMOR,
        "Weapon" => IT_WEAPON,
        "Card" => IT_CARD,
        "PetEgg" => IT_PET_EGG,
        "PetArmor" => IT_PET_ARMOR,
        "Ammo" => IT_AMMO,
        "DelayConsume" => IT_DELAY_CONSUME,
        "Cash" => IT_CASH,
        _ => IT_ETC,
    }
}

/// Deserialisiert das `Type`-Feld einer item_db*.yml-Einreichung.
/// Akzeptiert numerische Werte sowie String-Namen (z. B. `Healing`).
fn deserialize_item_type<'de, D>(deserializer: D) -> Result<Option<u32>, D::Error>
where
    D: Deserializer<'de>,
{
    let raw: Option<serde_yaml::Value> = Option::deserialize(deserializer)?;
    Ok(match raw {
        None => None,
        Some(serde_yaml::Value::Number(n)) => n.as_u64().map(|v| v as u32),
        Some(serde_yaml::Value::String(s)) => Some(item_type_from_name(&s)),
        _ => Some(IT_ETC),
    })
}

// ---------------------------------------------------------------------------
// Combos DB
// ---------------------------------------------------------------------------

/// Combo ID.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Ord, PartialOrd, Default)]
pub struct ComboId(pub u32);

/// Combo data (skill combos).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase")]
pub struct ComboData {
    pub name: String,
    #[serde(default)]
    pub skill: Option<u32>,
    #[serde(default)]
    pub level: Option<u32>,
}

/// Combos database.
#[derive(Debug)]
pub struct CombosDb {
    inner: StaticDb<ComboId, ComboData>,
}

impl CombosDb {
    pub fn load(db_root: impl Into<PathBuf>) -> DbResult<Self> {
        StaticDb::<ComboId, ComboData>::load(db_root).map(|inner| Self { inner })
    }

    /// Lädt eine einzelne benannte Datenbank-Datei (z. B. `item_combos.yml`) aus jedem
    /// Layer-Verzeichnis mit Precedence (letzter Layer gewinnt).
    pub fn load_named(config: YamlDbConfig, file_name: &str) -> DbResult<Self> {
        let yaml_db = YamlDb::<ComboId>::load_named(config, file_name)?;
        let inner: StaticDb<ComboId, ComboData> = StaticDb::from_yaml_db(yaml_db);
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

    pub fn entries(&self) -> impl Iterator<Item = (&ComboId, &serde_yaml::Value)> {
        self.inner.entries()
    }

    /// Erstellt eine leere CombosDb.
    pub fn empty() -> Self {
        Self {
            inner: StaticDb::new_empty(),
        }
    }
}

impl StaticDatabase for CombosDb {
    type Id = ComboId;
    type Data = ComboData;

    fn db_type() -> &'static str {
        "combos_db"
    }

    fn file_name() -> &'static str {
        "combos_db"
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

impl FromYamlValue for ComboData {
    fn from_yaml_value(value: &serde_yaml::Value) -> DbResult<Self> {
        serde_yaml::from_value(value.clone())
            .map_err(|e| DbError::Serialization(format!("Failed to parse ComboData: {e}")))
    }
}

// ---------------------------------------------------------------------------
// RandomOpt DB
// ---------------------------------------------------------------------------

/// Random option ID.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Ord, PartialOrd, Default)]
pub struct RandomOptId(pub u32);

/// Random option data.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase")]
pub struct RandomOptData {
    pub name: String,
    #[serde(default)]
    pub group: Option<u32>,
    #[serde(default)]
    pub option_type: Option<String>,
    #[serde(default)]
    pub value: Option<u32>,
}

/// RandomOpt database.
#[derive(Debug)]
pub struct RandomOptDb {
    inner: StaticDb<RandomOptId, RandomOptData>,
}

impl RandomOptDb {
    pub fn load(db_root: impl Into<PathBuf>) -> DbResult<Self> {
        StaticDb::<RandomOptId, RandomOptData>::load(db_root).map(|inner| Self { inner })
    }

    /// Lädt eine einzelne benannte Datenbank-Datei (z. B. `item_randomopt_db.yml`) aus jedem
    /// Layer-Verzeichnis mit Precedence (letzter Layer gewinnt).
    pub fn load_named(config: YamlDbConfig, file_name: &str) -> DbResult<Self> {
        let yaml_db = YamlDb::<RandomOptId>::load_named(config, file_name)?;
        let inner: StaticDb<RandomOptId, RandomOptData> = StaticDb::from_yaml_db(yaml_db);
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

    pub fn entries(&self) -> impl Iterator<Item = (&RandomOptId, &serde_yaml::Value)> {
        self.inner.entries()
    }

    /// Erstellt eine leere RandomOptDb.
    pub fn empty() -> Self {
        Self {
            inner: StaticDb::new_empty(),
        }
    }
}

impl StaticDatabase for RandomOptDb {
    type Id = RandomOptId;
    type Data = RandomOptData;

    fn db_type() -> &'static str {
        "randomopt_db"
    }

    fn file_name() -> &'static str {
        "randomopt_db"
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

impl FromYamlValue for RandomOptData {
    fn from_yaml_value(value: &serde_yaml::Value) -> DbResult<Self> {
        serde_yaml::from_value(value.clone())
            .map_err(|e| DbError::Serialization(format!("Failed to parse RandomOptData: {e}")))
    }
}

// ---------------------------------------------------------------------------
// EnchantGrade DB
// ---------------------------------------------------------------------------

/// Enchant grade ID.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Ord, PartialOrd, Default)]
pub struct EnchantGradeId(pub u32);

/// Enchant grade data.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase")]
pub struct EnchantGradeData {
    pub name: String,
    #[serde(default)]
    pub grade: Option<u32>,
    #[serde(default)]
    pub rate: Option<u32>,
}

/// EnchantGrade database.
#[derive(Debug)]
pub struct EnchantGradeDb {
    inner: StaticDb<EnchantGradeId, EnchantGradeData>,
}

impl EnchantGradeDb {
    pub fn load(db_root: impl Into<PathBuf>) -> DbResult<Self> {
        StaticDb::<EnchantGradeId, EnchantGradeData>::load(db_root).map(|inner| Self { inner })
    }

    /// Lädt eine einzelne benannte Datenbank-Datei (z. B. `enchantgrade.yml`) aus jedem
    /// Layer-Verzeichnis mit Precedence (letzter Layer gewinnt).
    pub fn load_named(config: YamlDbConfig, file_name: &str) -> DbResult<Self> {
        let yaml_db = YamlDb::<EnchantGradeId>::load_named(config, file_name)?;
        let inner: StaticDb<EnchantGradeId, EnchantGradeData> = StaticDb::from_yaml_db(yaml_db);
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

    pub fn entries(&self) -> impl Iterator<Item = (&EnchantGradeId, &serde_yaml::Value)> {
        self.inner.entries()
    }

    /// Erstellt eine leere EnchantGradeDb.
    pub fn empty() -> Self {
        Self {
            inner: StaticDb::new_empty(),
        }
    }
}

impl StaticDatabase for EnchantGradeDb {
    type Id = EnchantGradeId;
    type Data = EnchantGradeData;

    fn db_type() -> &'static str {
        "enchantgrade_db"
    }

    fn file_name() -> &'static str {
        "enchantgrade_db"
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

impl FromYamlValue for EnchantGradeData {
    fn from_yaml_value(value: &serde_yaml::Value) -> DbResult<Self> {
        serde_yaml::from_value(value.clone())
            .map_err(|e| DbError::Serialization(format!("Failed to parse EnchantGradeData: {e}")))
    }
}

// ---------------------------------------------------------------------------
// Reform DB
// ---------------------------------------------------------------------------

/// Reform ID.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Ord, PartialOrd, Default)]
pub struct ReformId(pub u32);

/// Reform data.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase")]
pub struct ReformData {
    pub name: String,
    #[serde(default)]
    pub reform_type: Option<String>,
    #[serde(default)]
    pub value: Option<u32>,
}

/// Reform database.
#[derive(Debug)]
pub struct ReformDb {
    inner: StaticDb<ReformId, ReformData>,
}

impl ReformDb {
    pub fn load(db_root: impl Into<PathBuf>) -> DbResult<Self> {
        StaticDb::<ReformId, ReformData>::load(db_root).map(|inner| Self { inner })
    }

    /// Lädt eine einzelne benannte Datenbank-Datei (z. B. `refine.yml`) aus jedem
    /// Layer-Verzeichnis mit Precedence (letzter Layer gewinnt).
    pub fn load_named(config: YamlDbConfig, file_name: &str) -> DbResult<Self> {
        let yaml_db = YamlDb::<ReformId>::load_named(config, file_name)?;
        let inner: StaticDb<ReformId, ReformData> = StaticDb::from_yaml_db(yaml_db);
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

    pub fn entries(&self) -> impl Iterator<Item = (&ReformId, &serde_yaml::Value)> {
        self.inner.entries()
    }

    /// Erstellt eine leere ReformDb.
    pub fn empty() -> Self {
        Self {
            inner: StaticDb::new_empty(),
        }
    }
}

impl StaticDatabase for ReformDb {
    type Id = ReformId;
    type Data = ReformData;

    fn db_type() -> &'static str {
        "reform_db"
    }

    fn file_name() -> &'static str {
        "reform_db"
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

impl FromYamlValue for ReformData {
    fn from_yaml_value(value: &serde_yaml::Value) -> DbResult<Self> {
        serde_yaml::from_value(value.clone())
            .map_err(|e| DbError::Serialization(format!("Failed to parse ReformData: {e}")))
    }
}

// ---------------------------------------------------------------------------
// Stylist DB
// ---------------------------------------------------------------------------

/// Stylist ID.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Ord, PartialOrd, Default)]
pub struct StylistId(pub u32);

/// Stylist data.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase")]
pub struct StylistData {
    pub name: String,
    #[serde(default)]
    pub stylist_type: Option<String>,
    #[serde(default)]
    pub value: Option<u32>,
}

/// Stylist database.
#[derive(Debug)]
pub struct StylistDb {
    inner: StaticDb<StylistId, StylistData>,
}

impl StylistDb {
    pub fn load(db_root: impl Into<PathBuf>) -> DbResult<Self> {
        StaticDb::<StylistId, StylistData>::load(db_root).map(|inner| Self { inner })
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

    pub fn entries(&self) -> impl Iterator<Item = (&StylistId, &serde_yaml::Value)> {
        self.inner.entries()
    }
}

impl StaticDatabase for StylistDb {
    type Id = StylistId;
    type Data = StylistData;

    fn db_type() -> &'static str {
        "stylist_db"
    }

    fn file_name() -> &'static str {
        "stylist_db"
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

impl FromYamlValue for StylistData {
    fn from_yaml_value(value: &serde_yaml::Value) -> DbResult<Self> {
        serde_yaml::from_value(value.clone())
            .map_err(|e| DbError::Serialization(format!("Failed to parse StylistData: {e}")))
    }
}

// ---------------------------------------------------------------------------
// Barter DB
// ---------------------------------------------------------------------------

/// Barter ID.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Ord, PartialOrd, Default)]
pub struct BarterId(pub u32);

/// Barter data.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase")]
pub struct BarterData {
    pub name: String,
    #[serde(default)]
    pub items: Option<Vec<u32>>,
    #[serde(default)]
    pub zeny: Option<u32>,
}

/// Barter database.
#[derive(Debug)]
pub struct BarterDb {
    inner: StaticDb<BarterId, BarterData>,
}

impl BarterDb {
    pub fn load(db_root: impl Into<PathBuf>) -> DbResult<Self> {
        StaticDb::<BarterId, BarterData>::load(db_root).map(|inner| Self { inner })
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

    pub fn entries(&self) -> impl Iterator<Item = (&BarterId, &serde_yaml::Value)> {
        self.inner.entries()
    }
}

impl StaticDatabase for BarterDb {
    type Id = BarterId;
    type Data = BarterData;

    fn db_type() -> &'static str {
        "barter_db"
    }

    fn file_name() -> &'static str {
        "barter_db"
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

impl FromYamlValue for BarterData {
    fn from_yaml_value(value: &serde_yaml::Value) -> DbResult<Self> {
        serde_yaml::from_value(value.clone())
            .map_err(|e| DbError::Serialization(format!("Failed to parse BarterData: {e}")))
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    reason = "Test-Code: from_str/from_yaml_value/Get-Ergebnisse sind hier kontrolliert"
)]
mod tests {
    use super::*;

    #[test]
    fn test_item_type_from_name() {
        assert_eq!(item_type_from_name("Healing"), IT_HEALING);
        assert_eq!(item_type_from_name("Usable"), IT_USABLE);
        assert_eq!(item_type_from_name("Etc"), IT_ETC);
        assert_eq!(item_type_from_name("Armor"), IT_ARMOR);
        assert_eq!(item_type_from_name("Weapon"), IT_WEAPON);
        assert_eq!(item_type_from_name("Card"), IT_CARD);
        assert_eq!(item_type_from_name("Cash"), IT_CASH);
        assert_eq!(item_type_from_name("DelayConsume"), IT_DELAY_CONSUME);
        assert_eq!(item_type_from_name("PetEgg"), IT_PET_EGG);
        assert_eq!(item_type_from_name("UnknownFoo"), IT_ETC);
        assert_eq!(item_type_from_name(""), IT_ETC);
    }

    #[test]
    fn test_item_data_type_parses_healing_string() {
        let value: serde_yaml::Value = serde_yaml::from_str("Name: Red Potion\nType: Healing\nWeight: 70\n").unwrap();
        let data = ItemData::from_yaml_value(&value).unwrap();
        assert_eq!(data.type_, Some(IT_HEALING));
    }

    #[test]
    fn test_item_data_type_parses_etc_string() {
        let value: serde_yaml::Value = serde_yaml::from_str("Name: Jellopy\nType: Etc\n").unwrap();
        let data = ItemData::from_yaml_value(&value).unwrap();
        assert_eq!(data.type_, Some(IT_ETC));
    }

    #[test]
    fn test_item_data_type_missing_defaults_to_none() {
        // Fehlendes Feld bleibt None; der Aufrufer nutzt unwrap_or(IT_ETC).
        let value: serde_yaml::Value = serde_yaml::from_str("Name: Mystery\n").unwrap();
        let data = ItemData::from_yaml_value(&value).unwrap();
        assert_eq!(data.type_, None);
    }

    #[test]
    fn test_item_data_type_unknown_string_defaults_to_etc() {
        // Unbekannter String wird wie in rAthena itemdb.cpp als IT_ETC behandelt.
        let value: serde_yaml::Value = serde_yaml::from_str("Name: Mystery\nType: DoesNotExist\n").unwrap();
        let data = ItemData::from_yaml_value(&value).unwrap();
        assert_eq!(data.type_, Some(IT_ETC));
    }
}
