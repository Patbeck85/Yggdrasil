//! Guild Service
//!
//! Implements guild management: create, join, leave, disband, member management.
use crate::services::ServiceResult;
use parking_lot::Mutex;
use rathena_db::ResilientPool;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tracing::debug;

/// Maximum guild members
pub const MAX_GUILD_MEMBERS: u16 = 100;

/// Guild member entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuildMember {
    pub char_id: u32,
    pub account_id: u32,
    pub name: String,
    pub class: u16,
    pub level: u16,
    pub rank: u16, // 0 = Guild Master, higher = lower rank
    pub contribution: i32,
    pub online: bool,
    pub map: String,
}

/// Guild data
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuildData {
    pub guild_id: u32,
    pub name: String,
    pub master: u32,                        // char_id of guild master
    pub members: HashMap<u32, GuildMember>, // char_id -> member
    pub max_members: u16,
    pub emblem_len: u16,
    pub emblem: Vec<u8>,
    pub created_at: i64,
    pub guild_lv: u16,
    pub guild_exp: u64,
    pub skill_point: u16,
    pub zeny: u32,
}

impl GuildData {
    pub fn new(guild_id: u32, name: &str, master_char_id: u32, master_name: &str, created_at: i64) -> Self {
        let mut members = HashMap::new();
        members.insert(
            master_char_id,
            GuildMember {
                char_id: master_char_id,
                account_id: 0,
                name: master_name.to_string(),
                class: 1,
                level: 1,
                rank: 0, // Guild Master
                contribution: 0,
                online: false,
                map: "prontera".to_string(),
            },
        );

        Self {
            guild_id,
            name: name.to_string(),
            master: master_char_id,
            members,
            max_members: MAX_GUILD_MEMBERS,
            emblem_len: 0,
            emblem: Vec::new(),
            created_at,
            guild_lv: 1,
            guild_exp: 0,
            skill_point: 0,
            zeny: 0,
        }
    }

    /// Get member count
    pub fn member_count(&self) -> usize {
        self.members.len()
    }

    /// Check if guild is full
    pub fn is_full(&self) -> bool {
        self.member_count() >= self.max_members as usize
    }

    /// Get the guild master
    pub fn get_master(&self) -> Option<&GuildMember> {
        self.members.get(&self.master)
    }
}

/// Guild service with Mutex protection
pub struct GuildService {
    pool: ResilientPool,
    // In-memory cache: guild_id -> GuildData
    guilds: Arc<Mutex<HashMap<u32, GuildData>>>,
    // Index: char_id -> guild_id
    char_to_guild: Arc<Mutex<HashMap<u32, u32>>>,
    next_guild_id: Arc<Mutex<u32>>,
}

impl GuildService {
    /// Create a new GuildService
    pub fn new(pool: ResilientPool) -> Self {
        Self {
            pool,
            guilds: Arc::new(Mutex::new(HashMap::new())),
            char_to_guild: Arc::new(Mutex::new(HashMap::new())),
            next_guild_id: Arc::new(Mutex::new(1)),
        }
    }

    /// Create a new guild
    pub async fn create_guild(
        &self,
        name: &str,
        master_char_id: u32,
        master_account_id: u32,
        master_name: &str,
    ) -> ServiceResult<u32> {
        let guild_id = {
            let mut next_id = self.next_guild_id.lock();
            let id = *next_id;
            *next_id = next_id.saturating_add(1);
            id
        };

        let created_at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| crate::services::ServiceError::Packet(format!("Time error: {}", e)))?
            .as_secs()
            .cast_signed();

        let guild = GuildData::new(guild_id, name, master_char_id, master_name, created_at);

        // Persist to database
        sqlx::query(
            "INSERT INTO `guild` (`guild_id`, `guild_name`, `master`, `guild_lv`, `guild_exp`, `skill_point`, `zeny`, `created_at`) \
             VALUES (?, ?, ?, 1, 0, 0, 0, ?)",
        )
        .bind(guild_id.cast_signed())
        .bind(name)
        .bind(master_char_id.cast_signed())
        .bind(guild.created_at)
        .execute(self.pool.pool())
        .await?;

        // Add master to guild_member table
        sqlx::query(
            "INSERT INTO `guild_member` (`guild_id`, `char_id`, `account_id`, `name`, `class`, `level`, `rank`, `online`) \
             VALUES (?, ?, ?, ?, 1, 1, 0, 0)",
        )
        .bind(guild_id.cast_signed())
        .bind(master_char_id.cast_signed())
        .bind(master_account_id.cast_signed())
        .bind(master_name)
        .execute(self.pool.pool())
        .await?;

        // Cache
        {
            let mut guilds = self.guilds.lock();
            guilds.insert(guild_id, guild.clone());
        }
        {
            let mut char_map = self.char_to_guild.lock();
            char_map.insert(master_char_id, guild_id);
        }

        debug!(
            "Created guild: guild_id={}, name={}, master={}",
            guild_id, name, master_char_id
        );
        Ok(guild_id)
    }

    /// Add a member to a guild
    pub async fn add_member(
        &self,
        guild_id: u32,
        char_id: u32,
        account_id: u32,
        name: &str,
        class: u16,
        level: u16,
    ) -> ServiceResult<()> {
        // Lock cache, add member, clone guild, then release lock
        let _guild_clone = {
            let mut guilds = self.guilds.lock();
            let guild = guilds
                .get_mut(&guild_id)
                .ok_or_else(|| crate::services::ServiceError::GuildNotFound(guild_id))?;

            if guild.is_full() {
                return Err(crate::services::ServiceError::InvalidOperation(
                    "Guild is full".to_string(),
                ));
            }

            if guild.members.contains_key(&char_id) {
                return Err(crate::services::ServiceError::InvalidOperation(
                    "Character already in guild".to_string(),
                ));
            }

            let member = GuildMember {
                char_id,
                account_id,
                name: name.to_string(),
                class,
                level,
                rank: 10, // Normal member rank
                contribution: 0,
                online: false,
                map: "prontera".to_string(),
            };
            guild.members.insert(char_id, member);

            // Clone before releasing lock
            guild.clone()
        }; // cache lock released here

        // Persist to database
        sqlx::query(
            "INSERT INTO `guild_member` (`guild_id`, `char_id`, `account_id`, `name`, `class`, `level`, `rank`, `online`) \
             VALUES (?, ?, ?, ?, ?, ?, ?, 0)",
        )
        .bind(guild_id.cast_signed())
        .bind(char_id.cast_signed())
        .bind(account_id.cast_signed())
        .bind(name)
        .bind(class.cast_signed())
        .bind(level.cast_signed())
        .bind(10)
        .execute(self.pool.pool())
        .await?;

        // Update index
        {
            let mut char_map = self.char_to_guild.lock();
            char_map.insert(char_id, guild_id);
        }

        debug!("Added member to guild: guild_id={}, char_id={}", guild_id, char_id);
        Ok(())
    }

    /// Remove a member from a guild
    pub async fn remove_member(&self, guild_id: u32, char_id: u32) -> ServiceResult<()> {
        // Lock cache, remove member, clone guild, then release lock
        let (_guild_clone, _removed_member_char_id) = {
            let mut guilds = self.guilds.lock();
            let guild = guilds
                .get_mut(&guild_id)
                .ok_or_else(|| crate::services::ServiceError::GuildNotFound(guild_id))?;

            let member = guild
                .members
                .remove(&char_id)
                .ok_or_else(|| crate::services::ServiceError::InvalidOperation("Character not in guild".to_string()))?;

            // If guild master left, transfer leadership
            if member.char_id == guild.master && !guild.members.is_empty() {
                if let Some(new_master) = guild.members.keys().next() {
                    guild.master = *new_master;
                }
            }

            // Clone before releasing lock
            let guild_clone = guild.clone();
            (guild_clone, member.char_id)
        }; // cache lock released here

        // Persist to database
        sqlx::query("DELETE FROM `guild_member` WHERE `char_id` = ?")
            .bind(char_id.cast_signed())
            .execute(self.pool.pool())
            .await?;

        // If guild is empty, delete it
        {
            let should_delete = {
                let guilds = self.guilds.lock();
                guilds.get(&guild_id).map(|g| g.members.is_empty()).unwrap_or(false)
            };

            if should_delete {
                sqlx::query("DELETE FROM `guild` WHERE `guild_id` = ?")
                    .bind(guild_id.cast_signed())
                    .execute(self.pool.pool())
                    .await?;

                let mut guilds = self.guilds.lock();
                guilds.remove(&guild_id);
            }
        }

        // Update index
        {
            let mut char_map = self.char_to_guild.lock();
            char_map.remove(&char_id);
        }

        debug!("Removed member from guild: guild_id={}, char_id={}", guild_id, char_id);
        Ok(())
    }

    /// Get guild by ID
    pub fn get_guild(&self, guild_id: u32) -> ServiceResult<GuildData> {
        let guilds = self.guilds.lock();
        guilds
            .get(&guild_id)
            .cloned()
            .ok_or_else(|| crate::services::ServiceError::GuildNotFound(guild_id))
    }

    /// Get guild ID for a character
    pub fn get_guild_id_for_char(&self, char_id: u32) -> ServiceResult<u32> {
        let char_map = self.char_to_guild.lock();
        char_map
            .get(&char_id)
            .copied()
            .ok_or_else(|| crate::services::ServiceError::InvalidOperation("Character not in any guild".to_string()))
    }

    /// Get members of a guild
    pub fn get_members(&self, guild_id: u32) -> ServiceResult<Vec<GuildMember>> {
        let guilds = self.guilds.lock();
        let guild = guilds
            .get(&guild_id)
            .ok_or_else(|| crate::services::ServiceError::GuildNotFound(guild_id))?;

        Ok(guild.members.values().cloned().collect())
    }

    /// Set member online status
    pub fn set_member_online(&self, char_id: u32, online: bool) -> ServiceResult<()> {
        let guild_id = self.get_guild_id_for_char(char_id)?;
        let mut guilds = self.guilds.lock();
        let guild = guilds
            .get_mut(&guild_id)
            .ok_or_else(|| crate::services::ServiceError::GuildNotFound(guild_id))?;

        if let Some(member) = guild.members.get_mut(&char_id) {
            member.online = online;
        }

        Ok(())
    }

    /// Disband a guild
    pub async fn disband_guild(&self, guild_id: u32) -> ServiceResult<()> {
        let char_ids: Vec<u32> = {
            let guilds = self.guilds.lock();
            let guild = guilds
                .get(&guild_id)
                .ok_or_else(|| crate::services::ServiceError::GuildNotFound(guild_id))?;
            guild.members.keys().copied().collect()
        };

        // Remove all members from database
        sqlx::query("DELETE FROM `guild_member` WHERE `guild_id` = ?")
            .bind(guild_id.cast_signed())
            .execute(self.pool.pool())
            .await?;

        // Delete guild from database
        sqlx::query("DELETE FROM `guild` WHERE `guild_id` = ?")
            .bind(guild_id.cast_signed())
            .execute(self.pool.pool())
            .await?;

        // Remove from cache
        {
            let mut guilds = self.guilds.lock();
            guilds.remove(&guild_id);
        }

        // Update index
        {
            let mut char_map = self.char_to_guild.lock();
            for char_id in &char_ids {
                char_map.remove(char_id);
            }
        }

        debug!("Disbanded guild: guild_id={}", guild_id);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_guild_data_new() {
        let guild = GuildData::new(1, "TestGuild", 1, "Master", 1000);
        assert_eq!(guild.guild_id, 1);
        assert_eq!(guild.name, "TestGuild");
        assert_eq!(guild.master, 1);
        assert_eq!(guild.member_count(), 1);
        assert!(!guild.is_full());
        assert_eq!(guild.guild_lv, 1);
    }

    #[test]
    fn test_guild_get_master() {
        let guild = GuildData::new(1, "TestGuild", 1, "Master", 1000);
        if let Some(master) = guild.get_master() {
            assert_eq!(master.char_id, 1);
            assert_eq!(master.rank, 0); // Guild Master rank
        }
    }

    #[test]
    fn test_guild_max_members() {
        assert_eq!(MAX_GUILD_MEMBERS, 100);
    }
}
