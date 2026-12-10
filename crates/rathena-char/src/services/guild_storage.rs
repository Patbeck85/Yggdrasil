//! Guild Storage Service
//!
//! Implements guild storage with Mutex protection for concurrent access.
//! Each guild has a shared storage that can be accessed by guild members.
use crate::services::ServiceResult;
use parking_lot::Mutex;
use rathena_db::ResilientPool;
use serde::{Deserialize, Serialize};
use sqlx::Row;
use std::collections::HashMap;
use std::sync::Arc;
use tracing::debug;

/// Maximum number of guild storage slots
pub const MAX_GUILD_STORAGE_SLOTS: u16 = 2000;

/// Guild storage item entry
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GuildStorageItem {
    pub slot: u16,
    pub nameid: u16,
    pub amount: u32,
    pub equip: u16,
    pub identify: u8,
    pub refine: u8,
    pub attr: u16,
    pub card0: u16,
    pub card1: u16,
    pub card2: u16,
    pub card3: u16,
    pub card4: u16,
    pub card5: u16,
    pub bound: u8,
}

/// Guild storage data
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GuildStorage {
    pub guild_id: u32,
    pub items: HashMap<u16, GuildStorageItem>,
    pub zeny: u32,
}

impl GuildStorage {
    pub fn new(guild_id: u32) -> Self {
        Self {
            guild_id,
            items: HashMap::new(),
            zeny: 0,
        }
    }

    /// Get item from a specific slot
    pub fn get_item(&self, slot: u16) -> Option<&GuildStorageItem> {
        self.items.get(&slot)
    }

    /// Check if a slot is occupied
    pub fn is_slot_occupied(&self, slot: u16) -> bool {
        self.items.contains_key(&slot)
    }

    /// Count items
    pub fn count_items(&self) -> usize {
        self.items.len()
    }

    /// Find first empty slot
    pub fn find_empty_slot(&self) -> Option<u16> {
        (0..MAX_GUILD_STORAGE_SLOTS).find(|&slot| !self.items.contains_key(&slot))
    }
}

/// Guild storage service with Mutex protection
pub struct GuildStorageService {
    pool: ResilientPool,
    // In-memory cache: guild_id -> GuildStorage (Mutex-protected for concurrent access)
    cache: Arc<Mutex<HashMap<u32, GuildStorage>>>,
}

impl GuildStorageService {
    /// Create a new GuildStorageService
    pub fn new(pool: ResilientPool) -> Self {
        Self {
            pool,
            cache: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Load guild storage from database
    pub async fn load_guild_storage(&self, guild_id: u32) -> ServiceResult<GuildStorage> {
        // Check cache first
        {
            let cache = self.cache.lock();
            if let Some(storage) = cache.get(&guild_id) {
                return Ok(storage.clone());
            }
        }

        // Verify guild exists
        let exists: Option<i32> = sqlx::query_scalar("SELECT COUNT(*) FROM `guild` WHERE `guild_id` = ?")
            .bind(guild_id.cast_signed())
            .fetch_optional(self.pool.pool())
            .await?;

        if exists.is_some_and(|c| c > 0) {
            // Guild exists
        } else {
            return Err(crate::services::ServiceError::GuildNotFound(guild_id));
        }

        let mut storage = GuildStorage::new(guild_id);

        // Load items
        let rows = sqlx::query(
            "SELECT slot, nameid, amount, equip, identify, refine, attr, card0, card1, card2, card3, card4, card5, bound              FROM `guild_storage` WHERE `guild_id` = ?",
        )
        .bind(guild_id.cast_signed())
        .fetch_all(self.pool.pool())
        .await?;

        for row in rows {
            let item = GuildStorageItem {
                slot: u16::try_from(row.try_get::<i32, _>("slot").unwrap_or(0)).unwrap_or(0),
                nameid: u16::try_from(row.try_get::<i32, _>("nameid").unwrap_or(0)).unwrap_or(0),
                amount: u32::try_from(row.try_get::<i64, _>("amount")?).unwrap_or(0),
                equip: u16::try_from(row.try_get::<i32, _>("equip").unwrap_or(0)).unwrap_or(0),
                identify: u8::try_from(row.try_get::<i32, _>("identify")?).unwrap_or(0),
                refine: u8::try_from(row.try_get::<i32, _>("refine")?).unwrap_or(0),
                attr: u16::try_from(row.try_get::<i32, _>("attr").unwrap_or(0)).unwrap_or(0),
                card0: u16::try_from(row.try_get::<i32, _>("card0").unwrap_or(0)).unwrap_or(0),
                card1: u16::try_from(row.try_get::<i32, _>("card1").unwrap_or(0)).unwrap_or(0),
                card2: u16::try_from(row.try_get::<i32, _>("card2").unwrap_or(0)).unwrap_or(0),
                card3: u16::try_from(row.try_get::<i32, _>("card3").unwrap_or(0)).unwrap_or(0),
                card4: u16::try_from(row.try_get::<i32, _>("card4").unwrap_or(0)).unwrap_or(0),
                card5: u16::try_from(row.try_get::<i32, _>("card5").unwrap_or(0)).unwrap_or(0),
                bound: u8::try_from(row.try_get::<i32, _>("bound")?).unwrap_or(0),
            };
            storage.items.insert(item.slot, item);
        }

        // Load guild storage zeny
        let storage_zeny: Option<i64> =
            sqlx::query_scalar("SELECT zeny FROM `guild_storage_zeny` WHERE `guild_id` = ?")
                .bind(guild_id.cast_signed())
                .fetch_optional(self.pool.pool())
                .await?;

        storage.zeny = u32::try_from(storage_zeny.unwrap_or(0)).unwrap_or(0);

        // Cache the result
        {
            let mut cache = self.cache.lock();
            cache.insert(guild_id, storage.clone());
        }

        debug!(
            "Loaded guild storage for guild_id={}: {} items, zeny={}",
            guild_id,
            storage.count_items(),
            storage.zeny
        );

        Ok(storage)
    }

    /// Save guild storage to database
    pub async fn save_guild_storage(&self, guild_id: u32, storage: &GuildStorage) -> ServiceResult<()> {
        // Save items
        for item in storage.items.values() {
            sqlx::query(
                "INSERT INTO `guild_storage` (`guild_id`, `slot`, `nameid`, `amount`, `equip`, `identify`, `refine`, `attr`, `card0`, `card1`, `card2`, `card3`, `card4`, `card5`, `bound`)                  VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)                  ON DUPLICATE KEY UPDATE `nameid`=VALUES(`nameid`), `amount`=VALUES(`amount`), `equip`=VALUES(`equip`), `identify`=VALUES(`identify`), `refine`=VALUES(`refine`), `attr`=VALUES(`attr`), `card0`=VALUES(`card0`), `card1`=VALUES(`card1`), `card2`=VALUES(`card2`), `card3`=VALUES(`card3`), `card4`=VALUES(`card4`), `card5`=VALUES(`card5`), `bound`=VALUES(`bound`))",
            )
            .bind(guild_id.cast_signed())
            .bind(item.slot.cast_signed())
            .bind(item.nameid.cast_signed())
            .bind(i64::from(item.amount))
            .bind(item.equip.cast_signed())
            .bind(item.identify.cast_signed())
            .bind(item.refine.cast_signed())
            .bind(item.attr.cast_signed())
            .bind(item.card0.cast_signed())
            .bind(item.card1.cast_signed())
            .bind(item.card2.cast_signed())
            .bind(item.card3.cast_signed())
            .bind(item.card4.cast_signed())
            .bind(item.card5.cast_signed())
            .bind(item.bound.cast_signed())
            .execute(self.pool.pool())
            .await?;
        }

        // Save guild storage zeny
        sqlx::query(
            "INSERT INTO `guild_storage_zeny` (`guild_id`, `zeny`) VALUES (?, ?)              ON DUPLICATE KEY UPDATE `zeny` = VALUES(`zeny`)",
        )
        .bind(guild_id.cast_signed())
        .bind(i64::from(storage.zeny))
        .execute(self.pool.pool())
        .await?;

        debug!(
            "Saved guild storage for guild_id={}: {} items, zeny={}",
            guild_id,
            storage.count_items(),
            storage.zeny
        );

        Ok(())
    }

    /// Add an item to guild storage (finds first empty slot)
    pub async fn add_item(&self, guild_id: u32, item: GuildStorageItem) -> ServiceResult<u16> {
        // Lock cache, find slot, clone storage, then release lock
        let (slot, storage_clone) = {
            let mut cache = self.cache.lock();
            let storage = cache
                .get_mut(&guild_id)
                .ok_or_else(|| crate::services::ServiceError::GuildNotFound(guild_id))?;

            // Find first empty slot
            let slot = storage
                .find_empty_slot()
                .ok_or_else(|| crate::services::ServiceError::StorageFull)?;

            let mut item_with_slot = item;
            item_with_slot.slot = slot;
            storage.items.insert(slot, item_with_slot);

            // Clone storage before releasing lock
            let storage_clone = storage.clone();
            (slot, storage_clone)
        }; // cache lock released here

        // Persist to database
        self.save_guild_storage(guild_id, &storage_clone).await?;

        debug!("Added item to guild storage: guild_id={}, slot={}", guild_id, slot);
        Ok(slot)
    }

    /// Remove an item from guild storage
    pub async fn remove_item(&self, guild_id: u32, slot: u16) -> ServiceResult<GuildStorageItem> {
        // Lock cache, remove item, clone storage, then release lock
        let (removed_item, storage_clone) = {
            let mut cache = self.cache.lock();
            let storage = cache
                .get_mut(&guild_id)
                .ok_or_else(|| crate::services::ServiceError::GuildNotFound(guild_id))?;

            let item = storage
                .items
                .remove(&slot)
                .ok_or_else(|| crate::services::ServiceError::ItemNotFound(slot))?;

            // Clone storage before releasing lock
            let storage_clone = storage.clone();
            (item, storage_clone)
        }; // cache lock released here

        // Persist to database
        self.save_guild_storage(guild_id, &storage_clone).await?;

        debug!("Removed item from guild storage: guild_id={}, slot={}", guild_id, slot);
        Ok(removed_item)
    }

    /// Get item from guild storage
    pub fn get_item(&self, guild_id: u32, slot: u16) -> ServiceResult<GuildStorageItem> {
        let cache = self.cache.lock();
        let storage = cache
            .get(&guild_id)
            .ok_or_else(|| crate::services::ServiceError::GuildNotFound(guild_id))?;

        storage
            .get_item(slot)
            .cloned()
            .ok_or_else(|| crate::services::ServiceError::ItemNotFound(slot))
    }

    /// Get guild storage zeny
    pub fn get_storage_zeny(&self, guild_id: u32) -> ServiceResult<u32> {
        let cache = self.cache.lock();
        let storage = cache
            .get(&guild_id)
            .ok_or_else(|| crate::services::ServiceError::GuildNotFound(guild_id))?;

        Ok(storage.zeny)
    }

    /// Set guild storage zeny
    pub async fn set_storage_zeny(&self, guild_id: u32, zeny: u32) -> ServiceResult<()> {
        // Lock cache, update zeny, clone storage, then release lock
        let storage_clone = {
            let mut cache = self.cache.lock();
            let storage = cache
                .get_mut(&guild_id)
                .ok_or_else(|| crate::services::ServiceError::GuildNotFound(guild_id))?;

            storage.zeny = zeny;
            storage.clone()
        }; // cache lock released here

        // Persist to database
        self.save_guild_storage(guild_id, &storage_clone).await?;

        debug!("Set guild storage zeny: guild_id={}, zeny={}", guild_id, zeny);
        Ok(())
    }

    /// Get available slots in guild storage
    pub fn available_slots(&self, guild_id: u32) -> ServiceResult<u16> {
        let cache = self.cache.lock();
        let storage = cache
            .get(&guild_id)
            .ok_or_else(|| crate::services::ServiceError::GuildNotFound(guild_id))?;

        let used = u16::try_from(storage.count_items()).unwrap_or(0);
        Ok(MAX_GUILD_STORAGE_SLOTS.saturating_sub(used))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_guild_storage_new() {
        let storage = GuildStorage::new(1);
        assert_eq!(storage.guild_id, 1);
        assert_eq!(storage.count_items(), 0);
        assert_eq!(storage.zeny, 0);
    }

    #[test]
    fn test_guild_storage_find_empty_slot() {
        let mut storage = GuildStorage::new(1);
        assert_eq!(storage.find_empty_slot(), Some(0));

        let item = GuildStorageItem {
            slot: 0,
            nameid: 100,
            amount: 1,
            equip: 0,
            identify: 1,
            refine: 0,
            attr: 0,
            card0: 0,
            card1: 0,
            card2: 0,
            card3: 0,
            card4: 0,
            card5: 0,
            bound: 0,
        };
        storage.items.insert(0, item);
        assert_eq!(storage.find_empty_slot(), Some(1));
    }

    #[test]
    fn test_guild_storage_is_slot_occupied() {
        let mut storage = GuildStorage::new(1);
        assert!(!storage.is_slot_occupied(5));

        let item = GuildStorageItem {
            slot: 5,
            nameid: 100,
            amount: 1,
            equip: 0,
            identify: 1,
            refine: 0,
            attr: 0,
            card0: 0,
            card1: 0,
            card2: 0,
            card3: 0,
            card4: 0,
            card5: 0,
            bound: 0,
        };
        storage.items.insert(5, item);
        assert!(storage.is_slot_occupied(5));
    }

    #[test]
    fn test_guild_storage_default_item() {
        let item = GuildStorageItem::default();
        assert_eq!(item.slot, 0);
        assert_eq!(item.nameid, 0);
        assert_eq!(item.amount, 0);
    }

    #[test]
    fn test_max_guild_storage_slots() {
        assert_eq!(MAX_GUILD_STORAGE_SLOTS, 2000);
    }
}
