//! Inventory repository for character items.

use crate::error::{DbError, DbResult};
use crate::pool::ResilientPool;
use sqlx::{query, query_as};

/// Inventory item entity matching the `inventory` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct InventoryItem {
    pub id: u64,
    pub char_id: u64,
    pub nameid: u32,
    pub amount: i32,
    pub equip: u8,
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
    pub favorite: u8,
    pub enchantgrade: u8,
}

/// New inventory item for insertion.
#[derive(Debug, Clone)]
pub struct NewInventoryItem {
    pub char_id: u64,
    pub nameid: u32,
    pub amount: i32,
    pub equip: u8,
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
    pub favorite: u8,
    pub enchantgrade: u8,
}

/// Inventory repository using ResilientPool.
#[derive(Debug, Clone)]
pub struct InventoryRepository {
    pool: ResilientPool,
}

impl InventoryRepository {
    /// Creates a new `InventoryRepository`.
    pub fn new(pool: ResilientPool) -> Self {
        Self { pool }
    }

    /// Returns the inner pool reference.
    pub fn pool(&self) -> &ResilientPool {
        &self.pool
    }

    /// Inserts a new inventory item.
    pub async fn insert(&self, item: &NewInventoryItem) -> DbResult<u64> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    r#"
                INSERT INTO `inventory` (
                    `char_id`, `nameid`, `amount`, `equip`, `identify`, `refine`,
                    `attribute`, `card0`, `card1`, `card2`, `card3`,
                    `expire_time`, `bound`, `unique_id`, `favorite`, `enchantgrade`
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                "#,
                    item.char_id as i64,
                    item.nameid as i64,
                    item.amount as i64,
                    item.equip as i64,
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
                    item.favorite as i64,
                    item.enchantgrade as i64,
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.last_insert_id())
    }

    /// Finds an inventory item by ID.
    pub async fn find_by_id(&self, id: u64) -> DbResult<Option<InventoryItem>> {
        let item = self
            .pool
            .query_with_retry(|p| async move {
                query_as!(
                    InventoryItem,
                    r#"
                SELECT `id`, `char_id`, `nameid`, `amount`, `equip`, `identify`, `refine`,
                       `attribute`, `card0`, `card1`, `card2`, `card3`,
                       `expire_time`, `bound`, `unique_id`, `favorite`, `enchantgrade`
                FROM `inventory`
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

    /// Finds all inventory items for a character.
    pub async fn find_by_char(&self, char_id: u64) -> DbResult<Vec<InventoryItem>> {
        let items = self
            .pool
            .query_with_retry(|p| async move {
                query_as!(
                    InventoryItem,
                    r#"
                SELECT `id`, `char_id`, `nameid`, `amount`, `equip`, `identify`, `refine`,
                       `attribute`, `card0`, `card1`, `card2`, `card3`,
                       `expire_time`, `bound`, `unique_id`, `favorite`, `enchantgrade`
                FROM `inventory`
                WHERE `char_id` = ?
                ORDER BY `id` ASC
                "#,
                    char_id as i64
                )
                .fetch_all(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(items)
    }

    /// Finds inventory items by nameid for a character.
    pub async fn find_by_char_and_nameid(&self, char_id: u64, nameid: u32) -> DbResult<Vec<InventoryItem>> {
        let items = self
            .pool
            .query_with_retry(|p| async move {
                query_as!(
                    InventoryItem,
                    r#"
                SELECT `id`, `char_id`, `nameid`, `amount`, `equip`, `identify`, `refine`,
                       `attribute`, `card0`, `card1`, `card2`, `card3`,
                       `expire_time`, `bound`, `unique_id`, `favorite`, `enchantgrade`
                FROM `inventory`
                WHERE `char_id` = ? AND `nameid` = ?
                ORDER BY `id` ASC
                "#,
                    char_id as i64,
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
                    "UPDATE `inventory` SET `amount` = ? WHERE `id` = ?",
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

    /// Updates item equip status.
    pub async fn update_equip(&self, id: u64, equip: u8) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "UPDATE `inventory` SET `equip` = ? WHERE `id` = ?",
                    equip as i64,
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
                    "UPDATE `inventory` SET `refine` = ? WHERE `id` = ?",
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
                    "UPDATE `inventory` SET `card0` = ?, `card1` = ?, `card2` = ?, `card3` = ? WHERE `id` = ?",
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
                    "UPDATE `inventory` SET `expire_time` = ? WHERE `id` = ?",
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
                    "UPDATE `inventory` SET `bound` = ? WHERE `id` = ?",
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

    /// Updates item favorite status.
    pub async fn update_favorite(&self, id: u64, favorite: u8) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "UPDATE `inventory` SET `favorite` = ? WHERE `id` = ?",
                    favorite as i64,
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
                    "UPDATE `inventory` SET `enchantgrade` = ? WHERE `id` = ?",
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

    /// Deletes an inventory item.
    pub async fn delete(&self, id: u64) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!("DELETE FROM `inventory` WHERE `id` = ?", id as i64)
                    .execute(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Deletes all inventory items for a character.
    pub async fn delete_by_char(&self, char_id: u64) -> DbResult<u64> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!("DELETE FROM `inventory` WHERE `char_id` = ?", char_id as i64)
                    .execute(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected())
    }

    /// Counts inventory items for a character.
    pub async fn count_by_char(&self, char_id: u64) -> DbResult<u64> {
        let row = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "SELECT COUNT(*) as count FROM `inventory` WHERE `char_id` = ?",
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
}
