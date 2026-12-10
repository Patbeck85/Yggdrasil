//! Job database type (job_db).

use crate::error::{DbError, DbResult};
use crate::static_db::{FromYamlValue, StaticDatabase, StaticDb};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Job ID (can be numeric job class ID).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Ord, PartialOrd, Default)]
pub struct JobId(pub u32);

/// Job data from job_db.yml.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct JobData {
    pub name: String,
    #[serde(default)]
    pub job_class: Option<u32>,
    #[serde(default)]
    pub base_level: Option<u32>,
    #[serde(default)]
    pub max_level: Option<u32>,
}

/// Job database wrapper.
#[derive(Debug)]
pub struct JobDb {
    inner: StaticDb<JobId, JobData>,
}

impl JobDb {
    pub fn load(db_root: impl Into<PathBuf>) -> DbResult<Self> {
        StaticDb::<JobId, JobData>::load(db_root).map(|inner| Self { inner })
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

    pub fn entries(&self) -> impl Iterator<Item = (&JobId, &serde_yaml::Value)> {
        self.inner.entries()
    }
}

impl StaticDatabase for JobDb {
    type Id = JobId;
    type Data = JobData;

    fn db_type() -> &'static str {
        "job_db"
    }

    fn file_name() -> &'static str {
        "job_db"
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

impl FromYamlValue for JobData {
    fn from_yaml_value(value: &serde_yaml::Value) -> DbResult<Self> {
        serde_yaml::from_value(value.clone())
            .map_err(|e| DbError::Serialization(format!("Failed to parse JobData: {e}")))
    }
}
