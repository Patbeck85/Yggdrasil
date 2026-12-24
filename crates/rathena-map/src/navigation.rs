//! Navigation module — path integration with A* from WP-7.2.
//! Provides high-level navigation services: path computation, waypoint
//! following, and movement validation using the SpatialGrid and Pathfinder.

use crate::pathfinding::{PathResult, Pathfinder};
use rathena_common::{EntityId, GridCoord};

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::debug;

/// Navigation mode — how the entity moves
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NavMode {
    /// Walk normally (avoid obstacles)
    Walk,
    /// Fly (ignore most obstacles)
    Fly,
    /// Teleport (instant, no path needed)
    Teleport,
    /// Follow another entity
    Follow,
}

/// Navigation state for an entity
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NavState {
    /// Entity being navigated
    pub entity_id: EntityId,
    /// Current position
    pub current_pos: GridCoord,
    /// Target position
    pub target_pos: GridCoord,
    /// Current path (list of waypoints)
    pub path: VecDeque<GridCoord>,
    /// Navigation mode
    pub mode: NavMode,
    /// Whether navigation is active
    pub active: bool,
    /// Movement speed (grid units per second)
    pub speed: u32,
}

impl NavState {
    /// Create a new navigation state
    pub fn new(entity_id: EntityId, pos: GridCoord) -> Self {
        Self {
            entity_id,
            current_pos: pos,
            target_pos: pos,
            path: VecDeque::new(),
            mode: NavMode::Walk,
            active: false,
            speed: 100, // 100 grid units/sec default
        }
    }

    /// Check if the entity has reached its target
    pub fn at_target(&self) -> bool {
        self.current_pos == self.target_pos
    }

    /// Get the next waypoint (without removing it)
    pub fn next_waypoint(&self) -> Option<GridCoord> {
        self.path.front().copied()
    }

    /// Consume the next waypoint
    pub fn consume_waypoint(&mut self) -> Option<GridCoord> {
        self.path.pop_front()
    }

    /// Get remaining waypoints count
    pub fn waypoints_remaining(&self) -> usize {
        self.path.len()
    }
}

/// Navigation service — computes and manages paths for entities
pub struct NavigationService {
    pathfinder: Pathfinder,
    /// Entity navigation states
    entity_states: Arc<RwLock<HashMap<EntityId, NavState>>>,
}

impl NavigationService {
    /// Create a new NavigationService with grid dimensions
    pub fn new(grid_width: u16, grid_height: u16) -> Self {
        Self {
            pathfinder: Pathfinder::new(grid_width, grid_height),
            entity_states: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Compute a path from start to goal, avoiding blocked cells
    pub fn compute_path<F>(&self, start: GridCoord, goal: GridCoord, is_blocked: F) -> PathResult
    where
        F: Fn(GridCoord) -> bool,
    {
        self.pathfinder.find_path(start, goal, is_blocked)
    }

    /// Register an entity for navigation
    pub async fn register_entity(&self, entity_id: EntityId, pos: GridCoord) {
        let state = NavState::new(entity_id, pos);
        let mut states = self.entity_states.write().await;
        states.insert(entity_id, state);
        debug!("Registered entity {} for navigation at {:?}", entity_id.0, pos);
    }

    /// Unregister an entity from navigation
    pub async fn unregister_entity(&self, entity_id: EntityId) {
        let mut states = self.entity_states.write().await;
        states.remove(&entity_id);
        debug!("Unregistered entity {} from navigation", entity_id.0);
    }

    /// Set a navigation target for an entity and compute a path
    pub async fn set_target<F>(
        &self,
        entity_id: EntityId,
        target: GridCoord,
        is_blocked: F,
        current_pos: GridCoord,
    ) -> PathResult
    where
        F: Fn(GridCoord) -> bool,
    {
        let path_result = self.pathfinder.find_path(current_pos, target, &is_blocked);

        let mut states = self.entity_states.write().await;
        if let Some(state) = states.get_mut(&entity_id) {
            state.target_pos = target;
            state.current_pos = current_pos;
            state.path = path_result.path.clone().into();
            state.active = path_result.found;
        } else {
            let mut path_deque: VecDeque<GridCoord> = VecDeque::new();
            for wp in &path_result.path {
                path_deque.push_back(*wp);
            }
            states.insert(
                entity_id,
                NavState {
                    entity_id,
                    current_pos,
                    target_pos: target,
                    path: path_deque,
                    mode: NavMode::Walk,
                    active: path_result.found,
                    speed: 100,
                },
            );
        }

        debug!(
            "Entity {} target set to {:?}, path found: {}, waypoints: {}",
            entity_id.0,
            target,
            path_result.found,
            path_result.path.len()
        );
        path_result
    }

    /// Get the navigation state for an entity
    pub async fn get_state(&self, entity_id: EntityId) -> Option<NavState> {
        let states = self.entity_states.read().await;
        states.get(&entity_id).cloned()
    }

    /// Update an entity's current position
    pub async fn update_position(&self, entity_id: EntityId, pos: GridCoord) {
        let mut states = self.entity_states.write().await;
        if let Some(state) = states.get_mut(&entity_id) {
            state.current_pos = pos;

            // If we've reached the current waypoint, consume it
            if let Some(next) = state.next_waypoint() {
                if pos == next {
                    state.consume_waypoint();
                }
            }

            // If at target, deactivate
            if state.at_target() {
                state.active = false;
                state.path.clear();
            }
        }
    }

    /// Set navigation mode for an entity
    pub async fn set_mode(&self, entity_id: EntityId, mode: NavMode) -> bool {
        let mut states = self.entity_states.write().await;
        if let Some(state) = states.get_mut(&entity_id) {
            state.mode = mode;
            true
        } else {
            false
        }
    }

    /// Set movement speed for an entity
    pub async fn set_speed(&self, entity_id: EntityId, speed: u32) -> bool {
        let mut states = self.entity_states.write().await;
        if let Some(state) = states.get_mut(&entity_id) {
            state.speed = speed;
            true
        } else {
            false
        }
    }

    /// Stop navigation for an entity
    pub async fn stop(&self, entity_id: EntityId) -> bool {
        let mut states = self.entity_states.write().await;
        if let Some(state) = states.get_mut(&entity_id) {
            state.active = false;
            state.path.clear();
            true
        } else {
            false
        }
    }

    /// Check if an entity is navigating
    pub async fn is_navigating(&self, entity_id: EntityId) -> bool {
        let states = self.entity_states.read().await;
        states.get(&entity_id).map(|s| s.active).unwrap_or(false)
    }

    /// Get all navigating entities
    pub async fn get_navigating_entities(&self) -> Vec<EntityId> {
        let states = self.entity_states.read().await;
        states.iter().filter(|(_, s)| s.active).map(|(id, _)| *id).collect()
    }

    /// Get the grid dimensions
    pub fn dimensions(&self) -> (u16, u16) {
        (self.pathfinder.grid_width(), self.pathfinder.grid_height())
    }

    /// Check if a straight line path is clear (line-of-sight based)
    pub fn is_path_clear<F>(&self, start: GridCoord, goal: GridCoord, is_blocked: F) -> bool
    where
        F: Fn(GridCoord) -> bool,
    {
        // Use Bresenham line to check all cells between start and goal
        let cells = bresenham_line(start, goal);
        cells.iter().all(|cell| !is_blocked(*cell))
    }
}

/// Bresenham line algorithm — generates grid cells between two points
/// Includes both endpoints.
fn bresenham_line(start: GridCoord, end: GridCoord) -> Vec<GridCoord> {
    let mut cells = Vec::new();

    let x0 = i32::from(start.x);
    let y0 = i32::from(start.y);
    let x1 = i32::from(end.x);
    let y1 = i32::from(end.y);

    let dx = x1.wrapping_sub(x0).abs();
    let dy = y1.wrapping_sub(y0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx.wrapping_sub(dy);

    let mut x = x0;
    let mut y = y0;

    loop {
        cells.push(GridCoord {
            x: u16::try_from(x).unwrap_or(0),
            y: u16::try_from(y).unwrap_or(0),
        });

        if x == x1 && y == y1 {
            break;
        }

        let e2 = (2i32).wrapping_mul(err);
        if e2 > dy.wrapping_neg() {
            err = err.wrapping_sub(dy);
            x = x.wrapping_add(sx);
        }
        if e2 < dx {
            err = err.wrapping_add(dx);
            y = y.wrapping_add(sy);
        }
    }

    cells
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

    #[test]
    fn test_nav_state_new() {
        let state = NavState::new(EntityId(1), GridCoord { x: 10, y: 20 });
        assert_eq!(state.entity_id, EntityId(1));
        assert_eq!(state.current_pos, GridCoord { x: 10, y: 20 });
        assert_eq!(state.target_pos, GridCoord { x: 10, y: 20 });
        assert!(state.path.is_empty());
        assert!(!state.active);
        assert_eq!(state.speed, 100);
    }

    #[test]
    fn test_nav_state_at_target() {
        let mut state = NavState::new(EntityId(1), GridCoord { x: 5, y: 5 });
        assert!(state.at_target());

        state.target_pos = GridCoord { x: 10, y: 10 };
        assert!(!state.at_target());
    }

    #[test]
    fn test_nav_state_waypoints() {
        let mut state = NavState::new(EntityId(1), GridCoord { x: 0, y: 0 });
        state.path.push_back(GridCoord { x: 1, y: 0 });
        state.path.push_back(GridCoord { x: 2, y: 0 });

        assert_eq!(state.waypoints_remaining(), 2);
        assert_eq!(state.next_waypoint(), Some(GridCoord { x: 1, y: 0 }));

        let consumed = state.consume_waypoint();
        assert_eq!(consumed, Some(GridCoord { x: 1, y: 0 }));
        assert_eq!(state.waypoints_remaining(), 1);
    }

    #[tokio::test]
    async fn test_register_and_unregister() {
        let nav = NavigationService::new(100, 100);

        nav.register_entity(EntityId(1), GridCoord { x: 0, y: 0 }).await;
        assert!(!nav.is_navigating(EntityId(1)).await); // Not navigating yet, just registered

        let state = nav.get_state(EntityId(1)).await;
        assert!(state.is_some());
        assert_eq!(state.unwrap().entity_id, EntityId(1));

        nav.unregister_entity(EntityId(1)).await;
        let state = nav.get_state(EntityId(1)).await;
        assert!(state.is_none());
    }

    #[tokio::test]
    async fn test_set_target() {
        let nav = NavigationService::new(100, 100);
        nav.register_entity(EntityId(1), GridCoord { x: 0, y: 0 }).await;

        let result = nav
            .set_target(
                EntityId(1),
                GridCoord { x: 5, y: 5 },
                |_| false,
                GridCoord { x: 0, y: 0 },
            )
            .await;

        assert!(result.found);
        assert!(nav.is_navigating(EntityId(1)).await);

        let state = nav.get_state(EntityId(1)).await.unwrap();
        assert_eq!(state.target_pos, GridCoord { x: 5, y: 5 });
        assert!(state.active);
    }

    #[tokio::test]
    async fn test_set_target_blocked() {
        let nav = NavigationService::new(100, 100);
        nav.register_entity(EntityId(1), GridCoord { x: 0, y: 0 }).await;

        // Block the goal
        let result = nav
            .set_target(
                EntityId(1),
                GridCoord { x: 5, y: 5 },
                |coord| coord == GridCoord { x: 5, y: 5 },
                GridCoord { x: 0, y: 0 },
            )
            .await;

        assert!(!result.found);
        assert!(!nav.is_navigating(EntityId(1)).await);
    }

    #[tokio::test]
    async fn test_update_position() {
        let nav = NavigationService::new(100, 100);
        nav.register_entity(EntityId(1), GridCoord { x: 0, y: 0 }).await;

        nav.set_target(
            EntityId(1),
            GridCoord { x: 2, y: 0 },
            |_| false,
            GridCoord { x: 0, y: 0 },
        )
        .await;

        // Move to first waypoint
        nav.update_position(EntityId(1), GridCoord { x: 1, y: 0 }).await;

        let state = nav.get_state(EntityId(1)).await.unwrap();
        assert_eq!(state.current_pos, GridCoord { x: 1, y: 0 });
        // Path includes start point (0,0), (1,0), (2,0) - none match current pos yet
        assert_eq!(state.waypoints_remaining(), 3);

        // Move to target
        nav.update_position(EntityId(1), GridCoord { x: 2, y: 0 }).await;

        let state = nav.get_state(EntityId(1)).await.unwrap();
        assert!(!state.active); // Reached target
        assert_eq!(state.waypoints_remaining(), 0);
    }

    #[tokio::test]
    async fn test_set_mode() {
        let nav = NavigationService::new(100, 100);
        nav.register_entity(EntityId(1), GridCoord { x: 0, y: 0 }).await;

        assert!(nav.set_mode(EntityId(1), NavMode::Fly).await);
        let state = nav.get_state(EntityId(1)).await.unwrap();
        assert_eq!(state.mode, NavMode::Fly);

        assert!(!nav.set_mode(EntityId(999), NavMode::Fly).await);
    }

    #[tokio::test]
    async fn test_set_speed() {
        let nav = NavigationService::new(100, 100);
        nav.register_entity(EntityId(1), GridCoord { x: 0, y: 0 }).await;

        assert!(nav.set_speed(EntityId(1), 200).await);
        let state = nav.get_state(EntityId(1)).await.unwrap();
        assert_eq!(state.speed, 200);
    }

    #[tokio::test]
    async fn test_stop() {
        let nav = NavigationService::new(100, 100);
        nav.register_entity(EntityId(1), GridCoord { x: 0, y: 0 }).await;

        nav.set_target(
            EntityId(1),
            GridCoord { x: 5, y: 5 },
            |_| false,
            GridCoord { x: 0, y: 0 },
        )
        .await;
        assert!(nav.is_navigating(EntityId(1)).await);

        assert!(nav.stop(EntityId(1)).await);
        assert!(!nav.is_navigating(EntityId(1)).await);

        let state = nav.get_state(EntityId(1)).await.unwrap();
        assert_eq!(state.waypoints_remaining(), 0);
    }

    #[tokio::test]
    async fn test_get_navigating_entities() {
        let nav = NavigationService::new(100, 100);

        nav.register_entity(EntityId(1), GridCoord { x: 0, y: 0 }).await;
        nav.register_entity(EntityId(2), GridCoord { x: 10, y: 10 }).await;

        nav.set_target(
            EntityId(1),
            GridCoord { x: 5, y: 5 },
            |_| false,
            GridCoord { x: 0, y: 0 },
        )
        .await;

        let navigating = nav.get_navigating_entities().await;
        assert_eq!(navigating.len(), 1);
        assert_eq!(navigating[0], EntityId(1));
    }

    #[test]
    fn test_is_path_clear() {
        let nav = NavigationService::new(100, 100);

        // Clear path
        assert!(nav.is_path_clear(GridCoord { x: 0, y: 0 }, GridCoord { x: 3, y: 0 }, |_| false));

        // Blocked path
        assert!(!nav.is_path_clear(GridCoord { x: 0, y: 0 }, GridCoord { x: 3, y: 0 }, |coord| coord.x == 2));
    }

    #[test]
    fn test_dimensions() {
        let nav = NavigationService::new(200, 150);
        let (w, h) = nav.dimensions();
        assert_eq!(w, 200);
        assert_eq!(h, 150);
    }
}
