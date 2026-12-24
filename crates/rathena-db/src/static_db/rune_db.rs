//! Rune Tablet database type (rune_tablet_db).

use crate::error::{DbError, DbResult};
use crate::static_db::{FromYamlValue, StaticDatabase, StaticDb};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Rune tablet ID.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Ord, PartialOrd, Default)]
pub struct RuneTabletId(pub u32);

/// Rune tablet data.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RuneTabletData {
    pub name: String,
    #[serde(default)]
    pub rune_type: Option<String>,
    #[serde(default)]
    pub level: Option<u32>,
    #[serde(default)]
    pub bonus: Option<String>,
}

/// RuneTablet database wrapper.
#[derive(Debug)]
pub struct RuneTabletDb {
    inner: StaticDb<RuneTabletId, RuneTabletData>,
}

impl RuneTabletDb {
    pub fn load(db_root: impl Into<PathBuf>) -> DbResult<Self> {
        StaticDb::<RuneTabletId, RuneTabletData>::load(db_root).map(|inner| Self { inner })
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

    pub fn entries(&self) -> impl Iterator<Item = (&RuneTabletId, &serde_yaml::Value)> {
        self.inner.entries()
    }
}

impl StaticDatabase for RuneTabletDb {
    type Id = RuneTabletId;
    type Data = RuneTabletData;

    fn db_type() -> &'static str {
        "rune_tablet_db"
    }

    fn file_name() -> &'static str {
        "rune_tablet_db"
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

impl FromYamlValue for RuneTabletData {
    fn from_yaml_value(value: &serde_yaml::Value) -> DbResult<Self> {
        serde_yaml::from_value(value.clone())
            .map_err(|e| DbError::Serialization(format!("Failed to parse RuneTabletData: {e}")))
    }
}
