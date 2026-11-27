//! MapActor — entity type for players, NPCs, mobs, and other map objects.
//! Represents anything that can exist on a map with a position and state.

use rathena_common::{CharId, EntityId, GridCoord, MapId};
use serde::{Deserialize, Serialize};
use std::time::SystemTime;
use tracing::debug;

/// Actor type — distinguishes what kind of entity this is
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActorType {
    Player,
    Npc,
    Mob,
    Pet,
    Homunculus,
    Mercenary,
    Elemental,
    Object,
}

/// Movement state of an actor
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MovementState {
    Standing,
    Walking,
    Running,
    Sitting,
    Dead,
}

/// MapActor — a living entity on a map
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MapActor {
    pub entity_id: EntityId,
    pub actor_type: ActorType,
    pub map_id: MapId,
    pub position: GridCoord,
    pub movement_state: MovementState,
    pub name: String,
    pub owner_id: Option<EntityId>, // For pets/homunculi/mercenaries
    pub char_id: Option<CharId>,    // For player actors
    pub created_at: u64,
    pub last_move: u64,
}

impl MapActor {
    /// Create a new MapActor
    pub fn new(entity_id: EntityId, map_id: MapId, name: String) -> Self {
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);

        Self {
            entity_id,
            actor_type: ActorType::Object,
            map_id,
            position: GridCoord::new(0, 0),
            movement_state: MovementState::Standing,
            name,
            owner_id: None,
            char_id: None,
            created_at: now,
            last_move: now,
        }
    }

    /// Create a new player actor
    pub fn new_player(entity_id: EntityId, map_id: MapId, char_id: CharId, name: String) -> Self {
        let mut actor = Self::new(entity_id, map_id, name);
        actor.actor_type = ActorType::Player;
        actor.char_id = Some(char_id);
        actor
    }

    /// Create a new NPC actor
    pub fn new_npc(entity_id: EntityId, map_id: MapId, name: String) -> Self {
        let mut actor = Self::new(entity_id, map_id, name);
        actor.actor_type = ActorType::Npc;
        actor
    }

    /// Create a new mob actor
    pub fn new_mob(entity_id: EntityId, map_id: MapId, name: String) -> Self {
        let mut actor = Self::new(entity_id, map_id, name);
        actor.actor_type = ActorType::Mob;
        actor
    }

    /// Set the actor's position
    pub fn set_position(&mut self, pos: GridCoord) {
        debug!("Actor {:?} moved from {:?} to {:?}", self.entity_id, self.position, pos);
        self.position = pos;
        self.last_move = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
    }

    /// Set the movement state
    pub fn set_movement_state(&mut self, state: MovementState) {
        debug!(
            "Actor {:?} movement state: {:?} -> {:?}",
            self.entity_id, self.movement_state, state
        );
        self.movement_state = state;
    }

    /// Get the distance to another actor (in grid units, Manhattan distance)
    pub fn distance_to(&self, other: &MapActor) -> u32 {
        let dx = self.position.x.abs_diff(other.position.x);
        let dy = self.position.y.abs_diff(other.position.y);
        dx.saturating_add(dy).into()
    }

    /// Check if this actor is within a given distance of another
    pub fn is_within_distance(&self, other: &MapActor, max_distance: u32) -> bool {
        self.distance_to(other) <= max_distance
    }

    /// Check if the actor is a player
    pub fn is_player(&self) -> bool {
        matches!(self.actor_type, ActorType::Player)
    }

    /// Check if the actor is an NPC
    pub fn is_npc(&self) -> bool {
        matches!(self.actor_type, ActorType::Npc)
    }

    /// Check if the actor is a mob
    pub fn is_mob(&self) -> bool {
        matches!(self.actor_type, ActorType::Mob)
    }

    /// Get the display name
    pub fn display_name(&self) -> &str {
        &self.name
    }

    /// Set the owner (for pets, homunculi, mercenaries)
    pub fn set_owner(&mut self, owner_id: EntityId) {
        self.owner_id = Some(owner_id);
    }

    /// Get the uptime in seconds
    pub fn uptime_seconds(&self) -> u64 {
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        now.saturating_sub(self.created_at)
    }
}

impl Default for MapActor {
    fn default() -> Self {
        Self::new(EntityId(0), MapId(0), "Default".to_string())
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
    use rathena_common::{CharId, EntityId, GridCoord, MapId};

    #[test]
    fn test_map_actor_new() {
        let actor = MapActor::new(EntityId(1), MapId(5), "TestActor".to_string());
        assert_eq!(actor.entity_id.0, 1);
        assert_eq!(actor.map_id.0, 5);
        assert_eq!(actor.name, "TestActor");
        assert_eq!(actor.actor_type, ActorType::Object);
        assert_eq!(actor.position, GridCoord::new(0, 0));
        assert_eq!(actor.movement_state, MovementState::Standing);
    }

    #[test]
    fn test_new_player() {
        let actor = MapActor::new_player(EntityId(1), MapId(5), CharId(42), "Hero".to_string());
        assert_eq!(actor.actor_type, ActorType::Player);
        assert_eq!(actor.char_id, Some(CharId(42)));
        assert_eq!(actor.name, "Hero");
    }

    #[test]
    fn test_new_npc() {
        let actor = MapActor::new_npc(EntityId(2), MapId(5), "ToolDealer".to_string());
        assert_eq!(actor.actor_type, ActorType::Npc);
        assert_eq!(actor.name, "ToolDealer");
    }

    #[test]
    fn test_new_mob() {
        let actor = MapActor::new_mob(EntityId(3), MapId(5), "Poring".to_string());
        assert_eq!(actor.actor_type, ActorType::Mob);
        assert_eq!(actor.name, "Poring");
    }

    #[test]
    fn test_set_position() {
        let mut actor = MapActor::new(EntityId(1), MapId(5), "Test".to_string());
        actor.set_position(GridCoord { x: 100, y: 200 });
        assert_eq!(actor.position, GridCoord { x: 100, y: 200 });
    }

    #[test]
    fn test_set_movement_state() {
        let mut actor = MapActor::new(EntityId(1), MapId(5), "Test".to_string());
        assert_eq!(actor.movement_state, MovementState::Standing);
        actor.set_movement_state(MovementState::Walking);
        assert_eq!(actor.movement_state, MovementState::Walking);
        actor.set_movement_state(MovementState::Dead);
        assert_eq!(actor.movement_state, MovementState::Dead);
    }

    #[test]
    fn test_distance_to() {
        let actor1 = MapActor::new(EntityId(1), MapId(5), "A1".to_string());
        let mut actor2 = MapActor::new(EntityId(2), MapId(5), "A2".to_string());
        actor2.set_position(GridCoord { x: 10, y: 10 });

        let mut actor1_copy = actor1.clone();
        actor1_copy.set_position(GridCoord { x: 3, y: 7 });

        let dist = actor1_copy.distance_to(&actor2);
        assert_eq!(dist, 10); // |3-10| + |7-10| = 7 + 3 = 10
    }

    #[test]
    fn test_is_within_distance() {
        let mut actor1 = MapActor::new(EntityId(1), MapId(5), "A1".to_string());
        actor1.set_position(GridCoord { x: 0, y: 0 });

        let mut actor2 = MapActor::new(EntityId(2), MapId(5), "A2".to_string());
        actor2.set_position(GridCoord { x: 3, y: 4 });

        // Manhattan distance = 7
        assert!(actor1.is_within_distance(&actor2, 7));
        assert!(!actor1.is_within_distance(&actor2, 6));
    }

    #[test]
    fn test_is_player_is_npc_is_mob() {
        let player = MapActor::new_player(EntityId(1), MapId(1), CharId(1), "P".to_string());
        let npc = MapActor::new_npc(EntityId(2), MapId(1), "N".to_string());
        let mob = MapActor::new_mob(EntityId(3), MapId(1), "M".to_string());

        assert!(player.is_player());
        assert!(!player.is_npc());
        assert!(!player.is_mob());

        assert!(!npc.is_player());
        assert!(npc.is_npc());
        assert!(!npc.is_mob());

        assert!(!mob.is_player());
        assert!(!mob.is_npc());
        assert!(mob.is_mob());
    }

    #[test]
    fn test_set_owner() {
        let mut actor = MapActor::new(EntityId(1), MapId(1), "Pet".to_string());
        assert!(actor.owner_id.is_none());
        actor.set_owner(EntityId(42));
        assert_eq!(actor.owner_id, Some(EntityId(42)));
    }

    #[test]
    fn test_uptime_seconds() {
        let actor = MapActor::new(EntityId(1), MapId(1), "Test".to_string());
        // Uptime should be very small (just created)
        assert!(actor.uptime_seconds() < 10);
    }

    #[test]
    fn test_default() {
        let actor = MapActor::default();
        assert_eq!(actor.entity_id, EntityId(0));
        assert_eq!(actor.map_id, MapId(0));
        assert_eq!(actor.name, "Default");
    }

    #[test]
    fn test_display_name() {
        let actor = MapActor::new(EntityId(1), MapId(1), "MyName".to_string());
        assert_eq!(actor.display_name(), "MyName");
    }

    #[test]
    fn test_serialization() {
        let actor = MapActor::new_player(EntityId(1), MapId(5), CharId(42), "Hero".to_string());
        let json = serde_json::to_string(&actor).unwrap();
        assert!(json.contains("Hero"));
        assert!(json.contains("42"));
        assert!(json.contains("Player"));

        let deserialized: MapActor = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.entity_id, actor.entity_id);
        assert_eq!(deserialized.name, actor.name);
    }
}
