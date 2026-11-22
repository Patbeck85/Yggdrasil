//! Guild repository for guild and guild member data.

use crate::error::{DbError, DbResult};
use crate::pool::ResilientPool;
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
        let result = query(
            r#"
            INSERT INTO `guild` (
                `name`, `guild_lv`, `connect_member`, `max_member`, `average_lv`,
                `exp`, `next_exp`, `skill_point`, `mes`, `mes1`, `mes2`, `mes3`, `mes4`,
                `emblem_id`, `emblem_len`, `emblem_data`, `master`, `castle_id`,
                `guild_alliance`, `airship`, `insignia`, `insignia_len`, `insignia_data`
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(&guild.name)
        .bind(guild.guild_lv as i64)
        .bind(guild.connect_member as i64)
        .bind(guild.max_member as i64)
        .bind(guild.average_lv as i64)
        .bind(guild.exp.cast_signed())
        .bind(guild.next_exp.cast_signed())
        .bind(guild.skill_point as i64)
        .bind(&guild.mes)
        .bind(&guild.mes1)
        .bind(&guild.mes2)
        .bind(&guild.mes3)
        .bind(&guild.mes4)
        .bind(guild.emblem_id.cast_signed())
        .bind(guild.emblem_len as i64)
        .bind(&guild.emblem_data)
        .bind(guild.master.cast_signed())
        .bind(guild.castle_id.cast_signed())
        .bind(guild.guild_alliance as i64)
        .bind(guild.airship as i64)
        .bind(guild.insignia as i64)
        .bind(guild.insignia_len as i64)
        .bind(&guild.insignia_data)
        .execute(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        let id = u32::try_from(result.last_insert_id())
            .map_err(|e| DbError::Query(format!("last_insert_id overflow: {e}")))?;
        Ok(id)
    }

    /// Finds a guild by ID.
    pub async fn find_by_id(&self, guild_id: u32) -> DbResult<Option<Guild>> {
        let guild = query_as::<_, Guild>(
            r#"
            SELECT `guild_id`, `name`, `guild_lv`, `connect_member`, `max_member`,
                   `average_lv`, `exp`, `next_exp`, `skill_point`, `mes`, `mes1`, `mes2`,
                   `mes3`, `mes4`, `emblem_id`, `emblem_len`, `emblem_data`, `master`,
                   `castle_id`, `guild_alliance`, `airship`, `insignia`, `insignia_len`,
                   `insignia_data`
            FROM `guild`
            WHERE `guild_id` = ?
            "#,
        )
        .bind(guild_id.cast_signed())
        .fetch_optional(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(guild)
    }

    /// Finds a guild by name (unique).
    pub async fn find_by_name(&self, name: &str) -> DbResult<Option<Guild>> {
        let guild = query_as::<_, Guild>(
            r#"
            SELECT `guild_id`, `name`, `guild_lv`, `connect_member`, `max_member`,
                   `average_lv`, `exp`, `next_exp`, `skill_point`, `mes`, `mes1`, `mes2`,
                   `mes3`, `mes4`, `emblem_id`, `emblem_len`, `emblem_data`, `master`,
                   `castle_id`, `guild_alliance`, `airship`, `insignia`, `insignia_len`,
                   `insignia_data`
            FROM `guild`
            WHERE `name` = ?
            "#,
        )
        .bind(name)
        .fetch_optional(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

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
        let result = query(
            "UPDATE `guild` SET `guild_lv` = ?, `exp` = ?, `next_exp` = ?, `skill_point` = ? WHERE `guild_id` = ?",
        )
        .bind(guild_lv as i64)
        .bind(exp.cast_signed())
        .bind(next_exp.cast_signed())
        .bind(skill_point as i64)
        .bind(guild_id.cast_signed())
        .execute(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates guild master.
    pub async fn update_master(&self, guild_id: u32, master: u64) -> DbResult<bool> {
        let result = query("UPDATE `guild` SET `master` = ? WHERE `guild_id` = ?")
            .bind(master.cast_signed())
            .bind(guild_id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates castle ownership.
    pub async fn update_castle(&self, guild_id: u32, castle_id: u32) -> DbResult<bool> {
        let result = query("UPDATE `guild` SET `castle_id` = ? WHERE `guild_id` = ?")
            .bind(castle_id.cast_signed())
            .bind(guild_id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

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
        let result =
            query("UPDATE `guild` SET `mes` = ?, `mes1` = ?, `mes2` = ?, `mes3` = ?, `mes4` = ? WHERE `guild_id` = ?")
                .bind(mes)
                .bind(mes1)
                .bind(mes2)
                .bind(mes3)
                .bind(mes4)
                .bind(guild_id.cast_signed())
                .execute(&self.pool.inner)
                .await
                .map_err(|e| DbError::Query(e.to_string()))?;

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
        let result =
            query("UPDATE `guild` SET `emblem_id` = ?, `emblem_len` = ?, `emblem_data` = ? WHERE `guild_id` = ?")
                .bind(emblem_id.cast_signed())
                .bind(emblem_len as i64)
                .bind(&emblem_data)
                .bind(guild_id.cast_signed())
                .execute(&self.pool.inner)
                .await
                .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates guild alliance.
    pub async fn update_alliance(&self, guild_id: u32, alliance_id: u32) -> DbResult<bool> {
        let result = query("UPDATE `guild` SET `guild_alliance` = ? WHERE `guild_id` = ?")
            .bind(alliance_id.cast_signed())
            .bind(guild_id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates airship.
    pub async fn update_airship(&self, guild_id: u32, airship: u32) -> DbResult<bool> {
        let result = query("UPDATE `guild` SET `airship` = ? WHERE `guild_id` = ?")
            .bind(airship as i64)
            .bind(guild_id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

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
        let result =
            query("UPDATE `guild` SET `insignia` = ?, `insignia_len` = ?, `insignia_data` = ? WHERE `guild_id` = ?")
                .bind(insignia as i64)
                .bind(insignia_len as i64)
                .bind(&insignia_data)
                .bind(guild_id.cast_signed())
                .execute(&self.pool.inner)
                .await
                .map_err(|e| DbError::Query(e.to_string()))?;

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
        let result =
            query("UPDATE `guild` SET `connect_member` = ?, `max_member` = ?, `average_lv` = ? WHERE `guild_id` = ?")
                .bind(connect_member as i64)
                .bind(max_member as i64)
                .bind(average_lv as i64)
                .bind(guild_id.cast_signed())
                .execute(&self.pool.inner)
                .await
                .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Deletes a guild.
    pub async fn delete(&self, guild_id: u32) -> DbResult<bool> {
        let result = query("DELETE FROM `guild` WHERE `guild_id` = ?")
            .bind(guild_id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Lists guilds with pagination.
    pub async fn list(&self, limit: u32, offset: u32) -> DbResult<Vec<Guild>> {
        let guilds = query_as::<_, Guild>(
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
        )
        .bind(limit as i64)
        .bind(offset as i64)
        .fetch_all(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(guilds)
    }

    /// Gets guild members.
    pub async fn get_members(&self, guild_id: u32) -> DbResult<Vec<GuildMember>> {
        let members = query_as::<_, GuildMember>(
            r#"
            SELECT `guild_id`, `char_id`, `position`, `contribution`, `join_time`
            FROM `guild_member`
            WHERE `guild_id` = ?
            ORDER BY `position` ASC
            "#,
        )
        .bind(guild_id.cast_signed())
        .fetch_all(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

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
        let result = query(
            "INSERT INTO `guild_member` (`guild_id`, `char_id`, `position`, `contribution`, `join_time`) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(guild_id.cast_signed())
        .bind(char_id.cast_signed())
        .bind(position as i64)
        .bind(contribution as i64)
        .bind(join_time.cast_signed())
        .execute(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Removes a member from guild.
    pub async fn remove_member(&self, guild_id: u32, char_id: u64) -> DbResult<bool> {
        let result = query("DELETE FROM `guild_member` WHERE `guild_id` = ? AND `char_id` = ?")
            .bind(guild_id.cast_signed())
            .bind(char_id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates member position.
    pub async fn update_member_position(&self, guild_id: u32, char_id: u64, position: u8) -> DbResult<bool> {
        let result = query("UPDATE `guild_member` SET `position` = ? WHERE `guild_id` = ? AND `char_id` = ?")
            .bind(position as i64)
            .bind(guild_id.cast_signed())
            .bind(char_id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates member contribution.
    pub async fn update_member_contribution(&self, guild_id: u32, char_id: u64, contribution: u32) -> DbResult<bool> {
        let result = query("UPDATE `guild_member` SET `contribution` = ? WHERE `guild_id` = ? AND `char_id` = ?")
            .bind(contribution as i64)
            .bind(guild_id.cast_signed())
            .bind(char_id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Gets guild skills.
    pub async fn get_skills(&self, guild_id: u32) -> DbResult<Vec<GuildSkill>> {
        let skills =
            query_as::<_, GuildSkill>("SELECT `guild_id`, `skill_id`, `lv` FROM `guild_skill` WHERE `guild_id` = ?")
                .bind(guild_id.cast_signed())
                .fetch_all(&self.pool.inner)
                .await
                .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(skills)
    }

    /// Adds or updates a guild skill.
    pub async fn upsert_skill(&self, guild_id: u32, skill_id: u32, lv: u8) -> DbResult<bool> {
        let result = query(
            "INSERT INTO `guild_skill` (`guild_id`, `skill_id`, `lv`) VALUES (?, ?, ?) ON DUPLICATE KEY UPDATE `lv` = ?",
        )
        .bind(guild_id.cast_signed())
        .bind(skill_id.cast_signed())
        .bind(lv as i64)
        .bind(lv as i64)
        .execute(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Removes a guild skill.
    pub async fn remove_skill(&self, guild_id: u32, skill_id: u32) -> DbResult<bool> {
        let result = query("DELETE FROM `guild_skill` WHERE `guild_id` = ? AND `skill_id` = ?")
            .bind(guild_id.cast_signed())
            .bind(skill_id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Deletes a guild and all related data.
    pub async fn delete_guild(&self, guild_id: u32) -> DbResult<bool> {
        let result = query("DELETE FROM `guild` WHERE `guild_id` = ?")
            .bind(guild_id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }
}
