//! Status Change Data repository for SC (Status Change) persistence.

use crate::error::{DbError, DbResult};
use crate::pool::ResilientPool;
use sqlx::{query, query_as};

/// Count helper for aggregate queries.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct CountRow {
    pub count: i64,
}

/// Status change entity matching the `sc_data` table.
/// Primary key: (char_id, type). No auto_increment `id` column.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct StatusChange {
    pub account_id: u32,
    pub char_id: u32,
    pub r#type: u16,
    pub tick: i64,
    pub val1: i32,
    pub val2: i32,
    pub val3: i32,
    pub val4: i32,
}

/// New status change for insertion.
#[derive(Debug, Clone)]
pub struct NewStatusChange {
    pub char_id: u32,
    pub r#type: u16,
    pub tick: i64,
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
        let sc = sc.clone();
        let result = self
            .pool
            .query_with_retry(|| {
                let p = self.pool.pool();
                async move {
                    query(
                        r#"
                INSERT INTO `sc_data` (`char_id`, `type`, `tick`, `val1`, `val2`, `val3`, `val4`)
                VALUES (?, ?, ?, ?, ?, ?, ?)
                "#,
                    )
                    .bind(sc.char_id)
                    .bind(sc.r#type)
                    .bind(sc.tick)
                    .bind(sc.val1)
                    .bind(sc.val2)
                    .bind(sc.val3)
                    .bind(sc.val4)
                    .execute(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
                }
            })
            .await?;

        Ok(result.last_insert_id())
    }

    /// Finds a status change by char_id and type (primary key).
    pub async fn find_by_char_and_type(&self, char_id: u32, type_: u16) -> DbResult<Option<StatusChange>> {
        let sc = self
            .pool
            .query_with_retry(|| {
                let p = self.pool.pool();
                async move {
                    query_as::<_, StatusChange>(
                        "SELECT `account_id`, `char_id`, `type`, `tick`, `val1`, `val2`, `val3`, `val4` FROM `sc_data` WHERE `char_id` = ? AND `type` = ?",
                    )
                    .bind(char_id)
                    .bind(type_)
                    .fetch_optional(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
                }
            })
            .await?;

        Ok(sc)
    }

    /// Finds all status changes for a character.
    pub async fn find_by_char(&self, char_id: u32) -> DbResult<Vec<StatusChange>> {
        let scs = self
            .pool
            .query_with_retry(|| {
                let p = self.pool.pool();
                async move {
                    query_as::<_, StatusChange>(
                        "SELECT `account_id`, `char_id`, `type`, `tick`, `val1`, `val2`, `val3`, `val4` FROM `sc_data` WHERE `char_id` = ? ORDER BY `type` ASC",
                    )
                    .bind(char_id)
                    .fetch_all(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
                }
            })
            .await?;

        Ok(scs)
    }

    /// Finds status changes by type for a character.
    pub async fn find_by_char_and_type_list(&self, char_id: u32, type_: u16) -> DbResult<Vec<StatusChange>> {
        let scs = self
            .pool
            .query_with_retry(|| {
                let p = self.pool.pool();
                async move {
                    query_as::<_, StatusChange>(
                        "SELECT `account_id`, `char_id`, `type`, `tick`, `val1`, `val2`, `val3`, `val4` FROM `sc_data` WHERE `char_id` = ? AND `type` = ? ORDER BY `type` ASC",
                    )
                    .bind(char_id)
                    .bind(type_)
                    .fetch_all(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
                }
            })
            .await?;

        Ok(scs)
    }

    /// Updates a status change's tick and values by char_id + type.
    pub async fn update(&self, char_id: u32, type_: u16, tick: i64, val1: i32, val2: i32, val3: i32, val4: i32) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|| {
                let p = self.pool.pool();
                async move {
                    query(
                        "UPDATE `sc_data` SET `tick` = ?, `val1` = ?, `val2` = ?, `val3` = ?, `val4` = ? WHERE `char_id` = ? AND `type` = ?",
                    )
                    .bind(tick)
                    .bind(val1)
                    .bind(val2)
                    .bind(val3)
                    .bind(val4)
                    .bind(char_id)
                    .bind(type_)
                    .execute(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
                }
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Deletes a status change by char_id + type.
    pub async fn delete(&self, char_id: u32, type_: u16) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|| {
                let p = self.pool.pool();
                async move {
                    query("DELETE FROM `sc_data` WHERE `char_id` = ? AND `type` = ?")
                        .bind(char_id)
                        .bind(type_)
                        .execute(p)
                        .await
                        .map_err(|e| DbError::Query(e.to_string()))
                }
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Deletes all status changes for a character.
    pub async fn delete_by_char(&self, char_id: u32) -> DbResult<u64> {
        let result = self
            .pool
            .query_with_retry(|| {
                let p = self.pool.pool();
                async move {
                    query("DELETE FROM `sc_data` WHERE `char_id` = ?")
                        .bind(char_id)
                        .execute(p)
                        .await
                        .map_err(|e| DbError::Query(e.to_string()))
                }
            })
            .await?;

        Ok(result.rows_affected())
    }

    /// Deletes status changes by type for a character.
    pub async fn delete_by_char_and_type(&self, char_id: u32, type_: u16) -> DbResult<u64> {
        let result = self
            .pool
            .query_with_retry(|| {
                let p = self.pool.pool();
                async move {
                    query(
                        "DELETE FROM `sc_data` WHERE `char_id` = ? AND `type` = ?",
                    )
                    .bind(char_id)
                    .bind(type_)
                    .execute(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
                }
            })
            .await?;

        Ok(result.rows_affected())
    }

    /// Deletes expired status changes (tick > 0 and tick < min_tick).
    pub async fn delete_expired(&self, min_tick: i64) -> DbResult<u64> {
        let result = self
            .pool
            .query_with_retry(|| {
                let p = self.pool.pool();
                async move {
                    query("DELETE FROM `sc_data` WHERE `tick` > 0 AND `tick` < ?")
                        .bind(min_tick)
                        .execute(p)
                        .await
                        .map_err(|e| DbError::Query(e.to_string()))
                }
            })
            .await?;

        Ok(result.rows_affected())
    }

    /// Counts status changes for a character.
    pub async fn count_by_char(&self, char_id: u32) -> DbResult<u64> {
        let row = self
            .pool
            .query_with_retry(|| {
                let p = self.pool.pool();
                async move {
                    query_as::<_, CountRow>("SELECT COUNT(*) as count FROM `sc_data` WHERE `char_id` = ?")
                        .bind(char_id)
                        .fetch_one(p)
                        .await
                        .map_err(|e| DbError::Query(e.to_string()))
                }
            })
            .await?;

        u64::try_from(row.count)
            .map_err(|e| DbError::Query(format!("Count conversion failed: {e}")))
    }

    /// Inserts or updates a status change (upsert by char_id + type).
    pub async fn upsert(&self, sc: &NewStatusChange) -> DbResult<u64> {
        let existing = self.find_by_char_and_type(sc.char_id, sc.r#type).await?;

        if let Some(existing_sc) = existing {
            self.update(
                existing_sc.char_id,
                existing_sc.r#type,
                sc.tick,
                sc.val1,
                sc.val2,
                sc.val3,
                sc.val4,
            )
            .await?;
            Ok(existing_sc.char_id as u64)
        } else {
            self.insert(sc).await
        }
    }
}
