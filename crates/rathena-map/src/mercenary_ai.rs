//! Mercenary system — guild, contract, faith, master binding, max distance.
//! Mirrors rAthena `s_mercenary_data` (vendor/rathena-ref/src/map/mercenary.hpp).
//! Zero unsafe_code, strict clippy, deterministic by default.

use rathena_common::EntityId;
use serde::{Deserialize, Serialize};
use tracing::debug;

/// Mercenary guild type — mirrors rAthena `e_MercGuildType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MercGuildType {
    None = -1,
    Archer = 0,
    Spear,
    Sword,
}

/// Mercenary data — mirrors rAthena `s_mercenary_data` (subset).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MercenaryData {
    pub entity_id: EntityId,
    /// Mercenary class ID
    pub class_id: u32,
    /// Mercenary name
    pub name: String,
    /// Guild type
    pub guild: MercGuildType,
    /// Master (player who hired this mercenary)
    pub master_id: Option<EntityId>,
    /// Contract remaining time (ms)
    pub contract_timer: u32,
    /// Faith value (loyalty)
    pub faith: i32,
    /// Devotion flag
    pub devotion: bool,
    /// Whether the mercenary is dead
    pub dead: bool,
}

pub const MAX_MER_DISTANCE: u32 = 15;

impl MercenaryData {
    pub fn new(entity_id: EntityId, class_id: u32, name: String) -> Self {
        Self {
            entity_id,
            class_id,
            name,
            guild: MercGuildType::None,
            master_id: None,
            contract_timer: 0,
            faith: 0,
            devotion: false,
            dead: false,
        }
    }

    /// Whether the mercenary is dead
    pub fn is_dead(&self) -> bool {
        self.dead
    }

    /// Whether the mercenary has an active contract (timer > 0)
    pub fn has_contract(&self) -> bool {
        self.contract_timer > 0
    }

    /// Whether the mercenary is within max distance of its master
    pub fn within_max_distance(&self, distance: u32) -> bool {
        distance <= MAX_MER_DISTANCE
    }

    /// Set the mercenary master.
    pub fn set_master(&mut self, master_id: EntityId) -> bool {
        self.master_id = Some(master_id);
        debug!("Mercenary {} bound to master {}", self.entity_id.0, master_id.0);
        true
    }

    /// Set faith value.
    pub fn set_faith(&mut self, faith: i32) -> bool {
        self.faith = faith;
        debug!("Mercenary {} faith set to {}", self.entity_id.0, faith);
        true
    }

    /// Set devotion flag.
    pub fn set_devotion(&mut self, devotion: bool) -> bool {
        self.devotion = devotion;
        true
    }

    /// Mark the mercenary as dead.
    pub fn set_dead(&mut self) -> bool {
        self.dead = true;
        debug!("Mercenary {} died", self.entity_id.0);
        true
    }

    /// Revive the mercenary.
    pub fn revive(&mut self) -> bool {
        self.dead = false;
        debug!("Mercenary {} revived", self.entity_id.0);
        true
    }
}

/// Mercenary controller — manages mercenary state, contract, faith.
pub struct MercenaryController {
    mercenaries: std::collections::HashMap<EntityId, MercenaryData>,
}

impl Default for MercenaryController {
    fn default() -> Self {
        Self::new()
    }
}

impl MercenaryController {
    pub fn new() -> Self {
        Self {
            mercenaries: std::collections::HashMap::new(),
        }
    }

    /// Register a mercenary.
    pub fn register_mercenary(&mut self, merc: MercenaryData) -> bool {
        self.mercenaries.insert(merc.entity_id, merc);
        debug!("Registered mercenary entity {}", self.mercenaries.len());
        true
    }

    /// Get a reference to a mercenary's data.
    pub fn get_mercenary(&self, entity_id: EntityId) -> Option<&MercenaryData> {
        self.mercenaries.get(&entity_id)
    }

    /// Get a mutable reference to a mercenary's data.
    pub fn get_mercenary_mut(&mut self, entity_id: EntityId) -> Option<&mut MercenaryData> {
        self.mercenaries.get_mut(&entity_id)
    }

    /// Remove a mercenary (e.g. on contract expiry / death).
    pub fn remove_mercenary(&mut self, entity_id: EntityId) -> Option<MercenaryData> {
        self.mercenaries.remove(&entity_id)
    }

    /// Number of tracked mercenaries.
    pub fn mercenary_count(&self) -> usize {
        self.mercenaries.len()
    }

    /// Set the mercenary master.
    pub fn set_master(&mut self, entity_id: EntityId, master_id: EntityId) -> bool {
        let merc = match self.get_mercenary_mut(entity_id) {
            Some(m) => m,
            None => return false,
        };
        merc.set_master(master_id)
    }

    /// Set the mercenary's contract time.
    pub fn set_contract_time(&mut self, entity_id: EntityId, timer_ms: u32) -> bool {
        let Some(merc) = self.get_mercenary_mut(entity_id) else {
            return false;
        };
        merc.contract_timer = timer_ms;
        true
    }

    /// Tick the contract timer down by `delta_ms`. Returns false if expired.
    pub fn tick_contract(&mut self, entity_id: EntityId, delta_ms: u32) -> Option<bool> {
        let merc = self.get_mercenary_mut(entity_id)?;
        if merc.contract_timer > delta_ms {
            merc.contract_timer = merc.contract_timer.saturating_sub(delta_ms);
            Some(true)
        } else {
            merc.contract_timer = 0;
            Some(false)
        }
    }

    /// Set faith value.
    pub fn set_faith(&mut self, entity_id: EntityId, faith: i32) -> bool {
        let Some(merc) = self.get_mercenary_mut(entity_id) else {
            return false;
        };
        merc.set_faith(faith)
    }

    /// Set devotion flag.
    pub fn set_devotion(&mut self, entity_id: EntityId, devotion: bool) -> bool {
        let Some(merc) = self.get_mercenary_mut(entity_id) else {
            return false;
        };
        merc.set_devotion(devotion)
    }

    /// Mark the mercenary as dead.
    pub fn set_dead(&mut self, entity_id: EntityId) -> bool {
        let Some(merc) = self.get_mercenary_mut(entity_id) else {
            return false;
        };
        merc.set_dead()
    }

    /// Revive the mercenary.
    pub fn revive(&mut self, entity_id: EntityId) -> bool {
        let Some(merc) = self.get_mercenary_mut(entity_id) else {
            return false;
        };
        merc.revive()
    }

    /// Clear all mercenaries (e.g. on map unload).
    pub fn clear_all(&mut self) {
        self.mercenaries.clear();
        debug!("Cleared all mercenaries");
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

    fn test_merc() -> MercenaryData {
        MercenaryData::new(EntityId(1), 6017, "Archer".to_string())
    }

    #[test]
    fn test_merc_new_defaults() {
        let merc = test_merc();
        assert_eq!(merc.entity_id, EntityId(1));
        assert_eq!(merc.class_id, 6017);
        assert_eq!(merc.name, "Archer");
        assert_eq!(merc.guild, MercGuildType::None);
        assert!(merc.master_id.is_none());
        assert_eq!(merc.contract_timer, 0);
        assert_eq!(merc.faith, 0);
        assert!(!merc.devotion);
        assert!(!merc.dead);
        assert!(!merc.has_contract());
    }

    #[test]
    fn test_max_mer_distance() {
        assert!(MercenaryData::within_max_distance(&test_merc(), 0));
        assert!(MercenaryData::within_max_distance(&test_merc(), 15));
        assert!(!MercenaryData::within_max_distance(&test_merc(), 16));
        assert_eq!(MAX_MER_DISTANCE, 15);
    }

    #[test]
    fn test_guild_type_serialization() {
        assert_eq!(serde_json::to_string(&MercGuildType::Archer).unwrap(), "\"Archer\"");
        assert_eq!(serde_json::to_string(&MercGuildType::None).unwrap(), "\"None\"");
    }

    #[test]
    fn test_set_master() {
        let mut controller = MercenaryController::new();
        let entity = EntityId(1);
        controller.register_mercenary(test_merc());

        assert!(controller.set_master(entity, EntityId(42)));
        let merc = controller.get_mercenary(entity).unwrap();
        assert_eq!(merc.master_id, Some(EntityId(42)));
    }

    #[test]
    fn test_contract_timer() {
        let mut controller = MercenaryController::new();
        let entity = EntityId(1);
        controller.register_mercenary(test_merc());

        assert!(controller.set_contract_time(entity, 1000));
        assert!(controller.get_mercenary(entity).unwrap().has_contract());

        // Tick 500ms -> 500ms remaining, still active
        assert!(controller.tick_contract(entity, 500).unwrap());
        assert_eq!(controller.get_mercenary(entity).unwrap().contract_timer, 500);

        // Tick 500ms more -> 0ms, expired
        assert!(!controller.tick_contract(entity, 500).unwrap());
        assert_eq!(controller.get_mercenary(entity).unwrap().contract_timer, 0);
        assert!(!controller.get_mercenary(entity).unwrap().has_contract());
    }

    #[test]
    fn test_set_faith_and_devotion() {
        let mut controller = MercenaryController::new();
        let entity = EntityId(1);
        controller.register_mercenary(test_merc());

        assert!(controller.set_faith(entity, 100));
        assert_eq!(controller.get_mercenary(entity).unwrap().faith, 100);

        assert!(controller.set_devotion(entity, true));
        assert!(controller.get_mercenary(entity).unwrap().devotion);
    }

    #[test]
    fn test_set_dead_and_revive() {
        let mut controller = MercenaryController::new();
        let entity = EntityId(1);
        controller.register_mercenary(test_merc());

        assert!(controller.set_dead(entity));
        let merc = controller.get_mercenary(entity).unwrap();
        assert!(merc.dead);

        assert!(controller.revive(entity));
        let merc = controller.get_mercenary(entity).unwrap();
        assert!(!merc.dead);
    }

    #[test]
    fn test_default_controller_is_empty() {
        let controller = MercenaryController::default();
        assert_eq!(controller.mercenary_count(), 0);
    }

    #[test]
    fn test_register_and_remove_mercenary() {
        let mut controller = MercenaryController::new();
        let entity = EntityId(1);
        controller.register_mercenary(test_merc());
        assert_eq!(controller.mercenary_count(), 1);

        let removed = controller.remove_mercenary(entity);
        assert!(removed.is_some());
        assert_eq!(controller.mercenary_count(), 0);
        assert!(controller.get_mercenary(entity).is_none());
    }
}
