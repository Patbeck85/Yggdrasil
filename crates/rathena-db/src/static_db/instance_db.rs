//! Instance, Castle, and Zone database types.

use crate::error::{DbError, DbResult};
use crate::static_db::{FromYamlValue, StaticDatabase, StaticDb};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

// ---------------------------------------------------------------------------
// Instance DB
// ---------------------------------------------------------------------------

/// Instance ID.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Ord, PartialOrd, Default)]
pub struct InstanceId(pub u32);

/// Instance data.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct InstanceData {
    pub name: String,
    #[serde(default)]
    pub type_: Option<String>,
    #[serde(default)]
    pub max_users: Option<u32>,
    #[serde(default)]
    pub timeout: Option<u32>,
}

/// Instance database wrapper.
#[derive(Debug)]
pub struct InstanceDb {
    inner: StaticDb<InstanceId, InstanceData>,
}

impl InstanceDb {
    pub fn load(db_root: impl Into<PathBuf>) -> DbResult<Self> {
        StaticDb::<InstanceId, InstanceData>::load(db_root).map(|inner| Self { inner })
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

    pub fn entries(&self) -> impl Iterator<Item = (&InstanceId, &serde_yaml::Value)> {
        self.inner.entries()
    }
}

impl StaticDatabase for InstanceDb {
    type Id = InstanceId;
    type Data = InstanceData;

    fn db_type() -> &'static str {
        "instance_db"
    }

    fn file_name() -> &'static str {
        "instance_db"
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

impl FromYamlValue for InstanceData {
    fn from_yaml_value(value: &serde_yaml::Value) -> DbResult<Self> {
        serde_yaml::from_value(value.clone())
            .map_err(|e| DbError::Serialization(format!("Failed to parse InstanceData: {e}")))
    }
}

// ---------------------------------------------------------------------------
// Castle DB
// ---------------------------------------------------------------------------

/// Castle ID.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Ord, PartialOrd, Default)]
pub struct CastleId(pub u32);

/// Castle data.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CastleData {
    pub name: String,
    #[serde(default)]
    pub map: Option<String>,
    #[serde(default)]
    pub guild_id: Option<u32>,
}

/// Castle database wrapper.
#[derive(Debug)]
pub struct CastleDb {
    inner: StaticDb<CastleId, CastleData>,
}

impl CastleDb {
    pub fn load(db_root: impl Into<PathBuf>) -> DbResult<Self> {
        StaticDb::<CastleId, CastleData>::load(db_root).map(|inner| Self { inner })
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

    pub fn entries(&self) -> impl Iterator<Item = (&CastleId, &serde_yaml::Value)> {
        self.inner.entries()
    }
}

impl StaticDatabase for CastleDb {
    type Id = CastleId;
    type Data = CastleData;

    fn db_type() -> &'static str {
        "castle_db"
    }

    fn file_name() -> &'static str {
        "castle_db"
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

impl FromYamlValue for CastleData {
    fn from_yaml_value(value: &serde_yaml::Value) -> DbResult<Self> {
        serde_yaml::from_value(value.clone())
            .map_err(|e| DbError::Serialization(format!("Failed to parse CastleData: {e}")))
    }
}

// ---------------------------------------------------------------------------
// Zone DB
// ---------------------------------------------------------------------------

/// Zone ID.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Ord, PartialOrd, Default)]
pub struct ZoneId(pub u32);

/// Zone data.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ZoneData {
    pub name: String,
    #[serde(default)]
    pub map: Option<String>,
    #[serde(default)]
    pub type_: Option<String>,
}

/// Zone database wrapper.
#[derive(Debug)]
pub struct ZoneDb {
    inner: StaticDb<ZoneId, ZoneData>,
}

impl ZoneDb {
    pub fn load(db_root: impl Into<PathBuf>) -> DbResult<Self> {
        StaticDb::<ZoneId, ZoneData>::load(db_root).map(|inner| Self { inner })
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

    pub fn entries(&self) -> impl Iterator<Item = (&ZoneId, &serde_yaml::Value)> {
        self.inner.entries()
    }
}

impl StaticDatabase for ZoneDb {
    type Id = ZoneId;
    type Data = ZoneData;

    fn db_type() -> &'static str {
        "zone_db"
    }

    fn file_name() -> &'static str {
        "zone_db"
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

impl FromYamlValue for ZoneData {
    fn from_yaml_value(value: &serde_yaml::Value) -> DbResult<Self> {
        serde_yaml::from_value(value.clone())
            .map_err(|e| DbError::Serialization(format!("Failed to parse ZoneData: {e}")))
    }
}
