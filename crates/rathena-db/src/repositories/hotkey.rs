//! Hotkey repository for character hotkey bindings.

use crate::error::{DbError, DbResult};
use crate::pool::ResilientPool;
use sqlx::{query, query_as};

/// Hotkey entity matching the `hotkey` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Hotkey {
    pub char_id: u64,
    pub idx: u8,
    pub skill_id: u32,
    pub type_: u8,
    pub item_id: u32,
}

/// New hotkey for insertion.
#[derive(Debug, Clone)]
pub struct NewHotkey {
    pub char_id: u64,
    pub idx: u8,
    pub skill_id: u32,
    pub type_: u8,
    pub item_id: u32,
}

/// Hotkey repository using ResilientPool.
#[derive(Debug, Clone)]
pub struct HotkeyRepository {
    pool: ResilientPool,
}

impl HotkeyRepository {
    /// Creates a new `HotkeyRepository`.
    pub fn new(pool: ResilientPool) -> Self {
        Self { pool }
    }

    /// Returns the inner pool reference.
    pub fn pool(&self) -> &ResilientPool {
        &self.pool
    }

    /// Inserts or updates a hotkey (upsert).
    pub async fn upsert(&self, hotkey: &NewHotkey) -> DbResult<bool> {
        let result = self.pool.query_with_retry(|p| async move {
            query!(
                r#"
                INSERT INTO `hotkey` (`char_id`, `idx`, `skill_id`, `type`, `item_id`)
                VALUES (?, ?, ?, ?, ?)
                ON DUPLICATE KEY UPDATE `skill_id` = VALUES(`skill_id`), `type` = VALUES(`type`), `item_id` = VALUES(`item_id`)
                "#,
                hotkey.char_id as i64,
                hotkey.idx as i64,
                hotkey.skill_id as i64,
                hotkey.type_ as i64,
                hotkey.item_id as i64,
            )
            .execute(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        Ok(result.rows_affected() > 0)
    }

    /// Gets a hotkey by char_id and idx.
    pub async fn find(&self, char_id: u64, idx: u8) -> DbResult<Option<Hotkey>> {
        let hotkey = self.pool.query_with_retry(|p| async move {
            query_as!(
                Hotkey,
                "SELECT `char_id`, `idx`, `skill_id`, `type` as `type_`, `item_id` FROM `hotkey` WHERE `char_id` = ? AND `idx` = ?",
                char_id as i64,
                idx as i64
            )
            .fetch_optional(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        Ok(hotkey)
    }

    /// Gets all hotkeys for a character.
    pub async fn find_all(&self, char_id: u64) -> DbResult<Vec<Hotkey>> {
        let hotkeys = self.pool.query_with_retry(|p| async move {
            query_as!(
                Hotkey,
                "SELECT `char_id`, `idx`, `skill_id`, `type` as `type_`, `item_id` FROM `hotkey` WHERE `char_id` = ? ORDER BY `idx` ASC",
                char_id as i64
            )
            .fetch_all(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        Ok(hotkeys)
    }

    /// Deletes a hotkey.
    pub async fn delete(&self, char_id: u64, idx: u8) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "DELETE FROM `hotkey` WHERE `char_id` = ? AND `idx` = ?",
                    char_id as i64,
                    idx as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Deletes all hotkeys for a character.
    pub async fn delete_all(&self, char_id: u64) -> DbResult<u64> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!("DELETE FROM `hotkey` WHERE `char_id` = ?", char_id as i64)
                    .execute(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected())
    }

    /// Updates a hotkey's skill_id and type.
    pub async fn update_skill(&self, char_id: u64, idx: u8, skill_id: u32, type_: u8) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "UPDATE `hotkey` SET `skill_id` = ?, `type` = ? WHERE `char_id` = ? AND `idx` = ?",
                    skill_id as i64,
                    type_ as i64,
                    char_id as i64,
                    idx as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates a hotkey's item_id.
    pub async fn update_item(&self, char_id: u64, idx: u8, item_id: u32) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "UPDATE `hotkey` SET `item_id` = ? WHERE `char_id` = ? AND `idx` = ?",
                    item_id as i64,
                    char_id as i64,
                    idx as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Bulk upsert hotkeys for a character.
    pub async fn bulk_upsert(&self, char_id: u64, hotkeys: &[NewHotkey]) -> DbResult<u64> {
        let mut affected = 0u64;
        for hotkey in hotkeys {
            if self.upsert(hotkey).await? {
                affected += 1;
            }
        }
        Ok(affected)
    }
}
