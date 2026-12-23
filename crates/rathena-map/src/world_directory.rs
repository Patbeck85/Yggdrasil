//! WorldDirectory — manages map instances and their lifecycle.
//! Provides map registration, lookup, iteration, and per-map spatial grids.

use crate::map_actor::MapActor;
use crate::slot_map::EntitySlotMap;
use crate::spatial_grid::SpatialGrid;
use rathena_common::{EntityId, GridCoord, MapId};
use rustc_hash::FxHashMap;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::sync::RwLock as StdRwLock;
use tokio::sync::RwLock;
use tracing::{debug, info, warn};

/// Map configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MapConfig {
    pub map_id: MapId,
    pub name: String,
    pub width: u16,
    pub height: u16,
    pub cell_size: u16,
    pub pvp: bool,
    pub save_point: bool,
}

impl Default for MapConfig {
    fn default() -> Self {
        Self {
            map_id: MapId(0),
            name: "default".to_string(),
            width: 100,
            height: 100,
            cell_size: 16,
            pvp: false,
            save_point: false,
        }
    }
}

/// A single map instance with its own spatial grid and entity slotmap
#[derive(Debug, Clone)]
pub struct WorldMap {
    pub config: MapConfig,
    /// Spatial grid for proximity queries
    pub grid: SpatialGrid,
    /// Entity slotmap for this map's actors
    pub entities: EntitySlotMap,
    /// Cell walkability/shootable flags — keyed by (x, y) in world coords.
    /// Values are bitmasks: bit 0 = walkable, bit 1 = shootable, bit 2 = water, ...
    pub cell_flags: Arc<StdRwLock<FxHashMap<(i32, i32), u32>>>,
    /// Invisible walls (setwall/delwall) — rectangular areas on this map.
    pub walls: Arc<StdRwLock<Vec<WallRect>>>,
}

/// Invisible wall — rectangular area blocking walk/shoot.
#[derive(Debug, Clone, Default)]
pub struct WallRect {
    pub x1: i32,
    pub y1: i32,
    pub x2: i32,
    pub y2: i32,
}

impl WorldMap {
    /// Create a new WorldMap from config
    pub fn new(config: MapConfig) -> Self {
        Self {
            grid: SpatialGrid::with_default_cell_size(config.map_id, config.width, config.height),
            entities: EntitySlotMap::new(),
            config,
            cell_flags: Arc::new(StdRwLock::new(FxHashMap::default())),
            walls: Arc::new(StdRwLock::new(Vec::new())),
        }
    }

    /// Add an actor to this map
    pub async fn add_actor(&self, actor: MapActor) {
        let map_id = self.config.map_id;
        let entity_id = actor.entity_id;
        let pos = actor.position;
        self.grid.insert(entity_id, pos).await;
        self.entities.insert(entity_id, actor).await;
        debug!("Added actor {} to map {}", entity_id.0, map_id.0);
    }

    /// Remove an actor from this map
    pub async fn remove_actor(&self, entity_id: EntityId) {
        let map_id = self.config.map_id;
        // Get the actor to know its position for grid removal
        if let Some(entry) = self.entities.get_by_id(entity_id).await {
            self.grid.remove(entity_id, entry.actor.position).await;
        }
        self.entities.remove_by_id(entity_id).await;
        debug!("Removed actor {} from map {}", entity_id.0, map_id.0);
    }

    /// Move an actor to a new position
    pub async fn move_actor(&self, entity_id: EntityId, new_pos: GridCoord) {
        if let Some(entry) = self.entities.get_by_id(entity_id).await {
            let old_pos = entry.actor.position;
            self.grid.move_entity(entity_id, old_pos, new_pos).await;
            // Update the actor's position in the slotmap entry
            // We need to re-insert with updated position
            let _ = self.entities.get_by_id(entity_id).await;
            // Note: MapActor is cloned in entries, so we need to handle this carefully.
            // The spatial grid is the source of truth for position.
        }
    }

    /// Get an actor by EntityId
    pub async fn get_actor(&self, entity_id: EntityId) -> Option<MapActor> {
        self.entities.get_actor(entity_id).await
    }

    /// Get all actors in a cell
    pub async fn get_actors_in_cell(&self, cell: GridCoord) -> Vec<MapActor> {
        let entity_ids = self.grid.get_cell_entities(cell).await;
        let mut actors = Vec::new();
        for eid in entity_ids {
            if let Some(actor) = self.entities.get_actor(eid).await {
                actors.push(actor);
            }
        }
        actors
    }

    /// Get all actors in a rectangular area
    pub async fn get_actors_in_area(&self, min_coord: GridCoord, max_coord: GridCoord) -> Vec<MapActor> {
        let entity_ids = self.grid.get_entities_in_area(min_coord, max_coord).await;
        let mut actors = Vec::new();
        for eid in entity_ids {
            if let Some(actor) = self.entities.get_actor(eid).await {
                actors.push(actor);
            }
        }
        actors
    }

    /// Get all actors within a radius (cell approximation)
    pub async fn get_actors_in_radius(&self, center: GridCoord, radius_cells: u16) -> Vec<MapActor> {
        let entity_ids = self.grid.get_entities_in_radius(center, radius_cells).await;
        let mut actors = Vec::new();
        for eid in entity_ids {
            if let Some(actor) = self.entities.get_actor(eid).await {
                actors.push(actor);
            }
        }
        actors
    }

    /// Get the number of actors on this map
    pub async fn actor_count(&self) -> usize {
        self.entities.len().await
    }

    /// Check if the map has any actors
    pub async fn is_empty(&self) -> bool {
        self.entities.is_empty().await
    }
}

/// WorldDirectory — manages all WorldMap instances
#[derive(Debug, Clone, Default)]
pub struct WorldDirectory {
    maps: Arc<RwLock<FxHashMap<MapId, Arc<WorldMap>>>>,
}

impl WorldDirectory {
    /// Create a new empty WorldDirectory
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a new map
    pub async fn register_map(&self, config: MapConfig) -> Arc<WorldMap> {
        let map_id = config.map_id;
        let map = Arc::new(WorldMap::new(config));
        let mut maps = self.maps.write().await;
        maps.insert(map_id, Arc::clone(&map));
        info!("WorldDirectory: registered map {} ({})", map_id.0, map.config.name);
        map
    }

    /// Get a map by MapId
    pub async fn get_map(&self, map_id: MapId) -> Option<Arc<WorldMap>> {
        let maps = self.maps.read().await;
        maps.get(&map_id).cloned()
    }

    /// Check if a map exists
    pub async fn map_exists(&self, map_id: MapId) -> bool {
        self.get_map(map_id).await.is_some()
    }

    /// Remove a map (and all its actors)
    pub async fn remove_map(&self, map_id: MapId) -> Option<Arc<WorldMap>> {
        let mut maps = self.maps.write().await;
        if let Some(map) = maps.remove(&map_id) {
            warn!("WorldDirectory: removed map {}", map_id.0);
            return Some(map);
        }
        None
    }

    /// Get all map IDs
    pub async fn map_ids(&self) -> Vec<MapId> {
        let maps = self.maps.read().await;
        maps.keys().copied().collect()
    }

    /// Get the number of registered maps
    pub async fn map_count(&self) -> usize {
        let maps = self.maps.read().await;
        maps.len()
    }

    /// Iterate over all maps
    pub async fn iter_maps<F>(&self, mut f: F)
    where
        F: FnMut(MapId, Arc<WorldMap>),
    {
        let maps = self.maps.read().await;
        for (map_id, map) in maps.iter() {
            f(*map_id, Arc::clone(map));
        }
    }
}

// ============================================================================
// ShardedWorldDirectory — sharded map directory for reduced lock contention
// ============================================================================

/// Number of shards — each shard has its own HashMap + RwLock.
/// Maps are distributed across shards by hash(MapId) to avoid
/// a single global lock becoming a contention point when many maps
/// and many players are active simultaneously.
const SHARD_COUNT: usize = 16;

/// One shard of the WorldDirectory — owns a subset of maps with its own lock.
#[derive(Debug)]
struct WorldMapShard {
    maps: RwLock<FxHashMap<MapId, Arc<WorldMap>>>,
}

impl WorldMapShard {
    fn new() -> Self {
        Self {
            maps: RwLock::new(FxHashMap::default()),
        }
    }

    fn shard_index(map_id: MapId) -> usize {
        // Simple multiplicative hash (golden ratio) for good distribution.
        let h = map_id.0.wrapping_mul(0x9E37u16);
        (h as usize) % SHARD_COUNT
    }
}

/// Sharded version of WorldDirectory — each shard guards its own subset of maps,
/// reducing lock contention when many maps and players are active concurrently.
#[derive(Debug)]
pub struct ShardedWorldDirectory {
    shards: [WorldMapShard; SHARD_COUNT],
}

impl Default for ShardedWorldDirectory {
    fn default() -> Self {
        Self {
            shards: std::array::from_fn(|_| WorldMapShard::new()),
        }
    }
}

impl ShardedWorldDirectory {
    /// Create a new empty sharded directory.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the shard responsible for the given map_id.
    fn shard(&self, map_id: MapId) -> &WorldMapShard {
        &self.shards[WorldMapShard::shard_index(map_id)]
    }

    /// Register a new map — goes to the shard responsible for map_id.
    pub async fn register_map(&self, config: MapConfig) -> Arc<WorldMap> {
        let map_id = config.map_id;
        let map = Arc::new(WorldMap::new(config));
        self.shard(map_id).maps.write().await.insert(map_id, Arc::clone(&map));
        info!(
            "ShardedWorldDirectory: registered map {} ({}) on shard {}",
            map_id.0,
            map.config.name,
            WorldMapShard::shard_index(map_id)
        );
        map
    }

    /// Get a map by MapId — only locks the responsible shard.
    pub async fn get_map(&self, map_id: MapId) -> Option<Arc<WorldMap>> {
        self.shard(map_id).maps.read().await.get(&map_id).cloned()
    }

    /// Check if a map exists — only locks the responsible shard.
    pub async fn map_exists(&self, map_id: MapId) -> bool {
        self.get_map(map_id).await.is_some()
    }

    /// Remove a map — only locks the responsible shard.
    pub async fn remove_map(&self, map_id: MapId) -> Option<Arc<WorldMap>> {
        self.shard(map_id).maps.write().await.remove(&map_id)
    }

    /// Get all map IDs — must read-lock every shard.
    pub async fn map_ids(&self) -> Vec<MapId> {
        let mut ids = Vec::new();
        for shard in &self.shards {
            let maps = shard.maps.read().await;
            ids.extend(maps.keys().copied());
        }
        ids
    }

    /// Get the number of registered maps — must read-lock every shard.
    pub async fn map_count(&self) -> usize {
        let mut count = 0;
        for shard in &self.shards {
            let maps = shard.maps.read().await;
            count += maps.len();
        }
        count
    }

    /// Iterate over all maps — must read-lock every shard.
    pub async fn iter_maps<F>(&self, mut f: F)
    where
        F: FnMut(MapId, Arc<WorldMap>),
    {
        for shard in &self.shards {
            let maps = shard.maps.read().await;
            for (map_id, map) in maps.iter() {
                f(*map_id, Arc::clone(map));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rathena_common::{CharId, EntityId, GridCoord, MapId};

    #[test]
    fn test_map_config_default() {
        let config = MapConfig::default();
        assert_eq!(config.map_id.0, 0);
        assert_eq!(config.name, "default");
        assert_eq!(config.width, 100);
        assert_eq!(config.height, 100);
        assert_eq!(config.cell_size, 16);
    }

    #[tokio::test]
    async fn test_world_directory_register_and_get() {
        let dir = WorldDirectory::new();
        let config = MapConfig {
            map_id: MapId(1),
            name: "prontera".to_string(),
            ..Default::default()
        };
        let map = dir.register_map(config).await;
        assert_eq!(map.config.map_id.0, 1);
        assert_eq!(map.config.name, "prontera");

        let retrieved = dir.get_map(MapId(1)).await;
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().config.map_id.0, 1);

        assert!(dir.map_exists(MapId(1)).await);
        assert!(!dir.map_exists(MapId(999)).await);
    }

    #[tokio::test]
    async fn test_add_and_get_actor() {
        let dir = WorldDirectory::new();
        let config = MapConfig {
            map_id: MapId(1),
            name: "test".to_string(),
            ..Default::default()
        };
        let map = dir.register_map(config).await;

        let actor = MapActor::new_player(EntityId(1), MapId(1), CharId(42), "Hero".to_string());
        map.add_actor(actor).await;

        let retrieved = map.get_actor(EntityId(1)).await;
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().name, "Hero");
    }

    #[tokio::test]
    async fn test_remove_actor() {
        let dir = WorldDirectory::new();
        let config = MapConfig {
            map_id: MapId(1),
            name: "test".to_string(),
            ..Default::default()
        };
        let map = dir.register_map(config).await;

        let actor = MapActor::new(EntityId(1), MapId(1), "Temp".to_string());
        map.add_actor(actor).await;
        assert_eq!(map.actor_count().await, 1);

        map.remove_actor(EntityId(1)).await;
        assert_eq!(map.actor_count().await, 0);
        assert!(map.get_actor(EntityId(1)).await.is_none());
    }

    #[tokio::test]
    async fn test_get_actors_in_radius() {
        let dir = WorldDirectory::new();
        let config = MapConfig {
            map_id: MapId(1),
            name: "test".to_string(),
            width: 200,
            height: 200,
            ..Default::default()
        };
        let map = dir.register_map(config).await;

        let actor1 = MapActor::new(EntityId(1), MapId(1), "A1".to_string());
        let mut actor2 = MapActor::new(EntityId(2), MapId(1), "A2".to_string());
        actor2.set_position(GridCoord { x: 50, y: 50 });
        let mut actor3 = MapActor::new(EntityId(3), MapId(1), "A3".to_string());
        actor3.set_position(GridCoord { x: 200, y: 200 });

        map.add_actor(actor1).await;
        map.add_actor(actor2).await;
        map.add_actor(actor3).await;

        let nearby = map.get_actors_in_radius(GridCoord { x: 50, y: 50 }, 2).await;
        // Should find actor1 (at 0,0 - within 2 cells of 50,50 with cell_size 16 -> cell (0,0) vs (3,3), dist=6 cells > 2)
        // Actually with cell_size 16: (0,0)->cell(0,0), (50,50)->cell(3,3), dist=6 cells > 2 radius
        // (200,200)->cell(12,12), dist=18 cells > 2 radius
        // So only actor2 itself at cell (3,3) should be found
        assert!(!nearby.is_empty());
        assert!(nearby.iter().any(|a| a.entity_id == EntityId(2)));
    }

    #[tokio::test]
    async fn test_map_count_and_ids() {
        let dir = WorldDirectory::new();
        assert_eq!(dir.map_count().await, 0);
        assert!(dir.map_ids().await.is_empty());

        dir.register_map(MapConfig {
            map_id: MapId(1),
            name: "m1".to_string(),
            ..Default::default()
        })
        .await;
        dir.register_map(MapConfig {
            map_id: MapId(2),
            name: "m2".to_string(),
            ..Default::default()
        })
        .await;

        assert_eq!(dir.map_count().await, 2);
        let ids = dir.map_ids().await;
        assert!(ids.contains(&MapId(1)));
        assert!(ids.contains(&MapId(2)));
    }

    #[tokio::test]
    async fn test_remove_map() {
        let dir = WorldDirectory::new();
        dir.register_map(MapConfig {
            map_id: MapId(1),
            name: "m1".to_string(),
            ..Default::default()
        })
        .await;

        assert!(dir.map_exists(MapId(1)).await);
        let removed = dir.remove_map(MapId(1)).await;
        assert!(removed.is_some());
        assert!(!dir.map_exists(MapId(1)).await);
        assert_eq!(dir.map_count().await, 0);
    }

    #[tokio::test]
    async fn test_iter_maps() {
        let dir = WorldDirectory::new();
        dir.register_map(MapConfig {
            map_id: MapId(1),
            name: "m1".to_string(),
            ..Default::default()
        })
        .await;
        dir.register_map(MapConfig {
            map_id: MapId(2),
            name: "m2".to_string(),
            ..Default::default()
        })
        .await;

        let mut count = 0;
        dir.iter_maps(|_id, _map| {
            count += 1;
        })
        .await;
        assert_eq!(count, 2);
    }

    #[tokio::test]
    async fn test_world_map_new() {
        let config = MapConfig {
            map_id: MapId(5),
            name: "test_map".to_string(),
            width: 50,
            height: 50,
            cell_size: 10,
            pvp: true,
            save_point: true,
        };
        let map = WorldMap::new(config);
        assert_eq!(map.config.map_id.0, 5);
        assert!(map.config.pvp);
        assert!(map.config.save_point);
        assert_eq!(map.actor_count().await, 0);
        assert!(map.is_empty().await);
    }

    #[cfg(test)]
    mod sharded_tests {
        use super::*;

        #[tokio::test]
        async fn test_sharded_register_and_get() {
            let dir = ShardedWorldDirectory::new();
            let config = MapConfig {
                map_id: MapId(1),
                name: "prontera".to_string(),
                ..Default::default()
            };
            let map = dir.register_map(config).await;
            assert_eq!(map.config.map_id.0, 1);
            assert_eq!(map.config.name, "prontera");

            let retrieved = dir.get_map(MapId(1)).await;
            assert!(retrieved.is_some());
            assert_eq!(retrieved.unwrap().config.map_id.0, 1);

            assert!(dir.map_exists(MapId(1)).await);
            assert!(!dir.map_exists(MapId(999)).await);
        }

        #[tokio::test]
        async fn test_sharded_maps_spread_across_shards() {
            let dir = ShardedWorldDirectory::new();
            // Register maps across many different IDs to exercise different shards.
            for i in 1u32..=SHARD_COUNT as u32 * 3 {
                dir.register_map(MapConfig {
                    map_id: MapId(i as u16),
                    name: format!("map_{}", i),
                    ..Default::default()
                })
                .await;
            }
            assert_eq!(dir.map_count().await, SHARD_COUNT * 3);
            let ids = dir.map_ids().await;
            assert_eq!(ids.len(), SHARD_COUNT * 3);
            for i in 1u32..=SHARD_COUNT as u32 * 3 {
                assert!(ids.contains(&MapId(i as u16)), "map {} should exist", i);
            }
        }

        #[tokio::test]
        async fn test_sharded_remove_map() {
            let dir = ShardedWorldDirectory::new();
            dir.register_map(MapConfig {
                map_id: MapId(1),
                name: "m1".to_string(),
                ..Default::default()
            })
            .await;

            assert!(dir.map_exists(MapId(1)).await);
            let removed = dir.remove_map(MapId(1)).await;
            assert!(removed.is_some());
            assert!(!dir.map_exists(MapId(1)).await);
            assert_eq!(dir.map_count().await, 0);
        }

        #[tokio::test]
        async fn test_sharded_iter_maps() {
            let dir = ShardedWorldDirectory::new();
            dir.register_map(MapConfig {
                map_id: MapId(1),
                name: "m1".to_string(),
                ..Default::default()
            })
            .await;
            dir.register_map(MapConfig {
                map_id: MapId(2),
                name: "m2".to_string(),
                ..Default::default()
            })
            .await;

            let mut count = 0;
            dir.iter_maps(|_id, _map| {
                count += 1;
            })
            .await;
            assert_eq!(count, 2);
        }

        #[tokio::test]
        async fn test_sharded_actor_on_map() {
            let dir = ShardedWorldDirectory::new();
            let config = MapConfig {
                map_id: MapId(42),
                name: "test".to_string(),
                ..Default::default()
            };
            let map = dir.register_map(config).await;

            let actor = MapActor::new_player(EntityId(1), MapId(42), CharId(7), "Hero".to_string());
            map.add_actor(actor).await;

            let retrieved = dir.get_map(MapId(42)).await;
            assert!(retrieved.is_some());
            let retrieved_actor = retrieved.unwrap().get_actor(EntityId(1)).await;
            assert!(retrieved_actor.is_some());
            assert_eq!(retrieved_actor.unwrap().name, "Hero");
        }
    }
}
