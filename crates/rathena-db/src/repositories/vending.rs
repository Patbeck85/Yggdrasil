//! Vending repository for player vending shops.
//! Backed by the real rAthena schema: `vendings` and `vending_items` tables.

use crate::error::{DbError, DbResult};
use crate::pool::ResilientPool;
use sqlx::{query, query_as};

/// Vending shop entity matching the `vendings` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Vending {
    pub id: u32,
    pub account_id: u32,
    pub char_id: u32,
    pub sex: String,
    pub map: String,
    pub x: u16,
    pub y: u16,
    pub title: String,
    pub body_direction: String,
    pub head_direction: String,
    pub sit: String,
    pub autotrade: i8,
}

/// Update parameters for vending shop location.
#[derive(Debug, Clone)]
pub struct VendingLocationUpdate {
    pub id: u32,
    pub map: String,
    pub x: u16,
    pub y: u16,
    pub body_direction: String,
    pub head_direction: String,
    pub sit: String,
    pub autotrade: i8,
}

/// Vending item entity matching the `vending_items` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct VendingItem {
    pub vending_id: u32,
    pub index: u16,
    pub cartinventory_id: u32,
    pub amount: u16,
    pub price: u32,
}

/// New vending shop for insertion.
#[derive(Debug, Clone)]
pub struct NewVending {
    pub id: u32,
    pub account_id: u32,
    pub char_id: u32,
    pub sex: String,
    pub map: String,
    pub x: u16,
    pub y: u16,
    pub title: String,
    pub body_direction: String,
    pub head_direction: String,
    pub sit: String,
    pub autotrade: i8,
}

/// New vending item for insertion.
#[derive(Debug, Clone)]
pub struct NewVendingItem {
    pub vending_id: u32,
    pub index: u16,
    pub cartinventory_id: u32,
    pub amount: u16,
    pub price: u32,
}

/// Vending repository using ResilientPool.
#[derive(Debug, Clone)]
pub struct VendingRepository {
    pool: ResilientPool,
}

impl VendingRepository {
    /// Creates a new `VendingRepository`.
    pub fn new(pool: ResilientPool) -> Self {
        Self { pool }
    }

    /// Returns the inner pool reference.
    pub fn pool(&self) -> &ResilientPool {
        &self.pool
    }

    /// Inserts a new vending shop.
    pub async fn insert(&self, vending: &NewVending) -> DbResult<bool> {
        let result = query(
            r#"
            INSERT INTO `vendings` (`id`, `account_id`, `char_id`, `sex`, `map`, `x`, `y`, `title`, `body_direction`, `head_direction`, `sit`, `autotrade`)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(vending.id.cast_signed())
        .bind(vending.account_id.cast_signed())
        .bind(vending.char_id.cast_signed())
        .bind(&vending.sex)
        .bind(&vending.map)
        .bind(i64::from(vending.x))
        .bind(i64::from(vending.y))
        .bind(&vending.title)
        .bind(&vending.body_direction)
        .bind(&vending.head_direction)
        .bind(&vending.sit)
        .bind(vending.autotrade)
        .execute(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Inserts multiple vending items in a batch.
    pub async fn insert_items(&self, items: &[NewVendingItem]) -> DbResult<bool> {
        if items.is_empty() {
            return Ok(true);
        }

        let mut value_strings = Vec::with_capacity(items.len());
        for item in items {
            let item_str = format!(
                "({},{},{},{},{})",
                item.vending_id.cast_signed(),
                item.index.cast_signed(),
                item.cartinventory_id,
                item.amount.cast_signed(),
                item.price.cast_signed()
            );
            value_strings.push(item_str);
        }
        let values = value_strings.join(",");
        let query_str = format!(
            "INSERT INTO `vending_items` (`vending_id`, `index`, `cartinventory_id`, `amount`, `price`) VALUES {}",
            values
        );
        query(&query_str)
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(true)
    }

    /// Finds a vending shop by ID.
    pub async fn find_by_id(&self, id: u32) -> DbResult<Option<Vending>> {
        let vending = query_as::<_, Vending>(
            "SELECT `id`, `account_id`, `char_id`, `sex`, `map`, `x`, `y`, `title`, `body_direction`, `head_direction`, `sit`, `autotrade` FROM `vendings` WHERE `id` = ?",
        )
        .bind(id.cast_signed())
        .fetch_optional(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(vending)
    }

    /// Finds a vending shop by character ID.
    pub async fn find_by_char_id(&self, char_id: u32) -> DbResult<Option<Vending>> {
        let vending = query_as::<_, Vending>(
            "SELECT `id`, `account_id`, `char_id`, `sex`, `map`, `x`, `y`, `title`, `body_direction`, `head_direction`, `sit`, `autotrade` FROM `vendings` WHERE `char_id` = ?",
        )
        .bind(char_id.cast_signed())
        .fetch_optional(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(vending)
    }

    /// Gets all vending items for a vending shop.
    pub async fn get_items(&self, vending_id: u32) -> DbResult<Vec<VendingItem>> {
        let items = query_as::<_, VendingItem>(
            "SELECT `vending_id`, `index`, `cartinventory_id`, `amount`, `price` FROM `vending_items` WHERE `vending_id` = ? ORDER BY `index` ASC",
        )
        .bind(vending_id.cast_signed())
        .fetch_all(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(items)
    }

    /// Updates vending item amount.
    pub async fn update_item_amount(&self, vending_id: u32, cartinventory_id: u32, amount: u16) -> DbResult<bool> {
        let result = query("UPDATE `vending_items` SET `amount` = ? WHERE `vending_id` = ? AND `cartinventory_id` = ?")
            .bind(i64::from(amount))
            .bind(vending_id.cast_signed())
            .bind(cartinventory_id)
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Deletes a vending item.
    pub async fn delete_item(&self, vending_id: u32, cartinventory_id: u32) -> DbResult<bool> {
        let result = query("DELETE FROM `vending_items` WHERE `vending_id` = ? AND `cartinventory_id` = ?")
            .bind(vending_id.cast_signed())
            .bind(cartinventory_id)
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Deletes a vending shop and all its items.
    pub async fn delete(&self, id: u32) -> DbResult<bool> {
        // Delete items first (FK constraint)
        let _ = query("DELETE FROM `vending_items` WHERE `vending_id` = ?")
            .bind(id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        // Delete shop
        let result = query("DELETE FROM `vendings` WHERE `id` = ?")
            .bind(id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates vending shop location and status.
    pub async fn update_location(&self, update: VendingLocationUpdate) -> DbResult<bool> {
        let result = query(
            "UPDATE `vendings` SET `map` = ?, `x` = ?, `y` = ?, `body_direction` = ?, `head_direction` = ?, `sit` = ?, `autotrade` = ? WHERE `id` = ?",
        )
        .bind(&update.map)
        .bind(i64::from(update.x))
        .bind(i64::from(update.y))
        .bind(&update.body_direction)
        .bind(&update.head_direction)
        .bind(&update.sit)
        .bind(update.autotrade)
        .bind(update.id.cast_signed())
        .execute(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Loads all autotrade vendings on server boot.
    pub async fn load_autotrade_vendings(&self) -> DbResult<Vec<Vending>> {
        let vendings = query_as::<_, Vending>(
            r#"
            SELECT v.`id`, v.`account_id`, v.`char_id`, v.`sex`, v.`map`, v.`x`, v.`y`, v.`title`,
                   v.`body_direction`, v.`head_direction`, v.`sit`, v.`autotrade`
            FROM `vendings` v
            WHERE v.`autotrade` = 1
              AND (SELECT COUNT(*) FROM `vending_items` vi WHERE vi.`vending_id` = v.`id`) > 0
            ORDER BY v.`id` ASC
            "#,
        )
        .fetch_all(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(vendings)
    }

    /// Clears all vendings and vending_items tables (used on autotrade reload).
    pub async fn clear_all(&self) -> DbResult<()> {
        let _ = query("DELETE FROM `vending_items`")
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        let _ = query("DELETE FROM `vendings`")
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(())
    }
}
