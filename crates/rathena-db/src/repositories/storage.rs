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
    pub amount: u16,
    pub equip: u32,
    pub identify: u16,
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
    pub expire_time: u32,
    pub bound: u8,
    pub unique_id: u64,
    pub enchantgrade: u8,
}

/// Guild storage item entity matching the `guild_storage` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct GuildStorageItem {
    pub id: u64,
    pub guild_id: u32,
    pub nameid: u32,
    pub amount: u32,
    pub equip: u32,
    pub identify: u16,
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
    pub expire_time: u32,
    pub bound: u8,
    pub unique_id: u64,
    pub enchantgrade: u8,
}

/// New storage item for insertion.
#[derive(Debug, Clone)]
pub struct NewStorageItem {
    pub account_id: u32,
    pub nameid: u32,
    pub amount: u16,
    pub equip: u32,
    pub identify: u16,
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
    pub expire_time: u32,
    pub bound: u8,
    pub unique_id: u64,
    pub enchantgrade: u8,
}

/// New guild storage item for insertion.
#[derive(Debug, Clone)]
pub struct NewGuildStorageItem {
    pub guild_id: u32,
    pub nameid: u32,
    pub amount: u32,
    pub equip: u32,
    pub identify: u16,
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
    pub expire_time: u32,
    pub bound: u8,
    pub unique_id: u64,
    pub enchantgrade: u8,
}

/// Count helper for aggregate queries.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct CountRow {
    pub count: i64,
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
        let item = item.clone();
        let result = self
            .pool
            .query_with_retry(|| {
                let p = self.pool.pool();
                async move {
                    query(
                        r#"
                INSERT INTO `storage` (
                    `account_id`, `nameid`, `amount`, `equip`, `identify`, `refine`,
                    `attribute`, `card0`, `card1`, `card2`, `card3`,
                    `option_id0`, `option_val0`, `option_parm0`,
                    `option_id1`, `option_val1`, `option_parm1`,
                    `option_id2`, `option_val2`, `option_parm2`,
                    `option_id3`, `option_val3`, `option_parm3`,
                    `option_id4`, `option_val4`, `option_parm4`,
                    `expire_time`, `bound`, `unique_id`, `enchantgrade`
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                "#,
                    )
                    .bind(item.account_id)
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
                    .execute(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
                }
            })
            .await?;

        Ok(result.last_insert_id())
    }

    /// Inserts a new guild storage item.
    pub async fn insert_guild(&self, item: &NewGuildStorageItem) -> DbResult<u64> {
        let item = item.clone();
        let result = self
            .pool
            .query_with_retry(|| {
                let p = self.pool.pool();
                async move {
                    query(
                        r#"
                INSERT INTO `guild_storage` (
                    `guild_id`, `nameid`, `amount`, `equip`, `identify`, `refine`,
                    `attribute`, `card0`, `card1`, `card2`, `card3`,
                    `option_id0`, `option_val0`, `option_parm0`,
                    `option_id1`, `option_val1`, `option_parm1`,
                    `option_id2`, `option_val2`, `option_parm2`,
                    `option_id3`, `option_val3`, `option_parm3`,
                    `option_id4`, `option_val4`, `option_parm4`,
                    `expire_time`, `bound`, `unique_id`, `enchantgrade`
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                "#,
                    )
                    .bind(item.guild_id)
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
                    .execute(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
                }
            })
            .await?;

        Ok(result.last_insert_id())
    }

    /// Finds a storage item by ID.
    pub async fn find_by_id(&self, id: u64) -> DbResult<Option<StorageItem>> {
        let item = self
            .pool
            .query_with_retry(|| {
                let p = self.pool.pool();
                async move {
                    query_as::<_, StorageItem>(
                        "SELECT `id`, `account_id`, `nameid`, `amount`, `equip`, `identify`, `refine`, `attribute`, `card0`, `card1`, `card2`, `card3`, `option_id0`, `option_val0`, `option_parm0`, `option_id1`, `option_val1`, `option_parm1`, `option_id2`, `option_val2`, `option_parm2`, `option_id3`, `option_val3`, `option_parm3`, `option_id4`, `option_val4`, `option_parm4`, `expire_time`, `bound`, `unique_id`, `enchantgrade` FROM `storage` WHERE `id` = ?",
                    )
                    .bind(id)
                    .fetch_optional(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
                }
            })
            .await?;

        Ok(item)
    }

    /// Finds all storage items for an account.
    pub async fn find_by_account(&self, account_id: u32) -> DbResult<Vec<StorageItem>> {
        let items = self
            .pool
            .query_with_retry(|| {
                let p = self.pool.pool();
                async move {
                    query_as::<_, StorageItem>(
                        "SELECT `id`, `account_id`, `nameid`, `amount`, `equip`, `identify`, `refine`, `attribute`, `card0`, `card1`, `card2`, `card3`, `option_id0`, `option_val0`, `option_parm0`, `option_id1`, `option_val1`, `option_parm1`, `option_id2`, `option_val2`, `option_parm2`, `option_id3`, `option_val3`, `option_parm3`, `option_id4`, `option_val4`, `option_parm4`, `expire_time`, `bound`, `unique_id`, `enchantgrade` FROM `storage` WHERE `account_id` = ? ORDER BY `id` ASC",
                    )
                    .bind(account_id)
                    .fetch_all(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
                }
            })
            .await?;

        Ok(items)
    }

    /// Finds all guild storage items for a guild.
    pub async fn find_by_guild(&self, guild_id: u32) -> DbResult<Vec<GuildStorageItem>> {
        let items = self
            .pool
            .query_with_retry(|| {
                let p = self.pool.pool();
                async move {
                    query_as::<_, GuildStorageItem>(
                        "SELECT `id`, `guild_id`, `nameid`, `amount`, `equip`, `identify`, `refine`, `attribute`, `card0`, `card1`, `card2`, `card3`, `option_id0`, `option_val0`, `option_parm0`, `option_id1`, `option_val1`, `option_parm1`, `option_id2`, `option_val2`, `option_parm2`, `option_id3`, `option_val3`, `option_parm3`, `option_id4`, `option_val4`, `option_parm4`, `expire_time`, `bound`, `unique_id`, `enchantgrade` FROM `guild_storage` WHERE `guild_id` = ? ORDER BY `id` ASC",
                    )
                    .bind(guild_id)
                    .fetch_all(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
                }
            })
            .await?;

        Ok(items)
    }

    /// Finds storage items by nameid for an account.
    pub async fn find_by_account_and_nameid(&self, account_id: u32, nameid: u32) -> DbResult<Vec<StorageItem>> {
        let items = self
            .pool
            .query_with_retry(|| {
                let p = self.pool.pool();
                async move {
                    query_as::<_, StorageItem>(
                        "SELECT `id`, `account_id`, `nameid`, `amount`, `equip`, `identify`, `refine`, `attribute`, `card0`, `card1`, `card2`, `card3`, `option_id0`, `option_val0`, `option_parm0`, `option_id1`, `option_val1`, `option_parm1`, `option_id2`, `option_val2`, `option_parm2`, `option_id3`, `option_val3`, `option_parm3`, `option_id4`, `option_val4`, `option_parm4`, `expire_time`, `bound`, `unique_id`, `enchantgrade` FROM `storage` WHERE `account_id` = ? AND `nameid` = ? ORDER BY `id` ASC",
                    )
                    .bind(account_id)
                    .bind(nameid)
                    .fetch_all(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
                }
            })
            .await?;

        Ok(items)
    }

    /// Updates item amount.
    pub async fn update_amount(&self, id: u64, amount: u16) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|| {
                let p = self.pool.pool();
                async move {
                    query("UPDATE `storage` SET `amount` = ? WHERE `id` = ?")
                        .bind(amount)
                        .bind(id)
                        .execute(p)
                        .await
                        .map_err(|e| DbError::Query(e.to_string()))
                }
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates item refine level.
    pub async fn update_refine(&self, id: u64, refine: u8) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|| {
                let p = self.pool.pool();
                async move {
                    query("UPDATE `storage` SET `refine` = ? WHERE `id` = ?")
                        .bind(refine)
                        .bind(id)
                        .execute(p)
                        .await
                        .map_err(|e| DbError::Query(e.to_string()))
                }
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates item cards.
    pub async fn update_cards(&self, id: u64, card0: u32, card1: u32, card2: u32, card3: u32) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|| {
                let p = self.pool.pool();
                async move {
                    query(
                        "UPDATE `storage` SET `card0` = ?, `card1` = ?, `card2` = ?, `card3` = ? WHERE `id` = ?",
                    )
                    .bind(card0)
                    .bind(card1)
                    .bind(card2)
                    .bind(card3)
                    .bind(id)
                    .execute(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
                }
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates item expire time.
    pub async fn update_expire_time(&self, id: u64, expire_time: u32) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|| {
                let p = self.pool.pool();
                async move {
                    query("UPDATE `storage` SET `expire_time` = ? WHERE `id` = ?")
                        .bind(expire_time)
                        .bind(id)
                        .execute(p)
                        .await
                        .map_err(|e| DbError::Query(e.to_string()))
                }
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates item bound status.
    pub async fn update_bound(&self, id: u64, bound: u8) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|| {
                let p = self.pool.pool();
                async move {
                    query("UPDATE `storage` SET `bound` = ? WHERE `id` = ?")
                        .bind(bound)
                        .bind(id)
                        .execute(p)
                        .await
                        .map_err(|e| DbError::Query(e.to_string()))
                }
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates item enchant grade.
    pub async fn update_enchantgrade(&self, id: u64, enchantgrade: u8) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|| {
                let p = self.pool.pool();
                async move {
                    query("UPDATE `storage` SET `enchantgrade` = ? WHERE `id` = ?")
                        .bind(enchantgrade)
                        .bind(id)
                        .execute(p)
                        .await
                        .map_err(|e| DbError::Query(e.to_string()))
                }
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Deletes a storage item.
    pub async fn delete(&self, id: u64) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|| {
                let p = self.pool.pool();
                async move {
                    query("DELETE FROM `storage` WHERE `id` = ?")
                        .bind(id)
                        .execute(p)
                        .await
                        .map_err(|e| DbError::Query(e.to_string()))
                }
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Deletes all storage items for an account.
    pub async fn delete_by_account(&self, account_id: u32) -> DbResult<u64> {
        let result = self
            .pool
            .query_with_retry(|| {
                let p = self.pool.pool();
                async move {
                    query("DELETE FROM `storage` WHERE `account_id` = ?")
                        .bind(account_id)
                        .execute(p)
                        .await
                        .map_err(|e| DbError::Query(e.to_string()))
                }
            })
            .await?;

        Ok(result.rows_affected())
    }

    /// Counts storage items for an account.
    pub async fn count_by_account(&self, account_id: u32) -> DbResult<u64> {
        let row = self
            .pool
            .query_with_retry(|| {
                let p = self.pool.pool();
                async move {
                    query_as::<_, CountRow>("SELECT COUNT(*) as count FROM `storage` WHERE `account_id` = ?")
                        .bind(account_id)
                        .fetch_one(p)
                        .await
                        .map_err(|e| DbError::Query(e.to_string()))
                }
            })
            .await?;

        u64::try_from(row.count)
            .map_err(|e| DbError::Query(format!("Count conversion failed: {e}")))
    }

    /// Counts guild storage items for a guild.
    pub async fn count_by_guild(&self, guild_id: u32) -> DbResult<u64> {
        let row = self
            .pool
            .query_with_retry(|| {
                let p = self.pool.pool();
                async move {
                    query_as::<_, CountRow>("SELECT COUNT(*) as count FROM `guild_storage` WHERE `guild_id` = ?")
                        .bind(guild_id)
                        .fetch_one(p)
                        .await
                        .map_err(|e| DbError::Query(e.to_string()))
                }
            })
            .await?;

        u64::try_from(row.count)
            .map_err(|e| DbError::Query(format!("Count conversion failed: {e}")))
    }
}
