//! Memo repository for character memo (save points via @memo or skills).
//! Backed by the real rAthena schema: `memo` table.

use crate::error::{DbError, DbResult};
use crate::pool::ResilientPool;
use sqlx::{query, query_as};

/// Memo entity matching the `memo` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Memo {
    pub memo_id: u32,
    pub char_id: u32,
    pub map: String,
    pub x: u16,
    pub y: u16,
}

/// New memo for insertion.
#[derive(Debug, Clone)]
pub struct NewMemo {
    pub char_id: u32,
    pub map: String,
    pub x: u16,
    pub y: u16,
}

/// Memo repository using ResilientPool.
#[derive(Debug, Clone)]
pub struct MemoRepository {
    pool: ResilientPool,
}

impl MemoRepository {
    /// Creates a new `MemoRepository`.
    pub fn new(pool: ResilientPool) -> Self {
        Self { pool }
    }

    /// Returns the inner pool reference.
    pub fn pool(&self) -> &ResilientPool {
        &self.pool
    }

    /// Inserts a new memo.
    pub async fn insert(&self, memo: &NewMemo) -> DbResult<u32> {
        let result = query("INSERT INTO `memo` (`char_id`, `map`, `x`, `y`) VALUES (?, ?, ?, ?)")
            .bind(memo.char_id.cast_signed())
            .bind(&memo.map)
            .bind(i64::from(memo.x))
            .bind(i64::from(memo.y))
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        let id =
            u32::try_from(result.last_insert_id()).map_err(|e| DbError::Query(format!("memo_id overflow: {e}")))?;
        Ok(id)
    }

    /// Gets all memos for a character.
    pub async fn find_by_char(&self, char_id: u32) -> DbResult<Vec<Memo>> {
        let memos = query_as::<_, Memo>(
            "SELECT `memo_id`, `char_id`, `map`, `x`, `y` FROM `memo` WHERE `char_id` = ? ORDER BY `memo_id` ASC",
        )
        .bind(char_id.cast_signed())
        .fetch_all(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(memos)
    }

    /// Deletes a specific memo.
    pub async fn delete(&self, memo_id: u32) -> DbResult<bool> {
        let result = query("DELETE FROM `memo` WHERE `memo_id` = ?")
            .bind(memo_id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Deletes all memos for a character.
    pub async fn delete_by_char(&self, char_id: u32) -> DbResult<u64> {
        let result = query("DELETE FROM `memo` WHERE `char_id` = ?")
            .bind(char_id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected())
    }
}
