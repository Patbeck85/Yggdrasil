//! Storage repository for account storage items.

use crate::error::{DbError, DbResult};
use crate::pool::ResilientPool;
use sqlx::{query, query_as};

/// Storage item entity matching the `storage` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct StorageItem {
    pub id: u64,
    pub account_id: u32,
    pub nameid: u32,
    pub amount: i32,
    pub identify: u8,
    pub refine: u8,
    pub attribute: u8,
    pub card0: i16,
    pub card1: i16,
    pub card2: i16,
    pub card3: i16,
    pub expire_time: u64,
    pub bound: u8,
    pub unique_id: u64,
    pub enchantgrade: u8,
}

/// New storage item for insertion.
#[derive(Debug, Clone)]
pub struct NewStorageItem {
    pub account_id: u32,
    pub nameid: u32,
    pub amount: i32,
    pub identify: u8,
    pub refine: u8,
    pub attribute: u8,
    pub card0: i16,
    pub card1: i16,
    pub card2: i16,
    pub card3: i16,
    pub expire_time: u64,
    pub bound: u8,
    pub unique_id: u64,
    pub enchantgrade: u8,
}

/// Storage repository using ResilientPool.
#[derive(Debug, Clone)]
pub struct StorageRepository {
    pool: ResilientPool,
}

impl StorageRepository {
    /// Creates a new `StorageRepository`.
    pub fn new(pool: ResilientPool) -> Self {
        Self { pool }
    }

    /// Returns the inner pool reference.
    pub fn pool(&self) -> &ResilientPool {
        &self.pool
    }

    /// Inserts a new storage item.
    pub async fn insert(&self, item: &NewStorageItem) -> DbResult<u64> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    r#"
                INSERT INTO `storage` (
                    `account_id`, `nameid`, `amount`, `identify`, `refine`,
                    `attribute`, `card0`, `card1`, `card2`, `card3`,
                    `expire_time`, `bound`, `unique_id`, `enchantgrade`
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                "#,
                    item.account_id as i64,
                    item.nameid as i64,
                    item.amount as i64,
                    item.identify as i64,
                    item.refine as i64,
                    item.attribute as i64,
                    item.card0 as i64,
                    item.card1 as i64,
                    item.card2 as i64,
                    item.card3 as i64,
                    item.expire_time as i64,
                    item.bound as i64,
                    item.unique_id as i64,
                    item.enchantgrade as i64,
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.last_insert_id())
    }

    /// Finds a storage item by ID.
    pub async fn find_by_id(&self, id: u64) -> DbResult<Option<StorageItem>> {
        let item = self
            .pool
            .query_with_retry(|p| async move {
                query_as!(
                    StorageItem,
                    r#"
                SELECT `id`, `account_id`, `nameid`, `amount`, `identify`, `refine`,
                       `attribute`, `card0`, `card1`, `card2`, `card3`,
                       `expire_time`, `bound`, `unique_id`, `enchantgrade`
                FROM `storage`
                WHERE `id` = ?
                "#,
                    id as i64
                )
                .fetch_optional(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(item)
    }

    /// Finds all storage items for an account.
    pub async fn find_by_account(&self, account_id: u32) -> DbResult<Vec<StorageItem>> {
        let items = self
            .pool
            .query_with_retry(|p| async move {
                query_as!(
                    StorageItem,
                    r#"
                SELECT `id`, `account_id`, `nameid`, `amount`, `identify`, `refine`,
                       `attribute`, `card0`, `card1`, `card2`, `card3`,
                       `expire_time`, `bound`, `unique_id`, `enchantgrade`
                FROM `storage`
                WHERE `account_id` = ?
                ORDER BY `id` ASC
                "#,
                    account_id as i64
                )
                .fetch_all(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(items)
    }

    /// Finds storage items by nameid for an account.
    pub async fn find_by_account_and_nameid(&self, account_id: u32, nameid: u32) -> DbResult<Vec<StorageItem>> {
        let items = self
            .pool
            .query_with_retry(|p| async move {
                query_as!(
                    StorageItem,
                    r#"
                SELECT `id`, `account_id`, `nameid`, `amount`, `identify`, `refine`,
                       `attribute`, `card0`, `card1`, `card2`, `card3`,
                       `expire_time`, `bound`, `unique_id`, `enchantgrade`
                FROM `storage`
                WHERE `account_id` = ? AND `nameid` = ?
                ORDER BY `id` ASC
                "#,
                    account_id as i64,
                    nameid as i64
                )
                .fetch_all(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(items)
    }

    /// Updates item amount.
    pub async fn update_amount(&self, id: u64, amount: i32) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "UPDATE `storage` SET `amount` = ? WHERE `id` = ?",
                    amount as i64,
                    id as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates item refine level.
    pub async fn update_refine(&self, id: u64, refine: u8) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "UPDATE `storage` SET `refine` = ? WHERE `id` = ?",
                    refine as i64,
                    id as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates item cards.
    pub async fn update_cards(&self, id: u64, card0: i16, card1: i16, card2: i16, card3: i16) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "UPDATE `storage` SET `card0` = ?, `card1` = ?, `card2` = ?, `card3` = ? WHERE `id` = ?",
                    card0 as i64,
                    card1 as i64,
                    card2 as i64,
                    card3 as i64,
                    id as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates item expire time.
    pub async fn update_expire_time(&self, id: u64, expire_time: u64) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "UPDATE `storage` SET `expire_time` = ? WHERE `id` = ?",
                    expire_time as i64,
                    id as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates item bound status.
    pub async fn update_bound(&self, id: u64, bound: u8) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "UPDATE `storage` SET `bound` = ? WHERE `id` = ?",
                    bound as i64,
                    id as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates item enchant grade.
    pub async fn update_enchantgrade(&self, id: u64, enchantgrade: u8) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "UPDATE `storage` SET `enchantgrade` = ? WHERE `id` = ?",
                    enchantgrade as i64,
                    id as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Deletes a storage item.
    pub async fn delete(&self, id: u64) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!("DELETE FROM `storage` WHERE `id` = ?", id as i64)
                    .execute(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Deletes all storage items for an account.
    pub async fn delete_by_account(&self, account_id: u32) -> DbResult<u64> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!("DELETE FROM `storage` WHERE `account_id` = ?", account_id as i64)
                    .execute(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected())
    }

    /// Counts storage items for an account.
    pub async fn count_by_account(&self, account_id: u32) -> DbResult<u64> {
        let row = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "SELECT COUNT(*) as count FROM `storage` WHERE `account_id` = ?",
                    account_id as i64
                )
                .fetch_one(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        let count = row.get::<i64, _>("count");
        Ok(count as u64)
    }
}
