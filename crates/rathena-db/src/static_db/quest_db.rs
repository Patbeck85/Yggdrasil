//! Quest and Achievement database types.

use crate::error::{DbError, DbResult};
use crate::static_db::{FromYamlValue, StaticDatabase, StaticDb};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

// ---------------------------------------------------------------------------
// Quest DB
// ---------------------------------------------------------------------------

/// Quest ID.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Ord, PartialOrd, Default)]
pub struct QuestId(pub u32);

/// Quest data.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase")]
pub struct QuestData {
    pub name: String,
    #[serde(default)]
    pub type_: Option<String>,
    #[serde(default)]
    pub reward_exp: Option<u32>,
    #[serde(default)]
    pub reward_zeny: Option<u32>,
    #[serde(default)]
    pub reward_items: Option<Vec<u32>>,
}

/// Quest database wrapper.
#[derive(Debug)]
pub struct QuestDb {
    inner: StaticDb<QuestId, QuestData>,
}

impl QuestDb {
    pub fn load(db_root: impl Into<PathBuf>) -> DbResult<Self> {
        StaticDb::<QuestId, QuestData>::load(db_root).map(|inner| Self { inner })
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

    pub fn entries(&self) -> impl Iterator<Item = (&QuestId, &serde_yaml::Value)> {
        self.inner.entries()
    }
}

impl StaticDatabase for QuestDb {
    type Id = QuestId;
    type Data = QuestData;

    fn db_type() -> &'static str {
        "quest_db"
    }

    fn file_name() -> &'static str {
        "quest_db"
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

impl FromYamlValue for QuestData {
    fn from_yaml_value(value: &serde_yaml::Value) -> DbResult<Self> {
        serde_yaml::from_value(value.clone())
            .map_err(|e| DbError::Serialization(format!("Failed to parse QuestData: {e}")))
    }
}

// ---------------------------------------------------------------------------
// Achievement DB
// ---------------------------------------------------------------------------

/// Achievement ID.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Ord, PartialOrd, Default)]
pub struct AchievementId(pub u32);

/// Achievement data.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase")]
pub struct AchievementData {
    pub name: String,
    #[serde(default)]
    pub type_: Option<String>,
    #[serde(default)]
    pub reward: Option<String>,
    #[serde(default)]
    pub points: Option<u32>,
}

/// Achievement database wrapper.
#[derive(Debug)]
pub struct AchievementDb {
    inner: StaticDb<AchievementId, AchievementData>,
}

impl AchievementDb {
    pub fn load(db_root: impl Into<PathBuf>) -> DbResult<Self> {
        StaticDb::<AchievementId, AchievementData>::load(db_root).map(|inner| Self { inner })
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

    pub fn entries(&self) -> impl Iterator<Item = (&AchievementId, &serde_yaml::Value)> {
        self.inner.entries()
    }
}

impl StaticDatabase for AchievementDb {
    type Id = AchievementId;
    type Data = AchievementData;

    fn db_type() -> &'static str {
        "achievement_db"
    }

    fn file_name() -> &'static str {
        "achievement_db"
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

impl FromYamlValue for AchievementData {
    fn from_yaml_value(value: &serde_yaml::Value) -> DbResult<Self> {
        serde_yaml::from_value(value.clone())
            .map_err(|e| DbError::Serialization(format!("Failed to parse AchievementData: {e}")))
    }
}
