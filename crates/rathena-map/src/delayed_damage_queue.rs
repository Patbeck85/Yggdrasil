//! Delayed damage queue module.
//! Manages delayed damage instances (DOTs, delayed skills, etc.) that
//! apply damage to entities after a configurable delay.

use rathena_common::EntityId;
use serde::{Deserialize, Serialize};
use std::collections::BinaryHeap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::debug;

/// Delayed damage instance
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DelayedDamage {
    /// Unique damage instance ID
    pub damage_id: u32,
    /// Target entity ID
    pub target_id: EntityId,
    /// Source entity ID (who applied the damage)
    pub source_id: Option<EntityId>,
    /// Damage amount to apply
    pub damage: u32,
    /// Damage type
    pub damage_type: crate::battle_formula::DamageType,
    /// Absolute timestamp (ms) when damage should be applied
    pub apply_at_ms: u64,
    /// Whether the damage has been applied
    pub applied: bool,
    /// Whether the damage was cancelled
    pub cancelled: bool,
}

/// Comparison for BinaryHeap (earliest apply_at_ms first)
impl Ord for DelayedDamage {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        // Reverse order: BinaryHeap is max-heap, so we negate for min-heap behavior
        other.apply_at_ms.cmp(&self.apply_at_ms)
    }
}

impl PartialOrd for DelayedDamage {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for DelayedDamage {
    fn eq(&self, other: &Self) -> bool {
        self.damage_id == other.damage_id
    }
}

impl Eq for DelayedDamage {}

/// Delayed damage queue
#[derive(Debug, Clone, Default)]
pub struct DelayedDamageQueue {
    /// Pending damage instances (min-heap by apply_at_ms)
    queue: Arc<RwLock<BinaryHeap<DelayedDamage>>>,
    /// Next damage ID counter
    next_id: Arc<RwLock<u32>>,
}

impl DelayedDamageQueue {
    /// Create a new empty queue
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a delayed damage instance
    #[allow(clippy::arithmetic_side_effects)]
    pub async fn add_damage(
        &self,
        target_id: EntityId,
        source_id: Option<EntityId>,
        damage: u32,
        damage_type: crate::battle_formula::DamageType,
        delay_ms: u32,
        now_ms: u64,
    ) -> u32 {
        let mut next_id = self.next_id.write().await;
        let id = *next_id;
        *next_id = id.wrapping_add(1);

        let damage_instance = DelayedDamage {
            damage_id: id,
            target_id,
            source_id,
            damage,
            damage_type,
            apply_at_ms: now_ms + delay_ms as u64,
            applied: false,
            cancelled: false,
        };

        let mut queue = self.queue.write().await;
        queue.push(damage_instance);

        debug!(
            "Scheduled damage {} to entity {} in {}ms (apply at {})",
            id,
            target_id.0,
            delay_ms,
            now_ms + delay_ms as u64
        );
        id
    }

    /// Get all damage instances due at or before the given time (without removing them)
    pub async fn get_due_damage(&self, now_ms: u64) -> Vec<DelayedDamage> {
        let queue = self.queue.read().await;
        let mut due = Vec::new();

        // BinaryHeap doesn't support efficient iteration in order, so we collect and filter
        for damage in queue.iter() {
            if damage.apply_at_ms <= now_ms && !damage.cancelled && !damage.applied {
                due.push(damage.clone());
            }
        }

        if !due.is_empty() {
            debug!("Retrieved {} due damage instances at {}", due.len(), now_ms);
        }

        due
    }

    /// Mark a damage instance as applied
    pub async fn mark_applied(&self, damage_id: u32) -> bool {
        let mut queue = self.queue.write().await;

        // BinaryHeap doesn't support efficient arbitrary removal, so we rebuild
        let mut temp: Vec<DelayedDamage> = queue.drain().collect();
        let found = temp.iter().any(|d| d.damage_id == damage_id && !d.applied);

        if let Some(d) = temp.iter_mut().find(|d| d.damage_id == damage_id && !d.applied) {
            d.applied = true;
        }

        // Re-insert remaining items
        for d in temp {
            if !d.applied && !d.cancelled {
                queue.push(d);
            }
        }

        found
    }

    /// Cancel a damage instance
    pub async fn cancel_damage(&self, damage_id: u32) -> bool {
        let mut queue = self.queue.write().await;

        let mut temp: Vec<DelayedDamage> = queue.drain().collect();
        let found = temp
            .iter()
            .any(|d| d.damage_id == damage_id && !d.cancelled && !d.applied);

        if let Some(d) = temp
            .iter_mut()
            .find(|d| d.damage_id == damage_id && !d.cancelled && !d.applied)
        {
            d.cancelled = true;
        }

        // Re-insert remaining items
        for d in temp {
            if !d.applied && !d.cancelled {
                queue.push(d);
            }
        }

        found
    }

    /// Cancel all damage for a target entity
    #[allow(clippy::arithmetic_side_effects)]
    pub async fn cancel_all_for_target(&self, target_id: EntityId) -> u32 {
        let mut queue = self.queue.write().await;

        let mut temp: Vec<DelayedDamage> = queue.drain().collect();
        let mut cancelled_count = 0;

        for d in temp.iter_mut() {
            if d.target_id == target_id && !d.cancelled && !d.applied {
                d.cancelled = true;
                cancelled_count += 1;
            }
        }

        // Re-insert remaining items
        for d in temp {
            if !d.applied && !d.cancelled {
                queue.push(d);
            }
        }

        if cancelled_count > 0 {
            debug!(
                "Cancelled {} damage instances for target {}",
                cancelled_count, target_id.0
            );
        }

        cancelled_count
    }

    /// Get pending damage count
    #[allow(clippy::cast_possible_truncation)]
    pub async fn pending_count(&self) -> u32 {
        let queue = self.queue.read().await;
        queue.len() as u32
    }

    /// Get pending damage count for a specific target
    #[allow(clippy::cast_possible_truncation)]
    pub async fn pending_count_for_target(&self, target_id: EntityId) -> u32 {
        let queue = self.queue.read().await;
        queue
            .iter()
            .filter(|d| d.target_id == target_id && !d.cancelled && !d.applied)
            .count() as u32
    }

    /// Clear all pending damage (e.g., on map unload)
    pub async fn clear_all(&self) {
        let mut queue = self.queue.write().await;
        queue.clear();
        debug!("Cleared all delayed damage instances");
    }

    /// Get the next damage ID (for testing/inspection)
    pub async fn next_id(&self) -> u32 {
        let next_id = self.next_id.read().await;
        *next_id
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::cast_possible_truncation)]
mod tests {
    use super::*;
    use rathena_common::EntityId;

    #[test]
    fn test_delayed_damage_creation() {
        let damage = DelayedDamage {
            damage_id: 1,
            target_id: EntityId(42),
            source_id: Some(EntityId(1)),
            damage: 100,
            damage_type: crate::battle_formula::DamageType::Physical,
            apply_at_ms: 5000,
            applied: false,
            cancelled: false,
        };

        assert_eq!(damage.damage_id, 1);
        assert_eq!(damage.target_id.0, 42);
        assert_eq!(damage.source_id.unwrap().0, 1);
        assert_eq!(damage.damage, 100);
        assert!(!damage.applied);
        assert!(!damage.cancelled);
    }

    #[tokio::test]
    async fn test_add_and_get_due_damage() {
        let queue = DelayedDamageQueue::new();
        let now = 10000;

        // Add damage due at 11000 (1 second from now)
        let id1 = queue
            .add_damage(
                EntityId(1),
                Some(EntityId(2)),
                100,
                crate::battle_formula::DamageType::Physical,
                1000,
                now,
            )
            .await;

        // Add damage due at 15000 (5 seconds from now)
        let _id2 = queue
            .add_damage(
                EntityId(1),
                Some(EntityId(2)),
                200,
                crate::battle_formula::DamageType::Magical,
                5000,
                now,
            )
            .await;

        // At now + 500ms, nothing should be due
        let due = queue.get_due_damage(now + 500).await;
        assert!(due.is_empty());

        // At now + 1000ms, first damage should be due
        let due = queue.get_due_damage(now + 1000).await;
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].damage_id, id1);
        assert_eq!(due[0].damage, 100);

        // At now + 5000ms, both should be due
        let due = queue.get_due_damage(now + 5000).await;
        assert_eq!(due.len(), 2);
    }

    #[tokio::test]
    async fn test_mark_applied() {
        let queue = DelayedDamageQueue::new();
        let id = queue
            .add_damage(
                EntityId(1),
                None,
                50,
                crate::battle_formula::DamageType::Physical,
                1000,
                10000,
            )
            .await;

        assert!(queue.mark_applied(id).await);
        assert!(!queue.mark_applied(id).await); // Already applied
    }

    #[tokio::test]
    async fn test_cancel_damage() {
        let queue = DelayedDamageQueue::new();
        let id = queue
            .add_damage(
                EntityId(1),
                None,
                50,
                crate::battle_formula::DamageType::Physical,
                1000,
                10000,
            )
            .await;

        assert!(queue.cancel_damage(id).await);
        assert!(!queue.cancel_damage(id).await); // Already cancelled
    }

    #[tokio::test]
    async fn test_cancel_all_for_target() {
        let queue = DelayedDamageQueue::new();

        queue
            .add_damage(
                EntityId(1),
                None,
                50,
                crate::battle_formula::DamageType::Physical,
                1000,
                10000,
            )
            .await;
        queue
            .add_damage(
                EntityId(1),
                None,
                100,
                crate::battle_formula::DamageType::Magical,
                2000,
                10000,
            )
            .await;
        queue
            .add_damage(
                EntityId(2),
                None,
                200,
                crate::battle_formula::DamageType::Physical,
                3000,
                10000,
            )
            .await;

        assert_eq!(queue.pending_count().await, 3);
        let cancelled = queue.cancel_all_for_target(EntityId(1)).await;
        assert_eq!(cancelled, 2);
        assert_eq!(queue.pending_count().await, 1);
    }

    #[tokio::test]
    async fn test_pending_count() {
        let queue = DelayedDamageQueue::new();
        assert_eq!(queue.pending_count().await, 0);

        queue
            .add_damage(
                EntityId(1),
                None,
                50,
                crate::battle_formula::DamageType::Physical,
                1000,
                10000,
            )
            .await;
        assert_eq!(queue.pending_count().await, 1);

        queue
            .add_damage(
                EntityId(2),
                None,
                100,
                crate::battle_formula::DamageType::Magical,
                2000,
                10000,
            )
            .await;
        assert_eq!(queue.pending_count().await, 2);
    }

    #[tokio::test]
    async fn test_pending_count_for_target() {
        let queue = DelayedDamageQueue::new();

        queue
            .add_damage(
                EntityId(1),
                None,
                50,
                crate::battle_formula::DamageType::Physical,
                1000,
                10000,
            )
            .await;
        queue
            .add_damage(
                EntityId(1),
                None,
                100,
                crate::battle_formula::DamageType::Magical,
                2000,
                10000,
            )
            .await;
        queue
            .add_damage(
                EntityId(2),
                None,
                200,
                crate::battle_formula::DamageType::Physical,
                3000,
                10000,
            )
            .await;

        assert_eq!(queue.pending_count_for_target(EntityId(1)).await, 2);
        assert_eq!(queue.pending_count_for_target(EntityId(2)).await, 1);
        assert_eq!(queue.pending_count_for_target(EntityId(99)).await, 0);
    }

    #[tokio::test]
    async fn test_clear_all() {
        let queue = DelayedDamageQueue::new();

        queue
            .add_damage(
                EntityId(1),
                None,
                50,
                crate::battle_formula::DamageType::Physical,
                1000,
                10000,
            )
            .await;
        queue
            .add_damage(
                EntityId(2),
                None,
                100,
                crate::battle_formula::DamageType::Magical,
                2000,
                10000,
            )
            .await;

        assert_eq!(queue.pending_count().await, 2);
        queue.clear_all().await;
        assert_eq!(queue.pending_count().await, 0);
    }

    #[tokio::test]
    async fn test_next_id_increments() {
        let queue = DelayedDamageQueue::new();

        let id1 = queue
            .add_damage(
                EntityId(1),
                None,
                50,
                crate::battle_formula::DamageType::Physical,
                1000,
                10000,
            )
            .await;
        let _id2 = queue
            .add_damage(
                EntityId(2),
                None,
                100,
                crate::battle_formula::DamageType::Magical,
                2000,
                10000,
            )
            .await;

        assert_eq!(_id2, id1.wrapping_add(1));
    }

    #[test]
    fn test_delayed_damage_serialization() {
        let damage = DelayedDamage {
            damage_id: 1,
            target_id: EntityId(42),
            source_id: None,
            damage: 100,
            damage_type: crate::battle_formula::DamageType::Physical,
            apply_at_ms: 5000,
            applied: false,
            cancelled: false,
        };

        let json = serde_json::to_string(&damage).unwrap();
        assert!(json.contains("100"));
        assert!(json.contains("5000"));

        let deserialized: DelayedDamage = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.damage_id, 1);
        assert_eq!(deserialized.damage, 100);
    }

    #[test]
    fn test_damage_type_serialization() {
        assert_eq!(
            serde_json::to_string(&crate::battle_formula::DamageType::Physical).unwrap(),
            "\"Physical\""
        );
        assert_eq!(
            serde_json::to_string(&crate::battle_formula::DamageType::Magical).unwrap(),
            "\"Magical\""
        );
        assert_eq!(
            serde_json::to_string(&crate::battle_formula::DamageType::Pure).unwrap(),
            "\"Pure\""
        );
        assert_eq!(
            serde_json::to_string(&crate::battle_formula::DamageType::Heal).unwrap(),
            "\"Heal\""
        );
    }

    #[test]
    fn test_damage_result_heap_ordering() {
        // BinaryHeap should return earliest apply_at_ms first
        let mut heap: BinaryHeap<DelayedDamage> = BinaryHeap::new();

        let d1 = DelayedDamage {
            damage_id: 1,
            target_id: EntityId(1),
            source_id: None,
            damage: 10,
            damage_type: crate::battle_formula::DamageType::Physical,
            apply_at_ms: 10000,
            applied: false,
            cancelled: false,
        };
        let d2 = DelayedDamage {
            damage_id: 2,
            target_id: EntityId(2),
            source_id: None,
            damage: 20,
            damage_type: crate::battle_formula::DamageType::Magical,
            apply_at_ms: 5000,
            applied: false,
            cancelled: false,
        };
        let d3 = DelayedDamage {
            damage_id: 3,
            target_id: EntityId(3),
            source_id: None,
            damage: 30,
            damage_type: crate::battle_formula::DamageType::Pure,
            apply_at_ms: 15000,
            applied: false,
            cancelled: false,
        };

        heap.push(d1);
        heap.push(d2);
        heap.push(d3);

        // Should pop in order: 5000, 10000, 15000
        assert_eq!(heap.pop().unwrap().damage_id, 2);
        assert_eq!(heap.pop().unwrap().damage_id, 1);
        assert_eq!(heap.pop().unwrap().damage_id, 3);
    }
}
