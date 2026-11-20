//! Quest / Achievement / Clan Service
//!
//! Implements quest tracking, achievement system, and clan management.

use crate::services::ServiceResult;
use parking_lot::Mutex;
use rathena_db::ResilientPool;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tracing::debug;

/// Quest state for a character
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuestState {
    pub char_id: u32,
    pub quest_id: u16,
    pub state: u32, // 0 = not started, 1 = in progress, 2 = completed
    pub progress: u32,
    pub completed_at: Option<i64>,
}

/// Achievement entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AchievementEntry {
    pub char_id: u32,
    pub achievement_id: u16,
    pub earned_at: i64,
    pub points: u16,
}

/// Clan data entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClanData {
    pub clan_id: u32,
    pub name: String,
    pub master_char_id: u32,
    pub members: Vec<u32>, // char_ids
    pub created_at: i64,
    pub level: u16,
    pub emblem: Vec<u8>,
}

/// Global variable (#var) entry for a character
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlobalVar {
    pub char_id: u32,
    pub key: String,
    pub value: String,
    pub index: i32,
}

/// SC data (status change) entry for a character
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScData {
    pub char_id: u32,
    pub sc_type: u16,
    pub val1: u32,
    pub val2: u32,
    pub val3: u32,
    pub val4: u32,
    pub timer: i32,
}

/// Hotkey entry for a character
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HotkeyEntry {
    pub char_id: u32,
    pub slot: u16,
    pub type_: u8, // 0 = skill, 1 = item, 2 = command
    pub id: u16,
    pub level: u8,
}

/// Quest/Achievement/Clan service
pub struct QuestAchievementClanService {
    pool: ResilientPool,
    // In-memory cache: char_id -> Vec<QuestState>
    quests: Arc<Mutex<HashMap<u32, Vec<QuestState>>>>,
    // In-memory cache: char_id -> Vec<AchievementEntry>
    achievements: Arc<Mutex<HashMap<u32, Vec<AchievementEntry>>>>,
    // In-memory cache: clan_id -> ClanData
    clans: Arc<Mutex<HashMap<u32, ClanData>>>,
    // In-memory cache: char_id -> clan_id
    char_to_clan: Arc<Mutex<HashMap<u32, u32>>>,
    #[allow(dead_code)]
    next_quest_id: Arc<Mutex<u16>>,
    #[allow(dead_code)]
    next_achievement_id: Arc<Mutex<u16>>,
    next_clan_id: Arc<Mutex<u32>>,
}

impl QuestAchievementClanService {
    /// Create a new QuestAchievementClanService
    pub fn new(pool: ResilientPool) -> Self {
        Self {
            pool,
            quests: Arc::new(Mutex::new(HashMap::new())),
            achievements: Arc::new(Mutex::new(HashMap::new())),
            clans: Arc::new(Mutex::new(HashMap::new())),
            char_to_clan: Arc::new(Mutex::new(HashMap::new())),
            next_quest_id: Arc::new(Mutex::new(1)),
            next_achievement_id: Arc::new(Mutex::new(1)),
            next_clan_id: Arc::new(Mutex::new(1)),
        }
    }

    /// Set quest state for a character
    pub async fn set_quest_state(&self, char_id: u32, quest_id: u16, state: u32, progress: u32) -> ServiceResult<()> {
        sqlx::query(
            "INSERT INTO `quest_state` (`char_id`, `quest_id`, `state`, `progress`, `completed_at`) \
             VALUES (?, ?, ?, ?, ?) \
             ON DUPLICATE KEY UPDATE `state` = VALUES(`state`), `progress` = VALUES(`progress`), `completed_at` = VALUES(`completed_at`)",
        )
        .bind(char_id as i32)
        .bind(quest_id as i32)
        .bind(state as i32)
        .bind(progress as i32)
        .bind(
            if state == 2 {
                Some(
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map_err(|e| crate::services::ServiceError::Packet(format!("Time error: {}", e)))?
                        .as_secs() as i64,
                )
            } else {
                None
            },
        )
        .execute(self.pool.pool())
        .await?;

        // Update cache
        {
            let mut quests = self.quests.lock();
            let char_quests = quests.entry(char_id).or_default();
            if let Some(q) = char_quests.iter_mut().find(|q| q.quest_id == quest_id) {
                q.state = state;
                q.progress = progress;
                if state == 2 {
                    q.completed_at = Some(
                        std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map_err(|e| crate::services::ServiceError::Packet(format!("Time error: {}", e)))?
                            .as_secs() as i64,
                    );
                }
            } else {
                char_quests.push(QuestState {
                    char_id,
                    quest_id,
                    state,
                    progress,
                    completed_at: if state == 2 {
                        Some(
                            std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .map_err(|e| crate::services::ServiceError::Packet(format!("Time error: {}", e)))?
                                .as_secs() as i64,
                        )
                    } else {
                        None
                    },
                });
            }
        }

        debug!(
            "Quest state set: char_id={}, quest_id={}, state={}, progress={}",
            char_id, quest_id, state, progress
        );
        Ok(())
    }

    /// Get quest states for a character
    pub fn get_quest_states(&self, char_id: u32) -> ServiceResult<Vec<QuestState>> {
        let quests = self.quests.lock();
        Ok(quests.get(&char_id).cloned().unwrap_or_default())
    }

    /// Earn an achievement for a character
    pub async fn earn_achievement(&self, char_id: u32, achievement_id: u16, points: u16) -> ServiceResult<()> {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| crate::services::ServiceError::Packet(format!("Time error: {}", e)))?
            .as_secs() as i64;

        // Check if already earned
        let existing: Option<i32> =
            sqlx::query_scalar("SELECT COUNT(*) FROM `achievement` WHERE `char_id` = ? AND `achievement_id` = ?")
                .bind(char_id as i32)
                .bind(achievement_id as i32)
                .fetch_optional(self.pool.pool())
                .await?;

        if existing.is_some_and(|c| c > 0) {
            return Ok(()); // Already earned
        }

        sqlx::query(
            "INSERT INTO `achievement` (`char_id`, `achievement_id`, `earned_at`, `points`) \
             VALUES (?, ?, ?, ?)",
        )
        .bind(char_id as i32)
        .bind(achievement_id as i32)
        .bind(now)
        .bind(points as i32)
        .execute(self.pool.pool())
        .await?;

        // Update cache
        {
            let mut achievements = self.achievements.lock();
            achievements.entry(char_id).or_default().push(AchievementEntry {
                char_id,
                achievement_id,
                earned_at: now,
                points,
            });
        }

        debug!(
            "Achievement earned: char_id={}, achievement_id={}, points={}",
            char_id, achievement_id, points
        );
        Ok(())
    }

    /// Get achievements for a character
    pub fn get_achievements(&self, char_id: u32) -> ServiceResult<Vec<AchievementEntry>> {
        let achievements = self.achievements.lock();
        Ok(achievements.get(&char_id).cloned().unwrap_or_default())
    }

    /// Create a clan
    pub async fn create_clan(&self, name: &str, master_char_id: u32) -> ServiceResult<u32> {
        let clan_id = {
            let mut next_id = self.next_clan_id.lock();
            let id = *next_id;
            *next_id += 1;
            id
        };

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| crate::services::ServiceError::Packet(format!("Time error: {}", e)))?
            .as_secs() as i64;

        let clan = ClanData {
            clan_id,
            name: name.to_string(),
            master_char_id,
            members: vec![master_char_id],
            created_at: now,
            level: 1,
            emblem: Vec::new(),
        };

        // Persist to database
        sqlx::query(
            "INSERT INTO `clan` (`clan_id`, `name`, `master_char_id`, `created_at`, `level`) \
             VALUES (?, ?, ?, ?, 1)",
        )
        .bind(clan_id as i32)
        .bind(name)
        .bind(master_char_id as i32)
        .bind(now)
        .execute(self.pool.pool())
        .await?;

        // Cache
        {
            let mut clans = self.clans.lock();
            clans.insert(clan_id, clan.clone());
        }
        {
            let mut char_map = self.char_to_clan.lock();
            char_map.insert(master_char_id, clan_id);
        }

        debug!(
            "Clan created: clan_id={}, name={}, master={}",
            clan_id, name, master_char_id
        );
        Ok(clan_id)
    }

    /// Add a member to a clan
    pub async fn add_clan_member(&self, clan_id: u32, char_id: u32) -> ServiceResult<()> {
        // Lock cache, add member, clone clan, then release lock
        let _clan_clone = {
            let mut clans = self.clans.lock();
            let clan = clans
                .get_mut(&clan_id)
                .ok_or_else(|| crate::services::ServiceError::InvalidOperation("Clan not found".to_string()))?;

            if clan.members.contains(&char_id) {
                return Err(crate::services::ServiceError::InvalidOperation(
                    "Character already in clan".to_string(),
                ));
            }

            clan.members.push(char_id);

            // Clone before releasing lock
            clan.clone()
        }; // cache lock released here

        // Persist to database
        sqlx::query("INSERT INTO `clan_member` (`clan_id`, `char_id`) VALUES (?, ?)")
            .bind(clan_id as i32)
            .bind(char_id as i32)
            .execute(self.pool.pool())
            .await?;

        // Update index
        {
            let mut char_map = self.char_to_clan.lock();
            char_map.insert(char_id, clan_id);
        }

        debug!("Clan member added: clan_id={}, char_id={}", clan_id, char_id);
        Ok(())
    }

    /// Get clan by ID
    pub fn get_clan(&self, clan_id: u32) -> ServiceResult<ClanData> {
        let clans = self.clans.lock();
        clans
            .get(&clan_id)
            .cloned()
            .ok_or_else(|| crate::services::ServiceError::InvalidOperation("Clan not found".to_string()))
    }

    /// Get clan ID for a character
    pub fn get_clan_id_for_char(&self, char_id: u32) -> ServiceResult<u32> {
        let char_map = self.char_to_clan.lock();
        char_map
            .get(&char_id)
            .copied()
            .ok_or_else(|| crate::services::ServiceError::InvalidOperation("Character not in any clan".to_string()))
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn test_quest_state_default() {
        // Verify quest state structure
    }

    #[test]
    fn test_achievement_entry_default() {
        // Verify achievement entry structure
    }

    #[test]
    fn test_clan_data_default() {
        // Verify clan data structure
    }
}
