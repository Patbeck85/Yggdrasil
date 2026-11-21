//! Guild repository for guild and guild member data.

use crate::error::{DbError, DbResult};
use crate::pool::ResilientPool;
use chrono::NaiveDateTime;
use sqlx::{query, query_as};

/// Guild entity matching the `guild` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Guild {
    pub guild_id: u32,
    pub name: String,
    pub guild_lv: u16,
    pub connect_member: u16,
    pub max_member: u16,
    pub average_lv: u16,
    pub exp: u64,
    pub next_exp: u64,
    pub skill_point: u16,
    pub mes: String,
    pub mes1: String,
    pub mes2: String,
    pub mes3: String,
    pub mes4: String,
    pub emblem_id: u32,
    pub emblem_len: u32,
    pub emblem_data: Option<Vec<u8>>,
    pub master: u64,
    pub castle_id: u32,
    pub guild_alliance: u32,
    pub airship: u32,
    pub insignia: u32,
    pub insignia_len: u32,
    pub insignia_data: Option<Vec<u8>>,
}

/// Guild member entity matching the `guild_member` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct GuildMember {
    pub guild_id: u32,
    pub char_id: u64,
    pub position: u8,
    pub contribution: u32,
    pub join_time: u64,
}

/// Guild skill entity matching the `guild_skill` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct GuildSkill {
    pub guild_id: u32,
    pub skill_id: u32,
    pub lv: u8,
}

/// New guild data for insertion.
#[derive(Debug, Clone)]
pub struct NewGuild {
    pub name: String,
    pub guild_lv: u16,
    pub connect_member: u16,
    pub max_member: u16,
    pub average_lv: u16,
    pub exp: u64,
    pub next_exp: u64,
    pub skill_point: u16,
    pub mes: String,
    pub mes1: String,
    pub mes2: String,
    pub mes3: String,
    pub mes4: String,
    pub emblem_id: u32,
    pub emblem_len: u32,
    pub emblem_data: Option<Vec<u8>>,
    pub master: u64,
    pub castle_id: u32,
    pub guild_alliance: u32,
    pub airship: u32,
    pub insignia: u32,
    pub insignia_len: u32,
    pub insignia_data: Option<Vec<u8>>,
}

/// Guild repository using ResilientPool.
#[derive(Debug, Clone)]
pub struct GuildRepository {
    pool: ResilientPool,
}

impl GuildRepository {
    /// Creates a new `GuildRepository`.
    pub fn new(pool: ResilientPool) -> Self {
        Self { pool }
    }

    /// Returns the inner pool reference.
    pub fn pool(&self) -> &ResilientPool {
        &self.pool
    }

    /// Inserts a new guild.
    pub async fn insert(&self, guild: &NewGuild) -> DbResult<u32> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    r#"
                INSERT INTO `guild` (
                    `name`, `guild_lv`, `connect_member`, `max_member`, `average_lv`,
                    `exp`, `next_exp`, `skill_point`, `mes`, `mes1`, `mes2`, `mes3`, `mes4`,
                    `emblem_id`, `emblem_len`, `emblem_data`, `master`, `castle_id`,
                    `guild_alliance`, `airship`, `insignia`, `insignia_len`, `insignia_data`
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                "#,
                    guild.name,
                    guild.guild_lv as i64,
                    guild.connect_member as i64,
                    guild.max_member as i64,
                    guild.average_lv as i64,
                    guild.exp as i64,
                    guild.next_exp as i64,
                    guild.skill_point as i64,
                    guild.mes,
                    guild.mes1,
                    guild.mes2,
                    guild.mes3,
                    guild.mes4,
                    guild.emblem_id as i64,
                    guild.emblem_len as i64,
                    guild.emblem_data,
                    guild.master as i64,
                    guild.castle_id as i64,
                    guild.guild_alliance as i64,
                    guild.airship as i64,
                    guild.insignia as i64,
                    guild.insignia_len as i64,
                    guild.insignia_data,
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.last_insert_id())
    }

    /// Finds a guild by ID.
    pub async fn find_by_id(&self, guild_id: u32) -> DbResult<Option<Guild>> {
        let guild = self
            .pool
            .query_with_retry(|p| async move {
                query_as!(
                    Guild,
                    r#"
                SELECT `guild_id`, `name`, `guild_lv`, `connect_member`, `max_member`,
                       `average_lv`, `exp`, `next_exp`, `skill_point`, `mes`, `mes1`, `mes2`,
                       `mes3`, `mes4`, `emblem_id`, `emblem_len`, `emblem_data`, `master`,
                       `castle_id`, `guild_alliance`, `airship`, `insignia`, `insignia_len`,
                       `insignia_data`
                FROM `guild`
                WHERE `guild_id` = ?
                "#,
                    guild_id as i64
                )
                .fetch_optional(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(guild)
    }

    /// Finds a guild by name (unique).
    pub async fn find_by_name(&self, name: &str) -> DbResult<Option<Guild>> {
        let guild = self
            .pool
            .query_with_retry(|p| async move {
                query_as!(
                    Guild,
                    r#"
                SELECT `guild_id`, `name`, `guild_lv`, `connect_member`, `max_member`,
                       `average_lv`, `exp`, `next_exp`, `skill_point`, `mes`, `mes1`, `mes2`,
                       `mes3`, `mes4`, `emblem_id`, `emblem_len`, `emblem_data`, `master`,
                       `castle_id`, `guild_alliance`, `airship`, `insignia`, `insignia_len`,
                       `insignia_data`
                FROM `guild`
                WHERE `name` = ?
                "#,
                    name
                )
                .fetch_optional(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(guild)
    }

    /// Updates guild level and exp.
    pub async fn update_level_exp(
        &self,
        guild_id: u32,
        guild_lv: u16,
        exp: u64,
        next_exp: u64,
        skill_point: u16,
    ) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                "UPDATE `guild` SET `guild_lv` = ?, `exp` = ?, `next_exp` = ?, `skill_point` = ? WHERE `guild_id` = ?",
                guild_lv as i64,
                exp as i64,
                next_exp as i64,
                skill_point as i64,
                guild_id as i64
            )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates guild master.
    pub async fn update_master(&self, guild_id: u32, master: u64) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "UPDATE `guild` SET `master` = ? WHERE `guild_id` = ?",
                    master as i64,
                    guild_id as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates castle ownership.
    pub async fn update_castle(&self, guild_id: u32, castle_id: u32) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "UPDATE `guild` SET `castle_id` = ? WHERE `guild_id` = ?",
                    castle_id as i64,
                    guild_id as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates guild messages.
    pub async fn update_mes(
        &self,
        guild_id: u32,
        mes: &str,
        mes1: &str,
        mes2: &str,
        mes3: &str,
        mes4: &str,
    ) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "UPDATE `guild` SET `mes` = ?, `mes1` = ?, `mes2` = ?, `mes3` = ?, `mes4` = ? WHERE `guild_id` = ?",
                    mes,
                    mes1,
                    mes2,
                    mes3,
                    mes4,
                    guild_id as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates guild emblem.
    pub async fn update_emblem(
        &self,
        guild_id: u32,
        emblem_id: u32,
        emblem_len: u32,
        emblem_data: Option<Vec<u8>>,
    ) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "UPDATE `guild` SET `emblem_id` = ?, `emblem_len` = ?, `emblem_data` = ? WHERE `guild_id` = ?",
                    emblem_id as i64,
                    emblem_len as i64,
                    emblem_data,
                    guild_id as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates guild alliance.
    pub async fn update_alliance(&self, guild_id: u32, alliance_id: u32) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "UPDATE `guild` SET `guild_alliance` = ? WHERE `guild_id` = ?",
                    alliance_id as i64,
                    guild_id as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates airship.
    pub async fn update_airship(&self, guild_id: u32, airship: u32) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "UPDATE `guild` SET `airship` = ? WHERE `guild_id` = ?",
                    airship as i64,
                    guild_id as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates insignia.
    pub async fn update_insignia(
        &self,
        guild_id: u32,
        insignia: u32,
        insignia_len: u32,
        insignia_data: Option<Vec<u8>>,
    ) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "UPDATE `guild` SET `insignia` = ?, `insignia_len` = ?, `insignia_data` = ? WHERE `guild_id` = ?",
                    insignia as i64,
                    insignia_len as i64,
                    insignia_data,
                    guild_id as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates member count.
    pub async fn update_member_count(
        &self,
        guild_id: u32,
        connect_member: u16,
        max_member: u16,
        average_lv: u16,
    ) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "UPDATE `guild` SET `connect_member` = ?, `max_member` = ?, `average_lv` = ? WHERE `guild_id` = ?",
                    connect_member as i64,
                    max_member as i64,
                    average_lv as i64,
                    guild_id as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Deletes a guild.
    pub async fn delete(&self, guild_id: u32) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!("DELETE FROM `guild` WHERE `guild_id` = ?", guild_id as i64)
                    .execute(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Lists guilds with pagination.
    pub async fn list(&self, limit: u32, offset: u32) -> DbResult<Vec<Guild>> {
        let guilds = self
            .pool
            .query_with_retry(|p| async move {
                query_as!(
                    Guild,
                    r#"
                SELECT `guild_id`, `name`, `guild_lv`, `connect_member`, `max_member`,
                       `average_lv`, `exp`, `next_exp`, `skill_point`, `mes`, `mes1`, `mes2`,
                       `mes3`, `mes4`, `emblem_id`, `emblem_len`, `emblem_data`, `master`,
                       `castle_id`, `guild_alliance`, `airship`, `insignia`, `insignia_len`,
                       `insignia_data`
                FROM `guild`
                ORDER BY `guild_id` DESC
                LIMIT ? OFFSET ?
                "#,
                    limit as i64,
                    offset as i64
                )
                .fetch_all(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(guilds)
    }

    /// Gets guild members.
    pub async fn get_members(&self, guild_id: u32) -> DbResult<Vec<GuildMember>> {
        let members = self
            .pool
            .query_with_retry(|p| async move {
                query_as!(
                    GuildMember,
                    r#"
                SELECT `guild_id`, `char_id`, `position`, `contribution`, `join_time`
                FROM `guild_member`
                WHERE `guild_id` = ?
                ORDER BY `position` ASC
                "#,
                    guild_id as i64
                )
                .fetch_all(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(members)
    }

    /// Adds a member to guild.
    pub async fn add_member(
        &self,
        guild_id: u32,
        char_id: u64,
        position: u8,
        contribution: u32,
        join_time: u64,
    ) -> DbResult<bool> {
        let result = self.pool.query_with_retry(|p| async move {
            query!(
                "INSERT INTO `guild_member` (`guild_id`, `char_id`, `position`, `contribution`, `join_time`) VALUES (?, ?, ?, ?, ?)",
                guild_id as i64,
                char_id as i64,
                position as i64,
                contribution as i64,
                join_time as i64
            )
            .execute(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        Ok(result.rows_affected() > 0)
    }

    /// Removes a member from guild.
    pub async fn remove_member(&self, guild_id: u32, char_id: u64) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "DELETE FROM `guild_member` WHERE `guild_id` = ? AND `char_id` = ?",
                    guild_id as i64,
                    char_id as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates member position.
    pub async fn update_member_position(&self, guild_id: u32, char_id: u64, position: u8) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "UPDATE `guild_member` SET `position` = ? WHERE `guild_id` = ? AND `char_id` = ?",
                    position as i64,
                    guild_id as i64,
                    char_id as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates member contribution.
    pub async fn update_member_contribution(&self, guild_id: u32, char_id: u64, contribution: u32) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "UPDATE `guild_member` SET `contribution` = ? WHERE `guild_id` = ? AND `char_id` = ?",
                    contribution as i64,
                    guild_id as i64,
                    char_id as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Gets guild skills.
    pub async fn get_skills(&self, guild_id: u32) -> DbResult<Vec<GuildSkill>> {
        let skills = self
            .pool
            .query_with_retry(|p| async move {
                query_as!(
                    GuildSkill,
                    "SELECT `guild_id`, `skill_id`, `lv` FROM `guild_skill` WHERE `guild_id` = ?",
                    guild_id as i64
                )
                .fetch_all(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(skills)
    }

    /// Adds or updates a guild skill.
    pub async fn upsert_skill(&self, guild_id: u32, skill_id: u32, lv: u8) -> DbResult<bool> {
        let result = self.pool.query_with_retry(|p| async move {
            query!(
                "INSERT INTO `guild_skill` (`guild_id`, `skill_id`, `lv`) VALUES (?, ?, ?) ON DUPLICATE KEY UPDATE `lv` = ?",
                guild_id as i64,
                skill_id as i64,
                lv as i64,
                lv as i64
            )
            .execute(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        Ok(result.rows_affected() > 0)
    }

    /// Removes a guild skill.
    pub async fn remove_skill(&self, guild_id: u32, skill_id: u32) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "DELETE FROM `guild_skill` WHERE `guild_id` = ? AND `skill_id` = ?",
                    guild_id as i64,
                    skill_id as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Deletes a guild and all related data.
    pub async fn delete_guild(&self, guild_id: u32) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!("DELETE FROM `guild` WHERE `guild_id` = ?", guild_id as i64)
                    .execute(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }
}
