//! Unit Controller — Movement, Attack, Cast state machine.
//! Manages per-entity unit state (walkpath, target, skill cast timers,
//! attack timers, can-move/can-act ticks) and delay events.
//! Mirrors rAthena `unit_data` (vendor/rathena-ref/src/map/unit.hpp).
//! Zero unsafe_code, strict clippy, deterministic by default.

use bitflags::bitflags;
use rathena_common::{EntityId, GridCoord};

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tracing::debug;

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
    pub struct UnitState: u32 {
        /// Walk target may be changed by scripts / AI
        const CHANGE_WALK_TARGET = 1 << 0;
        /// Skill cast was cancelled
        const SKILL_CAST_CANCEL = 1 << 1;
        /// Continue attacking after reaching chase target
        const ATTACK_CONTINUE = 1 << 2;
        /// Execute action on step (playtester)
        const STEP_ATTACK = 1 << 3;
        /// Use easy walk (monster idle walk)
        const WALK_EASY = 1 << 4;
        /// Unit is running (faster walk)
        const RUNNING = 1 << 5;
        /// Walk driven by script command
        const WALK_SCRIPT = 1 << 6;
        /// Movement is blocked
        const BLOCKED_MOVE = 1 << 7;
        /// Skill usage is blocked
        const BLOCKED_SKILL = 1 << 8;
        /// Ignore cell stack limit
        const IGNORE_CELL_STACK_LIMIT = 1 << 9;
        /// Force walk (disable monster idle / random walk)
        const FORCE_WALK = 1 << 10;
    }
}

/// 8 movement directions — matches rAthena `dirx`/`diry` lookup (unit.cpp).
///
/// ```text
///   1 0 7
///   2 . 6
///   3 4 5
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Direction {
    North = 0,
    NorthWest = 1,
    West = 2,
    SouthWest = 3,
    South = 4,
    SouthEast = 5,
    East = 6,
    NorthEast = 7,
}

impl Direction {
    /// Offset (dx, dy) for this direction (matches rAthena `dirx`/`diry`).
    pub const fn offset(self) -> (i16, i16) {
        match self {
            Direction::North => (0, 1),
            Direction::NorthWest => (-1, 1),
            Direction::West => (-1, 0),
            Direction::SouthWest => (-1, -1),
            Direction::South => (0, -1),
            Direction::SouthEast => (1, -1),
            Direction::East => (1, 0),
            Direction::NorthEast => (1, 1),
        }
    }
}

/// Apply a signed direction offset to an unsigned coordinate without panicking
/// or truncating (saturating arithmetic).
fn apply_offset(value: u16, offset: i16) -> u16 {
    match offset {
        1 => value.saturating_add(1),
        -1 => value.saturating_sub(1),
        _ => value,
    }
}

/// Move a coordinate by a direction, clamped to grid bounds.
pub fn move_in_direction(pos: GridCoord, dir: Direction, grid_width: u16, grid_height: u16) -> GridCoord {
    let (dx, dy) = dir.offset();
    let new_x = apply_offset(pos.x, dx).min(grid_width.saturating_sub(1));
    let new_y = apply_offset(pos.y, dy).min(grid_height.saturating_sub(1));
    GridCoord { x: new_x, y: new_y }
}

/// Walk path — ordered list of grid cells to walk to, with a read cursor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WalkPath {
    /// Cells from start to goal (inclusive)
    pub coords: Vec<GridCoord>,
    /// Index of the next cell to step into
    pub path_pos: usize,
}

impl WalkPath {
    /// Create an empty walk path
    pub fn new() -> Self {
        Self {
            coords: Vec::new(),
            path_pos: 0,
        }
    }

    /// Number of cells in the path
    pub fn len(&self) -> usize {
        self.coords.len()
    }

    /// True when no cells are queued
    pub fn is_empty(&self) -> bool {
        self.coords.is_empty()
    }

    /// Cells remaining to walk (len - path_pos)
    pub fn remaining(&self) -> usize {
        self.coords.len().saturating_sub(self.path_pos)
    }

    /// The cell the unit is currently stepping into (or None if at end)
    pub fn current(&self) -> Option<GridCoord> {
        self.coords.get(self.path_pos).copied()
    }

    /// Advance the cursor by one cell
    pub fn advance(&mut self) {
        self.path_pos = self.path_pos.saturating_add(1);
    }

    /// Replace the path and reset the cursor
    pub fn set(&mut self, coords: Vec<GridCoord>) {
        self.coords = coords;
        self.path_pos = 0;
    }

    /// Clear the path
    pub fn clear(&mut self) {
        self.coords.clear();
        self.path_pos = 0;
    }
}

impl Default for WalkPath {
    fn default() -> Self {
        Self::new()
    }
}

/// Target of a skill cast — either an entity or a ground position.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CastTarget {
    /// Cast on an entity
    Id(EntityId),
    /// Cast on a ground position
    Position(GridCoord),
}

/// State of an active skill cast.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CastState {
    /// No cast in progress
    Idle,
    /// A skill is being cast
    Casting {
        /// Skill being cast
        skill_id: u16,
        /// Skill level
        skill_lv: u16,
        /// Cast target
        target: CastTarget,
        /// Tick when the cast started
        cast_start_tick: u64,
        /// Cast duration in milliseconds
        cast_duration_ms: u32,
    },
}

/// State of an active attack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AttackState {
    /// Not attacking
    Idle,
    /// Attacking a target
    Attacking {
        /// Target entity id
        target_id: EntityId,
        /// Tick when the next attack becomes available
        attack_timer: u64,
    },
}

/// Delay event type — mirrors rAthena `e_delay_event`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DelayEvent {
    /// Normal attack executed
    Attack,
    /// Started casting a target skill
    CastBeginId,
    /// Started casting a ground skill
    CastBeginPos,
    /// Finished casting a skill
    CastEnd,
    /// Skill cast was cancelled
    CastCancel,
    /// Unit got damaged
    Damaged,
    /// Parry activated
    Parry,
}

/// Per-entity unit state — mirrors rAthena `unit_data` (subset for WP-8.4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitData {
    pub entity_id: EntityId,
    /// Current attack/chase target
    pub target: Option<EntityId>,
    /// Chase target (walk toward, then attack when in range)
    pub target_to: Option<EntityId>,
    /// Queued walk path
    pub walkpath: WalkPath,
    /// Walk target X (when walking to a coordinate)
    pub to_x: Option<u16>,
    /// Walk target Y (when walking to a coordinate)
    pub to_y: Option<u16>,
    /// Current facing direction
    pub dir: Direction,
    /// Earliest tick at which the unit may move
    pub canmove_tick: u64,
    /// Earliest tick at which the unit may act (attack/cast)
    pub canact_tick: u64,
    /// Current attack state
    pub attack_state: AttackState,
    /// Current cast state
    pub cast_state: CastState,
    /// Chase range (attack when within this many cells)
    pub chaserange: u32,
    /// Tick of the last damage taken
    pub dmg_tick: u64,
    /// Tick until which the unit cannot be stopped (endure)
    pub endure_tick: u64,
    /// Unit state bitflags
    pub state: UnitState,
}

impl UnitData {
    /// Create a new empty unit data for an entity
    pub fn new(entity_id: EntityId) -> Self {
        Self {
            entity_id,
            target: None,
            target_to: None,
            walkpath: WalkPath::new(),
            to_x: None,
            to_y: None,
            dir: Direction::South,
            canmove_tick: 0,
            canact_tick: 0,
            attack_state: AttackState::Idle,
            cast_state: CastState::Idle,
            chaserange: 2,
            dmg_tick: 0,
            endure_tick: 0,
            state: UnitState::empty(),
        }
    }

    /// Whether the unit may move right now (canmove_tick <= now)
    pub fn can_move(&self, now: u64) -> bool {
        now >= self.canmove_tick
    }

    /// Whether the unit may act (attack/cast) right now (canact_tick <= now)
    pub fn can_act(&self, now: u64) -> bool {
        now >= self.canact_tick
    }

    /// Whether the unit is currently walking (has remaining path cells)
    pub fn is_walking(&self) -> bool {
        !self.walkpath.is_empty() && self.walkpath.remaining() > 0
    }

    /// Whether the unit is currently attacking
    pub fn is_attacking(&self) -> bool {
        matches!(self.attack_state, AttackState::Attacking { .. })
    }

    /// Whether the unit is currently casting a skill
    pub fn is_casting(&self) -> bool {
        matches!(self.cast_state, CastState::Casting { .. })
    }

    /// Whether the current cast has expired (cast_start + duration <= now)
    pub fn cast_expired(&self, now: u64) -> bool {
        match self.cast_state {
            CastState::Casting {
                cast_start_tick,
                cast_duration_ms,
                ..
            } => now >= cast_start_tick.saturating_add(cast_duration_ms as u64),
            CastState::Idle => true,
        }
    }
}

/// Unit controller — manages unit state for all entities on a map.
pub struct UnitController {
    units: HashMap<EntityId, UnitData>,
}

impl Default for UnitController {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Debug)]
pub struct SkillUsePosParams {
    pub src_id: EntityId,
    pub x: u16,
    pub y: u16,
    pub skill_id: u16,
    pub skill_lv: u16,
    pub cast_duration_ms: u32,
    pub now_ms: u64,
}

impl UnitController {
    /// Create a new empty unit controller
    pub fn new() -> Self {
        Self { units: HashMap::new() }
    }

    /// Get a reference to an entity's unit data
    pub fn get_unit_data(&self, entity_id: EntityId) -> Option<&UnitData> {
        self.units.get(&entity_id)
    }

    /// Get a mutable reference to an entity's unit data
    pub fn get_unit_data_mut(&mut self, entity_id: EntityId) -> Option<&mut UnitData> {
        self.units.get_mut(&entity_id)
    }

    /// Ensure unit data exists for an entity and return a mutable reference
    pub fn ensure_unit_data(&mut self, entity_id: EntityId) -> &mut UnitData {
        self.units.entry(entity_id).or_insert_with(|| UnitData::new(entity_id))
    }

    /// Remove unit data for an entity (e.g. on despawn)
    pub fn remove_unit(&mut self, entity_id: EntityId) -> Option<UnitData> {
        self.units.remove(&entity_id)
    }

    /// Number of entities tracked
    pub fn entity_count(&self) -> usize {
        self.units.len()
    }

    // --- Movement -----------------------------------------------------------

    /// Set a full walk path for an entity.
    pub fn set_walkpath(&mut self, entity_id: EntityId, coords: Vec<GridCoord>) -> bool {
        let data = self.ensure_unit_data(entity_id);
        data.walkpath.set(coords);
        debug!(
            "Set walkpath for entity {} ({} cells)",
            entity_id.0,
            data.walkpath.len()
        );
        true
    }

    /// Clear the walk path for an entity (stop walking to a coordinate)
    pub fn clear_walkpath(&mut self, entity_id: EntityId) -> bool {
        let data = match self.get_unit_data_mut(entity_id) {
            Some(d) => d,
            None => return false,
        };
        data.walkpath.clear();
        data.to_x = None;
        data.to_y = None;
        debug!("Cleared walkpath for entity {}", entity_id.0);
        true
    }

    /// Walk to a coordinate: store the walk target and a direct path.
    /// `current_pos` is the entity's current map position.
    pub fn walk_to_xy(&mut self, entity_id: EntityId, target_x: u16, target_y: u16, current_pos: GridCoord) -> bool {
        let data = self.ensure_unit_data(entity_id);
        data.to_x = Some(target_x);
        data.to_y = Some(target_y);
        // Direct 2-cell path: current -> target (obstacle avoidance handled by map server)
        let path = if current_pos.x == target_x && current_pos.y == target_y {
            vec![current_pos]
        } else {
            vec![
                current_pos,
                GridCoord {
                    x: target_x,
                    y: target_y,
                },
            ]
        };
        data.walkpath.set(path);
        debug!("Entity {} walking to ({}, {})", entity_id.0, target_x, target_y);
        true
    }

    /// Walk toward a target entity within `range` cells (chase intent).
    pub fn walk_to_bl(&mut self, entity_id: EntityId, target_id: EntityId, range: u32) -> bool {
        let data = self.ensure_unit_data(entity_id);
        data.target_to = Some(target_id);
        data.chaserange = range;
        debug!(
            "Entity {} chasing entity {} within range {}",
            entity_id.0, target_id.0, range
        );
        true
    }

    /// Stop walking. `canmove_delay_ms` delays the next movement (like
    /// C++ `unit_stop_walking(bl, type, canmove_delay)`).
    pub fn stop_walking(&mut self, entity_id: EntityId, canmove_delay_ms: u32, now_ms: u64) -> bool {
        let data = match self.get_unit_data_mut(entity_id) {
            Some(d) => d,
            None => return false,
        };
        data.walkpath.clear();
        data.to_x = None;
        data.to_y = None;
        data.target_to = None;
        data.canmove_tick = now_ms.saturating_add(canmove_delay_ms as u64);
        debug!(
            "Entity {} stopped walking (canmove at {})",
            entity_id.0, data.canmove_tick
        );
        true
    }

    /// Set the facing direction of an entity.
    pub fn set_dir(&mut self, entity_id: EntityId, dir: Direction) -> bool {
        let data = self.ensure_unit_data(entity_id);
        data.dir = dir;
        debug!("Entity {} direction set to {:?}", entity_id.0, dir);
        true
    }

    /// Get the facing direction of an entity
    pub fn get_dir(&self, entity_id: EntityId) -> Option<Direction> {
        self.get_unit_data(entity_id).map(|d| d.dir)
    }

    // --- Attack -------------------------------------------------------------

    /// Start attacking a target.
    /// `continuous` — whether to continue attacking after reaching chase range.
    pub fn attack(&mut self, src_id: EntityId, target_id: EntityId, continuous: bool, now_ms: u64) -> bool {
        let data = self.ensure_unit_data(src_id);
        data.target = Some(target_id);
        data.attack_state = AttackState::Attacking {
            target_id,
            attack_timer: now_ms,
        };
        if continuous {
            data.state.insert(UnitState::ATTACK_CONTINUE);
        } else {
            data.state.remove(UnitState::ATTACK_CONTINUE);
        }
        debug!("Entity {} attacking entity {}", src_id.0, target_id.0);
        true
    }

    /// Stop attacking for an entity
    pub fn stop_attack(&mut self, entity_id: EntityId) -> bool {
        let data = match self.get_unit_data_mut(entity_id) {
            Some(d) => d,
            None => return false,
        };
        data.attack_state = AttackState::Idle;
        data.state.remove(UnitState::ATTACK_CONTINUE);
        data.target = None;
        debug!("Entity {} stopped attacking", entity_id.0);
        true
    }

    /// Whether the entity may attack `target_id` right now (in range, can_act)
    pub fn can_attack(&self, entity_id: EntityId, target_id: EntityId, now_ms: u64) -> bool {
        let Some(data) = self.get_unit_data(entity_id) else {
            return false;
        };
        if !data.can_act(now_ms) {
            return false;
        }
        match &data.attack_state {
            AttackState::Attacking { target_id: t, .. } => *t == target_id,
            AttackState::Idle => false,
        }
    }

    // --- Cast ---------------------------------------------------------------

    /// Start casting a skill on an entity target.
    pub fn skill_use_id(
        &mut self,
        src_id: EntityId,
        target_id: EntityId,
        skill_id: u16,
        skill_lv: u16,
        cast_duration_ms: u32,
        now_ms: u64,
    ) -> bool {
        let data = self.ensure_unit_data(src_id);
        data.cast_state = CastState::Casting {
            skill_id,
            skill_lv,
            target: CastTarget::Id(target_id),
            cast_start_tick: now_ms,
            cast_duration_ms,
        };
        data.canact_tick = now_ms.saturating_add(cast_duration_ms as u64);
        debug!(
            "Entity {} casting skill {} on entity {}",
            src_id.0, skill_id, target_id.0
        );
        true
    }

    /// Start casting a skill on a ground position.
    pub fn skill_use_pos(&mut self, params: SkillUsePosParams) -> bool {
        let SkillUsePosParams {
            src_id,
            x,
            y,
            skill_id,
            skill_lv,
            cast_duration_ms,
            now_ms,
        } = params;
        let data = self.ensure_unit_data(src_id);
        data.cast_state = CastState::Casting {
            skill_id,
            skill_lv,
            target: CastTarget::Position(GridCoord { x, y }),
            cast_start_tick: now_ms,
            cast_duration_ms,
        };
        data.canact_tick = now_ms.saturating_add(cast_duration_ms as u64);
        debug!(
            "Entity {} casting skill {} on position ({}, {})",
            src_id.0, skill_id, x, y
        );
        true
    }

    /// Cancel the current skill cast (like C++ `unit_skillcastcancel`)
    pub fn skill_cast_cancel(&mut self, entity_id: EntityId) -> bool {
        let data = match self.get_unit_data_mut(entity_id) {
            Some(d) => d,
            None => return false,
        };
        if matches!(data.cast_state, CastState::Idle) {
            return false;
        }
        data.cast_state = CastState::Idle;
        data.state.insert(UnitState::SKILL_CAST_CANCEL);
        debug!("Entity {} skill cast cancelled", entity_id.0);
        true
    }

    // --- Delay events -------------------------------------------------------

    /// Apply a delay event to an entity (sets canmove/canact ticks).
    /// `delay_ms` is the duration the unit is delayed for the given event.
    pub fn apply_delay(&mut self, entity_id: EntityId, event: DelayEvent, delay_ms: u32, now_ms: u64) -> bool {
        let data = self.ensure_unit_data(entity_id);
        let until = now_ms.saturating_add(delay_ms as u64);
        match event {
            DelayEvent::Attack | DelayEvent::CastEnd | DelayEvent::CastCancel => {
                // Action delay — affects can_act
                data.canact_tick = data.canact_tick.max(until);
            }
            DelayEvent::CastBeginId | DelayEvent::CastBeginPos => {
                // Cast begin delays both move and act
                data.canmove_tick = data.canmove_tick.max(until);
                data.canact_tick = data.canact_tick.max(until);
            }
            DelayEvent::Damaged => {
                // Being damaged delays movement briefly (flinch)
                data.canmove_tick = data.canmove_tick.max(until);
                data.dmg_tick = until;
            }
            DelayEvent::Parry => {
                // Parry delays action
                data.canact_tick = data.canact_tick.max(until);
            }
        }
        debug!("Entity {} delay event {:?} until {}", entity_id.0, event, until);
        true
    }

    /// Tick the controller at `now_ms`. Expired casts are completed.
    pub fn tick(&mut self, now_ms: u64) {
        for data in self.units.values_mut() {
            if data.cast_expired(now_ms) {
                if matches!(data.cast_state, CastState::Casting { .. }) {
                    debug!("Entity {} cast completed at {}", data.entity_id.0, now_ms);
                }
                data.cast_state = CastState::Idle;
            }
        }
    }

    /// Called when an entity takes damage — interrupts cast and sets dmg_tick.
    pub fn on_damaged(&mut self, entity_id: EntityId, now_ms: u64) -> bool {
        let data = match self.get_unit_data_mut(entity_id) {
            Some(d) => d,
            None => return false,
        };
        // Damage interrupts an in-progress cast (like C++ unit_skillcastcancel on DELAY_EVENT_DAMAGED)
        if !matches!(data.cast_state, CastState::Idle) {
            data.cast_state = CastState::Idle;
            data.state.insert(UnitState::SKILL_CAST_CANCEL);
            debug!("Entity {} cast interrupted by damage", entity_id.0);
        }
        data.dmg_tick = now_ms;
        true
    }

    /// Clear all unit data (e.g. on map unload)
    pub fn clear_all(&mut self) {
        self.units.clear();
        debug!("Cleared all unit data");
    }
}
#[cfg(test)]
#[allow(clippy::unwrap_used, unused_imports)]
mod tests {
    use super::*;
    use rathena_common::{EntityId, GridCoord};

    fn test_entity() -> EntityId {
        EntityId(42)
    }

    #[test]
    fn test_direction_offset() {
        assert_eq!(Direction::North.offset(), (0, 1));
        assert_eq!(Direction::South.offset(), (0, -1));
        assert_eq!(Direction::East.offset(), (1, 0));
        assert_eq!(Direction::West.offset(), (-1, 0));
        assert_eq!(Direction::NorthEast.offset(), (1, 1));
        assert_eq!(Direction::SouthWest.offset(), (-1, -1));
    }

    #[test]
    fn test_move_in_direction_clamps_to_grid() {
        // Moving north from (0,0) on 10x10 grid -> (0,1)
        let pos = GridCoord { x: 0, y: 0 };
        let moved = move_in_direction(pos, Direction::North, 10, 10);
        assert_eq!(moved, GridCoord { x: 0, y: 1 });

        // Moving west from x=0 clamps to 0 (no underflow)
        let moved = move_in_direction(pos, Direction::West, 10, 10);
        assert_eq!(moved, GridCoord { x: 0, y: 0 });

        // Moving east from x=9 on width=10 clamps to 9
        let pos = GridCoord { x: 9, y: 5 };
        let moved = move_in_direction(pos, Direction::East, 10, 10);
        assert_eq!(moved, GridCoord { x: 9, y: 5 });
    }

    #[test]
    fn test_walk_path_new_and_len() {
        let mut path = WalkPath::new();
        assert!(path.is_empty());
        assert_eq!(path.len(), 0);
        assert_eq!(path.remaining(), 0);

        path.set(vec![
            GridCoord { x: 0, y: 0 },
            GridCoord { x: 1, y: 0 },
            GridCoord { x: 2, y: 0 },
        ]);
        assert_eq!(path.len(), 3);
        assert_eq!(path.remaining(), 3);
        assert_eq!(path.current(), Some(GridCoord { x: 0, y: 0 }));

        path.advance();
        assert_eq!(path.current(), Some(GridCoord { x: 1, y: 0 }));
        assert_eq!(path.remaining(), 2);

        path.advance();
        path.advance();
        assert_eq!(path.remaining(), 0);
        assert_eq!(path.current(), None);
    }

    #[test]
    fn test_apply_offset_no_underflow() {
        // Direction offsets are only -1, 0, 1
        assert_eq!(apply_offset(0, -1), 0);
        assert_eq!(apply_offset(10, -1), 9);
        assert_eq!(apply_offset(10, 1), 11);
        assert_eq!(apply_offset(u16::MAX, 1), u16::MAX);
    }

    #[test]
    fn test_unit_data_defaults() {
        let data = UnitData::new(EntityId(1));
        assert_eq!(data.entity_id, EntityId(1));
        assert_eq!(data.dir, Direction::South);
        assert_eq!(data.chaserange, 2);
        assert!(data.target.is_none());
        assert!(data.target_to.is_none());
        assert!(data.walkpath.is_empty());
        assert!(data.can_move(100));
        assert!(data.can_act(100));
        assert!(!data.is_walking());
        assert!(!data.is_attacking());
        assert!(!data.is_casting());
    }

    #[test]
    fn test_unit_data_can_move_can_act() {
        let mut data = UnitData::new(EntityId(1));
        data.canmove_tick = 1000;
        data.canact_tick = 2000;

        assert!(!data.can_move(500));
        assert!(data.can_move(1000));
        assert!(data.can_move(1500));

        assert!(!data.can_act(1500));
        assert!(data.can_act(2000));
        assert!(data.can_act(3000));
    }

    #[test]
    fn test_set_and_get_unit_data() {
        let mut controller = UnitController::new();
        assert!(controller.get_unit_data(EntityId(1)).is_none());

        controller.ensure_unit_data(EntityId(1));
        let data = controller.get_unit_data(EntityId(1)).unwrap();
        assert_eq!(data.entity_id, EntityId(1));
        assert_eq!(controller.entity_count(), 1);
    }

    #[test]
    fn test_set_walkpath() {
        let mut controller = UnitController::new();
        let entity = test_entity();
        let path = vec![GridCoord { x: 0, y: 0 }, GridCoord { x: 1, y: 0 }];

        assert!(controller.set_walkpath(entity, path.clone()));
        let data = controller.get_unit_data(entity).unwrap();
        assert_eq!(data.walkpath.coords, path);
        assert!(data.is_walking());
    }

    #[test]
    fn test_walk_to_xy() {
        let mut controller = UnitController::new();
        let entity = test_entity();
        let current = GridCoord { x: 10, y: 10 };

        assert!(controller.walk_to_xy(entity, 20, 30, current));
        let data = controller.get_unit_data(entity).unwrap();
        assert_eq!(data.to_x, Some(20));
        assert_eq!(data.to_y, Some(30));
        assert_eq!(data.walkpath.current(), Some(current));
        assert!(data.is_walking());

        // Walking to current position -> single cell path
        assert!(controller.walk_to_xy(entity, 10, 10, current));
        let data = controller.get_unit_data(entity).unwrap();
        assert_eq!(data.walkpath.len(), 1);
    }

    #[test]
    fn test_walk_to_bl() {
        let mut controller = UnitController::new();
        let entity = test_entity();
        let target = EntityId(99);

        assert!(controller.walk_to_bl(entity, target, 5));
        let data = controller.get_unit_data(entity).unwrap();
        assert_eq!(data.target_to, Some(target));
        assert_eq!(data.chaserange, 5);
    }

    #[test]
    fn test_stop_walking_delays_movement() {
        let mut controller = UnitController::new();
        let entity = test_entity();

        controller.set_walkpath(entity, vec![GridCoord { x: 5, y: 5 }]);
        assert!(controller.get_unit_data(entity).unwrap().is_walking());

        assert!(controller.stop_walking(entity, 1000, 10000));
        let data = controller.get_unit_data(entity).unwrap();
        assert!(!data.is_walking());
        assert_eq!(data.canmove_tick, 11000);
        assert!(!data.can_move(10500));
        assert!(data.can_move(11000));
    }

    #[test]
    fn test_set_get_dir() {
        let mut controller = UnitController::new();
        let entity = test_entity();

        assert!(controller.set_dir(entity, Direction::East));
        assert_eq!(controller.get_dir(entity), Some(Direction::East));
        assert!(controller.get_dir(EntityId(999)).is_none());
    }

    #[test]
    fn test_attack_and_stop() {
        let mut controller = UnitController::new();
        let src = test_entity();
        let target = EntityId(7);

        assert!(controller.attack(src, target, true, 5000));
        let data = controller.get_unit_data(src).unwrap();
        assert_eq!(data.target, Some(target));
        assert!(data.is_attacking());
        assert!(data.state.contains(UnitState::ATTACK_CONTINUE));

        assert!(controller.stop_attack(src));
        let data = controller.get_unit_data(src).unwrap();
        assert!(!data.is_attacking());
        assert_eq!(data.target, None);
        assert!(!data.state.contains(UnitState::ATTACK_CONTINUE));
    }

    #[test]
    fn test_can_attack() {
        let mut controller = UnitController::new();
        let src = test_entity();
        let target = EntityId(7);

        // Not attacking -> can_attack false
        assert!(!controller.can_attack(src, target, 5000));

        controller.attack(src, target, false, 5000);
        assert!(controller.can_attack(src, target, 5000));

        // Delayed (can't act yet)
        controller.apply_delay(src, DelayEvent::Attack, 3000, 5000);
        assert!(!controller.can_attack(src, target, 6000));
        assert!(controller.can_attack(src, target, 8000));
    }

    #[test]
    fn test_skill_use_id_and_cast_state() {
        let mut controller = UnitController::new();
        let src = test_entity();
        let target = EntityId(7);

        assert!(controller.skill_use_id(src, target, 10, 5, 2000, 10000));
        let data = controller.get_unit_data(src).unwrap();
        assert!(data.is_casting());
        assert_eq!(data.canact_tick, 12000);
        assert!(!data.cast_expired(11000));
        assert!(data.cast_expired(12000));
    }

    #[test]
    fn test_skill_use_pos() {
        let mut controller = UnitController::new();
        let src = test_entity();

        assert!(controller.skill_use_pos(SkillUsePosParams {
            src_id: src,
            x: 100,
            y: 200,
            skill_id: 15,
            skill_lv: 3,
            cast_duration_ms: 1500,
            now_ms: 10000,
        }));
        let data = controller.get_unit_data(src).unwrap();
        assert!(data.is_casting());
        if let CastState::Casting {
            target: CastTarget::Position(pos),
            skill_id,
            ..
        } = &data.cast_state
        {
            assert_eq!(*pos, GridCoord { x: 100, y: 200 });
            assert_eq!(*skill_id, 15);
        }
    }

    #[test]
    fn test_skill_cast_cancel() {
        let mut controller = UnitController::new();
        let src = test_entity();

        controller.skill_use_id(src, EntityId(1), 10, 5, 2000, 10000);
        assert!(controller.get_unit_data(src).unwrap().is_casting());

        assert!(controller.skill_cast_cancel(src));
        let data = controller.get_unit_data(src).unwrap();
        assert!(!data.is_casting());
        assert!(data.state.contains(UnitState::SKILL_CAST_CANCEL));

        // Cancelling an idle cast returns false
        assert!(!controller.skill_cast_cancel(src));
    }

    #[test]
    fn test_apply_delay_attack() {
        let mut controller = UnitController::new();
        let entity = test_entity();

        controller.apply_delay(entity, DelayEvent::Attack, 3000, 10000);
        let data = controller.get_unit_data(entity).unwrap();
        assert_eq!(data.canact_tick, 13000);
        assert!(!data.can_act(12000));
        assert!(data.can_act(13000));
    }

    #[test]
    fn test_apply_delay_cast_begin_blocks_move_and_act() {
        let mut controller = UnitController::new();
        let entity = test_entity();

        controller.apply_delay(entity, DelayEvent::CastBeginId, 2000, 10000);
        let data = controller.get_unit_data(entity).unwrap();
        assert_eq!(data.canmove_tick, 12000);
        assert_eq!(data.canact_tick, 12000);
    }

    #[test]
    fn test_apply_delay_damaged() {
        let mut controller = UnitController::new();
        let entity = test_entity();

        controller.apply_delay(entity, DelayEvent::Damaged, 1000, 10000);
        let data = controller.get_unit_data(entity).unwrap();
        assert_eq!(data.canmove_tick, 11000);
        assert_eq!(data.dmg_tick, 11000);
    }

    #[test]
    fn test_on_damaged_interrupts_cast() {
        let mut controller = UnitController::new();
        let entity = test_entity();

        controller.skill_use_id(entity, EntityId(1), 10, 5, 5000, 10000);
        assert!(controller.get_unit_data(entity).unwrap().is_casting());

        assert!(controller.on_damaged(entity, 11000));
        let data = controller.get_unit_data(entity).unwrap();
        assert!(!data.is_casting());
        assert!(data.state.contains(UnitState::SKILL_CAST_CANCEL));
        assert_eq!(data.dmg_tick, 11000);
    }

    #[test]
    fn test_tick_completes_expired_cast() {
        let mut controller = UnitController::new();
        let entity = test_entity();

        controller.skill_use_id(entity, EntityId(1), 10, 5, 1000, 10000);
        assert!(controller.get_unit_data(entity).unwrap().is_casting());

        // Not yet expired
        controller.tick(10500);
        assert!(controller.get_unit_data(entity).unwrap().is_casting());

        // Expired
        controller.tick(11000);
        assert!(!controller.get_unit_data(entity).unwrap().is_casting());
    }

    #[test]
    fn test_clear_all() {
        let mut controller = UnitController::new();
        controller.ensure_unit_data(EntityId(1));
        controller.ensure_unit_data(EntityId(2));
        assert_eq!(controller.entity_count(), 2);

        controller.clear_all();
        assert_eq!(controller.entity_count(), 0);
    }

    #[test]
    fn test_default_controller_is_empty() {
        let controller = UnitController::default();
        assert_eq!(controller.entity_count(), 0);
    }

    #[test]
    fn test_unit_state_bitflags() {
        let mut state = UnitState::RUNNING;
        assert!(state.contains(UnitState::RUNNING));
        assert!(!state.contains(UnitState::BLOCKED_MOVE));

        state.insert(UnitState::BLOCKED_MOVE);
        assert!(state.contains(UnitState::RUNNING | UnitState::BLOCKED_MOVE));

        state.remove(UnitState::RUNNING);
        assert!(!state.contains(UnitState::RUNNING));
        assert!(state.contains(UnitState::BLOCKED_MOVE));
    }

    #[test]
    fn test_cast_expired_idle_is_true() {
        let data = UnitData::new(EntityId(1));
        assert!(data.cast_expired(0));
    }

    #[test]
    fn test_remove_unit() {
        let mut controller = UnitController::new();
        controller.ensure_unit_data(EntityId(1));
        assert_eq!(controller.entity_count(), 1);

        let removed = controller.remove_unit(EntityId(1));
        assert!(removed.is_some());
        assert_eq!(controller.entity_count(), 0);
        assert!(controller.remove_unit(EntityId(1)).is_none());
    }
}
