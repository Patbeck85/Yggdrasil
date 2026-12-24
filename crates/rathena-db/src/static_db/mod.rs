//! Static game database loaders for rAthena.
//!
//! Provides typed wrappers around `YamlDb<T>` for all static game data:
//! items, mobs, skills, jobs, quests, achievements, pets, homunculi,
//! mercenaries, elementals, instances, castles, zones, runes, and more.
//!
//! Zero unsafe_code, strict clippy, all errors via `DbError`.

pub mod instance_db;
pub mod item_db;
pub mod job_db;
pub mod mob_db;
pub mod mob_skill_db;
pub mod pet_db;
pub mod quest_db;
pub mod rune_db;
pub mod skill_db;

pub use instance_db::{CastleDb, InstanceDb, ZoneDb};
pub use item_db::{BarterDb, CombosDb, EnchantGradeDb, ItemDb, RandomOptDb, ReformDb, StylistDb};
pub use job_db::JobDb;
pub use mob_db::{MobDb, StatusDb};
pub use mob_skill_db::MobSkillDb;
pub use pet_db::{ElementalDb, HomunculusDb, MercenaryDb, PetDb};
pub use quest_db::{AchievementDb, QuestDb};
pub use rune_db::RuneTabletDb;
pub use skill_db::SkillDb;

use crate::error::DbResult;
use crate::yaml_loader::{YamlDb, YamlDbConfig};
use serde::{Deserialize, Serialize};
use std::fmt::Debug;
use std::hash::Hash;
use std::path::PathBuf;

/// Common trait for all static game databases.
///
/// Implementations provide typed access to YAML database files
/// with layer precedence support.
pub trait StaticDatabase: Debug {
    /// The ID type used as key in the database.
    type Id: Clone + Ord + Hash + for<'de> Deserialize<'de> + Serialize + Debug + Default;

    /// The data type stored per entry.
    type Data: for<'de> Deserialize<'de> + Serialize + Debug;

    /// The database type name (used in YAML Header).
    fn db_type() -> &'static str;

    /// The YAML file name (without extension).
    fn file_name() -> &'static str;

    /// Loads the database from the given directory root.
    ///
    /// # Errors
    /// Returns `DbError` if loading fails.
    fn load(db_root: impl Into<PathBuf>) -> DbResult<Self>
    where
        Self: Sized;

    /// Returns an entry's data by ID.
    fn get(&self, id: &Self::Id) -> Option<&Self::Data>;

    /// Returns all entries as an iterator.
    fn entries(&self) -> impl Iterator<Item = (&Self::Id, &Self::Data)>;

    /// Returns the number of entries.
    fn len(&self) -> usize;

    /// Returns true if the database is empty.
    fn is_empty(&self) -> bool;
}

/// Generic static database wrapper around `YamlDb<T>`.
///
/// Provides typed access to raw YAML values.
#[derive(Debug)]
pub struct StaticDb<T, D>
where
    T: Clone + Ord + Hash + for<'de> Deserialize<'de> + Serialize + Debug + Default,
    D: for<'de> Deserialize<'de> + Serialize + Debug,
{
    inner: YamlDb<T>,
    _marker: std::marker::PhantomData<D>,
}

impl<T, D> StaticDb<T, D>
where
    T: Clone + Ord + Hash + for<'de> Deserialize<'de> + Serialize + Debug + Default,
    D: for<'de> Deserialize<'de> + Serialize + Debug,
{
    /// Erstellt eine leere StaticDb (ohne Einträge).
    pub fn new_empty() -> Self {
        Self {
            inner: YamlDb::empty(),
            _marker: std::marker::PhantomData,
        }
    }

    /// Creates a new `StaticDb` by loading from YAML files.
    ///
    /// # Errors
    /// Returns `DbError` if loading fails.
    pub fn load(db_root: impl Into<PathBuf>) -> DbResult<Self> {
        let config = YamlDbConfig::new(db_root);
        let inner = YamlDb::load(config)?;
        Ok(Self {
            inner,
            _marker: std::marker::PhantomData,
        })
    }

    /// Creates a `StaticDb` from an already-loaded `YamlDb` (e.g. when only a
    /// single named database file such as `skill_db.yml` shall be loaded).
    pub fn from_yaml_db(inner: YamlDb<T>) -> Self {
        Self {
            inner,
            _marker: std::marker::PhantomData,
        }
    }

    /// Returns the header from the highest-precedence file.
    pub fn header(&self) -> Option<&crate::yaml_loader::YamlHeader> {
        self.inner.header()
    }

    /// Returns true if the database is empty.
    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    /// Returns the number of entries.
    pub fn len(&self) -> usize {
        self.inner.len()
    }

    /// Returns an iterator over all entries.
    pub fn entries(&self) -> impl Iterator<Item = (&T, &serde_yaml::Value)> {
        self.inner.entries()
    }
}

/// Trait for converting raw YAML values into typed data.
pub trait FromYamlValue: Sized {
    /// Converts a raw YAML value into typed data.
    ///
    /// # Errors
    /// Returns `DbError::Serialization` if conversion fails.
    fn from_yaml_value(value: &serde_yaml::Value) -> DbResult<Self>;
}
