//! Pet system — intimacy, hunger, master binding, loot.
//! Mirrors rAthena `pet_data` (vendor/rathena-ref/src/map/pet.hpp).
//! Zero unsafe_code, strict clippy, deterministic by default.

use rathena_common::EntityId;
use serde::{Deserialize, Serialize};
use tracing::debug;

/// Pet intimacy level — mirrors rAthena `e_pet_intimate_level`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PetIntimacyLevel {
    None = 0,
    Awkward = 1,
    Shy = 100,
    Neutral = 250,
    Cordial = 750,
    Loyal = 910,
    Max = 1000,
}

/// Pet hunger state — mirrors rAthena `e_pet_hungry`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PetHungerState {
    None = 0,
    VeryHungry = 10,
    Hungry = 25,
    Neutral = 75,
    Satisfied = 90,
    Stuffed = 100,
}

/// Pet item type — mirrors rAthena `e_pet_itemtype`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PetItemType {
    Catch,
    Egg,
    Equip,
    Food,
}

/// Pet catch flag — mirrors rAthena `e_pet_catch_flag`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PetCatchFlag {
    Normal = 0,
    UniversalNoBoss,
    UniversalAll,
}

/// Pet data — mirrors rAthena `pet_data` (subset).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PetData {
    pub entity_id: EntityId,
    /// Pet class / monster ID
    pub class_id: u16,
    /// Pet name
    pub name: String,
    /// Intimacy (0-1000)
    pub intimacy: u32,
    /// Hunger (0-100)
    pub hunger: u32,
    /// Master (player who owns this pet)
    pub master_id: Option<EntityId>,
    /// Current target (for pet attacks)
    pub target_id: Option<EntityId>,
    /// Hungry timer (ms)
    pub hungry_timer: u32,
    /// Whether pet can use skills
    pub skill_bonus: bool,
    /// Move fail count (pathfinding failures)
    pub move_fail_count: u16,
    /// Last think time (ms)
    pub last_think_time: u64,
    /// Whether the pet is dead
    pub dead: bool,
}

impl PetData {
    pub fn new(entity_id: EntityId, class_id: u16, name: String) -> Self {
        Self {
            entity_id,
            class_id,
            name,
            intimacy: 0,
            hunger: 100, // start stuffed
            master_id: None,
            target_id: None,
            hungry_timer: 0,
            skill_bonus: false,
            move_fail_count: 0,
            last_think_time: 0,
            dead: false,
        }
    }

    /// Intimacy grade based on current intimacy value
    pub fn intimacy_grade(&self) -> PetIntimacyLevel {
        match self.intimacy {
            0 => PetIntimacyLevel::None,
            1..=99 => PetIntimacyLevel::Awkward,
            100..=249 => PetIntimacyLevel::Shy,
            250..=749 => PetIntimacyLevel::Neutral,
            750..=909 => PetIntimacyLevel::Cordial,
            910..=999 => PetIntimacyLevel::Loyal,
            _ => PetIntimacyLevel::Max,
        }
    }

    /// Hunger state based on current hunger value
    pub fn hunger_state(&self) -> PetHungerState {
        match self.hunger {
            0 => PetHungerState::None,
            1..=9 => PetHungerState::VeryHungry,
            10..=24 => PetHungerState::Hungry,
            25..=74 => PetHungerState::Neutral,
            75..=89 => PetHungerState::Satisfied,
            _ => PetHungerState::Stuffed,
        }
    }

    /// Whether the pet is loyal (intimacy >= 910)
    pub fn is_loyal(&self) -> bool {
        self.intimacy >= 910
    }

    /// Whether the pet is very hungry (hunger <= 10)
    pub fn is_very_hungry(&self) -> bool {
        self.hunger <= 10
    }

    /// Whether the pet is dead
    pub fn is_dead(&self) -> bool {
        self.dead
    }
}

/// Pet controller — manages pet state, intimacy, hunger.
pub struct PetController {
    pets: std::collections::HashMap<EntityId, PetData>,
}

impl Default for PetController {
    fn default() -> Self {
        Self::new()
    }
}

impl PetController {
    pub fn new() -> Self {
        Self {
            pets: std::collections::HashMap::new(),
        }
    }

    /// Register a pet.
    pub fn register_pet(&mut self, pet: PetData) -> bool {
        self.pets.insert(pet.entity_id, pet);
        debug!("Registered pet entity {}", self.pets.len());
        true
    }

    /// Get a reference to a pet's data.
    pub fn get_pet(&self, entity_id: EntityId) -> Option<&PetData> {
        self.pets.get(&entity_id)
    }

    /// Get a mutable reference to a pet's data.
    pub fn get_pet_mut(&mut self, entity_id: EntityId) -> Option<&mut PetData> {
        self.pets.get_mut(&entity_id)
    }

    /// Remove a pet (e.g. on death / return to egg).
    pub fn remove_pet(&mut self, entity_id: EntityId) -> Option<PetData> {
        self.pets.remove(&entity_id)
    }

    /// Number of tracked pets.
    pub fn pet_count(&self) -> usize {
        self.pets.len()
    }

    /// Set the pet's master.
    pub fn set_master(&mut self, entity_id: EntityId, master_id: EntityId) -> bool {
        let pet = match self.get_pet_mut(entity_id) {
            Some(p) => p,
            None => return false,
        };
        pet.master_id = Some(master_id);
        debug!("Pet {} bound to master {}", entity_id.0, master_id.0);
        true
    }

    /// Change intimacy by `delta` (can be negative). Clamped to 0..=1000.
    pub fn change_intimacy(&mut self, entity_id: EntityId, delta: i32) -> Option<PetIntimacyLevel> {
        let pet = self.get_pet_mut(entity_id)?;
        let new = u32::try_from(i64::from(pet.intimacy).saturating_add(i64::from(delta)).clamp(0, 1000)).unwrap_or(0);
        pet.intimacy = new;
        debug!(
            "Pet {} intimacy changed by {} -> {} ({:?})",
            entity_id.0,
            delta,
            new,
            pet.intimacy_grade()
        );
        Some(pet.intimacy_grade())
    }

    /// Change hunger by `delta` (can be negative). Clamped to 0..=100.
    pub fn change_hunger(&mut self, entity_id: EntityId, delta: i32) -> Option<PetHungerState> {
        let pet = self.get_pet_mut(entity_id)?;
        let new = u32::try_from(i64::from(pet.hunger).saturating_add(i64::from(delta)).clamp(0, 100)).unwrap_or(0);
        pet.hunger = new;
        debug!(
            "Pet {} hunger changed by {} -> {} ({:?})",
            entity_id.0,
            delta,
            new,
            pet.hunger_state()
        );
        Some(pet.hunger_state())
    }

    /// Feed the pet: increases intimacy and hunger.
    pub fn feed(&mut self, entity_id: EntityId, intimacy_gain: i32, hunger_gain: i32) -> bool {
        let Some(pet) = self.get_pet_mut(entity_id) else {
            return false;
        };
        if pet.dead {
            return false;
        }
        let _ = self.change_intimacy(entity_id, intimacy_gain);
        let _ = self.change_hunger(entity_id, hunger_gain);
        debug!(
            "Pet {} fed (intimacy +{}, hunger +{})",
            entity_id.0, intimacy_gain, hunger_gain
        );
        true
    }

    /// Set the pet's target.
    pub fn set_target(&mut self, entity_id: EntityId, target_id: EntityId) -> bool {
        let Some(pet) = self.get_pet_mut(entity_id) else {
            return false;
        };
        pet.target_id = Some(target_id);
        true
    }

    /// Clear the pet's target.
    pub fn unlock_target(&mut self, entity_id: EntityId) -> bool {
        let Some(pet) = self.get_pet_mut(entity_id) else {
            return false;
        };
        pet.target_id = None;
        true
    }

    /// Mark the pet as dead.
    pub fn pet_dead(&mut self, entity_id: EntityId) -> bool {
        let Some(pet) = self.get_pet_mut(entity_id) else {
            return false;
        };
        pet.dead = true;
        pet.target_id = None;
        debug!("Pet {} died", entity_id.0);
        true
    }

    /// Revive the pet.
    pub fn pet_revive(&mut self, entity_id: EntityId) -> bool {
        let Some(pet) = self.get_pet_mut(entity_id) else {
            return false;
        };
        pet.dead = false;
        pet.target_id = None;
        debug!("Pet {} revived", entity_id.0);
        true
    }

    /// Update the pet's last think time.
    pub fn set_think_time(&mut self, entity_id: EntityId, now_ms: u64) -> bool {
        let Some(pet) = self.get_pet_mut(entity_id) else {
            return false;
        };
        pet.last_think_time = now_ms;
        true
    }

    /// Whether the pet may think at `now_ms` (min 100ms interval like C++).
    pub fn can_think(&self, entity_id: EntityId, now_ms: u64) -> bool {
        self.get_pet(entity_id)
            .map(|p| now_ms.saturating_sub(p.last_think_time) >= 100)
            .unwrap_or(false)
    }

    /// Clear all pets (e.g. on map unload).
    pub fn clear_all(&mut self) {
        self.pets.clear();
        debug!("Cleared all pets");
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

    fn test_pet() -> PetData {
        PetData::new(EntityId(1), 1002, "Poring".to_string())
    }

    #[test]
    fn test_pet_new_defaults() {
        let pet = test_pet();
        assert_eq!(pet.entity_id, EntityId(1));
        assert_eq!(pet.class_id, 1002);
        assert_eq!(pet.name, "Poring");
        assert_eq!(pet.intimacy, 0);
        assert_eq!(pet.hunger, 100);
        assert!(pet.master_id.is_none());
        assert!(pet.target_id.is_none());
        assert!(!pet.dead);
        assert_eq!(pet.intimacy_grade(), PetIntimacyLevel::None);
        assert_eq!(pet.hunger_state(), PetHungerState::Stuffed);
        assert!(!pet.is_loyal());
        assert!(!pet.is_very_hungry());
    }

    #[test]
    fn test_intimacy_grade() {
        let mut pet = test_pet();
        pet.intimacy = 0;
        assert_eq!(pet.intimacy_grade(), PetIntimacyLevel::None);
        pet.intimacy = 50;
        assert_eq!(pet.intimacy_grade(), PetIntimacyLevel::Awkward);
        pet.intimacy = 100;
        assert_eq!(pet.intimacy_grade(), PetIntimacyLevel::Shy);
        pet.intimacy = 250;
        assert_eq!(pet.intimacy_grade(), PetIntimacyLevel::Neutral);
        pet.intimacy = 750;
        assert_eq!(pet.intimacy_grade(), PetIntimacyLevel::Cordial);
        pet.intimacy = 910;
        assert_eq!(pet.intimacy_grade(), PetIntimacyLevel::Loyal);
        pet.intimacy = 1000;
        assert_eq!(pet.intimacy_grade(), PetIntimacyLevel::Max);
        assert!(pet.is_loyal());
    }

    #[test]
    fn test_hunger_state() {
        let mut pet = test_pet();
        pet.hunger = 0;
        assert_eq!(pet.hunger_state(), PetHungerState::None);
        assert!(pet.is_very_hungry());
        pet.hunger = 10;
        assert_eq!(pet.hunger_state(), PetHungerState::Hungry);
        pet.hunger = 25;
        assert_eq!(pet.hunger_state(), PetHungerState::Neutral);
        pet.hunger = 75;
        assert_eq!(pet.hunger_state(), PetHungerState::Satisfied);
        pet.hunger = 100;
        assert_eq!(pet.hunger_state(), PetHungerState::Stuffed);
        assert!(!pet.is_very_hungry());
    }

    #[test]
    fn test_change_intimacy_clamps() {
        let mut controller = PetController::new();
        let entity = EntityId(1);
        controller.register_pet(test_pet());

        // Clamp at max
        controller.change_intimacy(entity, 5000);
        let pet = controller.get_pet(entity).unwrap();
        assert_eq!(pet.intimacy, 1000);
        assert_eq!(pet.intimacy_grade(), PetIntimacyLevel::Max);

        // Clamp at min
        controller.change_intimacy(entity, -5000);
        let pet = controller.get_pet(entity).unwrap();
        assert_eq!(pet.intimacy, 0);
        assert_eq!(pet.intimacy_grade(), PetIntimacyLevel::None);
    }

    #[test]
    fn test_change_hunger_clamps() {
        let mut controller = PetController::new();
        let entity = EntityId(1);
        controller.register_pet(test_pet());

        controller.change_hunger(entity, 5000);
        let pet = controller.get_pet(entity).unwrap();
        assert_eq!(pet.hunger, 100);

        controller.change_hunger(entity, -5000);
        let pet = controller.get_pet(entity).unwrap();
        assert_eq!(pet.hunger, 0);
    }

    #[test]
    fn test_feed() {
        let mut controller = PetController::new();
        let entity = EntityId(1);
        controller.register_pet(test_pet());

        assert!(controller.feed(entity, 100, 50));
        let pet = controller.get_pet(entity).unwrap();
        assert_eq!(pet.intimacy, 100);
        assert_eq!(pet.hunger, 100); // was 100, +50 clamped to 100

        // Feeding a dead pet fails
        controller.pet_dead(entity);
        assert!(!controller.feed(entity, 100, 50));
    }

    #[test]
    fn test_set_master() {
        let mut controller = PetController::new();
        let entity = EntityId(1);
        controller.register_pet(test_pet());

        assert!(controller.set_master(entity, EntityId(42)));
        let pet = controller.get_pet(entity).unwrap();
        assert_eq!(pet.master_id, Some(EntityId(42)));
    }

    #[test]
    fn test_set_and_unlock_target() {
        let mut controller = PetController::new();
        let entity = EntityId(1);
        controller.register_pet(test_pet());

        assert!(controller.set_target(entity, EntityId(7)));
        assert_eq!(controller.get_pet(entity).unwrap().target_id, Some(EntityId(7)));

        assert!(controller.unlock_target(entity));
        assert_eq!(controller.get_pet(entity).unwrap().target_id, None);
    }

    #[test]
    fn test_pet_dead_and_revive() {
        let mut controller = PetController::new();
        let entity = EntityId(1);
        controller.register_pet(test_pet());

        assert!(controller.pet_dead(entity));
        let pet = controller.get_pet(entity).unwrap();
        assert!(pet.dead);
        assert!(pet.target_id.is_none());

        assert!(controller.pet_revive(entity));
        let pet = controller.get_pet(entity).unwrap();
        assert!(!pet.dead);
    }

    #[test]
    fn test_can_think_interval() {
        let mut controller = PetController::new();
        let entity = EntityId(1);
        controller.register_pet(test_pet());

        // Initially last_think_time = 0, can think at 100ms
        assert!(controller.can_think(entity, 100));
        assert!(!controller.can_think(entity, 50));

        controller.set_think_time(entity, 1000);
        assert!(!controller.can_think(entity, 1050));
        assert!(controller.can_think(entity, 1100));
    }

    #[test]
    fn test_default_controller_is_empty() {
        let controller = PetController::default();
        assert_eq!(controller.pet_count(), 0);
    }

    #[test]
    fn test_register_and_remove_pet() {
        let mut controller = PetController::new();
        let entity = EntityId(1);
        controller.register_pet(test_pet());
        assert_eq!(controller.pet_count(), 1);

        let removed = controller.remove_pet(entity);
        assert!(removed.is_some());
        assert_eq!(controller.pet_count(), 0);
        assert!(controller.get_pet(entity).is_none());
    }

    #[test]
    fn test_pet_intimacy_serialization() {
        assert_eq!(serde_json::to_string(&PetIntimacyLevel::Loyal).unwrap(), "\"Loyal\"");
        assert_eq!(
            serde_json::to_string(&PetHungerState::VeryHungry).unwrap(),
            "\"VeryHungry\""
        );
    }
}
