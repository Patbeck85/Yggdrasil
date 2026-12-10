//! Cart repository for character cart inventory.
//! Backed by the real rAthena schema: `cart_inventory` table.

use crate::error::{DbError, DbResult};
use crate::pool::ResilientPool;
use sqlx::{query, query_as, Row};

/// Cart inventory item entity matching the `cart_inventory` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct CartItem {
    pub id: u32,
    pub char_id: u32,
    pub nameid: u32,
    pub amount: u32,
    pub equip: u32,
    pub identify: i16,
    pub refine: u8,
    pub attribute: i8,
    pub card0: u32,
    pub card1: u32,
    pub card2: u32,
    pub card3: u32,
    pub option_id0: i16,
    pub option_val0: i16,
    pub option_parm0: i8,
    pub option_id1: i16,
    pub option_val1: i16,
    pub option_parm1: i8,
    pub option_id2: i16,
    pub option_val2: i16,
    pub option_parm2: i8,
    pub option_id3: i16,
    pub option_val3: i16,
    pub option_parm3: i8,
    pub option_id4: i16,
    pub option_val4: i16,
    pub option_parm4: i8,
    pub expire_time: u32,
    pub bound: u8,
    pub unique_id: u64,
    pub enchantgrade: u8,
}

/// New cart item for insertion.
#[derive(Debug, Clone)]
pub struct NewCartItem {
    pub char_id: u32,
    pub nameid: u32,
    pub amount: u32,
    pub equip: u32,
    pub identify: i16,
    pub refine: u8,
    pub attribute: i8,
    pub card0: u32,
    pub card1: u32,
    pub card2: u32,
    pub card3: u32,
    pub option_id0: i16,
    pub option_val0: i16,
    pub option_parm0: i8,
    pub option_id1: i16,
    pub option_val1: i16,
    pub option_parm1: i8,
    pub option_id2: i16,
    pub option_val2: i16,
    pub option_parm2: i8,
    pub option_id3: i16,
    pub option_val3: i16,
    pub option_parm3: i8,
    pub option_id4: i16,
    pub option_val4: i16,
    pub option_parm4: i8,
    pub expire_time: u32,
    pub bound: u8,
    pub unique_id: u64,
    pub enchantgrade: u8,
}

/// Cart repository using ResilientPool.
#[derive(Debug, Clone)]
pub struct CartRepository {
    pool: ResilientPool,
}

impl CartRepository {
    /// Creates a new `CartRepository`.
    pub fn new(pool: ResilientPool) -> Self {
        Self { pool }
    }

    /// Returns the inner pool reference.
    pub fn pool(&self) -> &ResilientPool {
        &self.pool
    }

    /// Inserts a new cart item.
    pub async fn insert(&self, item: &NewCartItem) -> DbResult<u64> {
        let result = query(
            r#"
            INSERT INTO `cart_inventory` (
                `char_id`, `nameid`, `amount`, `equip`, `identify`, `refine`,
                `attribute`, `card0`, `card1`, `card2`, `card3`,
                `option_id0`, `option_val0`, `option_parm0`,
                `option_id1`, `option_val1`, `option_parm1`,
                `option_id2`, `option_val2`, `option_parm2`,
                `option_id3`, `option_val3`, `option_parm3`,
                `option_id4`, `option_val4`, `option_parm4`,
                `expire_time`, `bound`, `unique_id`, `enchantgrade`
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(item.char_id)
        .bind(item.nameid)
        .bind(item.amount)
        .bind(item.equip)
        .bind(item.identify)
        .bind(item.refine)
        .bind(item.attribute)
        .bind(item.card0)
        .bind(item.card1)
        .bind(item.card2)
        .bind(item.card3)
        .bind(item.option_id0)
        .bind(item.option_val0)
        .bind(item.option_parm0)
        .bind(item.option_id1)
        .bind(item.option_val1)
        .bind(item.option_parm1)
        .bind(item.option_id2)
        .bind(item.option_val2)
        .bind(item.option_parm2)
        .bind(item.option_id3)
        .bind(item.option_val3)
        .bind(item.option_parm3)
        .bind(item.option_id4)
        .bind(item.option_val4)
        .bind(item.option_parm4)
        .bind(item.expire_time)
        .bind(item.bound)
        .bind(item.unique_id)
        .bind(item.enchantgrade)
        .execute(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.last_insert_id())
    }

    /// Finds a cart item by ID.
    pub async fn find_by_id(&self, id: u32) -> DbResult<Option<CartItem>> {
        let item = query_as::<_, CartItem>(
            "SELECT `id`, `char_id`, `nameid`, `amount`, `equip`, `identify`, `refine`, `attribute`, `card0`, `card1`, `card2`, `card3`, `option_id0`, `option_val0`, `option_parm0`, `option_id1`, `option_val1`, `option_parm1`, `option_id2`, `option_val2`, `option_parm2`, `option_id3`, `option_val3`, `option_parm3`, `option_id4`, `option_val4`, `option_parm4`, `expire_time`, `bound`, `unique_id`, `enchantgrade` FROM `cart_inventory` WHERE `id` = ?",
        )
        .bind(id)
        .fetch_optional(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(item)
    }

    /// Finds all cart items for a character.
    pub async fn find_by_char(&self, char_id: u32) -> DbResult<Vec<CartItem>> {
        let items = query_as::<_, CartItem>(
            "SELECT `id`, `char_id`, `nameid`, `amount`, `equip`, `identify`, `refine`, `attribute`, `card0`, `card1`, `card2`, `card3`, `option_id0`, `option_val0`, `option_parm0`, `option_id1`, `option_val1`, `option_parm1`, `option_id2`, `option_val2`, `option_parm2`, `option_id3`, `option_val3`, `option_parm3`, `option_id4`, `option_val4`, `option_parm4`, `expire_time`, `bound`, `unique_id`, `enchantgrade` FROM `cart_inventory` WHERE `char_id` = ? ORDER BY `id` ASC",
        )
        .bind(char_id)
        .fetch_all(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(items)
    }

    /// Updates item amount.
    pub async fn update_amount(&self, id: u32, amount: u32) -> DbResult<bool> {
        let result = query("UPDATE `cart_inventory` SET `amount` = ? WHERE `id` = ?")
            .bind(amount)
            .bind(id)
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates item equip flag.
    pub async fn update_equip(&self, id: u32, equip: u32) -> DbResult<bool> {
        let result = query("UPDATE `cart_inventory` SET `equip` = ? WHERE `id` = ?")
            .bind(equip)
            .bind(id)
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Deletes a cart item.
    pub async fn delete(&self, id: u32) -> DbResult<bool> {
        let result = query("DELETE FROM `cart_inventory` WHERE `id` = ?")
            .bind(id)
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Deletes all cart items for a character.
    pub async fn delete_by_char(&self, char_id: u32) -> DbResult<u64> {
        let result = query("DELETE FROM `cart_inventory` WHERE `char_id` = ?")
            .bind(char_id)
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected())
    }

    /// Counts cart items for a character.
    pub async fn count_by_char(&self, char_id: u32) -> DbResult<u64> {
        let row = query("SELECT COUNT(*) as count FROM `cart_inventory` WHERE `char_id` = ?")
            .bind(char_id.cast_signed())
            .fetch_one(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        let count: i64 = row.get("count");
        Ok(u64::try_from(count).unwrap_or(0))
    }
}
