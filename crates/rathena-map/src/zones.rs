//! Zones module — map zone/region management.
//! Defines rectangular regions within a map with properties such as
//! safe zones, damage zones, warp zones, and no-build areas.

use rathena_common::GridCoord;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::debug;

/// Zone type — what kind of zone this is
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ZoneType {
    /// Safe zone — no combat or damage
    Safe,
    /// Damage zone — periodic damage (lava, poison, etc.)
    Damage,
    /// Warp zone — teleports players to another map/position
    Warp,
    /// No-build zone — players cannot place objects
    NoBuild,
    /// Restricted zone — only certain players can enter
    Restricted,
    /// PVP zone — combat is allowed
    PvP,
    /// Healing zone — periodic HP/SP regeneration
    Healing,
    /// Silent zone — no chat or skill announcements
    Silent,
}

/// Zone definition — a rectangular region on a map
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Zone {
    /// Unique zone identifier
    pub zone_id: u32,
    /// Zone name for debugging
    pub name: String,
    /// Zone type
    pub zone_type: ZoneType,
    /// Top-left corner of the zone
    pub min: GridCoord,
    /// Bottom-right corner of the zone (inclusive)
    pub max: GridCoord,
    /// Damage amount per tick (for Damage zones)
    pub damage_per_tick: u32,
    /// Tick interval in milliseconds (for Damage/Healing zones)
    pub tick_interval_ms: u32,
    /// Target map ID for warp zones
    pub warp_target_map: Option<u16>,
    /// Target position for warp zones
    pub warp_target_pos: Option<GridCoord>,
    /// Healing amount per tick (for Healing zones)
    pub heal_per_tick: u32,
    /// Zone is active
    pub active: bool,
}

impl Zone {
    /// Check if a coordinate is within this zone
    pub fn contains(&self, coord: GridCoord) -> bool {
        coord.x >= self.min.x && coord.x <= self.max.x && coord.y >= self.min.y && coord.y <= self.max.y
    }

    /// Get the zone's width in grid units
    pub fn width(&self) -> u16 {
        self.max.x.saturating_sub(self.min.x).saturating_add(1)
    }

    /// Get the zone's height in grid units
    pub fn height(&self) -> u16 {
        self.max.y.saturating_sub(self.min.y).saturating_add(1)
    }

    /// Get the zone's area in grid units
    pub fn area(&self) -> u32 {
        (self.width().cast_signed())
            .saturating_mul(self.height().cast_signed())
            .try_into()
            .unwrap_or(0)
    }
}

/// Zone manager — manages all zones on a map
#[derive(Debug, Clone, Default)]
pub struct ZoneManager {
    zones: Arc<RwLock<HashMap<u32, Zone>>>,
    /// Next available zone ID
    next_id: Arc<RwLock<u32>>,
}

impl ZoneManager {
    /// Create a new empty ZoneManager
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a new zone and return its assigned ID
    pub async fn add_zone(&self, mut zone: Zone) -> u32 {
        let mut next_id = self.next_id.write().await;
        let id = *next_id;
        zone.zone_id = id;
        *next_id = id.wrapping_add(1);

        let mut zones = self.zones.write().await;
        zones.insert(id, zone);

        debug!("Added zone {} to map", id);
        id
    }

    /// Add a zone with a specific ID
    pub async fn add_zone_with_id(&self, id: u32, zone: Zone) {
        let mut zones = self.zones.write().await;
        zones.insert(id, zone);
        debug!("Added zone {} with explicit ID", id);
    }

    /// Remove a zone by ID
    pub async fn remove_zone(&self, id: u32) -> Option<Zone> {
        let mut zones = self.zones.write().await;
        let removed = zones.remove(&id);
        if removed.is_some() {
            debug!("Removed zone {}", id);
        }
        removed
    }

    /// Get a zone by ID
    pub async fn get_zone(&self, id: u32) -> Option<Zone> {
        let zones = self.zones.read().await;
        zones.get(&id).cloned()
    }

    /// Find all zones that contain a given coordinate
    pub async fn find_zones_at(&self, coord: GridCoord) -> Vec<Zone> {
        let zones = self.zones.read().await;
        zones
            .values()
            .filter(|z| z.active && z.contains(coord))
            .cloned()
            .collect()
    }

    /// Get all zones on the map
    pub async fn get_all_zones(&self) -> Vec<Zone> {
        let zones = self.zones.read().await;
        zones.values().cloned().collect()
    }

    /// Get the count of zones
    pub async fn zone_count(&self) -> usize {
        let zones = self.zones.read().await;
        zones.len()
    }

    /// Check if a coordinate is in a safe zone
    pub async fn is_safe_zone(&self, coord: GridCoord) -> bool {
        let zones = self.zones.read().await;
        zones
            .values()
            .any(|z| z.active && z.contains(coord) && z.zone_type == ZoneType::Safe)
    }

    /// Check if a coordinate is in a damage zone
    pub async fn is_damage_zone(&self, coord: GridCoord) -> bool {
        let zones = self.zones.read().await;
        zones
            .values()
            .any(|z| z.active && z.contains(coord) && z.zone_type == ZoneType::Damage)
    }

    /// Get damage per tick at a coordinate (if in a damage zone)
    pub async fn get_damage_at(&self, coord: GridCoord) -> Option<u32> {
        let zones = self.zones.read().await;
        zones.values().find_map(|z| {
            if z.active && z.contains(coord) && z.zone_type == ZoneType::Damage {
                Some(z.damage_per_tick)
            } else {
                None
            }
        })
    }

    /// Get healing per tick at a coordinate (if in a healing zone)
    pub async fn get_heal_at(&self, coord: GridCoord) -> Option<u32> {
        let zones = self.zones.read().await;
        zones.values().find_map(|z| {
            if z.active && z.contains(coord) && z.zone_type == ZoneType::Healing {
                Some(z.heal_per_tick)
            } else {
                None
            }
        })
    }

    /// Set a zone's active state
    pub async fn set_zone_active(&self, id: u32, active: bool) -> bool {
        let mut zones = self.zones.write().await;
        if let Some(zone) = zones.get_mut(&id) {
            zone.active = active;
            debug!("Zone {} active set to {}", id, active);
            true
        } else {
            false
        }
    }

    /// Iterate over all zones
    pub async fn iter_zones<F>(&self, mut f: F)
    where
        F: FnMut(u32, &Zone),
    {
        let zones = self.zones.read().await;
        for (id, zone) in zones.iter() {
            f(*id, zone);
        }
    }
}
#[cfg(test)]
#[allow(clippy::unwrap_used, unused_imports)]
mod tests {
    use super::*;
    use rathena_common::GridCoord;

    #[test]
    fn test_zone_contains() {
        let zone = Zone {
            zone_id: 1,
            name: "test_zone".to_string(),
            zone_type: ZoneType::Safe,
            min: GridCoord { x: 10, y: 10 },
            max: GridCoord { x: 20, y: 20 },
            damage_per_tick: 0,
            tick_interval_ms: 1000,
            warp_target_map: None,
            warp_target_pos: None,
            heal_per_tick: 0,
            active: true,
        };

        assert!(zone.contains(GridCoord { x: 10, y: 10 }));
        assert!(zone.contains(GridCoord { x: 15, y: 15 }));
        assert!(zone.contains(GridCoord { x: 20, y: 20 }));
        assert!(!zone.contains(GridCoord { x: 9, y: 10 }));
        assert!(!zone.contains(GridCoord { x: 10, y: 9 }));
        assert!(!zone.contains(GridCoord { x: 21, y: 20 }));
        assert!(!zone.contains(GridCoord { x: 20, y: 21 }));
    }

    #[test]
    fn test_zone_dimensions() {
        let zone = Zone {
            zone_id: 1,
            name: "test".to_string(),
            zone_type: ZoneType::Safe,
            min: GridCoord { x: 0, y: 0 },
            max: GridCoord { x: 9, y: 9 },
            damage_per_tick: 0,
            tick_interval_ms: 1000,
            warp_target_map: None,
            warp_target_pos: None,
            heal_per_tick: 0,
            active: true,
        };

        assert_eq!(zone.width(), 10);
        assert_eq!(zone.height(), 10);
        assert_eq!(zone.area(), 100);
    }

    #[tokio::test]
    async fn test_add_and_get_zone() {
        let manager = ZoneManager::new();
        let zone = Zone {
            zone_id: 0,
            name: "prt_gate".to_string(),
            zone_type: ZoneType::Warp,
            min: GridCoord { x: 150, y: 100 },
            max: GridCoord { x: 160, y: 110 },
            damage_per_tick: 0,
            tick_interval_ms: 1000,
            warp_target_map: Some(2),
            warp_target_pos: Some(GridCoord { x: 50, y: 50 }),
            heal_per_tick: 0,
            active: true,
        };
        let id = manager.add_zone(zone).await;
        assert_eq!(id, 0);

        let retrieved = manager.get_zone(id).await;
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().name, "prt_gate");
    }

    #[tokio::test]
    async fn test_find_zones_at() {
        let manager = ZoneManager::new();
        let zone1 = Zone {
            zone_id: 0,
            name: "zone1".to_string(),
            zone_type: ZoneType::Safe,
            min: GridCoord { x: 0, y: 0 },
            max: GridCoord { x: 10, y: 10 },
            damage_per_tick: 0,
            tick_interval_ms: 1000,
            warp_target_map: None,
            warp_target_pos: None,
            heal_per_tick: 0,
            active: true,
        };
        let zone2 = Zone {
            zone_id: 0,
            name: "zone2".to_string(),
            zone_type: ZoneType::Damage,
            min: GridCoord { x: 5, y: 5 },
            max: GridCoord { x: 15, y: 15 },
            damage_per_tick: 10,
            tick_interval_ms: 1000,
            warp_target_map: None,
            warp_target_pos: None,
            heal_per_tick: 0,
            active: true,
        };

        manager.add_zone(zone1).await;
        manager.add_zone(zone2).await;

        // Point (5,5) is in both zones
        let zones = manager.find_zones_at(GridCoord { x: 5, y: 5 }).await;
        assert_eq!(zones.len(), 2);

        // Point (20,20) is in neither
        let zones = manager.find_zones_at(GridCoord { x: 20, y: 20 }).await;
        assert!(zones.is_empty());

        // Point (2,2) is only in zone1
        let zones = manager.find_zones_at(GridCoord { x: 2, y: 2 }).await;
        assert_eq!(zones.len(), 1);
        assert_eq!(zones.first().unwrap().name, "zone1");
    }

    #[tokio::test]
    async fn test_remove_zone() {
        let manager = ZoneManager::new();
        let zone = Zone {
            zone_id: 0,
            name: "temp".to_string(),
            zone_type: ZoneType::Safe,
            min: GridCoord { x: 0, y: 0 },
            max: GridCoord { x: 5, y: 5 },
            damage_per_tick: 0,
            tick_interval_ms: 1000,
            warp_target_map: None,
            warp_target_pos: None,
            heal_per_tick: 0,
            active: true,
        };
        let id = manager.add_zone(zone).await;

        assert!(manager.get_zone(id).await.is_some());
        let removed = manager.remove_zone(id).await;
        assert!(removed.is_some());
        assert!(manager.get_zone(id).await.is_none());
    }

    #[tokio::test]
    async fn test_is_safe_zone() {
        let manager = ZoneManager::new();
        let safe_zone = Zone {
            zone_id: 0,
            name: "safe".to_string(),
            zone_type: ZoneType::Safe,
            min: GridCoord { x: 0, y: 0 },
            max: GridCoord { x: 10, y: 10 },
            damage_per_tick: 0,
            tick_interval_ms: 1000,
            warp_target_map: None,
            warp_target_pos: None,
            heal_per_tick: 0,
            active: true,
        };
        manager.add_zone(safe_zone).await;

        assert!(manager.is_safe_zone(GridCoord { x: 5, y: 5 }).await);
        assert!(!manager.is_safe_zone(GridCoord { x: 20, y: 20 }).await);
    }

    #[tokio::test]
    async fn test_is_damage_zone() {
        let manager = ZoneManager::new();
        let damage_zone = Zone {
            zone_id: 0,
            name: "lava".to_string(),
            zone_type: ZoneType::Damage,
            min: GridCoord { x: 0, y: 0 },
            max: GridCoord { x: 5, y: 5 },
            damage_per_tick: 25,
            tick_interval_ms: 1000,
            warp_target_map: None,
            warp_target_pos: None,
            heal_per_tick: 0,
            active: true,
        };
        manager.add_zone(damage_zone).await;

        assert!(manager.is_damage_zone(GridCoord { x: 3, y: 3 }).await);
        assert_eq!(manager.get_damage_at(GridCoord { x: 3, y: 3 }).await, Some(25));
        assert!(!manager.is_damage_zone(GridCoord { x: 20, y: 20 }).await);
        assert_eq!(manager.get_damage_at(GridCoord { x: 20, y: 20 }).await, None);
    }

    #[tokio::test]
    async fn test_get_heal_at() {
        let manager = ZoneManager::new();
        let heal_zone = Zone {
            zone_id: 0,
            name: "spring".to_string(),
            zone_type: ZoneType::Healing,
            min: GridCoord { x: 0, y: 0 },
            max: GridCoord { x: 5, y: 5 },
            damage_per_tick: 0,
            tick_interval_ms: 2000,
            warp_target_map: None,
            warp_target_pos: None,
            heal_per_tick: 10,
            active: true,
        };
        manager.add_zone(heal_zone).await;

        assert_eq!(manager.get_heal_at(GridCoord { x: 2, y: 2 }).await, Some(10));
        assert_eq!(manager.get_heal_at(GridCoord { x: 20, y: 20 }).await, None);
    }

    #[tokio::test]
    async fn test_set_zone_active() {
        let manager = ZoneManager::new();
        let zone = Zone {
            zone_id: 0,
            name: "temp".to_string(),
            zone_type: ZoneType::Safe,
            min: GridCoord { x: 0, y: 0 },
            max: GridCoord { x: 5, y: 5 },
            damage_per_tick: 0,
            tick_interval_ms: 1000,
            warp_target_map: None,
            warp_target_pos: None,
            heal_per_tick: 0,
            active: true,
        };
        let id = manager.add_zone(zone).await;

        assert!(manager.is_safe_zone(GridCoord { x: 2, y: 2 }).await);

        manager.set_zone_active(id, false).await;
        assert!(!manager.is_safe_zone(GridCoord { x: 2, y: 2 }).await);

        manager.set_zone_active(id, true).await;
        assert!(manager.is_safe_zone(GridCoord { x: 2, y: 2 }).await);
    }

    #[tokio::test]
    async fn test_zone_count() {
        let manager = ZoneManager::new();
        assert_eq!(manager.zone_count().await, 0);

        let zone = Zone {
            zone_id: 0,
            name: "z1".to_string(),
            zone_type: ZoneType::Safe,
            min: GridCoord { x: 0, y: 0 },
            max: GridCoord { x: 5, y: 5 },
            damage_per_tick: 0,
            tick_interval_ms: 1000,
            warp_target_map: None,
            warp_target_pos: None,
            heal_per_tick: 0,
            active: true,
        };
        let zone_clone = zone.clone();
        manager.add_zone(zone).await;
        manager.add_zone(zone_clone).await;

        assert_eq!(manager.zone_count().await, 2);
    }

    #[tokio::test]
    async fn test_iter_zones() {
        let manager = ZoneManager::new();
        manager
            .add_zone(Zone {
                zone_id: 0,
                name: "z1".to_string(),
                zone_type: ZoneType::Safe,
                min: GridCoord { x: 0, y: 0 },
                max: GridCoord { x: 5, y: 5 },
                damage_per_tick: 0,
                tick_interval_ms: 1000,
                warp_target_map: None,
                warp_target_pos: None,
                heal_per_tick: 0,
                active: true,
            })
            .await;
        manager
            .add_zone(Zone {
                zone_id: 0,
                name: "z2".to_string(),
                zone_type: ZoneType::Damage,
                min: GridCoord { x: 10, y: 10 },
                max: GridCoord { x: 15, y: 15 },
                damage_per_tick: 5,
                tick_interval_ms: 1000,
                warp_target_map: None,
                warp_target_pos: None,
                heal_per_tick: 0,
                active: true,
            })
            .await;

        let mut count = 0;
        manager
            .iter_zones(|id, zone| {
                count += 1;
                assert!(zone.active);
                let _ = id;
            })
            .await;
        assert_eq!(count, 2);
    }

    #[test]
    fn test_zone_serialization() {
        let zone = Zone {
            zone_id: 1,
            name: "test".to_string(),
            zone_type: ZoneType::PvP,
            min: GridCoord { x: 0, y: 0 },
            max: GridCoord { x: 10, y: 10 },
            damage_per_tick: 0,
            tick_interval_ms: 1000,
            warp_target_map: Some(2),
            warp_target_pos: Some(GridCoord { x: 5, y: 5 }),
            heal_per_tick: 0,
            active: true,
        };
        let json = serde_json::to_string(&zone).unwrap();
        assert!(json.contains("PvP"));
        assert!(json.contains("test"));
        assert!(json.contains("2"));

        let deserialized: Zone = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.zone_id, 1);
        assert_eq!(deserialized.name, "test");
    }

    #[test]
    fn test_zone_type_serialization() {
        assert_eq!(serde_json::to_string(&ZoneType::Safe).unwrap(), "\"Safe\"");
        assert_eq!(serde_json::to_string(&ZoneType::Damage).unwrap(), "\"Damage\"");
        assert_eq!(serde_json::to_string(&ZoneType::Warp).unwrap(), "\"Warp\"");
    }
}
