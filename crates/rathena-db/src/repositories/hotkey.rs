//! Hotkey repository for character hotkey bindings.

use crate::error::{DbError, DbResult};
use crate::pool::ResilientPool;
use sqlx::{query, query_as};

/// Hotkey entity matching the `hotkey` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Hotkey {
    pub char_id: u64,
    pub hotkey: u8,
    pub itemskill_id: u32,
    pub type_: u8,
    pub skill_lvl: u8,
}

/// New hotkey for insertion.
#[derive(Debug, Clone)]
pub struct NewHotkey {
    pub char_id: u64,
    pub hotkey: u8,
    pub itemskill_id: u32,
    pub type_: u8,
    pub skill_lvl: u8,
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
        let result = query(
            r#"
            INSERT INTO `hotkey` (`char_id`, `hotkey`, `itemskill_id`, `type`, `skill_lvl`)
            VALUES (?, ?, ?, ?, ?)
            ON DUPLICATE KEY UPDATE `itemskill_id` = VALUES(`itemskill_id`), `type` = VALUES(`type`), `skill_lvl` = VALUES(`skill_lvl`)
            "#,
        )
        .bind(hotkey.char_id.cast_signed())
        .bind(i64::from(hotkey.hotkey))
        .bind(hotkey.itemskill_id.cast_signed())
        .bind(i64::from(hotkey.type_))
        .bind(i64::from(hotkey.skill_lvl))
        .execute(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Gets a hotkey by char_id and hotkey slot.
    pub async fn find(&self, char_id: u64, hotkey: u8) -> DbResult<Option<Hotkey>> {
        let hotkey = query_as::<_, Hotkey>(
            "SELECT `char_id`, `hotkey`, `itemskill_id`, `type` as `type_`, `skill_lvl` FROM `hotkey` WHERE `char_id` = ? AND `hotkey` = ?",
        )
        .bind(char_id.cast_signed())
        .bind(i64::from(hotkey))
        .fetch_optional(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(hotkey)
    }

    /// Gets all hotkeys for a character.
    pub async fn find_all(&self, char_id: u64) -> DbResult<Vec<Hotkey>> {
        let hotkeys = query_as::<_, Hotkey>(
            "SELECT `char_id`, `hotkey`, `itemskill_id`, `type` as `type_`, `skill_lvl` FROM `hotkey` WHERE `char_id` = ? ORDER BY `hotkey` ASC",
        )
        .bind(char_id.cast_signed())
        .fetch_all(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(hotkeys)
    }

    /// Deletes a hotkey.
    pub async fn delete(&self, char_id: u64, hotkey: u8) -> DbResult<bool> {
        let result = query("DELETE FROM `hotkey` WHERE `char_id` = ? AND `hotkey` = ?")
            .bind(char_id.cast_signed())
            .bind(i64::from(hotkey))
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Deletes all hotkeys for a character.
    pub async fn delete_all(&self, char_id: u64) -> DbResult<u64> {
        let result = query("DELETE FROM `hotkey` WHERE `char_id` = ?")
            .bind(char_id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected())
    }

    /// Updates a hotkey's itemskill_id and type.
    pub async fn update_skill(&self, char_id: u64, hotkey: u8, itemskill_id: u32, type_: u8) -> DbResult<bool> {
        let result = query("UPDATE `hotkey` SET `itemskill_id` = ?, `type` = ? WHERE `char_id` = ? AND `hotkey` = ?")
            .bind(itemskill_id.cast_signed())
            .bind(i64::from(type_))
            .bind(char_id.cast_signed())
            .bind(i64::from(hotkey))
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates a hotkey's skill_lvl.
    pub async fn update_item(&self, char_id: u64, hotkey: u8, skill_lvl: u32) -> DbResult<bool> {
        let result = query("UPDATE `hotkey` SET `skill_lvl` = ? WHERE `char_id` = ? AND `hotkey` = ?")
            .bind(i64::from(skill_lvl))
            .bind(char_id.cast_signed())
            .bind(i64::from(hotkey))
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Bulk upsert hotkeys for a character.
    pub async fn bulk_upsert(&self, _char_id: u64, hotkeys: &[NewHotkey]) -> DbResult<u64> {
        let mut affected = 0u64;
        for hotkey in hotkeys {
            if self.upsert(hotkey).await? {
                affected = affected.saturating_add(1);
            }
        }
        Ok(affected)
    }
}
