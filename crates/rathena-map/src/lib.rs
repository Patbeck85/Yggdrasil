//! rAthena Map Server — Library crate.
//! WorldDirectory, Map-Actor, SlotMap & Spatial Grid (WP-7.1).
//! Zero unsafe_code, strict clippy.

#![forbid(unsafe_code)]
#![deny(
    clippy::all,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::float_arithmetic,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    rust_2018_idioms
)]

pub mod line_of_sight;
pub mod map_actor;
pub mod pathfinding;
pub mod slot_map;
pub mod spatial_grid;
pub mod world_directory;

// Re-export key types for convenience
pub use line_of_sight::{has_line_of_sight, LineOfSightResult};
pub use map_actor::{ActorType, MapActor, MovementState};
pub use pathfinding::{PathResult, Pathfinder};
pub use slot_map::{EntitySlot, EntitySlotMap, MapActorEntry as SlotMapEntry};
pub use spatial_grid::{SpatialGrid, DEFAULT_CELL_SIZE};
pub use world_directory::{MapConfig, WorldDirectory, WorldMap};
