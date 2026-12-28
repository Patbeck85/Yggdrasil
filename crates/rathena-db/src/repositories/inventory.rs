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
        .bind(item.amount)
        .bind(i64::from(item.equip))
        .bind(i64::from(item.identify))
        .bind(i64::from(item.refine))
        .bind(i64::from(item.attribute))
        .bind(i64::from(item.card0))
        .bind(i64::from(item.card1))
        .bind(i64::from(item.card2))
        .bind(i64::from(item.card3))
        .bind(i64::from(item.option_id0))
        .bind(i64::from(item.option_val0))
        .bind(i64::from(item.option_parm0))
        .bind(i64::from(item.option_id1))
        .bind(i64::from(item.option_val1))
        .bind(i64::from(item.option_parm1))
        .bind(i64::from(item.option_id2))
        .bind(i64::from(item.option_val2))
        .bind(i64::from(item.option_parm2))
        .bind(i64::from(item.option_id3))
        .bind(i64::from(item.option_val3))
        .bind(i64::from(item.option_parm3))
        .bind(i64::from(item.option_id4))
        .bind(i64::from(item.option_val4))
        .bind(i64::from(item.option_parm4))
        .bind(item.expire_time.cast_signed())
        .bind(i64::from(item.bound))
        .bind(item.unique_id.cast_signed())
        .bind(i64::from(item.favorite))
        .bind(i64::from(item.equip_switch))
        .bind(i64::from(item.enchantgrade))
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
            .bind(amount)
            .bind(id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates item equip status.
    pub async fn update_equip(&self, id: u64, equip: u8) -> DbResult<bool> {
        let result = query("UPDATE `inventory` SET `equip` = ? WHERE `id` = ?")
            .bind(i64::from(equip))
            .bind(id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates item refine level.
    pub async fn update_refine(&self, id: u64, refine: u8) -> DbResult<bool> {
        let result = query("UPDATE `inventory` SET `refine` = ? WHERE `id` = ?")
            .bind(i64::from(refine))
            .bind(id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates item cards.
    pub async fn update_cards(&self, id: u64, card0: i16, card1: i16, card2: i16, card3: i16) -> DbResult<bool> {
        let result = query("UPDATE `inventory` SET `card0` = ?, `card1` = ?, `card2` = ?, `card3` = ? WHERE `id` = ?")
            .bind(i64::from(card0))
            .bind(i64::from(card1))
            .bind(i64::from(card2))
            .bind(i64::from(card3))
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
            .bind(i64::from(bound))
            .bind(id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates item favorite status.
    pub async fn update_favorite(&self, id: u64, favorite: u8) -> DbResult<bool> {
        let result = query("UPDATE `inventory` SET `favorite` = ? WHERE `id` = ?")
            .bind(i64::from(favorite))
            .bind(id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates item enchant grade.
    pub async fn update_enchantgrade(&self, id: u64, enchantgrade: u8) -> DbResult<bool> {
        let result = query("UPDATE `inventory` SET `enchantgrade` = ? WHERE `id` = ?")
            .bind(i64::from(enchantgrade))
            .bind(id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Deletes an inventory item (uses the pool, outside a transaction).
    pub async fn delete(&self, id: u64) -> DbResult<bool> {
        let result = query("DELETE FROM `inventory` WHERE `id` = ?")
            .bind(id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Locks the inventory row and reads its current amount (`SELECT ... FOR UPDATE`).
    /// Must be called within a transaction.
    pub async fn lock_amount(&self, conn: &mut sqlx::mysql::MySqlConnection, id: u64) -> DbResult<Option<u32>> {
        let locked: Option<(u32,)> = query_as("SELECT `amount` FROM `inventory` WHERE `id` = ? FOR UPDATE")
            .bind(id.cast_signed())
            .fetch_optional(conn)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;
        Ok(locked.map(|(a,)| a))
    }

    /// Atomically decrements the amount (`UPDATE ... SET amount = amount - ?`).
    /// Returns `true` if the row was found and updated.
    pub async fn decrement_amount(
        &self,
        conn: &mut sqlx::mysql::MySqlConnection,
        id: u64,
        amount: u32,
    ) -> DbResult<bool> {
        let result = query("UPDATE `inventory` SET `amount` = `amount` - ? WHERE `id` = ?")
            .bind(amount)
            .bind(id.cast_signed())
            .execute(conn)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;
        Ok(result.rows_affected() > 0)
    }

    /// Deletes an inventory row within a transaction.
    pub async fn delete_item(&self, conn: &mut sqlx::mysql::MySqlConnection, id: u64) -> DbResult<bool> {
        let result = query("DELETE FROM `inventory` WHERE `id` = ?")
            .bind(id.cast_signed())
            .execute(conn)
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

/// Trait für Inventar-Repository-Operationen (ermöglicht Mocking in Tests).
///
/// Alle Methoden sind `async` und geben `DbResult` zurück, damit der Trait
/// sowohl vom echten `InventoryRepository` als auch von Mock-Implementierungen
/// in Tests genutzt werden kann.
#[allow(dead_code)]
#[async_trait::async_trait]
pub trait InventoryRepositoryTrait: Send + Sync {
    /// Gibt alle Inventar-Items eines Charakters zurück.
    async fn find_by_char(&self, char_id: u64) -> DbResult<Vec<InventoryItem>>;

    /// Gibt ein Inventar-Item nach ID zurück.
    async fn find_by_id(&self, id: u64) -> DbResult<Option<InventoryItem>>;

    /// Gibt Inventar-Items nach Char und nameid zurück.
    async fn find_by_char_and_nameid(&self, char_id: u64, nameid: u32) -> DbResult<Vec<InventoryItem>>;

    /// Setzt den Betrag eines Items.
    async fn update_amount(&self, id: u64, amount: u32) -> DbResult<bool>;

    /// Löscht ein Inventar-Item.
    async fn delete(&self, id: u64) -> DbResult<bool>;
}

#[async_trait::async_trait]
impl InventoryRepositoryTrait for InventoryRepository {
    async fn find_by_char(&self, char_id: u64) -> DbResult<Vec<InventoryItem>> {
        self.find_by_char(char_id).await
    }

    async fn find_by_id(&self, id: u64) -> DbResult<Option<InventoryItem>> {
        self.find_by_id(id).await
    }

    async fn find_by_char_and_nameid(&self, char_id: u64, nameid: u32) -> DbResult<Vec<InventoryItem>> {
        self.find_by_char_and_nameid(char_id, nameid).await
    }

    async fn update_amount(&self, id: u64, amount: u32) -> DbResult<bool> {
        self.update_amount(id, amount).await
    }

    async fn delete(&self, id: u64) -> DbResult<bool> {
        self.delete(id).await
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    unused_imports
)]
mod tests {
    use super::*;
    use std::env;
    use std::sync::Arc;

    async fn test_pool() -> Option<Arc<ResilientPool>> {
        let database_url = match env::var("DATABASE_URL") {
            Ok(url) => url,
            Err(_) => {
                eprintln!("SKIP: DATABASE_URL ist nicht gesetzt");
                return None;
            }
        };
        let config = crate::pool::PoolConfig {
            database_url,
            ..Default::default()
        };
        match ResilientPool::new(config).await {
            Ok(pool) => Some(Arc::new(pool)),
            Err(e) => {
                eprintln!("SKIP: MariaDB nicht erreichbar: {e}");
                None
            }
        }
    }

    async fn insert_test_item(repo: &InventoryRepository, char_id: u64, nameid: u32, amount: u32) -> u64 {
        let item = NewInventoryItem {
            char_id,
            nameid,
            amount,
            equip: 0,
            identify: 1,
            refine: 0,
            attribute: 0,
            card0: 0,
            card1: 0,
            card2: 0,
            card3: 0,
            option_id0: 0,
            option_val0: 0,
            option_parm0: 0,
            option_id1: 0,
            option_val1: 0,
            option_parm1: 0,
            option_id2: 0,
            option_val2: 0,
            option_parm2: 0,
            option_id3: 0,
            option_val3: 0,
            option_parm3: 0,
            option_id4: 0,
            option_val4: 0,
            option_parm4: 0,
            expire_time: 0,
            bound: 0,
            unique_id: 0,
            favorite: 0,
            equip_switch: 0,
            enchantgrade: 0,
        };
        repo.insert(&item).await.expect("inventory insert")
    }

    #[tokio::test]
    async fn test_lock_amount_reads_current_amount() {
        let Some(pool) = test_pool().await else {
            return;
        };
        let repo = InventoryRepository::new((*pool).clone());
        let char_id: u64 = 70_001;
        let item_id = insert_test_item(&repo, char_id, 501, 5).await;

        let mut tx = pool.inner.begin().await.expect("begin tx");
        let amount = repo.lock_amount(&mut tx, item_id).await.expect("lock_amount");
        assert_eq!(amount, Some(5), "lock_amount sollte die aktuelle Menge lesen");
        tx.rollback().await.expect("rollback");
    }

    #[tokio::test]
    async fn test_decrement_amount_reduces_atomically() {
        let Some(pool) = test_pool().await else {
            return;
        };
        let repo = InventoryRepository::new((*pool).clone());
        let char_id: u64 = 70_002;
        let item_id = insert_test_item(&repo, char_id, 501, 5).await;

        let mut tx = pool.inner.begin().await.expect("begin tx");
        let result = repo
            .decrement_amount(&mut tx, item_id, 3)
            .await
            .expect("decrement_amount");
        assert!(result, "decrement_amount sollte true zurückgeben");
        tx.rollback().await.expect("rollback");

        // Menge sollte unverändert sein (rollback)
        let after = repo
            .find_by_id(item_id)
            .await
            .expect("find_by_id")
            .expect("Item existiert");
        assert_eq!(after.amount, 5, "Nach Rollback sollte Menge unverändert sein");
    }

    #[tokio::test]
    async fn test_delete_item_within_transaction() {
        let Some(pool) = test_pool().await else {
            return;
        };
        let repo = InventoryRepository::new((*pool).clone());
        let char_id: u64 = 70_003;
        let item_id = insert_test_item(&repo, char_id, 501, 1).await;

        let mut tx = pool.inner.begin().await.expect("begin tx");
        let result = repo.delete_item(&mut tx, item_id).await.expect("delete_item");
        assert!(result, "delete_item sollte true zurückgeben");
        tx.commit().await.expect("commit");

        let after = repo.find_by_id(item_id).await.expect("find_by_id");
        assert!(after.is_none(), "Item sollte gelöscht sein");
    }
}
