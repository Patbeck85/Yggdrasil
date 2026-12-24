//! Instances module — map instance/dungeon management.
//! Manages instanced maps (dungeons, battlegrounds, etc.) where each
//! instance is an isolated copy of a map with its own set of players.

use rathena_common::{EntityId, MapId};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{debug, info};

/// Instance type — what kind of instance this is
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InstanceType {
    /// Dungeon instance — PvE content for a party
    Dungeon,
    /// Battleground instance — PvP content
    Battleground,
    /// WoE (War of Emperium) instance — guild vs guild
    WarOfEmperium,
    /// Quest instance — single player or small group quest
    Quest,
    /// Private instance — player-created private map
    Private,
}

/// Instance status
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InstanceStatus {
    /// Instance is being created
    Creating,
    /// Instance is active and accepting players
    Active,
    /// Instance is in progress (combat started)
    InProgress,
    /// Instance is completed
    Completed,
    /// Instance is expired/closed
    Expired,
    /// Instance is being destroyed
    Destroying,
}

/// Instance configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstanceConfig {
    /// Base map ID this instance is based on
    pub base_map_id: MapId,
    /// Type of instance
    pub instance_type: InstanceType,
    /// Maximum number of players
    pub max_players: u32,
    /// Instance duration in seconds (None = no limit)
    pub duration_secs: Option<u64>,
    /// Whether players can enter after creation
    pub open_entry: bool,
    /// Minimum level required
    pub min_level: u16,
    /// Maximum level allowed
    pub max_level: Option<u16>,
}

impl Default for InstanceConfig {
    fn default() -> Self {
        Self {
            base_map_id: MapId(0),
            instance_type: InstanceType::Dungeon,
            max_players: 12,
            duration_secs: Some(3600),
            open_entry: true,
            min_level: 1,
            max_level: None,
        }
    }
}

/// Map instance — an isolated copy of a map
#[derive(Debug, Clone)]
pub struct MapInstance {
    /// Unique instance ID
    pub instance_id: u32,
    /// Instance configuration
    pub config: InstanceConfig,
    /// Current status
    pub status: InstanceStatus,
    /// Entity IDs of players in this instance
    pub players: Vec<EntityId>,
    /// Entity IDs of mobs/NPCs in this instance
    pub npcs: Vec<EntityId>,
    /// Timestamp when the instance was created (Unix epoch seconds)
    pub created_at: u64,
    /// Timestamp when the instance expires (if duration limited)
    pub expires_at: Option<u64>,
    /// Timestamp when the last player left the instance (for idle cleanup)
    pub last_player_left_at: Option<u64>,
    /// Whether the instance is cleared/completed
    pub cleared: bool,
}

impl MapInstance {
    /// Check if the instance is expired
    pub fn is_expired(&self, now: u64) -> bool {
        match self.expires_at {
            Some(expires) => now >= expires,
            None => false,
        }
    }

    /// Check if the instance is full
    pub fn is_full(&self) -> bool {
        self.players.len() as u64 >= self.config.max_players as u64
    }

    /// Get the number of players in the instance
    pub fn player_count(&self) -> usize {
        self.players.len()
    }

    /// Check if a player is in the instance
    pub fn has_player(&self, entity_id: EntityId) -> bool {
        self.players.contains(&entity_id)
    }

    /// Get remaining time in seconds
    pub fn remaining_time_secs(&self, now: u64) -> Option<u64> {
        match self.expires_at {
            Some(expires) if now < expires => Some(expires.saturating_sub(now)),
            _ => None,
        }
    }

    /// Get the base map ID
    pub fn base_map_id(&self) -> MapId {
        self.config.base_map_id
    }
}

/// Instance manager — manages all map instances
#[derive(Debug, Clone, Default)]
pub struct InstanceManager {
    /// All active instances
    pub instances: Arc<RwLock<HashMap<u32, MapInstance>>>,
    /// Next available instance ID
    pub next_id: Arc<RwLock<u32>>,
}

impl InstanceManager {
    /// Create a new empty InstanceManager
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a new instance and return its ID
    pub async fn create_instance(&self, config: InstanceConfig, now: u64) -> u32 {
        let mut next_id = self.next_id.write().await;
        let id = *next_id;
        *next_id = id.wrapping_add(1);

        let expires_at = config.duration_secs.map(|d| now.saturating_add(d));

        let instance = MapInstance {
            instance_id: id,
            config: config.clone(),
            status: InstanceStatus::Creating,
            players: Vec::new(),
            npcs: Vec::new(),
            created_at: now,
            expires_at,
            last_player_left_at: None,
            cleared: false,
        };

        let mut instances = self.instances.write().await;
        instances.insert(id, instance);

        info!(
            "Created instance {} for map {} (type: {:?})",
            id, config.base_map_id.0, config.instance_type
        );
        id
    }

    /// Destroy an instance by ID
    pub async fn destroy_instance(&self, instance_id: u32) -> Option<MapInstance> {
        let mut instances = self.instances.write().await;
        let removed = instances.remove(&instance_id);
        if removed.is_some() {
            debug!("Destroyed instance {}", instance_id);
        }
        removed
    }

    /// Get an instance by ID
    pub async fn get_instance(&self, instance_id: u32) -> Option<MapInstance> {
        let instances = self.instances.read().await;
        instances.get(&instance_id).cloned()
    }

    /// Add a player to an instance
    pub async fn add_player(&self, instance_id: u32, entity_id: EntityId) -> bool {
        let mut instances = self.instances.write().await;
        if let Some(instance) = instances.get_mut(&instance_id) {
            if instance.is_full() {
                return false;
            }
            if instance.has_player(entity_id) {
                return true; // Already in instance
            }
            instance.players.push(entity_id);
            instance.status = InstanceStatus::Active;
            debug!("Added player {} to instance {}", entity_id.0, instance_id);
            true
        } else {
            false
        }
    }

    /// Remove a player from an instance
    pub async fn remove_player(&self, instance_id: u32, entity_id: EntityId) -> bool {
        let mut instances = self.instances.write().await;
        if let Some(instance) = instances.get_mut(&instance_id) {
            instance.players.retain(|e| *e != entity_id);
            debug!("Removed player {} from instance {}", entity_id.0, instance_id);
            true
        } else {
            false
        }
    }

    /// Add an NPC to an instance
    pub async fn add_npc(&self, instance_id: u32, entity_id: EntityId) -> bool {
        let mut instances = self.instances.write().await;
        if let Some(instance) = instances.get_mut(&instance_id) {
            if !instance.npcs.contains(&entity_id) {
                instance.npcs.push(entity_id);
            }
            debug!("Added NPC {} to instance {}", entity_id.0, instance_id);
            true
        } else {
            false
        }
    }

    /// Remove an NPC from an instance
    pub async fn remove_npc(&self, instance_id: u32, entity_id: EntityId) -> bool {
        let mut instances = self.instances.write().await;
        if let Some(instance) = instances.get_mut(&instance_id) {
            instance.npcs.retain(|e| *e != entity_id);
            debug!("Removed NPC {} from instance {}", entity_id.0, instance_id);
            true
        } else {
            false
        }
    }

    /// Get all instances of a given type
    pub async fn get_instances_by_type(&self, instance_type: InstanceType) -> Vec<MapInstance> {
        let instances = self.instances.read().await;
        instances
            .values()
            .filter(|i| i.config.instance_type == instance_type)
            .cloned()
            .collect()
    }

    /// Get all active instances
    pub async fn get_active_instances(&self) -> Vec<MapInstance> {
        let instances = self.instances.read().await;
        instances
            .values()
            .filter(|i| i.status == InstanceStatus::Active || i.status == InstanceStatus::InProgress)
            .cloned()
            .collect()
    }

    /// Get all expired instances
    pub async fn get_expired_instances(&self, now: u64) -> Vec<MapInstance> {
        let instances = self.instances.read().await;
        instances.values().filter(|i| i.is_expired(now)).cloned().collect()
    }

    /// Get instance count
    pub async fn instance_count(&self) -> usize {
        let instances = self.instances.read().await;
        instances.len()
    }

    /// Mark an instance as cleared
    pub async fn mark_cleared(&self, instance_id: u32) -> bool {
        let mut instances = self.instances.write().await;
        if let Some(instance) = instances.get_mut(&instance_id) {
            instance.cleared = true;
            instance.status = InstanceStatus::Completed;
            debug!("Instance {} marked as cleared", instance_id);
            true
        } else {
            false
        }
    }

    /// Update instance status
    pub async fn update_status(&self, instance_id: u32, status: InstanceStatus) -> bool {
        let mut instances = self.instances.write().await;
        if let Some(instance) = instances.get_mut(&instance_id) {
            instance.status = status;
            true
        } else {
            false
        }
    }

    /// Iterate over all instances
    pub async fn iter_instances<F>(&self, mut f: F)
    where
        F: FnMut(u32, &MapInstance),
    {
        let instances = self.instances.read().await;
        for (id, instance) in instances.iter() {
            f(*id, instance);
        }
    }
}
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_fun_call,
    clippy::panic,
    clippy::indexing_slicing,
    unused_imports
)]
mod tests {
    use super::*;
    use rathena_common::{EntityId, MapId};

    #[test]
    fn test_instance_config_default() {
        let config = InstanceConfig::default();
        assert_eq!(config.base_map_id, MapId(0));
        assert_eq!(config.instance_type, InstanceType::Dungeon);
        assert_eq!(config.max_players, 12);
        assert_eq!(config.duration_secs, Some(3600));
        assert!(config.open_entry);
        assert_eq!(config.min_level, 1);
        assert_eq!(config.max_level, None);
    }

    #[test]
    fn test_instance_is_expired() {
        let instance = MapInstance {
            instance_id: 1,
            config: InstanceConfig {
                base_map_id: MapId(1),
                instance_type: InstanceType::Dungeon,
                max_players: 5,
                duration_secs: Some(100),
                open_entry: true,
                min_level: 1,
                max_level: None,
            },
            status: InstanceStatus::Active,
            players: vec![],
            npcs: vec![],
            created_at: 1000,
            expires_at: Some(1100),
            last_player_left_at: None,
            cleared: false,
        };

        assert!(!instance.is_expired(1050));
        assert!(instance.is_expired(1100));
        assert!(instance.is_expired(2000));
    }

    #[test]
    fn test_instance_no_expiry() {
        let instance = MapInstance {
            instance_id: 1,
            config: InstanceConfig {
                base_map_id: MapId(1),
                instance_type: InstanceType::Private,
                max_players: 1,
                duration_secs: None,
                open_entry: true,
                min_level: 1,
                max_level: None,
            },
            status: InstanceStatus::Active,
            players: vec![],
            npcs: vec![],
            created_at: 1000,
            expires_at: None,
            last_player_left_at: None,
            cleared: false,
        };

        assert!(!instance.is_expired(5000));
        assert_eq!(instance.remaining_time_secs(500), None);
    }

    #[test]
    fn test_instance_is_full() {
        let instance = MapInstance {
            instance_id: 1,
            config: InstanceConfig {
                base_map_id: MapId(1),
                instance_type: InstanceType::Dungeon,
                max_players: 2,
                duration_secs: Some(3600),
                open_entry: true,
                min_level: 1,
                max_level: None,
            },
            status: InstanceStatus::Active,
            players: vec![EntityId(1), EntityId(2)],
            npcs: vec![],
            created_at: 1000,
            expires_at: Some(4600),
            last_player_left_at: None,
            cleared: false,
        };

        assert!(instance.is_full());
        assert!(instance.has_player(EntityId(1)));
        assert!(instance.has_player(EntityId(2)));
        assert!(!instance.has_player(EntityId(3)));
    }

    #[test]
    fn test_instance_remaining_time() {
        let instance = MapInstance {
            instance_id: 1,
            config: InstanceConfig {
                base_map_id: MapId(1),
                instance_type: InstanceType::Dungeon,
                max_players: 5,
                duration_secs: Some(3600),
                open_entry: true,
                min_level: 1,
                max_level: None,
            },
            status: InstanceStatus::Active,
            players: vec![],
            npcs: vec![],
            created_at: 1000,
            expires_at: Some(4600),
            last_player_left_at: None,
            cleared: false,
        };

        assert_eq!(instance.remaining_time_secs(1000), Some(3600));
        assert_eq!(instance.remaining_time_secs(2000), Some(2600));
        assert_eq!(instance.remaining_time_secs(5000), None); // expired
    }

    #[tokio::test]
    async fn test_create_and_get_instance() {
        let manager = InstanceManager::new();
        let config = InstanceConfig {
            base_map_id: MapId(1),
            instance_type: InstanceType::Dungeon,
            max_players: 5,
            duration_secs: Some(3600),
            open_entry: true,
            min_level: 1,
            max_level: None,
        };
        let id = manager.create_instance(config, 1000).await;
        assert_eq!(id, 0);

        let instance = manager.get_instance(id).await;
        assert!(instance.is_some());
        let instance = instance.unwrap();
        assert_eq!(instance.instance_id, 0);
        assert_eq!(instance.status, InstanceStatus::Creating);
    }

    #[tokio::test]
    async fn test_add_and_remove_player() {
        let manager = InstanceManager::new();
        let config = InstanceConfig::default();
        let id = manager.create_instance(config, 1000).await;

        assert!(manager.add_player(id, EntityId(1)).await);
        assert!(manager.add_player(id, EntityId(2)).await);
        assert!(manager.get_instance(id).await.unwrap().has_player(EntityId(1)));

        assert!(manager.remove_player(id, EntityId(1)).await);
        assert!(!manager.get_instance(id).await.unwrap().has_player(EntityId(1)));
        assert!(manager.get_instance(id).await.unwrap().has_player(EntityId(2)));
    }

    #[tokio::test]
    async fn test_instance_full() {
        let manager = InstanceManager::new();
        let config = InstanceConfig {
            base_map_id: MapId(1),
            instance_type: InstanceType::Dungeon,
            max_players: 1,
            duration_secs: Some(3600),
            open_entry: true,
            min_level: 1,
            max_level: None,
        };
        let id = manager.create_instance(config, 1000).await;

        assert!(manager.add_player(id, EntityId(1)).await);
        assert!(!manager.add_player(id, EntityId(2)).await); // Full
    }

    #[tokio::test]
    async fn test_add_npc() {
        let manager = InstanceManager::new();
        let config = InstanceConfig::default();
        let id = manager.create_instance(config, 1000).await;

        assert!(manager.add_npc(id, EntityId(100)).await);
        assert!(manager.add_npc(id, EntityId(101)).await);

        let instance = manager.get_instance(id).await.unwrap();
        assert_eq!(instance.npcs.len(), 2);
        assert!(instance.npcs.contains(&EntityId(100)));
        assert!(instance.npcs.contains(&EntityId(101)));
    }

    #[tokio::test]
    async fn test_destroy_instance() {
        let manager = InstanceManager::new();
        let config = InstanceConfig::default();
        let id = manager.create_instance(config, 1000).await;

        assert!(manager.get_instance(id).await.is_some());
        let removed = manager.destroy_instance(id).await;
        assert!(removed.is_some());
        assert!(manager.get_instance(id).await.is_none());
    }

    #[tokio::test]
    async fn test_get_instances_by_type() {
        let manager = InstanceManager::new();

        let dungeon_config = InstanceConfig {
            base_map_id: MapId(1),
            instance_type: InstanceType::Dungeon,
            max_players: 5,
            duration_secs: Some(3600),
            open_entry: true,
            min_level: 1,
            max_level: None,
        };
        let pvp_config = InstanceConfig {
            base_map_id: MapId(2),
            instance_type: InstanceType::Battleground,
            max_players: 10,
            duration_secs: Some(1800),
            open_entry: true,
            min_level: 1,
            max_level: None,
        };

        manager.create_instance(dungeon_config, 1000).await;
        manager.create_instance(pvp_config, 1000).await;
        manager
            .create_instance(
                InstanceConfig {
                    base_map_id: MapId(1),
                    instance_type: InstanceType::Dungeon,
                    max_players: 5,
                    duration_secs: Some(3600),
                    open_entry: true,
                    min_level: 1,
                    max_level: None,
                },
                1000,
            )
            .await;

        let dungeons = manager.get_instances_by_type(InstanceType::Dungeon).await;
        assert_eq!(dungeons.len(), 2);

        let pvp = manager.get_instances_by_type(InstanceType::Battleground).await;
        assert_eq!(pvp.len(), 1);
    }

    #[tokio::test]
    async fn test_get_expired_instances() {
        let manager = InstanceManager::new();

        let active_config = InstanceConfig {
            base_map_id: MapId(1),
            instance_type: InstanceType::Dungeon,
            max_players: 5,
            duration_secs: Some(3600),
            open_entry: true,
            min_level: 1,
            max_level: None,
        };
        let expired_config = InstanceConfig {
            base_map_id: MapId(2),
            instance_type: InstanceType::Dungeon,
            max_players: 5,
            duration_secs: Some(100),
            open_entry: true,
            min_level: 1,
            max_level: None,
        };

        manager.create_instance(active_config, 1000).await;
        manager.create_instance(expired_config, 1000).await;

        let expired = manager.get_expired_instances(2000).await;
        assert_eq!(expired.len(), 1);
        assert_eq!(expired.first().unwrap().base_map_id(), MapId(2));
    }

    #[tokio::test]
    async fn test_mark_cleared() {
        let manager = InstanceManager::new();
        let config = InstanceConfig::default();
        let id = manager.create_instance(config, 1000).await;

        assert!(manager.mark_cleared(id).await);
        let instance = manager.get_instance(id).await.unwrap();
        assert!(instance.cleared);
        assert_eq!(instance.status, InstanceStatus::Completed);
    }

    #[tokio::test]
    async fn test_instance_count() {
        let manager = InstanceManager::new();
        assert_eq!(manager.instance_count().await, 0);

        let config = InstanceConfig::default();
        manager.create_instance(config.clone(), 1000).await;
        manager.create_instance(config, 1000).await;

        assert_eq!(manager.instance_count().await, 2);
    }
}
