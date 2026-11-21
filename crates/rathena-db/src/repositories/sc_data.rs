//! Status Change Data repository for SC (Status Change) persistence.

use crate::error::{DbError, DbResult};
use crate::pool::ResilientPool;
use sqlx::{query, query_as};

/// Status change entity matching the `sc_data` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct StatusChange {
    pub id: u64,
    pub char_id: u64,
    pub type_: u32,
    pub tick: u64,
    pub val1: i32,
    pub val2: i32,
    pub val3: i32,
    pub val4: i32,
}

/// New status change for insertion.
#[derive(Debug, Clone)]
pub struct NewStatusChange {
    pub char_id: u64,
    pub type_: u32,
    pub tick: u64,
    pub val1: i32,
    pub val2: i32,
    pub val3: i32,
    pub val4: i32,
}

/// Status Change Data repository using ResilientPool.
#[derive(Debug, Clone)]
pub struct ScDataRepository {
    pool: ResilientPool,
}

impl ScDataRepository {
    /// Creates a new `ScDataRepository`.
    pub fn new(pool: ResilientPool) -> Self {
        Self { pool }
    }

    /// Returns the inner pool reference.
    pub fn pool(&self) -> &ResilientPool {
        &self.pool
    }

    /// Inserts a new status change.
    pub async fn insert(&self, sc: &NewStatusChange) -> DbResult<u64> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    r#"
                INSERT INTO `sc_data` (`char_id`, `type`, `tick`, `val1`, `val2`, `val3`, `val4`)
                VALUES (?, ?, ?, ?, ?, ?, ?)
                "#,
                    sc.char_id as i64,
                    sc.type_ as i64,
                    sc.tick as i64,
                    sc.val1 as i64,
                    sc.val2 as i64,
                    sc.val3 as i64,
                    sc.val4 as i64,
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.last_insert_id())
    }

    /// Finds a status change by ID.
    pub async fn find_by_id(&self, id: u64) -> DbResult<Option<StatusChange>> {
        let sc = self.pool.query_with_retry(|p| async move {
            query_as!(
                StatusChange,
                "SELECT `id`, `char_id`, `type` as `type_`, `tick`, `val1`, `val2`, `val3`, `val4` FROM `sc_data` WHERE `id` = ?",
                id as i64
            )
            .fetch_optional(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        Ok(sc)
    }

    /// Finds all status changes for a character.
    pub async fn find_by_char(&self, char_id: u64) -> DbResult<Vec<StatusChange>> {
        let scs = self.pool.query_with_retry(|p| async move {
            query_as!(
                StatusChange,
                "SELECT `id`, `char_id`, `type` as `type_`, `tick`, `val1`, `val2`, `val3`, `val4` FROM `sc_data` WHERE `char_id` = ? ORDER BY `id` ASC",
                char_id as i64
            )
            .fetch_all(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        Ok(scs)
    }

    /// Finds status changes by type for a character.
    pub async fn find_by_char_and_type(&self, char_id: u64, type_: u32) -> DbResult<Vec<StatusChange>> {
        let scs = self.pool.query_with_retry(|p| async move {
            query_as!(
                StatusChange,
                "SELECT `id`, `char_id`, `type` as `type_`, `tick`, `val1`, `val2`, `val3`, `val4` FROM `sc_data` WHERE `char_id` = ? AND `type` = ? ORDER BY `id` ASC",
                char_id as i64,
                type_ as i64
            )
            .fetch_all(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        Ok(scs)
    }

    /// Updates a status change's tick and values.
    pub async fn update(&self, id: u64, tick: u64, val1: i32, val2: i32, val3: i32, val4: i32) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "UPDATE `sc_data` SET `tick` = ?, `val1` = ?, `val2` = ?, `val3` = ?, `val4` = ? WHERE `id` = ?",
                    tick as i64,
                    val1 as i64,
                    val2 as i64,
                    val3 as i64,
                    val4 as i64,
                    id as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates only the tick.
    pub async fn update_tick(&self, id: u64, tick: u64) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!("UPDATE `sc_data` SET `tick` = ? WHERE `id` = ?", tick as i64, id as i64)
                    .execute(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Deletes a status change.
    pub async fn delete(&self, id: u64) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!("DELETE FROM `sc_data` WHERE `id` = ?", id as i64)
                    .execute(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Deletes all status changes for a character.
    pub async fn delete_by_char(&self, char_id: u64) -> DbResult<u64> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!("DELETE FROM `sc_data` WHERE `char_id` = ?", char_id as i64)
                    .execute(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected())
    }

    /// Deletes status changes by type for a character.
    pub async fn delete_by_char_and_type(&self, char_id: u64, type_: u32) -> DbResult<u64> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "DELETE FROM `sc_data` WHERE `char_id` = ? AND `type` = ?",
                    char_id as i64,
                    type_ as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected())
    }

    /// Deletes expired status changes (tick = 0 or very low).
    pub async fn delete_expired(&self, min_tick: u64) -> DbResult<u64> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!("DELETE FROM `sc_data` WHERE `tick` > 0 AND `tick` < ?", min_tick as i64)
                    .execute(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected())
    }

    /// Counts status changes for a character.
    pub async fn count_by_char(&self, char_id: u64) -> DbResult<u64> {
        let row = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "SELECT COUNT(*) as count FROM `sc_data` WHERE `char_id` = ?",
                    char_id as i64
                )
                .fetch_one(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        let count = row.get::<i64, _>("count");
        Ok(count as u64)
    }

    /// Inserts or updates a status change (upsert by char_id + type).
    pub async fn upsert(&self, sc: &NewStatusChange) -> DbResult<u64> {
        // Try to find existing
        let existing = self.find_by_char_and_type(sc.char_id, sc.type_).await?;

        if let Some(existing_sc) = existing.first() {
            // Update existing
            self.update(existing_sc.id, sc.tick, sc.val1, sc.val2, sc.val3, sc.val4)
                .await?;
            Ok(existing_sc.id)
        } else {
            // Insert new
            self.insert(sc).await
        }
    }
}
