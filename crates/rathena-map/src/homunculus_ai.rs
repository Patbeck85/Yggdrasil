//! Homunculus system — grade, state, EXP, master binding.
//! Mirrors rAthena `homun_data` (vendor/rathena-ref/src/map/homunculus.hpp).
//! Zero unsafe_code, strict clippy, deterministic by default.

use rathena_common::EntityId;
use serde::{Deserialize, Serialize};
use tracing::debug;

/// Homunculus state — mirrors rAthena `e_hom_state`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HomState {
    Active = 0,
    Rest = 1,
    Morph = 2,
}

/// Homunculus grade — mirrors rAthena `e_homun_grade`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HomGrade {
    HateWithPassion = 0,
    Hate,
    Awkward,
    Shy,
    Neutral,
    Cordial,
    Loyal,
}

/// Homunculus type — mirrors rAthena `homun_type`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HomType {
    Regular = 0x1,
    Evolved = 0x2,
    HomS = 0x4,
    Invalid = -1,
}

/// Homunculus data — mirrors rAthena `homun_data` (subset).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HomunculusData {
    pub entity_id: EntityId,
    /// Homunculus class ID
    pub class_id: u32,
    /// Homunculus name
    pub name: String,
    /// Current state
    pub state: HomState,
    /// Current grade (derived from intimacy)
    pub grade: HomGrade,
    /// Intimacy value (0-1000)
    pub intimacy: u32,
    /// Hunger timer (ms)
    pub hungry_timer: u32,
    /// Master (player who created this homunculus)
    pub master_id: Option<EntityId>,
    /// EXP required for next level
    pub exp_next: u64,
    /// Current EXP
    pub exp: u64,
    /// Current level
    pub level: u16,
    /// Whether the homunculus is dead (hp == 0)
    pub dead: bool,
}

impl HomunculusData {
    pub fn new(entity_id: EntityId, class_id: u32, name: String) -> Self {
        Self {
            entity_id,
            class_id,
            name,
            state: HomState::Active,
            grade: HomGrade::HateWithPassion,
            intimacy: 0,
            hungry_timer: 0,
            master_id: None,
            exp_next: 100,
            exp: 0,
            level: 1,
            dead: false,
        }
    }

    /// Whether the homunculus is active (state == Active && !dead)
    pub fn is_active(&self) -> bool {
        self.state == HomState::Active && !self.dead
    }

    /// Whether the homunculus is dead
    pub fn is_dead(&self) -> bool {
        self.dead
    }

    /// Intimacy grade based on current intimacy value
    pub fn intimacy_grade(&self) -> HomGrade {
        match self.intimacy {
            0 => HomGrade::HateWithPassion,
            1..=99 => HomGrade::Hate,
            100..=249 => HomGrade::Awkward,
            250..=749 => HomGrade::Neutral,
            750..=909 => HomGrade::Cordial,
            910..=999 => HomGrade::Loyal,
            _ => HomGrade::Loyal, // Max caps at Loyal in rAthena
        }
    }

    /// Gain EXP and potentially level up
    pub fn gain_exp(&mut self, exp: u64) -> bool {
        if self.dead {
            return false;
        }
        self.exp = self.exp.saturating_add(exp);
        let leveled_up = self.exp >= self.exp_next;
        if leveled_up {
            self.exp = self.exp.saturating_sub(self.exp_next);
            self.exp_next = self.exp_next.saturating_add(100); // Simple progression
            self.level = self.level.saturating_add(1);
            debug!(
                "Homunculus {} leveled up to {} (exp_next={})",
                self.entity_id.0, self.level, self.exp_next
            );
        }
        leveled_up
    }

    /// Set the homunculus master.
    pub fn set_master(&mut self, master_id: EntityId) -> bool {
        self.master_id = Some(master_id);
        debug!("Homunculus {} bound to master {}", self.entity_id.0, master_id.0);
        true
    }

    /// Change intimacy by `delta` (can be negative). Clamped to 0..=1000.
    pub fn change_intimacy(&mut self, delta: i32) -> HomGrade {
        let new = u32::try_from(i64::from(self.intimacy).saturating_add(i64::from(delta)).clamp(0, 1000)).unwrap_or(0);
        self.intimacy = new;
        self.grade = self.intimacy_grade();
        debug!(
            "Homunculus {} intimacy changed by {} -> {} ({:?})",
            self.entity_id.0, delta, new, self.grade
        );
        self.grade
    }

    /// Mark the homunculus as dead.
    pub fn set_dead(&mut self) -> bool {
        self.dead = true;
        self.state = HomState::Rest;
        debug!("Homunculus {} died", self.entity_id.0);
        true
    }

    /// Revive the homunculus.
    pub fn revive(&mut self) -> bool {
        self.dead = false;
        self.state = HomState::Active;
        debug!("Homunculus {} revived", self.entity_id.0);
        true
    }
}

/// Homunculus controller — manages homunculus state, intimacy, EXP.
pub struct HomunculusController {
    homunculi: std::collections::HashMap<EntityId, HomunculusData>,
}

impl Default for HomunculusController {
    fn default() -> Self {
        Self::new()
    }
}

impl HomunculusController {
    pub fn new() -> Self {
        Self {
            homunculi: std::collections::HashMap::new(),
        }
    }

    /// Register a homunculus.
    pub fn register_homunculus(&mut self, hom: HomunculusData) -> bool {
        self.homunculi.insert(hom.entity_id, hom);
        debug!("Registered homunculus entity {}", self.homunculi.len());
        true
    }

    /// Get a reference to a homunculus's data.
    pub fn get_homunculus(&self, entity_id: EntityId) -> Option<&HomunculusData> {
        self.homunculi.get(&entity_id)
    }

    /// Get a mutable reference to a homunculus's data.
    pub fn get_homunculus_mut(&mut self, entity_id: EntityId) -> Option<&mut HomunculusData> {
        self.homunculi.get_mut(&entity_id)
    }

    /// Remove a homunculus (e.g. on vaporize).
    pub fn remove_homunculus(&mut self, entity_id: EntityId) -> Option<HomunculusData> {
        self.homunculi.remove(&entity_id)
    }

    /// Number of tracked homunculi.
    pub fn homunculus_count(&self) -> usize {
        self.homunculi.len()
    }

    /// Set the homunculus master.
    pub fn set_master(&mut self, entity_id: EntityId, master_id: EntityId) -> bool {
        let hom = match self.get_homunculus_mut(entity_id) {
            Some(h) => h,
            None => return false,
        };
        hom.set_master(master_id)
    }

    /// Change intimacy by `delta` (can be negative). Clamped to 0..=1000.
    pub fn change_intimacy(&mut self, entity_id: EntityId, delta: i32) -> Option<HomGrade> {
        let hom = self.get_homunculus_mut(entity_id)?;
        Some(hom.change_intimacy(delta))
    }

    /// Gain EXP for a homunculus.
    pub fn gain_exp(&mut self, entity_id: EntityId, exp: u64) -> Option<bool> {
        let hom = self.get_homunculus_mut(entity_id)?;
        Some(hom.gain_exp(exp))
    }

    /// Mark the homunculus as dead.
    pub fn set_dead(&mut self, entity_id: EntityId) -> bool {
        let Some(hom) = self.get_homunculus_mut(entity_id) else {
            return false;
        };
        hom.set_dead()
    }

    /// Revive the homunculus.
    pub fn revive(&mut self, entity_id: EntityId) -> bool {
        let Some(hom) = self.get_homunculus_mut(entity_id) else {
            return false;
        };
        hom.revive()
    }

    /// Set the homunculus state.
    pub fn set_state(&mut self, entity_id: EntityId, state: HomState) -> bool {
        let Some(hom) = self.get_homunculus_mut(entity_id) else {
            return false;
        };
        hom.state = state;
        true
    }

    /// Set the EXP required for next level.
    pub fn set_exp_next(&mut self, entity_id: EntityId, exp_next: u64) -> bool {
        let Some(hom) = self.get_homunculus_mut(entity_id) else {
            return false;
        };
        hom.exp_next = exp_next;
        true
    }

    /// Clear all homunculi (e.g. on map unload).
    pub fn clear_all(&mut self) {
        self.homunculi.clear();
        debug!("Cleared all homunculi");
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

    fn test_hom() -> HomunculusData {
        HomunculusData::new(EntityId(1), 6001, "Lif".to_string())
    }

    #[test]
    fn test_hom_new_defaults() {
        let hom = test_hom();
        assert_eq!(hom.entity_id, EntityId(1));
        assert_eq!(hom.class_id, 6001);
        assert_eq!(hom.name, "Lif");
        assert_eq!(hom.state, HomState::Active);
        assert_eq!(hom.grade, HomGrade::HateWithPassion);
        assert_eq!(hom.intimacy, 0);
        assert_eq!(hom.exp_next, 100);
        assert_eq!(hom.exp, 0);
        assert_eq!(hom.level, 1);
        assert!(!hom.dead);
        assert!(hom.is_active());
        assert!(!hom.is_dead());
    }

    #[test]
    fn test_intimacy_grade() {
        let mut hom = test_hom();
        hom.intimacy = 0;
        assert_eq!(hom.intimacy_grade(), HomGrade::HateWithPassion);
        hom.intimacy = 50;
        assert_eq!(hom.intimacy_grade(), HomGrade::Hate);
        hom.intimacy = 100;
        assert_eq!(hom.intimacy_grade(), HomGrade::Awkward);
        hom.intimacy = 250;
        assert_eq!(hom.intimacy_grade(), HomGrade::Neutral);
        hom.intimacy = 750;
        assert_eq!(hom.intimacy_grade(), HomGrade::Cordial);
        hom.intimacy = 910;
        assert_eq!(hom.intimacy_grade(), HomGrade::Loyal);
    }

    #[test]
    fn test_change_intimacy_clamps() {
        let mut controller = HomunculusController::new();
        let entity = EntityId(1);
        controller.register_homunculus(test_hom());

        // Clamp at max
        controller.change_intimacy(entity, 5000);
        let hom = controller.get_homunculus(entity).unwrap();
        assert_eq!(hom.intimacy, 1000);
        assert_eq!(hom.grade, HomGrade::Loyal);

        // Clamp at min
        controller.change_intimacy(entity, -5000);
        let hom = controller.get_homunculus(entity).unwrap();
        assert_eq!(hom.intimacy, 0);
        assert_eq!(hom.grade, HomGrade::HateWithPassion);
    }

    #[test]
    fn test_gain_exp_and_levelup() {
        let mut controller = HomunculusController::new();
        let entity = EntityId(1);
        controller.register_homunculus(test_hom());

        // Not enough to level up
        assert!(!controller.gain_exp(entity, 50).unwrap());
        let hom = controller.get_homunculus(entity).unwrap();
        assert_eq!(hom.level, 1);
        assert_eq!(hom.exp, 50);

        // Enough to level up
        assert!(controller.gain_exp(entity, 50).unwrap());
        let hom = controller.get_homunculus(entity).unwrap();
        assert_eq!(hom.level, 2);
        assert_eq!(hom.exp_next, 200);

        // Dead homunculus cannot gain exp
        controller.set_dead(entity);
        assert!(!controller.gain_exp(entity, 1000).unwrap());
    }

    #[test]
    fn test_set_master() {
        let mut controller = HomunculusController::new();
        let entity = EntityId(1);
        controller.register_homunculus(test_hom());

        assert!(controller.set_master(entity, EntityId(42)));
        let hom = controller.get_homunculus(entity).unwrap();
        assert_eq!(hom.master_id, Some(EntityId(42)));
    }

    #[test]
    fn test_set_dead_and_revive() {
        let mut controller = HomunculusController::new();
        let entity = EntityId(1);
        controller.register_homunculus(test_hom());

        assert!(controller.set_dead(entity));
        let hom = controller.get_homunculus(entity).unwrap();
        assert!(hom.dead);
        assert_eq!(hom.state, HomState::Rest);
        assert!(!hom.is_active());

        assert!(controller.revive(entity));
        let hom = controller.get_homunculus(entity).unwrap();
        assert!(!hom.dead);
        assert_eq!(hom.state, HomState::Active);
        assert!(hom.is_active());
    }

    #[test]
    fn test_set_state() {
        let mut controller = HomunculusController::new();
        let entity = EntityId(1);
        controller.register_homunculus(test_hom());

        assert!(controller.set_state(entity, HomState::Rest));
        assert_eq!(controller.get_homunculus(entity).unwrap().state, HomState::Rest);
        assert!(!controller.get_homunculus(entity).unwrap().is_active());
    }

    #[test]
    fn test_default_controller_is_empty() {
        let controller = HomunculusController::default();
        assert_eq!(controller.homunculus_count(), 0);
    }

    #[test]
    fn test_register_and_remove_homunculus() {
        let mut controller = HomunculusController::new();
        let entity = EntityId(1);
        controller.register_homunculus(test_hom());
        assert_eq!(controller.homunculus_count(), 1);

        let removed = controller.remove_homunculus(entity);
        assert!(removed.is_some());
        assert_eq!(controller.homunculus_count(), 0);
        assert!(controller.get_homunculus(entity).is_none());
    }

    #[test]
    fn test_hom_grade_serialization() {
        assert_eq!(serde_json::to_string(&HomGrade::Loyal).unwrap(), "\"Loyal\"");
        assert_eq!(serde_json::to_string(&HomState::Active).unwrap(), "\"Active\"");
    }
}
