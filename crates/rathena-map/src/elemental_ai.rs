//! Elemental system — mode, skill mode, master binding, timers.
//! Mirrors rAthena `s_elemental_data` (vendor/rathena-ref/src/map/elemental.hpp).
//! Zero unsafe_code, strict clippy, deterministic by default.

use rathena_common::EntityId;
use serde::{Deserialize, Serialize};
use tracing::debug;

pub const MIN_ELE_THINK_TIME: u64 = 100;
pub const MIN_ELE_DISTANCE: u32 = 2;
pub const MAX_ELE_DISTANCE: u32 = 5;

/// Elemental mode — mirrors rAthena EL_MODE_* flags.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ElementalMode {
    Aggressive,
    Assist,
    Passive,
}

/// Elemental skill mode — mirrors rAthena `e_elemental_skillmode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ElementalSkillMode {
    Passive,
    Assist,
    Aggressive,
}

/// Elemental ID — mirrors rAthena `elemental_elementalid`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ElementalId {
    /// Sorcerer's Elementals
    AgniS,
    AgniM,
    AgniL,
    AquaS,
    AquaM,
    AquaL,
    VentusS,
    VentusM,
    VentusL,
    TeraS,
    TeraM,
    TeraL,
    /// Elemental Master's Elementals
    Diluvio,
    Ardor,
    Procella,
    Terremotus,
    Serpens,
}

/// Elemental data — mirrors rAthena `s_elemental_data` (subset).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ElementalData {
    pub entity_id: EntityId,
    /// Elemental class ID
    pub class_id: u32,
    /// Elemental name
    pub name: String,
    /// Elemental ID
    pub elemental_id: ElementalId,
    /// Master (player who summoned this elemental)
    pub master_id: Option<EntityId>,
    /// Current mode
    pub mode: ElementalMode,
    /// Current skill mode
    pub skill_mode: ElementalSkillMode,
    /// Summon timer (ms remaining until despawn)
    pub summon_timer: u32,
    /// Skill timer (ms)
    pub skill_timer: u32,
    /// Last think time (ms)
    pub last_think_time: u64,
    /// Last link time (ms)
    pub last_link_time: u64,
    /// Last SP drain time (ms)
    pub last_sp_drain_time: u64,
    /// Minimum chase distance
    pub min_chase: u32,
    /// Current target
    pub target_id: Option<EntityId>,
    /// Last attacked entity
    pub attacked_id: Option<EntityId>,
    /// Whether the elemental is dead
    pub dead: bool,
}

impl ElementalData {
    pub fn new(entity_id: EntityId, class_id: u32, name: String, elemental_id: ElementalId) -> Self {
        Self {
            entity_id,
            class_id,
            name,
            elemental_id,
            master_id: None,
            mode: ElementalMode::Assist,
            skill_mode: ElementalSkillMode::Assist,
            summon_timer: 0,
            skill_timer: 0,
            last_think_time: 0,
            last_link_time: 0,
            last_sp_drain_time: 0,
            min_chase: MIN_ELE_DISTANCE,
            target_id: None,
            attacked_id: None,
            dead: false,
        }
    }

    /// Whether the elemental is dead
    pub fn is_dead(&self) -> bool {
        self.dead
    }

    /// Whether the summon timer has expired
    pub fn is_summon_expired(&self) -> bool {
        self.summon_timer == 0
    }

    /// Whether the elemental may think (MIN_ELE_THINKTIME interval)
    pub fn can_think(&self, now_ms: u64) -> bool {
        now_ms.saturating_sub(self.last_think_time) >= MIN_ELE_THINK_TIME
    }

    /// Whether a distance is within elemental chase range
    pub fn within_distance(&self, distance: u32) -> bool {
        (MIN_ELE_DISTANCE..=MAX_ELE_DISTANCE).contains(&distance)
    }

    /// Set the elemental master.
    pub fn set_master(&mut self, master_id: EntityId) -> bool {
        self.master_id = Some(master_id);
        debug!("Elemental {} bound to master {}", self.entity_id.0, master_id.0);
        true
    }

    /// Change the elemental mode.
    pub fn set_mode(&mut self, mode: ElementalMode) -> bool {
        self.mode = mode;
        debug!("Elemental {} mode set to {:?}", self.entity_id.0, mode);
        true
    }

    /// Change the elemental skill mode.
    pub fn set_skill_mode(&mut self, skill_mode: ElementalSkillMode) -> bool {
        self.skill_mode = skill_mode;
        true
    }

    /// Mark the elemental as dead.
    pub fn set_dead(&mut self) -> bool {
        self.dead = true;
        debug!("Elemental {} died", self.entity_id.0);
        true
    }

    /// Revive the elemental.
    pub fn revive(&mut self) -> bool {
        self.dead = false;
        debug!("Elemental {} revived", self.entity_id.0);
        true
    }
}

/// Elemental controller — manages elemental state, mode, timers.
pub struct ElementalController {
    elementals: std::collections::HashMap<EntityId, ElementalData>,
}

impl Default for ElementalController {
    fn default() -> Self {
        Self::new()
    }
}

impl ElementalController {
    pub fn new() -> Self {
        Self {
            elementals: std::collections::HashMap::new(),
        }
    }

    /// Register an elemental.
    pub fn register_elemental(&mut self, ele: ElementalData) -> bool {
        self.elementals.insert(ele.entity_id, ele);
        debug!("Registered elemental entity {}", self.elementals.len());
        true
    }

    /// Get a reference to an elemental's data.
    pub fn get_elemental(&self, entity_id: EntityId) -> Option<&ElementalData> {
        self.elementals.get(&entity_id)
    }

    /// Get a mutable reference to an elemental's data.
    pub fn get_elemental_mut(&mut self, entity_id: EntityId) -> Option<&mut ElementalData> {
        self.elementals.get_mut(&entity_id)
    }

    /// Remove an elemental (e.g. on summon expiry / death).
    pub fn remove_elemental(&mut self, entity_id: EntityId) -> Option<ElementalData> {
        self.elementals.remove(&entity_id)
    }

    /// Number of tracked elementals.
    pub fn elemental_count(&self) -> usize {
        self.elementals.len()
    }

    /// Set the elemental master.
    pub fn set_master(&mut self, entity_id: EntityId, master_id: EntityId) -> bool {
        let ele = match self.get_elemental_mut(entity_id) {
            Some(e) => e,
            None => return false,
        };
        ele.set_master(master_id)
    }

    /// Set the elemental mode.
    pub fn set_mode(&mut self, entity_id: EntityId, mode: ElementalMode) -> bool {
        let Some(ele) = self.get_elemental_mut(entity_id) else {
            return false;
        };
        ele.set_mode(mode)
    }

    /// Set the elemental skill mode.
    pub fn set_skill_mode(&mut self, entity_id: EntityId, skill_mode: ElementalSkillMode) -> bool {
        let Some(ele) = self.get_elemental_mut(entity_id) else {
            return false;
        };
        ele.set_skill_mode(skill_mode)
    }

    /// Set the summon timer.
    pub fn set_summon_timer(&mut self, entity_id: EntityId, timer_ms: u32) -> bool {
        let Some(ele) = self.get_elemental_mut(entity_id) else {
            return false;
        };
        ele.summon_timer = timer_ms;
        true
    }

    /// Tick the summon timer down by `delta_ms`. Returns false if expired.
    pub fn tick_summon_timer(&mut self, entity_id: EntityId, delta_ms: u32) -> Option<bool> {
        let ele = self.get_elemental_mut(entity_id)?;
        if ele.summon_timer > delta_ms {
            ele.summon_timer = ele.summon_timer.saturating_sub(delta_ms);
            Some(true)
        } else {
            ele.summon_timer = 0;
            Some(false)
        }
    }

    /// Set the skill timer.
    pub fn set_skill_timer(&mut self, entity_id: EntityId, timer_ms: u32) -> bool {
        let Some(ele) = self.get_elemental_mut(entity_id) else {
            return false;
        };
        ele.skill_timer = timer_ms;
        true
    }

    /// Set the elemental target.
    pub fn set_target(&mut self, entity_id: EntityId, target_id: EntityId) -> bool {
        let Some(ele) = self.get_elemental_mut(entity_id) else {
            return false;
        };
        ele.target_id = Some(target_id);
        true
    }

    /// Clear the elemental target.
    pub fn unlock_target(&mut self, entity_id: EntityId) -> bool {
        let Some(ele) = self.get_elemental_mut(entity_id) else {
            return false;
        };
        ele.target_id = None;
        true
    }

    /// Mark the elemental as dead.
    pub fn set_dead(&mut self, entity_id: EntityId) -> bool {
        let Some(ele) = self.get_elemental_mut(entity_id) else {
            return false;
        };
        ele.set_dead()
    }

    /// Revive the elemental.
    pub fn revive(&mut self, entity_id: EntityId) -> bool {
        let Some(ele) = self.get_elemental_mut(entity_id) else {
            return false;
        };
        ele.revive()
    }

    /// Update the last think time.
    pub fn set_think_time(&mut self, entity_id: EntityId, now_ms: u64) -> bool {
        let Some(ele) = self.get_elemental_mut(entity_id) else {
            return false;
        };
        ele.last_think_time = now_ms;
        true
    }

    /// Clear all elementals (e.g. on map unload).
    pub fn clear_all(&mut self) {
        self.elementals.clear();
        debug!("Cleared all elementals");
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

    fn test_ele() -> ElementalData {
        ElementalData::new(EntityId(1), 2114, "Agni".to_string(), ElementalId::AgniS)
    }

    #[test]
    fn test_ele_new_defaults() {
        let ele = test_ele();
        assert_eq!(ele.entity_id, EntityId(1));
        assert_eq!(ele.class_id, 2114);
        assert_eq!(ele.name, "Agni");
        assert_eq!(ele.elemental_id, ElementalId::AgniS);
        assert!(ele.master_id.is_none());
        assert_eq!(ele.mode, ElementalMode::Assist);
        assert_eq!(ele.skill_mode, ElementalSkillMode::Assist);
        assert_eq!(ele.summon_timer, 0);
        assert_eq!(ele.skill_timer, 0);
        assert_eq!(ele.min_chase, MIN_ELE_DISTANCE);
        assert!(ele.target_id.is_none());
        assert!(ele.attacked_id.is_none());
        assert!(!ele.dead);
        assert!(!ele.is_dead());
        assert!(ele.is_summon_expired());
    }

    #[test]
    fn test_elemental_id_serialization() {
        assert_eq!(serde_json::to_string(&ElementalId::AgniS).unwrap(), "\"AgniS\"");
        assert_eq!(serde_json::to_string(&ElementalId::Diluvio).unwrap(), "\"Diluvio\"");
    }

    #[test]
    fn test_mode_and_skill_mode_serialization() {
        assert_eq!(
            serde_json::to_string(&ElementalMode::Aggressive).unwrap(),
            "\"Aggressive\""
        );
        assert_eq!(
            serde_json::to_string(&ElementalSkillMode::Passive).unwrap(),
            "\"Passive\""
        );
    }

    #[test]
    fn test_within_distance() {
        let ele = test_ele();
        assert!(!ele.within_distance(0)); // below MIN
        assert!(!ele.within_distance(1)); // below MIN
        assert!(ele.within_distance(2)); // MIN
        assert!(ele.within_distance(5)); // MAX
        assert!(!ele.within_distance(6)); // above MAX
    }

    #[test]
    fn test_set_master() {
        let mut controller = ElementalController::new();
        let entity = EntityId(1);
        controller.register_elemental(test_ele());

        assert!(controller.set_master(entity, EntityId(42)));
        let ele = controller.get_elemental(entity).unwrap();
        assert_eq!(ele.master_id, Some(EntityId(42)));
    }

    #[test]
    fn test_set_mode_and_skill_mode() {
        let mut controller = ElementalController::new();
        let entity = EntityId(1);
        controller.register_elemental(test_ele());

        assert!(controller.set_mode(entity, ElementalMode::Aggressive));
        assert_eq!(
            controller.get_elemental(entity).unwrap().mode,
            ElementalMode::Aggressive
        );

        assert!(controller.set_skill_mode(entity, ElementalSkillMode::Passive));
        assert_eq!(
            controller.get_elemental(entity).unwrap().skill_mode,
            ElementalSkillMode::Passive
        );
    }

    #[test]
    fn test_summon_timer() {
        let mut controller = ElementalController::new();
        let entity = EntityId(1);
        controller.register_elemental(test_ele());

        assert!(controller.set_summon_timer(entity, 1000));
        assert!(!controller.get_elemental(entity).unwrap().is_summon_expired());

        // Tick 500ms -> 500ms remaining, still active
        assert!(controller.tick_summon_timer(entity, 500).unwrap());
        assert_eq!(controller.get_elemental(entity).unwrap().summon_timer, 500);

        // Tick 500ms more -> 0ms, expired
        assert!(!controller.tick_summon_timer(entity, 500).unwrap());
        assert_eq!(controller.get_elemental(entity).unwrap().summon_timer, 0);
        assert!(controller.get_elemental(entity).unwrap().is_summon_expired());
    }

    #[test]
    fn test_skill_timer() {
        let mut controller = ElementalController::new();
        let entity = EntityId(1);
        controller.register_elemental(test_ele());

        assert!(controller.set_skill_timer(entity, 2000));
        assert_eq!(controller.get_elemental(entity).unwrap().skill_timer, 2000);
    }

    #[test]
    fn test_set_and_unlock_target() {
        let mut controller = ElementalController::new();
        let entity = EntityId(1);
        controller.register_elemental(test_ele());

        assert!(controller.set_target(entity, EntityId(7)));
        assert_eq!(controller.get_elemental(entity).unwrap().target_id, Some(EntityId(7)));

        assert!(controller.unlock_target(entity));
        assert_eq!(controller.get_elemental(entity).unwrap().target_id, None);
    }

    #[test]
    fn test_set_dead_and_revive() {
        let mut controller = ElementalController::new();
        let entity = EntityId(1);
        controller.register_elemental(test_ele());

        assert!(controller.set_dead(entity));
        let ele = controller.get_elemental(entity).unwrap();
        assert!(ele.dead);

        assert!(controller.revive(entity));
        let ele = controller.get_elemental(entity).unwrap();
        assert!(!ele.dead);
    }

    #[test]
    fn test_can_think_interval() {
        let mut controller = ElementalController::new();
        let entity = EntityId(1);
        controller.register_elemental(test_ele());

        // Initially last_think_time = 0, can think at 100ms
        assert!(controller.get_elemental(entity).unwrap().can_think(100));
        assert!(!controller.get_elemental(entity).unwrap().can_think(50));

        controller.set_think_time(entity, 1000);
        assert!(!controller.get_elemental(entity).unwrap().can_think(1050));
        assert!(controller.get_elemental(entity).unwrap().can_think(1100));
    }

    #[test]
    fn test_default_controller_is_empty() {
        let controller = ElementalController::default();
        assert_eq!(controller.elemental_count(), 0);
    }

    #[test]
    fn test_register_and_remove_elemental() {
        let mut controller = ElementalController::new();
        let entity = EntityId(1);
        controller.register_elemental(test_ele());
        assert_eq!(controller.elemental_count(), 1);

        let removed = controller.remove_elemental(entity);
        assert!(removed.is_some());
        assert_eq!(controller.elemental_count(), 0);
        assert!(controller.get_elemental(entity).is_none());
    }
}
