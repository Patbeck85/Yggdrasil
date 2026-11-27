//! Kafra / Multi-Storage Service
//!
//! Implements character storage with multiple storage tabs.
//! Each character has a base storage plus VIP bonus slots.
use crate::services::ServiceResult;
use parking_lot::Mutex;
use rathena_db::ResilientPool;
use serde::{Deserialize, Serialize};
use sqlx::Row;
use std::collections::HashMap;
use std::sync::Arc;
use tracing::debug;

/// Maximum number of storage tabs (Kafra tabs)
pub const MAX_STORAGE_TABS: u8 = 4;

/// Base storage slots per tab (non-VIP)
pub const BASE_STORAGE_SLOTS: u16 = 200;

/// VIP storage slot increase per tab
pub const VIP_STORAGE_SLOT_INCREASE: u16 = 100;

/// Storage item entry
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct StorageItem {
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

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct StorageTab {
    pub tab_id: u8,
    pub items: HashMap<u16, StorageItem>, // slot -> item
}

/// Character's complete storage (all tabs)
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CharacterStorage {
    pub char_id: u32,
    pub account_id: u32,
    pub tabs: HashMap<u8, StorageTab>,
    pub zeny: u32,
    pub is_vip: bool,
}

impl CharacterStorage {
    pub fn new(char_id: u32, account_id: u32, is_vip: bool) -> Self {
        let mut tabs = HashMap::new();
        for tab_id in 0..MAX_STORAGE_TABS {
            tabs.insert(tab_id, StorageTab::default());
        }
        Self {
            char_id,
            account_id,
            tabs,
            zeny: 0,
            is_vip,
        }
    }

    /// Get max slots for a tab based on VIP status
    pub fn max_slots_per_tab(&self) -> u16 {
        if self.is_vip {
            BASE_STORAGE_SLOTS + VIP_STORAGE_SLOT_INCREASE
        } else {
            BASE_STORAGE_SLOTS
        }
    }

    /// Get item from a specific tab and slot
    pub fn get_item(&self, tab_id: u8, slot: u16) -> Option<&StorageItem> {
        self.tabs.get(&tab_id).and_then(|t| t.items.get(&slot))
    }

    /// Check if a slot is occupied in a tab
    pub fn is_slot_occupied(&self, tab_id: u8, slot: u16) -> bool {
        self.tabs
            .get(&tab_id)
            .map(|t| t.items.contains_key(&slot))
            .unwrap_or(false)
    }

    /// Count items in a tab
    pub fn count_items(&self, tab_id: u8) -> usize {
        self.tabs.get(&tab_id).map(|t| t.items.len()).unwrap_or(0)
    }

    /// Count total items across all tabs
    pub fn count_total_items(&self) -> usize {
        self.tabs.values().map(|t| t.items.len()).sum()
    }
}

/// Storage service for Kafra/Multi-Storage operations
pub struct StorageService {
    pool: ResilientPool,
    // In-memory cache: char_id -> CharacterStorage (Mutex-protected for concurrent access)
    cache: Arc<Mutex<HashMap<u32, CharacterStorage>>>,
}

impl StorageService {
    /// Create a new StorageService
    pub fn new(pool: ResilientPool) -> Self {
        Self {
            pool,
            cache: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Load storage for a character from database
    pub async fn load_storage(&self, char_id: u32) -> ServiceResult<CharacterStorage> {
        // Check cache first
        {
            let cache = self.cache.lock();
            if let Some(storage) = cache.get(&char_id) {
                return Ok(storage.clone());
            }
        }

        // Load from database
        let account_id: i32 = sqlx::query_scalar("SELECT account_id FROM `char` WHERE `char_id` = ?")
            .bind(i64::from(char_id))
            .fetch_optional(self.pool.pool())
            .await?
            .ok_or_else(|| crate::services::ServiceError::CharacterNotFound(char_id))?;

        let is_vip: i32 =
            sqlx::query_scalar("SELECT vip_time > 0 AND vip_time <= UNIX_TIMESTAMP() FROM `char` WHERE `char_id` = ?")
                .bind(i64::from(char_id))
                .fetch_optional(self.pool.pool())
                .await?
                .unwrap_or(0);

        let mut storage = CharacterStorage::new(char_id, account_id.cast_unsigned(), is_vip != 0);

        // Load items for each tab
        for tab_id in 0..MAX_STORAGE_TABS {
            let rows = sqlx::query(
                "SELECT slot, nameid, amount, equip, identify, refine, attr, card0, card1, card2, card3, card4, card5, bound                  FROM `storage` WHERE `char_id` = ? AND `tab` = ?",
            )
            .bind(i64::from(char_id))
            .bind(tab_id.cast_signed())
            .fetch_all(self.pool.pool())
            .await?;

            let mut items = HashMap::new();
            for row in rows {
                let item = StorageItem {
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
                items.insert(item.slot, item);
            }
            storage.tabs.insert(tab_id, StorageTab { tab_id, items });
        }

        // Load storage zeny
        let storage_zeny: Option<i64> = sqlx::query_scalar("SELECT zeny FROM `storage_zeny` WHERE `char_id` = ?")
            .bind(i64::from(char_id))
            .fetch_optional(self.pool.pool())
            .await?;

        storage.zeny = u32::try_from(storage_zeny.unwrap_or(0)).unwrap_or(0);

        // Cache the result
        {
            let mut cache = self.cache.lock();
            cache.insert(char_id, storage.clone());
        }

        debug!(
            "Loaded storage for char_id={}: {} items across {} tabs, zeny={}",
            char_id,
            storage.count_total_items(),
            storage.tabs.len(),
            storage.zeny
        );

        Ok(storage)
    }

    /// Save storage for a character to database
    pub async fn save_storage(&self, char_id: u32, storage: &CharacterStorage) -> ServiceResult<()> {
        // Save items for each tab
        for tab_id in 0..MAX_STORAGE_TABS {
            if let Some(tab) = storage.tabs.get(&tab_id) {
                for item in tab.items.values() {
                    sqlx::query(
                        "INSERT INTO `storage` (`char_id`, `tab`, `slot`, `nameid`, `amount`, `equip`, `identify`, `refine`, `attr`, `card0`, `card1`, `card2`, `card3`, `card4`, `card5`, `bound`)                          VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)                          ON DUPLICATE KEY UPDATE `nameid`=VALUES(`nameid`), `amount`=VALUES(`amount`), `equip`=VALUES(`equip`), `identify`=VALUES(`identify`), `refine`=VALUES(`refine`), `attr`=VALUES(`attr`), `card0`=VALUES(`card0`), `card1`=VALUES(`card1`), `card2`=VALUES(`card2`), `card3`=VALUES(`card3`), `card4`=VALUES(`card4`), `card5`=VALUES(`card5`), `bound`=VALUES(`bound`))",
                    )
                    .bind(i64::from(char_id))
                    .bind(tab_id.cast_signed())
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
            }
        }

        // Save storage zeny
        sqlx::query(
            "INSERT INTO `storage_zeny` (`char_id`, `zeny`) VALUES (?, ?)              ON DUPLICATE KEY UPDATE `zeny` = VALUES(`zeny`)",
        )
        .bind(i64::from(char_id))
        .bind(i64::from(storage.zeny))
        .execute(self.pool.pool())
        .await?;

        debug!(
            "Saved storage for char_id={}: {} items, zeny={}",
            char_id,
            storage.count_total_items(),
            storage.zeny
        );

        Ok(())
    }

    /// Add an item to storage (finds first empty slot)
    pub async fn add_item(&self, char_id: u32, tab_id: u8, item: StorageItem) -> ServiceResult<u16> {
        // Lock cache, find slot, clone storage, then release lock
        let (slot, storage_clone) = {
            let mut cache = self.cache.lock();
            let storage = cache
                .get_mut(&char_id)
                .ok_or_else(|| crate::services::ServiceError::CharacterNotFound(char_id))?;

            // Find first empty slot
            let max_slots = storage.max_slots_per_tab();
            let mut new_slot: Option<u16> = None;
            for slot in 0..max_slots {
                if !storage.is_slot_occupied(tab_id, slot) {
                    new_slot = Some(slot);
                    break;
                }
            }

            let slot = new_slot.ok_or_else(|| crate::services::ServiceError::StorageFull)?;

            let mut item_with_slot = item;
            item_with_slot.slot = slot;

            storage
                .tabs
                .get_mut(&tab_id)
                .ok_or_else(|| crate::services::ServiceError::InvalidStorageTab(tab_id))?
                .items
                .insert(slot, item_with_slot);

            // Clone storage before releasing lock
            let storage_clone = storage.clone();
            (slot, storage_clone)
        }; // cache lock released here

        // Persist to database
        self.save_storage(char_id, &storage_clone).await?;

        debug!(
            "Added item to storage: char_id={}, tab={}, slot={}",
            char_id, tab_id, slot
        );
        Ok(slot)
    }

    /// Remove an item from storage
    pub async fn remove_item(&self, char_id: u32, tab_id: u8, slot: u16) -> ServiceResult<StorageItem> {
        // Lock cache, remove item, clone storage, then release lock
        let (removed_item, storage_clone) = {
            let mut cache = self.cache.lock();
            let storage = cache
                .get_mut(&char_id)
                .ok_or_else(|| crate::services::ServiceError::CharacterNotFound(char_id))?;

            let item = storage
                .tabs
                .get_mut(&tab_id)
                .ok_or_else(|| crate::services::ServiceError::InvalidStorageTab(tab_id))?
                .items
                .remove(&slot)
                .ok_or_else(|| crate::services::ServiceError::ItemNotFound(slot))?;

            // Clone storage before releasing lock
            let storage_clone = storage.clone();
            (item, storage_clone)
        }; // cache lock released here

        // Persist to database
        self.save_storage(char_id, &storage_clone).await?;

        debug!(
            "Removed item from storage: char_id={}, tab={}, slot={}",
            char_id, tab_id, slot
        );
        Ok(removed_item)
    }

    /// Get item from storage
    pub fn get_item(&self, char_id: u32, tab_id: u8, slot: u16) -> ServiceResult<StorageItem> {
        let cache = self.cache.lock();
        let storage = cache
            .get(&char_id)
            .ok_or_else(|| crate::services::ServiceError::CharacterNotFound(char_id))?;

        storage
            .get_item(tab_id, slot)
            .cloned()
            .ok_or_else(|| crate::services::ServiceError::ItemNotFound(slot))
    }

    /// Get storage zeny
    pub fn get_storage_zeny(&self, char_id: u32) -> ServiceResult<u32> {
        let cache = self.cache.lock();
        let storage = cache
            .get(&char_id)
            .ok_or_else(|| crate::services::ServiceError::CharacterNotFound(char_id))?;

        Ok(storage.zeny)
    }

    /// Set storage zeny
    pub async fn set_storage_zeny(&self, char_id: u32, zeny: u32) -> ServiceResult<()> {
        // Lock cache, update zeny, clone storage, then release lock
        let storage_clone = {
            let mut cache = self.cache.lock();
            let storage = cache
                .get_mut(&char_id)
                .ok_or_else(|| crate::services::ServiceError::CharacterNotFound(char_id))?;

            storage.zeny = zeny;
            storage.clone()
        }; // cache lock released here

        // Persist to database
        self.save_storage(char_id, &storage_clone).await?;

        debug!("Set storage zeny: char_id={}, zeny={}", char_id, zeny);
        Ok(())
    }

    /// Get available slots in a tab
    pub fn available_slots(&self, char_id: u32, tab_id: u8) -> ServiceResult<u16> {
        let cache = self.cache.lock();
        let storage = cache
            .get(&char_id)
            .ok_or_else(|| crate::services::ServiceError::CharacterNotFound(char_id))?;

        let used = u16::try_from(storage.count_items(tab_id)).unwrap_or(0);
        let max = storage.max_slots_per_tab();
        Ok(max.saturating_sub(used))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_storage_max_slots_non_vip() {
        let storage = CharacterStorage::new(1, 1, false);
        assert_eq!(storage.max_slots_per_tab(), BASE_STORAGE_SLOTS);
    }

    #[test]
    fn test_storage_max_slots_vip() {
        let storage = CharacterStorage::new(1, 1, true);
        assert_eq!(
            storage.max_slots_per_tab(),
            BASE_STORAGE_SLOTS + VIP_STORAGE_SLOT_INCREASE
        );
    }

    #[test]
    fn test_storage_default_tabs() {
        let storage = CharacterStorage::new(1, 1, false);
        assert_eq!(storage.tabs.len(), MAX_STORAGE_TABS as usize);
        for tab_id in 0..MAX_STORAGE_TABS {
            assert!(storage.tabs.contains_key(&tab_id));
        }
    }

    #[test]
    fn test_storage_item_default() {
        let item = StorageItem::default();
        assert_eq!(item.slot, 0);
        assert_eq!(item.nameid, 0);
        assert_eq!(item.amount, 0);
    }

    #[test]
    fn test_storage_is_slot_occupied() {
        let mut storage = CharacterStorage::new(1, 1, false);
        assert!(!storage.is_slot_occupied(0, 5));

        let item = StorageItem {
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
        if let Some(tab) = storage.tabs.get_mut(&0) {
            tab.items.insert(5, item);
        }
        assert!(storage.is_slot_occupied(0, 5));
    }

    #[test]
    fn test_storage_count_items() {
        let mut storage = CharacterStorage::new(1, 1, false);
        assert_eq!(storage.count_items(0), 0);

        let item = StorageItem {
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
        if let Some(tab) = storage.tabs.get_mut(&0) {
            tab.items.insert(5, item);
        }
        assert_eq!(storage.count_items(0), 1);
        assert_eq!(storage.count_total_items(), 1);
    }

    #[test]
    fn test_storage_available_slots() {
        let storage = CharacterStorage::new(1, 1, false);
        assert_eq!(
            storage.max_slots_per_tab() - u16::try_from(storage.count_items(0)).unwrap_or(0),
            BASE_STORAGE_SLOTS
        );
    }
}
