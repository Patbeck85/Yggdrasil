//! Skill database type (skill_db).

use crate::error::{DbError, DbResult};
use crate::static_db::{FromYamlValue, StaticDatabase, StaticDb};
use crate::yaml_loader::{YamlDb, YamlDbConfig};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Skill ID.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Ord, PartialOrd, Default)]
pub struct SkillId(pub u32);

/// Skill data from skill_db.yml.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase")]
pub struct SkillData {
    pub name: String,
    #[serde(default)]
    pub max_level: Option<u32>,
    #[serde(default)]
    pub target: Option<String>,
    #[serde(default)]
    pub range: Option<u32>,
}

/// Skill database wrapper.
#[derive(Debug)]
pub struct SkillDb {
    inner: StaticDb<SkillId, SkillData>,
}

impl SkillDb {
    pub fn load(db_root: impl Into<PathBuf>) -> DbResult<Self> {
        // Nur die eigentliche skill_db.yml aus den Layern (pre-re -> re -> import)
        // laden – nicht alle *.yml-Dateien des Layer-Verzeichnisses.
        let config = YamlDbConfig::new(db_root);
        let yaml_db = YamlDb::<SkillId>::load_named(config, "skill_db.yml")?;
        let inner: StaticDb<SkillId, SkillData> = StaticDb::from_yaml_db(yaml_db);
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

    pub fn entries(&self) -> impl Iterator<Item = (&SkillId, &serde_yaml::Value)> {
        self.inner.entries()
    }

    /// Erstellt eine leere SkillDb (für den Fall, dass skill_db.yml nicht verfügbar ist).
    pub fn empty() -> Self {
        Self {
            inner: StaticDb::new_empty(),
        }
    }
}

impl StaticDatabase for SkillDb {
    type Id = SkillId;
    type Data = SkillData;

    fn db_type() -> &'static str {
        "skill_db"
    }

    fn file_name() -> &'static str {
        "skill_db"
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

impl FromYamlValue for SkillData {
    fn from_yaml_value(value: &serde_yaml::Value) -> DbResult<Self> {
        serde_yaml::from_value(value.clone())
            .map_err(|e| DbError::Serialization(format!("Failed to parse SkillData: {e}")))
    }
}
