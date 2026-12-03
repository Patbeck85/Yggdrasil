//! Mob Skill Database (mob_skill_db.txt / mob_skill_db.yml).
//! Mirrors rAthena's s_mob_skill / s_mob_skill_db structures.

use crate::error::{DbError, DbResult};
use crate::static_db::{FromYamlValue, StaticDatabase, StaticDb};
use crate::yaml_loader::{YamlDb, YamlDbConfig};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Mob Skill ID (used as key in the skill database).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Ord, PartialOrd, Default)]
pub struct MobSkillId(pub u32);

/// Mob Skill State — mirrors rAthena MobSkillState.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Ord, PartialOrd, Default)]
#[serde(rename_all = "lowercase")]
pub enum MobSkillState {
    #[default]
    Any,
    Idle,
    Walk,
    Dead,
    Loot,
    Attack,
    Angry,
    Chase,
    Follow,
    AnyTarget,
}

/// Mob Skill Target — mirrors rAthena MobSkillTarget.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Ord, PartialOrd, Default)]
#[serde(rename_all = "lowercase")]
pub enum MobSkillTarget {
    #[default]
    Target,
    Self_,
    Friend,
    Master,
    RandomTarget,
    Around1,
    Around2,
    Around3,
    Around4,
    Around5,
    Around6,
    Around7,
    Around8,
    Around,
}

/// Mob Skill Condition — mirrors rAthena MobSkillCondition.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Ord, PartialOrd, Default)]
#[serde(rename_all = "lowercase")]
pub enum MobSkillCondition {
    #[default]
    Always,
    OnSpawn,
    MyHpLtMaxRate,
    MyHpInRate,
    MyStatusOn,
    MyStatusOff,
    FriendHpLtMaxRate,
    FriendHpInRate,
    FriendStatusOn,
    FriendStatusOff,
    AttackPcGt,
    AttackPcGe,
    SlaveLt,
    SlaveLe,
    ClosedAttacked,
    LongRangeAttacked,
    SkillUsed,
    AfterSkill,
    CastTargeted,
    RudeAttacked,
    MobNearbyGt,
    GroundAttacked,
    DamagedGt,
    Alchemist,
    TrickCasting,
}

/// A single mob skill entry from mob_skill_db.txt/yml.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MobSkillEntry {
    /// Monster ID (negative for global: -1 boss, -2 normal, -3 all)
    pub mob_id: i32,
    /// Description / comment (e.g. "Poring@NPC_EMOTION")
    #[serde(default)]
    pub desc: Option<String>,
    /// State in which the skill triggers
    pub state: MobSkillState,
    /// Skill ID from skill_db.yml
    pub skill_id: u32,
    /// Skill level
    pub skill_lv: u32,
    /// Rate (10000 = 100%)
    pub rate: u32,
    /// Cast time in milliseconds
    pub cast_time: u32,
    /// Delay before recast in milliseconds
    pub delay: u32,
    /// Whether the skill can be cancelled
    pub cancelable: bool,
    /// Target type
    pub target: MobSkillTarget,
    /// Condition type
    pub condition: MobSkillCondition,
    /// Condition value (varies by condition type)
    #[serde(default)]
    pub condition_value: i32,
    /// Additional values (val1..val5)
    #[serde(default)]
    pub val1: i32,
    #[serde(default)]
    pub val2: i32,
    #[serde(default)]
    pub val3: i32,
    #[serde(default)]
    pub val4: i32,
    #[serde(default)]
    pub val5: i32,
    /// Emotion ID (for NPC_EMOTION)
    #[serde(default)]
    pub emotion: u32,
    /// Chat message
    #[serde(default)]
    pub chat: Option<String>,
}

/// Mob Skill Database wrapper.
#[derive(Debug)]
pub struct MobSkillDb {
    inner: StaticDb<MobSkillId, MobSkillEntry>,
}

impl MobSkillDb {
    /// Loads mob_skill_db from the given directory root (loads mob_skill_db.txt or mob_skill_db.yml).
    pub fn load(db_root: impl Into<PathBuf>) -> DbResult<Self> {
        let inner = StaticDb::<MobSkillId, MobSkillEntry>::load(db_root);
        inner.map(|inner| Self { inner })
    }

    /// Loads only the named file `mob_skill_db.txt` (or `.yml`) from each layer with precedence.
    pub fn load_named(config: YamlDbConfig, file_name: &str) -> DbResult<Self> {
        let yaml_db = YamlDb::<MobSkillId>::load_named(config, file_name)?;
        let inner: StaticDb<MobSkillId, MobSkillEntry> = StaticDb::from_yaml_db(yaml_db);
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

    pub fn entries(&self) -> impl Iterator<Item = (&MobSkillId, &serde_yaml::Value)> {
        self.inner.entries()
    }

    /// Get all skills for a specific mob_id (positive or negative for global).
    pub fn get_skills_for_mob(&self, mob_id: i32) -> Vec<MobSkillEntry> {
        self.inner
            .entries()
            .filter_map(|(_, v)| {
                let entry = MobSkillEntry::from_yaml_value(v).ok()?;
                if entry.mob_id == mob_id {
                    Some(entry)
                } else {
                    None
                }
            })
            .collect()
    }
}

impl StaticDatabase for MobSkillDb {
    type Id = MobSkillId;
    type Data = MobSkillEntry;

    fn db_type() -> &'static str {
        "mob_skill_db"
    }

    fn file_name() -> &'static str {
        "mob_skill_db"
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

impl FromYamlValue for MobSkillEntry {
    fn from_yaml_value(value: &serde_yaml::Value) -> DbResult<Self> {
        serde_yaml::from_value(value.clone())
            .map_err(|e| DbError::Serialization(format!("Failed to parse MobSkillEntry: {e}")))
    }
}

/// Creates an empty MobSkillDb (for when file is not available).
impl MobSkillDb {
    pub fn empty() -> Self {
        Self {
            inner: StaticDb::new_empty(),
        }
    }
}
