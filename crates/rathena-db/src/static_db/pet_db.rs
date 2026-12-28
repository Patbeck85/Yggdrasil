//! Pet, Homunculus, Mercenary and Elemental database types.

use crate::error::{DbError, DbResult};
use crate::static_db::{FromYamlValue, StaticDatabase, StaticDb};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

// ---------------------------------------------------------------------------
// Pet DB
// ---------------------------------------------------------------------------

/// Pet ID.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Ord, PartialOrd, Default)]
pub struct PetId(pub u32);

/// Pet data.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase")]
pub struct PetData {
    pub name: String,
    #[serde(default)]
    pub level: Option<u32>,
    #[serde(default)]
    pub hungry_time: Option<u32>,
    #[serde(default)]
    pub fullness: Option<u32>,
}

/// Pet database wrapper.
#[derive(Debug)]
pub struct PetDb {
    inner: StaticDb<PetId, PetData>,
}

impl PetDb {
    pub fn load(db_root: impl Into<PathBuf>) -> DbResult<Self> {
        StaticDb::<PetId, PetData>::load(db_root).map(|inner| Self { inner })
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

    pub fn entries(&self) -> impl Iterator<Item = (&PetId, &serde_yaml::Value)> {
        self.inner.entries()
    }
}

impl StaticDatabase for PetDb {
    type Id = PetId;
    type Data = PetData;

    fn db_type() -> &'static str {
        "pet_db"
    }

    fn file_name() -> &'static str {
        "pet_db"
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

impl FromYamlValue for PetData {
    fn from_yaml_value(value: &serde_yaml::Value) -> DbResult<Self> {
        serde_yaml::from_value(value.clone())
            .map_err(|e| DbError::Serialization(format!("Failed to parse PetData: {e}")))
    }
}

// ---------------------------------------------------------------------------
// Homunculus DB
// ---------------------------------------------------------------------------

/// Homunculus ID.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Ord, PartialOrd, Default)]
pub struct HomunculusId(pub u32);

/// Homunculus data.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase")]
pub struct HomunculusData {
    pub name: String,
    #[serde(default)]
    pub class: Option<u32>,
    #[serde(default)]
    pub base_level: Option<u32>,
}

/// Homunculus database wrapper.
#[derive(Debug)]
pub struct HomunculusDb {
    inner: StaticDb<HomunculusId, HomunculusData>,
}

impl HomunculusDb {
    pub fn load(db_root: impl Into<PathBuf>) -> DbResult<Self> {
        StaticDb::<HomunculusId, HomunculusData>::load(db_root).map(|inner| Self { inner })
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

    pub fn entries(&self) -> impl Iterator<Item = (&HomunculusId, &serde_yaml::Value)> {
        self.inner.entries()
    }
}

impl StaticDatabase for HomunculusDb {
    type Id = HomunculusId;
    type Data = HomunculusData;

    fn db_type() -> &'static str {
        "homunculus_db"
    }

    fn file_name() -> &'static str {
        "homunculus_db"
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

impl FromYamlValue for HomunculusData {
    fn from_yaml_value(value: &serde_yaml::Value) -> DbResult<Self> {
        serde_yaml::from_value(value.clone())
            .map_err(|e| DbError::Serialization(format!("Failed to parse HomunculusData: {e}")))
    }
}

// ---------------------------------------------------------------------------
// Mercenary DB
// ---------------------------------------------------------------------------

/// Mercenary ID.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Ord, PartialOrd, Default)]
pub struct MercenaryId(pub u32);

/// Mercenary data.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase")]
pub struct MercenaryData {
    pub name: String,
    #[serde(default)]
    pub class: Option<u32>,
    #[serde(default)]
    pub cost: Option<u32>,
}

/// Mercenary database wrapper.
#[derive(Debug)]
pub struct MercenaryDb {
    inner: StaticDb<MercenaryId, MercenaryData>,
}

impl MercenaryDb {
    pub fn load(db_root: impl Into<PathBuf>) -> DbResult<Self> {
        StaticDb::<MercenaryId, MercenaryData>::load(db_root).map(|inner| Self { inner })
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

    pub fn entries(&self) -> impl Iterator<Item = (&MercenaryId, &serde_yaml::Value)> {
        self.inner.entries()
    }
}

impl StaticDatabase for MercenaryDb {
    type Id = MercenaryId;
    type Data = MercenaryData;

    fn db_type() -> &'static str {
        "mercenary_db"
    }

    fn file_name() -> &'static str {
        "mercenary_db"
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

impl FromYamlValue for MercenaryData {
    fn from_yaml_value(value: &serde_yaml::Value) -> DbResult<Self> {
        serde_yaml::from_value(value.clone())
            .map_err(|e| DbError::Serialization(format!("Failed to parse MercenaryData: {e}")))
    }
}

// ---------------------------------------------------------------------------
// Elemental DB
// ---------------------------------------------------------------------------

/// Elemental ID.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Ord, PartialOrd, Default)]
pub struct ElementalId(pub u32);

/// Elemental data.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase")]
pub struct ElementalData {
    pub name: String,
    #[serde(default)]
    pub element: Option<String>,
    #[serde(default)]
    pub level: Option<u32>,
}

/// Elemental database wrapper.
#[derive(Debug)]
pub struct ElementalDb {
    inner: StaticDb<ElementalId, ElementalData>,
}

impl ElementalDb {
    pub fn load(db_root: impl Into<PathBuf>) -> DbResult<Self> {
        StaticDb::<ElementalId, ElementalData>::load(db_root).map(|inner| Self { inner })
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

    pub fn entries(&self) -> impl Iterator<Item = (&ElementalId, &serde_yaml::Value)> {
        self.inner.entries()
    }
}

impl StaticDatabase for ElementalDb {
    type Id = ElementalId;
    type Data = ElementalData;

    fn db_type() -> &'static str {
        "elemental_db"
    }

    fn file_name() -> &'static str {
        "elemental_db"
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

impl FromYamlValue for ElementalData {
    fn from_yaml_value(value: &serde_yaml::Value) -> DbResult<Self> {
        serde_yaml::from_value(value.clone())
            .map_err(|e| DbError::Serialization(format!("Failed to parse ElementalData: {e}")))
    }
}
