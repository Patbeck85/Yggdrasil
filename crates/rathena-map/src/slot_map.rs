//! SlotMap wrapper for entity storage.
//! Provides stable, compact entity handles with O(1) lookup and O(1) removal.
//! Used as the backing store for MapActor entities.

use rathena_common::EntityId;
use slotmap::{DefaultKey, SlotMap};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::debug;

/// Entity slot handle — wraps slotmap::Key for type safety
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EntitySlot(pub slotmap::DefaultKey);

impl EntitySlot {
    /// Create a new EntitySlot from a slotmap key
    pub fn from_key(key: slotmap::DefaultKey) -> Self {
        Self(key)
    }

    /// Get the underlying slotmap key
    pub fn key(&self) -> slotmap::DefaultKey {
        self.0
    }
}

/// SlotMap-backed entity storage.
/// Stores MapActorEntry values with stable slotmap keys.
#[derive(Debug, Clone, Default)]
pub struct EntitySlotMap {
    inner: Arc<RwLock<SlotMap<DefaultKey, MapActorEntry>>>,
    /// Index from EntityId to EntitySlot for O(1) lookup
    entity_id_index: Arc<RwLock<HashMap<EntityId, EntitySlot>>>,
}

/// Entry stored in the slotmap
#[derive(Debug, Clone)]
pub struct MapActorEntry {
    pub entity_id: EntityId,
    pub actor: crate::map_actor::MapActor,
}

impl EntitySlotMap {
    /// Create a new empty EntitySlotMap
    pub fn new() -> Self {
        Self::default()
    }

    /// Insert a new actor and return its EntitySlot
    pub async fn insert(&self, entity_id: EntityId, actor: crate::map_actor::MapActor) -> EntitySlot {
        let mut inner = self.inner.write().await;
        let key = inner.insert(MapActorEntry { entity_id, actor });
        let slot = EntitySlot(key);

        // Update the EntityId -> EntitySlot index
        let mut index = self.entity_id_index.write().await;
        index.insert(entity_id, slot);

        debug!("Inserted entity {} at slot {:?}", entity_id.0, slot.0);
        slot
    }

    /// Remove an entity by EntitySlot
    pub async fn remove_by_slot(&self, slot: EntitySlot) -> Option<MapActorEntry> {
        let mut inner = self.inner.write().await;
        let removed = inner.remove(slot.0);
        if let Some(ref entry) = removed {
            let mut index = self.entity_id_index.write().await;
            index.remove(&entry.entity_id);
            debug!("Removed entity {} at slot {:?}", entry.entity_id.0, slot.0);
        }
        removed
    }

    /// Remove an entity by EntityId
    pub async fn remove_by_id(&self, entity_id: EntityId) -> Option<MapActorEntry> {
        let slot = {
            let index = self.entity_id_index.read().await;
            index.get(&entity_id).copied()
        };

        if let Some(slot) = slot {
            self.remove_by_slot(slot).await
        } else {
            None
        }
    }

    /// Get an entry by EntitySlot
    pub async fn get_by_slot(&self, slot: EntitySlot) -> Option<MapActorEntry> {
        let inner = self.inner.read().await;
        inner.get(slot.0).cloned()
    }

    /// Get an entry by EntityId
    pub async fn get_by_id(&self, entity_id: EntityId) -> Option<MapActorEntry> {
        let slot = {
            let index = self.entity_id_index.read().await;
            index.get(&entity_id).copied()
        };

        if let Some(slot) = slot {
            self.get_by_slot(slot).await
        } else {
            None
        }
    }

    /// Get the actor by EntityId
    pub async fn get_actor(&self, entity_id: EntityId) -> Option<crate::map_actor::MapActor> {
        self.get_by_id(entity_id).await.map(|entry| entry.actor)
    }

    /// Get the slot for an EntityId
    pub async fn get_slot(&self, entity_id: EntityId) -> Option<EntitySlot> {
        let index = self.entity_id_index.read().await;
        index.get(&entity_id).copied()
    }

    /// Get the total number of entities
    pub async fn len(&self) -> usize {
        let inner = self.inner.read().await;
        inner.len()
    }

    /// Check if the slotmap is empty
    pub async fn is_empty(&self) -> bool {
        self.len().await == 0
    }

    /// Iterate over all entries (read lock held during iteration)
    pub async fn iter<F>(&self, mut f: F)
    where
        F: FnMut(EntitySlot, &MapActorEntry),
    {
        let inner = self.inner.read().await;
        for (key, entry) in inner.iter() {
            f(EntitySlot::from_key(key), entry);
        }
    }
}
#[cfg(test)]
#[allow(clippy::unwrap_used, unused_imports)]
mod tests {
    use super::*;
    use rathena_common::EntityId;

    #[tokio::test]
    async fn test_insert_and_get() {
        let slotmap = EntitySlotMap::new();
        let actor = crate::map_actor::MapActor::new(EntityId(1), rathena_common::MapId(5), "TestActor".to_string());
        let slot = slotmap.insert(EntityId(1), actor).await;
        let retrieved = slotmap.get_by_slot(slot).await;
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().entity_id.0, 1);
    }

    #[tokio::test]
    async fn test_get_by_id() {
        let slotmap = EntitySlotMap::new();
        let actor = crate::map_actor::MapActor::new(EntityId(42), rathena_common::MapId(1), "Actor42".to_string());
        let _slot = slotmap.insert(EntityId(42), actor).await;
        let retrieved = slotmap.get_by_id(EntityId(42)).await;
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().entity_id.0, 42);
    }

    #[tokio::test]
    async fn test_remove_by_id() {
        let slotmap = EntitySlotMap::new();
        let actor = crate::map_actor::MapActor::new(EntityId(7), rathena_common::MapId(3), "Actor7".to_string());
        let _slot = slotmap.insert(EntityId(7), actor).await;

        let removed = slotmap.remove_by_id(EntityId(7)).await;
        assert!(removed.is_some());

        let retrieved = slotmap.get_by_id(EntityId(7)).await;
        assert!(retrieved.is_none());
    }

    #[tokio::test]
    async fn test_len_and_is_empty() {
        let slotmap = EntitySlotMap::new();
        assert!(slotmap.is_empty().await);
        assert_eq!(slotmap.len().await, 0);

        let actor = crate::map_actor::MapActor::new(EntityId(1), rathena_common::MapId(1), "A1".to_string());
        slotmap.insert(EntityId(1), actor).await;

        assert!(!slotmap.is_empty().await);
        assert_eq!(slotmap.len().await, 1);
    }

    #[tokio::test]
    async fn test_get_nonexistent() {
        let slotmap = EntitySlotMap::new();
        let result = slotmap.get_by_id(EntityId(999)).await;
        assert!(result.is_none());
    }

    #[tokio::test]
    async fn test_remove_nonexistent() {
        let slotmap = EntitySlotMap::new();
        let result = slotmap.remove_by_id(EntityId(999)).await;
        assert!(result.is_none());
    }
}
