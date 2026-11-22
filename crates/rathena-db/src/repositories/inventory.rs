//! Inventory repository for character items.

use crate::error::{DbError, DbResult};
use crate::pool::ResilientPool;
use sqlx::{query, query_as, Row};

/// Inventory item entity matching the `inventory` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct InventoryItem {
    pub id: u64,
    pub char_id: u64,
    pub nameid: u32,
    pub amount: u32,
    pub equip: u8,
    pub identify: i16,
    pub refine: u8,
    pub attribute: u8,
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
    pub expire_time: u64,
    pub bound: u8,
    pub unique_id: u64,
    pub favorite: u8,
    pub equip_switch: u32,
    pub enchantgrade: u8,
}

/// New inventory item for insertion.
#[derive(Debug, Clone)]
pub struct NewInventoryItem {
    pub char_id: u64,
    pub nameid: u32,
    pub amount: u32,
    pub equip: u8,
    pub identify: i16,
    pub refine: u8,
    pub attribute: u8,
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
    pub expire_time: u64,
    pub bound: u8,
    pub unique_id: u64,
    pub favorite: u8,
    pub equip_switch: u32,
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
        let result = query(
            r#"
            INSERT INTO `inventory` (
                `char_id`, `nameid`, `amount`, `equip`, `identify`, `refine`,
                `attribute`, `card0`, `card1`, `card2`, `card3`,
                `option_id0`, `option_val0`, `option_parm0`,
                `option_id1`, `option_val1`, `option_parm1`,
                `option_id2`, `option_val2`, `option_parm2`,
                `option_id3`, `option_val3`, `option_parm3`,
                `option_id4`, `option_val4`, `option_parm4`,
                `expire_time`, `bound`, `unique_id`, `favorite`, `equip_switch`, `enchantgrade`
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(item.char_id.cast_signed())
        .bind(item.nameid.cast_signed())
        .bind(item.amount.cast_signed())
        .bind(item.equip as i64)
        .bind(item.identify as i64)
        .bind(item.refine as i64)
        .bind(item.attribute as i64)
        .bind(item.card0 as i64)
        .bind(item.card1 as i64)
        .bind(item.card2 as i64)
        .bind(item.card3 as i64)
        .bind(item.option_id0 as i64)
        .bind(item.option_val0 as i64)
        .bind(item.option_parm0 as i64)
        .bind(item.option_id1 as i64)
        .bind(item.option_val1 as i64)
        .bind(item.option_parm1 as i64)
        .bind(item.option_id2 as i64)
        .bind(item.option_val2 as i64)
        .bind(item.option_parm2 as i64)
        .bind(item.option_id3 as i64)
        .bind(item.option_val3 as i64)
        .bind(item.option_parm3 as i64)
        .bind(item.option_id4 as i64)
        .bind(item.option_val4 as i64)
        .bind(item.option_parm4 as i64)
        .bind(item.expire_time.cast_signed())
        .bind(item.bound as i64)
        .bind(item.unique_id.cast_signed())
        .bind(item.favorite as i64)
        .bind(item.equip_switch as i64)
        .bind(item.enchantgrade as i64)
        .execute(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.last_insert_id())
    }

    /// Finds an inventory item by ID.
    pub async fn find_by_id(&self, id: u64) -> DbResult<Option<InventoryItem>> {
        let item = query_as::<_, InventoryItem>(
            r#"
            SELECT `id`, `char_id`, `nameid`, `amount`, `equip`, `identify`, `refine`,
                   `attribute`, `card0`, `card1`, `card2`, `card3`,
                   `option_id0`, `option_val0`, `option_parm0`,
                   `option_id1`, `option_val1`, `option_parm1`,
                   `option_id2`, `option_val2`, `option_parm2`,
                   `option_id3`, `option_val3`, `option_parm3`,
                   `option_id4`, `option_val4`, `option_parm4`,
                   `expire_time`, `bound`, `unique_id`, `favorite`, `equip_switch`, `enchantgrade`
            FROM `inventory`
            WHERE `id` = ?
            "#,
        )
        .bind(id.cast_signed())
        .fetch_optional(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(item)
    }

    /// Finds all inventory items for a character.
    pub async fn find_by_char(&self, char_id: u64) -> DbResult<Vec<InventoryItem>> {
        let items = query_as::<_, InventoryItem>(
            r#"
            SELECT `id`, `char_id`, `nameid`, `amount`, `equip`, `identify`, `refine`,
                   `attribute`, `card0`, `card1`, `card2`, `card3`,
                   `option_id0`, `option_val0`, `option_parm0`,
                   `option_id1`, `option_val1`, `option_parm1`,
                   `option_id2`, `option_val2`, `option_parm2`,
                   `option_id3`, `option_val3`, `option_parm3`,
                   `option_id4`, `option_val4`, `option_parm4`,
                   `expire_time`, `bound`, `unique_id`, `favorite`, `equip_switch`, `enchantgrade`
            FROM `inventory`
            WHERE `char_id` = ?
            ORDER BY `id` ASC
            "#,
        )
        .bind(char_id.cast_signed())
        .fetch_all(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(items)
    }

    /// Finds inventory items by nameid for a character.
    pub async fn find_by_char_and_nameid(&self, char_id: u64, nameid: u32) -> DbResult<Vec<InventoryItem>> {
        let items = query_as::<_, InventoryItem>(
            r#"
            SELECT `id`, `char_id`, `nameid`, `amount`, `equip`, `identify`, `refine`,
                   `attribute`, `card0`, `card1`, `card2`, `card3`,
                   `option_id0`, `option_val0`, `option_parm0`,
                   `option_id1`, `option_val1`, `option_parm1`,
                   `option_id2`, `option_val2`, `option_parm2`,
                   `option_id3`, `option_val3`, `option_parm3`,
                   `option_id4`, `option_val4`, `option_parm4`,
                   `expire_time`, `bound`, `unique_id`, `favorite`, `equip_switch`, `enchantgrade`
            FROM `inventory`
            WHERE `char_id` = ? AND `nameid` = ?
            ORDER BY `id` ASC
            "#,
        )
        .bind(char_id.cast_signed())
        .bind(nameid.cast_signed())
        .fetch_all(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(items)
    }

    /// Updates item amount.
    pub async fn update_amount(&self, id: u64, amount: u32) -> DbResult<bool> {
        let result = query("UPDATE `inventory` SET `amount` = ? WHERE `id` = ?")
            .bind(amount.cast_signed())
            .bind(id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates item equip status.
    pub async fn update_equip(&self, id: u64, equip: u8) -> DbResult<bool> {
        let result = query("UPDATE `inventory` SET `equip` = ? WHERE `id` = ?")
            .bind(equip as i64)
            .bind(id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates item refine level.
    pub async fn update_refine(&self, id: u64, refine: u8) -> DbResult<bool> {
        let result = query("UPDATE `inventory` SET `refine` = ? WHERE `id` = ?")
            .bind(refine as i64)
            .bind(id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates item cards.
    pub async fn update_cards(&self, id: u64, card0: i16, card1: i16, card2: i16, card3: i16) -> DbResult<bool> {
        let result = query("UPDATE `inventory` SET `card0` = ?, `card1` = ?, `card2` = ?, `card3` = ? WHERE `id` = ?")
            .bind(card0 as i64)
            .bind(card1 as i64)
            .bind(card2 as i64)
            .bind(card3 as i64)
            .bind(id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates item expire time.
    pub async fn update_expire_time(&self, id: u64, expire_time: u64) -> DbResult<bool> {
        let result = query("UPDATE `inventory` SET `expire_time` = ? WHERE `id` = ?")
            .bind(expire_time.cast_signed())
            .bind(id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates item bound status.
    pub async fn update_bound(&self, id: u64, bound: u8) -> DbResult<bool> {
        let result = query("UPDATE `inventory` SET `bound` = ? WHERE `id` = ?")
            .bind(bound as i64)
            .bind(id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates item favorite status.
    pub async fn update_favorite(&self, id: u64, favorite: u8) -> DbResult<bool> {
        let result = query("UPDATE `inventory` SET `favorite` = ? WHERE `id` = ?")
            .bind(favorite as i64)
            .bind(id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates item enchant grade.
    pub async fn update_enchantgrade(&self, id: u64, enchantgrade: u8) -> DbResult<bool> {
        let result = query("UPDATE `inventory` SET `enchantgrade` = ? WHERE `id` = ?")
            .bind(enchantgrade as i64)
            .bind(id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Deletes an inventory item.
    pub async fn delete(&self, id: u64) -> DbResult<bool> {
        let result = query("DELETE FROM `inventory` WHERE `id` = ?")
            .bind(id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Deletes all inventory items for a character.
    pub async fn delete_by_char(&self, char_id: u64) -> DbResult<u64> {
        let result = query("DELETE FROM `inventory` WHERE `char_id` = ?")
            .bind(char_id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected())
    }

    /// Counts inventory items for a character.
    pub async fn count_by_char(&self, char_id: u64) -> DbResult<u64> {
        let row = query("SELECT COUNT(*) as count FROM `inventory` WHERE `char_id` = ?")
            .bind(char_id.cast_signed())
            .fetch_one(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        let count: i64 = row.get::<i64, _>("count");
        u64::try_from(count).map_err(|e| DbError::Query(format!("inventory count overflow: {e}")))
    }
}
