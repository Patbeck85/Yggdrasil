//! Web panel repository for admin panel / control panel tables.

use crate::error::{DbError, DbResult};
use crate::pool::ResilientPool;
use chrono::NaiveDateTime;
use sqlx::{query, query_as};

/// Web repository using ResilientPool.
#[derive(Debug, Clone)]
pub struct WebRepository {
    pool: ResilientPool,
}

// ==================== Guild Emblems ====================

/// Guild emblem entity matching the `guild_emblems` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct GuildEmblem {
    pub world_name: String,
    pub guild_id: u32,
    pub file_type: String,
    pub file_data: Option<Vec<u8>>,
    pub version: u32,
}

/// User config entity matching the `user_configs` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct UserConfig {
    pub world_name: String,
    pub account_id: u32,
    pub data: String,
}

/// Char config entity matching the `char_configs` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct CharConfig {
    pub world_name: String,
    pub account_id: u32,
    pub char_id: u32,
    pub data: String,
}

/// Merchant config entity matching the `merchant_configs` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct MerchantConfig {
    pub world_name: String,
    pub account_id: u32,
    pub char_id: u32,
    pub store_type: u8,
    pub data: String,
}

impl WebRepository {
    /// Creates a new `WebRepository`.
    pub fn new(pool: ResilientPool) -> Self {
        Self { pool }
    }

    /// Returns the inner pool reference.
    pub fn pool(&self) -> &ResilientPool {
        &self.pool
    }
}

impl WebRepository {
    // ==================== Guild Emblems ====================

    /// Inserts or updates a guild emblem.
    pub async fn upsert_guild_emblem(&self, emblem: &GuildEmblem) -> DbResult<bool> {
        let result = self.pool.query_with_retry(|p| async move {
            query!(
                r#"
                INSERT INTO `guild_emblems` (`world_name`, `guild_id`, `file_type`, `file_data`, `version`)
                VALUES (?, ?, ?, ?, ?)
                ON DUPLICATE KEY UPDATE
                    `file_type` = VALUES(`file_type`),
                    `file_data` = VALUES(`file_data`),
                    `version` = VALUES(`version`)
                "#,
                emblem.world_name,
                emblem.guild_id as i64,
                emblem.file_type,
                emblem.file_data,
                emblem.version as i64,
            )
            .execute(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        Ok(result.rows_affected() > 0)
    }

    /// Gets a guild emblem by world name and guild ID.
    pub async fn get_guild_emblem(
        &self,
        world_name: &str,
        guild_id: u32,
    ) -> DbResult<Option<GuildEmblem>> {
        let emblem = self.pool.query_with_retry(|p| async move {
            query_as!(
                GuildEmblem,
                "SELECT `world_name`, `guild_id`, `file_type`, `file_data`, `version` FROM `guild_emblems` WHERE `world_name` = ? AND `guild_id` = ?",
                world_name,
                guild_id as i64,
            )
            .fetch_optional(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        Ok(emblem)
    }

    // ==================== User Configs ====================

    /// Inserts or updates a user config.
    pub async fn upsert_user_config(&self, config: &UserConfig) -> DbResult<bool> {
        let result = self.pool.query_with_retry(|p| async move {
            query!(
                r#"
                INSERT INTO `user_configs` (`world_name`, `account_id`, `data`)
                VALUES (?, ?, ?)
                ON DUPLICATE KEY UPDATE
                    `data` = VALUES(`data`)
                "#,
                config.world_name,
                config.account_id as i64,
                config.data,
            )
            .execute(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        Ok(result.rows_affected() > 0)
    }

    /// Gets a user config by world name and account ID.
    pub async fn get_user_config(
        &self,
        world_name: &str,
        account_id: u32,
    ) -> DbResult<Option<UserConfig>> {
        let config = self.pool.query_with_retry(|p| async move {
            query_as!(
                UserConfig,
                "SELECT `world_name`, `account_id`, `data` FROM `user_configs` WHERE `world_name` = ? AND `account_id` = ?",
                world_name,
                account_id as i64,
            )
            .fetch_optional(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        Ok(config)
    }

    // ==================== Char Configs ====================

    /// Inserts or updates a char config.
    pub async fn upsert_char_config(&self, config: &CharConfig) -> DbResult<bool> {
        let result = self.pool.query_with_retry(|p| async move {
            query!(
                r#"
                INSERT INTO `char_configs` (`world_name`, `account_id`, `char_id`, `data`)
                VALUES (?, ?, ?, ?)
                ON DUPLICATE KEY UPDATE
                    `data` = VALUES(`data`)
                "#,
                config.world_name,
                config.account_id as i64,
                config.char_id as i64,
                config.data,
            )
            .execute(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        Ok(result.rows_affected() > 0)
    }

    /// Gets a char config by world name, account ID and char ID.
    pub async fn get_char_config(
        &self,
        world_name: &str,
        account_id: u32,
        char_id: u32,
    ) -> DbResult<Option<CharConfig>> {
        let config = self.pool.query_with_retry(|p| async move {
            query_as!(
                CharConfig,
                "SELECT `world_name`, `account_id`, `char_id`, `data` FROM `char_configs` WHERE `world_name` = ? AND `account_id` = ? AND `char_id` = ?",
                world_name,
                account_id as i64,
                char_id as i64,
            )
            .fetch_optional(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        Ok(config)
    }

    // ==================== Merchant Configs ====================

    /// Inserts or updates a merchant config.
    pub async fn upsert_merchant_config(&self, config: &MerchantConfig) -> DbResult<bool> {
        let result = self.pool.query_with_retry(|p| async move {
            query!(
                r#"
                INSERT INTO `merchant_configs` (`world_name`, `account_id`, `char_id`, `store_type`, `data`)
                VALUES (?, ?, ?, ?, ?)
                ON DUPLICATE KEY UPDATE
                    `data` = VALUES(`data`)
                "#,
                config.world_name,
                config.account_id as i64,
                config.char_id as i64,
                config.store_type as i64,
                config.data,
            )
            .execute(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        Ok(result.rows_affected() > 0)
    }

    /// Gets a merchant config by world name, account ID, char ID and store type.
    pub async fn get_merchant_config(
        &self,
        world_name: &str,
        account_id: u32,
        char_id: u32,
        store_type: u8,
    ) -> DbResult<Option<MerchantConfig>> {
        let config = self.pool.query_with_retry(|p| async move {
            query_as!(
                MerchantConfig,
                "SELECT `world_name`, `account_id`, `char_id`, `store_type`, `data` FROM `merchant_configs` WHERE `world_name` = ? AND `account_id` = ? AND `char_id` = ? AND `store_type` = ?",
                world_name,
                account_id as i64,
                char_id as i64,
                store_type as i64,
            )
            .fetch_optional(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        Ok(config)
    }
}
