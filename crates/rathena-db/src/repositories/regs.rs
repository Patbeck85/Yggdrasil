//! Global registers repository for character/account variables.

use crate::error::{DbError, DbResult};
use crate::pool::ResilientPool;
use sqlx::{query, query_as};

/// Global register value entity matching the `global_reg_value` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct GlobalRegValue {
    pub id: u64,
    pub char_id: u64,
    pub account_id: u32,
    pub key: String,
    pub value: i64,
    pub type_: u8,
}

/// Global register string entity matching the `global_reg_str` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct GlobalRegStr {
    pub id: u64,
    pub char_id: u64,
    pub account_id: u32,
    pub key: String,
    pub value: String,
    pub type_: u8,
}

/// New global register value for insertion.
#[derive(Debug, Clone)]
pub struct NewGlobalRegValue {
    pub char_id: u64,
    pub account_id: u32,
    pub key: String,
    pub value: i64,
    pub type_: u8,
}

/// New global register string for insertion.
#[derive(Debug, Clone)]
pub struct NewGlobalRegStr {
    pub char_id: u64,
    pub account_id: u32,
    pub key: String,
    pub value: String,
    pub type_: u8,
}

/// Registers repository using ResilientPool.
#[derive(Debug, Clone)]
pub struct RegsRepository {
    pool: ResilientPool,
}

impl RegsRepository {
    /// Creates a new `RegsRepository`.
    pub fn new(pool: ResilientPool) -> Self {
        Self { pool }
    }

    /// Returns the inner pool reference.
    pub fn pool(&self) -> &ResilientPool {
        &self.pool
    }

    // ==================== Integer Registers ====================

    /// Inserts or updates an integer register.
    pub async fn set_value(&self, reg: &NewGlobalRegValue) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    r#"
                INSERT INTO `global_reg_value` (`char_id`, `account_id`, `key`, `value`, `type`)
                VALUES (?, ?, ?, ?, ?)
                ON DUPLICATE KEY UPDATE `value` = VALUES(`value`)
                "#,
                    reg.char_id as i64,
                    reg.account_id as i64,
                    reg.key,
                    reg.value,
                    reg.type_ as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Gets an integer register value.
    pub async fn get_value(&self, char_id: u64, account_id: u32, key: &str, type_: u8) -> DbResult<Option<i64>> {
        let row = self.pool.query_with_retry(|p| async move {
            query!(
                "SELECT `value` FROM `global_reg_value` WHERE `char_id` = ? AND `account_id` = ? AND `key` = ? AND `type` = ?",
                char_id as i64,
                account_id as i64,
                key,
                type_ as i64
            )
            .fetch_optional(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        Ok(row.map(|r| r.value))
    }

    /// Gets an integer register value by char_id only.
    pub async fn get_value_by_char(&self, char_id: u64, key: &str, type_: u8) -> DbResult<Option<i64>> {
        let row = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "SELECT `value` FROM `global_reg_value` WHERE `char_id` = ? AND `key` = ? AND `type` = ?",
                    char_id as i64,
                    key,
                    type_ as i64
                )
                .fetch_optional(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(row.map(|r| r.value))
    }

    /// Gets an integer register value by account_id only.
    pub async fn get_value_by_account(&self, account_id: u32, key: &str, type_: u8) -> DbResult<Option<i64>> {
        let row = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "SELECT `value` FROM `global_reg_value` WHERE `account_id` = ? AND `key` = ? AND `type` = ?",
                    account_id as i64,
                    key,
                    type_ as i64
                )
                .fetch_optional(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(row.map(|r| r.value))
    }

    /// Deletes an integer register.
    pub async fn delete_value(&self, char_id: u64, account_id: u32, key: &str, type_: u8) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                "DELETE FROM `global_reg_value` WHERE `char_id` = ? AND `account_id` = ? AND `key` = ? AND `type` = ?",
                char_id as i64,
                account_id as i64,
                key,
                type_ as i64
            )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Gets all integer registers for a character.
    pub async fn get_all_values_by_char(&self, char_id: u64) -> DbResult<Vec<GlobalRegValue>> {
        let regs = self.pool.query_with_retry(|p| async move {
            query_as!(
                GlobalRegValue,
                "SELECT `id`, `char_id`, `account_id`, `key`, `value`, `type` as `type_` FROM `global_reg_value` WHERE `char_id` = ?",
                char_id as i64
            )
            .fetch_all(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        Ok(regs)
    }

    /// Gets all integer registers for an account.
    pub async fn get_all_values_by_account(&self, account_id: u32) -> DbResult<Vec<GlobalRegValue>> {
        let regs = self.pool.query_with_retry(|p| async move {
            query_as!(
                GlobalRegValue,
                "SELECT `id`, `char_id`, `account_id`, `key`, `value`, `type` as `type_` FROM `global_reg_value` WHERE `account_id` = ?",
                account_id as i64
            )
            .fetch_all(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        Ok(regs)
    }

    /// Increments an integer register value.
    pub async fn increment_value(
        &self,
        char_id: u64,
        account_id: u32,
        key: &str,
        type_: u8,
        delta: i64,
    ) -> DbResult<i64> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    r#"
                INSERT INTO `global_reg_value` (`char_id`, `account_id`, `key`, `value`, `type`)
                VALUES (?, ?, ?, ?, ?)
                ON DUPLICATE KEY UPDATE `value` = `value` + VALUES(`value`)
                "#,
                    char_id as i64,
                    account_id as i64,
                    key,
                    delta,
                    type_ as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        // Get the new value
        self.get_value(char_id, account_id, key, type_)
            .await
            .map(|opt| opt.unwrap_or(delta))
    }

    // ==================== String Registers ====================

    /// Inserts or updates a string register.
    pub async fn set_str(&self, reg: &NewGlobalRegStr) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    r#"
                INSERT INTO `global_reg_str` (`char_id`, `account_id`, `key`, `value`, `type`)
                VALUES (?, ?, ?, ?, ?)
                ON DUPLICATE KEY UPDATE `value` = VALUES(`value`)
                "#,
                    reg.char_id as i64,
                    reg.account_id as i64,
                    reg.key,
                    reg.value,
                    reg.type_ as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Gets a string register value.
    pub async fn get_str(&self, char_id: u64, account_id: u32, key: &str, type_: u8) -> DbResult<Option<String>> {
        let row = self.pool.query_with_retry(|p| async move {
            query!(
                "SELECT `value` FROM `global_reg_str` WHERE `char_id` = ? AND `account_id` = ? AND `key` = ? AND `type` = ?",
                char_id as i64,
                account_id as i64,
                key,
                type_ as i64
            )
            .fetch_optional(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        Ok(row.map(|r| r.value))
    }

    /// Gets a string register value by char_id only.
    pub async fn get_str_by_char(&self, char_id: u64, key: &str, type_: u8) -> DbResult<Option<String>> {
        let row = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "SELECT `value` FROM `global_reg_str` WHERE `char_id` = ? AND `key` = ? AND `type` = ?",
                    char_id as i64,
                    key,
                    type_ as i64
                )
                .fetch_optional(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(row.map(|r| r.value))
    }

    /// Gets a string register value by account_id only.
    pub async fn get_str_by_account(&self, account_id: u32, key: &str, type_: u8) -> DbResult<Option<String>> {
        let row = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "SELECT `value` FROM `global_reg_str` WHERE `account_id` = ? AND `key` = ? AND `type` = ?",
                    account_id as i64,
                    key,
                    type_ as i64
                )
                .fetch_optional(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(row.map(|r| r.value))
    }

    /// Deletes a string register.
    pub async fn delete_str(&self, char_id: u64, account_id: u32, key: &str, type_: u8) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                "DELETE FROM `global_reg_str` WHERE `char_id` = ? AND `account_id` = ? AND `key` = ? AND `type` = ?",
                char_id as i64,
                account_id as i64,
                key,
                type_ as i64
            )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Gets all string registers for a character.
    pub async fn get_all_strs_by_char(&self, char_id: u64) -> DbResult<Vec<GlobalRegStr>> {
        let regs = self.pool.query_with_retry(|p| async move {
            query_as!(
                GlobalRegStr,
                "SELECT `id`, `char_id`, `account_id`, `key`, `value`, `type` as `type_` FROM `global_reg_str` WHERE `char_id` = ?",
                char_id as i64
            )
            .fetch_all(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        Ok(regs)
    }

    /// Gets all string registers for an account.
    pub async fn get_all_strs_by_account(&self, account_id: u32) -> DbResult<Vec<GlobalRegStr>> {
        let regs = self.pool.query_with_retry(|p| async move {
            query_as!(
                GlobalRegStr,
                "SELECT `id`, `char_id`, `account_id`, `key`, `value`, `type` as `type_` FROM `global_reg_str` WHERE `account_id` = ?",
                account_id as i64
            )
            .fetch_all(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        Ok(regs)
    }

    // ==================== Bulk Operations ====================

    /// Deletes all registers for a character.
    pub async fn delete_all_by_char(&self, char_id: u64) -> DbResult<(u64, u64)> {
        let val_result = self
            .pool
            .query_with_retry(|p| async move {
                query!("DELETE FROM `global_reg_value` WHERE `char_id` = ?", char_id as i64)
                    .execute(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        let str_result = self
            .pool
            .query_with_retry(|p| async move {
                query!("DELETE FROM `global_reg_str` WHERE `char_id` = ?", char_id as i64)
                    .execute(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok((val_result.rows_affected(), str_result.rows_affected()))
    }

    /// Deletes all registers for an account.
    pub async fn delete_all_by_account(&self, account_id: u32) -> DbResult<(u64, u64)> {
        let val_result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "DELETE FROM `global_reg_value` WHERE `account_id` = ?",
                    account_id as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        let str_result = self
            .pool
            .query_with_retry(|p| async move {
                query!("DELETE FROM `global_reg_str` WHERE `account_id` = ?", account_id as i64)
                    .execute(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok((val_result.rows_affected(), str_result.rows_affected()))
    }
}
