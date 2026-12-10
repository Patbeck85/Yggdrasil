//! BuyingStore repository for player buying stores (want-to-buy shops).
//! Backed by the real rAthena schema: `buyingstores` and `buyingstore_items` tables.

use crate::error::{DbError, DbResult};
use crate::pool::ResilientPool;
use sqlx::{query, query_as};

/// Buying store entity matching the `buyingstores` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct BuyingStore {
    pub id: u32,
    pub account_id: u32,
    pub char_id: u32,
    pub sex: String,
    pub map: String,
    pub x: u16,
    pub y: u16,
    pub title: String,
    pub limit: u32,
    pub body_direction: String,
    pub head_direction: String,
    pub sit: String,
    pub autotrade: i8,
}

/// Update parameters for buying store location.
#[derive(Debug, Clone)]
pub struct BuyingStoreLocationUpdate {
    pub id: u32,
    pub map: String,
    pub x: u16,
    pub y: u16,
    pub body_direction: String,
    pub head_direction: String,
    pub sit: String,
    pub autotrade: i8,
}

/// Buying store item entity matching the `buyingstore_items` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct BuyingStoreItem {
    pub buyingstore_id: u32,
    pub index: u16,
    pub item_id: u32,
    pub amount: u16,
    pub price: u32,
}

/// New buying store for insertion.
#[derive(Debug, Clone)]
pub struct NewBuyingStore {
    pub id: u32,
    pub account_id: u32,
    pub char_id: u32,
    pub sex: String,
    pub map: String,
    pub x: u16,
    pub y: u16,
    pub title: String,
    pub limit: u32,
    pub body_direction: String,
    pub head_direction: String,
    pub sit: String,
    pub autotrade: i8,
}

/// New buying store item for insertion.
#[derive(Debug, Clone)]
pub struct NewBuyingStoreItem {
    pub buyingstore_id: u32,
    pub index: u16,
    pub item_id: u32,
    pub amount: u16,
    pub price: u32,
}

/// BuyingStore repository using ResilientPool.
#[derive(Debug, Clone)]
pub struct BuyingStoreRepository {
    pool: ResilientPool,
}

impl BuyingStoreRepository {
    /// Creates a new `BuyingStoreRepository`.
    pub fn new(pool: ResilientPool) -> Self {
        Self { pool }
    }

    /// Returns the inner pool reference.
    pub fn pool(&self) -> &ResilientPool {
        &self.pool
    }

    /// Inserts a new buying store.
    pub async fn insert(&self, store: &NewBuyingStore) -> DbResult<bool> {
        let result = query(
            r#"
            INSERT INTO `buyingstores` (`id`, `account_id`, `char_id`, `sex`, `map`, `x`, `y`, `title`, `limit`, `autotrade`, `body_direction`, `head_direction`, `sit`)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(store.id.cast_signed())
        .bind(store.account_id.cast_signed())
        .bind(store.char_id.cast_signed())
        .bind(&store.sex)
        .bind(&store.map)
        .bind(i64::from(store.x))
        .bind(i64::from(store.y))
        .bind(&store.title)
        .bind(store.limit.cast_signed())
        .bind(store.autotrade)
        .bind(&store.body_direction)
        .bind(&store.head_direction)
        .bind(&store.sit)
        .execute(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Inserts multiple buying store items in a batch.
    pub async fn insert_items(&self, items: &[NewBuyingStoreItem]) -> DbResult<bool> {
        if items.is_empty() {
            return Ok(true);
        }

        let mut value_strings = Vec::with_capacity(items.len());
        for item in items {
            let item_str = format!(
                "({},{},{},{},{})",
                item.buyingstore_id.cast_signed(),
                item.index.cast_signed(),
                item.item_id.cast_signed(),
                item.amount.cast_signed(),
                item.price.cast_signed()
            );
            value_strings.push(item_str);
        }
        let values = value_strings.join(",");
        let query_str = format!(
            "INSERT INTO `buyingstore_items` (`buyingstore_id`, `index`, `item_id`, `amount`, `price`) VALUES {}",
            values
        );
        query(&query_str)
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(true)
    }

    /// Finds a buying store by ID.
    pub async fn find_by_id(&self, id: u32) -> DbResult<Option<BuyingStore>> {
        let store = query_as::<_, BuyingStore>(
            "SELECT `id`, `account_id`, `char_id`, `sex`, `map`, `x`, `y`, `title`, `limit`, `body_direction`, `head_direction`, `sit`, `autotrade` FROM `buyingstores` WHERE `id` = ?",
        )
        .bind(id.cast_signed())
        .fetch_optional(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(store)
    }

    /// Finds a buying store by character ID.
    pub async fn find_by_char_id(&self, char_id: u32) -> DbResult<Option<BuyingStore>> {
        let store = query_as::<_, BuyingStore>(
            "SELECT `id`, `account_id`, `char_id`, `sex`, `map`, `x`, `y`, `title`, `limit`, `body_direction`, `head_direction`, `sit`, `autotrade` FROM `buyingstores` WHERE `char_id` = ?",
        )
        .bind(char_id.cast_signed())
        .fetch_optional(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(store)
    }

    /// Gets all buying store items for a buying store.
    pub async fn get_items(&self, buyingstore_id: u32) -> DbResult<Vec<BuyingStoreItem>> {
        let items = query_as::<_, BuyingStoreItem>(
            "SELECT `buyingstore_id`, `index`, `item_id`, `amount`, `price` FROM `buyingstore_items` WHERE `buyingstore_id` = ? ORDER BY `index` ASC",
        )
        .bind(buyingstore_id.cast_signed())
        .fetch_all(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(items)
    }

    /// Updates buying store item amount.
    pub async fn update_item_amount(&self, buyingstore_id: u32, index: u16, amount: u16) -> DbResult<bool> {
        let result = query("UPDATE `buyingstore_items` SET `amount` = ? WHERE `buyingstore_id` = ? AND `index` = ?")
            .bind(i64::from(amount))
            .bind(buyingstore_id.cast_signed())
            .bind(i64::from(index))
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Deletes a buying store item.
    pub async fn delete_item(&self, buyingstore_id: u32, index: u16) -> DbResult<bool> {
        let result = query("DELETE FROM `buyingstore_items` WHERE `buyingstore_id` = ? AND `index` = ?")
            .bind(buyingstore_id.cast_signed())
            .bind(i64::from(index))
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates buying store zeny limit.
    pub async fn update_limit(&self, id: u32, limit: u32) -> DbResult<bool> {
        let result = query("UPDATE `buyingstores` SET `limit` = ? WHERE `id` = ?")
            .bind(limit.cast_signed())
            .bind(id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Deletes a buying store and all its items.
    pub async fn delete(&self, id: u32) -> DbResult<bool> {
        // Delete items first (FK constraint)
        let _ = query("DELETE FROM `buyingstore_items` WHERE `buyingstore_id` = ?")
            .bind(id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        // Delete store
        let result = query("DELETE FROM `buyingstores` WHERE `id` = ?")
            .bind(id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates buying store location and status.
    pub async fn update_location(&self, update: BuyingStoreLocationUpdate) -> DbResult<bool> {
        let result = query(
            "UPDATE `buyingstores` SET `map` = ?, `x` = ?, `y` = ?, `body_direction` = ?, `head_direction` = ?, `sit` = ?, `autotrade` = ? WHERE `id` = ?",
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

    /// Loads all autotrade buying stores on server boot.
    pub async fn load_autotrade_stores(&self) -> DbResult<Vec<BuyingStore>> {
        let stores = query_as::<_, BuyingStore>(
            r#"
            SELECT b.`id`, b.`account_id`, b.`char_id`, b.`sex`, b.`map`, b.`x`, b.`y`, b.`title`,
                   b.`limit`, b.`body_direction`, b.`head_direction`, b.`sit`, b.`autotrade`
            FROM `buyingstores` b
            WHERE b.`autotrade` = 1
              AND b.`limit` > 0
              AND (SELECT COUNT(*) FROM `buyingstore_items` bi WHERE bi.`buyingstore_id` = b.`id`) > 0
            ORDER BY b.`id` ASC
            "#,
        )
        .fetch_all(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(stores)
    }

    /// Clears all buyingstores and buyingstore_items tables (used on autotrade reload).
    pub async fn clear_all(&self) -> DbResult<()> {
        let _ = query("DELETE FROM `buyingstore_items`")
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        let _ = query("DELETE FROM `buyingstores`")
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(())
    }
}
