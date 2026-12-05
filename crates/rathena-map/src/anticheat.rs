//! Serverseitiges Anti-Cheat — Distanz-Check.
//! Nutzt die gleiche Logik wie vendor/rathena-ref/src/map/path.cpp:check_distance.

use rathena_common::{EntityId, MapId};
use std::sync::Arc;

/// Prüft ob zwei Entities auf derselben Map innerhalb einer maximalen Distanz sind.
pub async fn check_actor_distance(
    world: &Arc<crate::world_directory::WorldDirectory>,
    map_id: MapId,
    src_id: EntityId,
    target_id: EntityId,
    max_distance_cells: u16,
) -> bool {
    let map = match world.get_map(map_id).await {
        Some(m) => m,
        None => return false,
    };
    let src = match map.get_actor(src_id).await {
        Some(a) => a,
        None => return false,
    };
    let target = match map.get_actor(target_id).await {
        Some(a) => a,
        None => return false,
    };
    let dx = src.position.x as i32 - target.position.x as i32;
    let dy = src.position.y as i32 - target.position.y as i32;
    let dx = dx.abs();
    let dy = dy.abs();
    // rAthena check_distance (non-circular): max(dx, dy) <= distance
    (dx < dy && dy <= max_distance_cells as i32) || (dx >= dy && dx <= max_distance_cells as i32)
}

/// Prüft ob ein Spieler schneller als erlaubt bewegt (Speedhack-Schutz).
/// Vergleicht den letzten Move-Tick mit dem aktuellen Tick.
pub fn check_move_speedhack(last_move_tick: Option<u64>, now_ms: u64, max_moves_per_sec: u32) -> bool {
    if let Some(last) = last_move_tick {
        let elapsed = now_ms.saturating_sub(last);
        if elapsed < 1000 / max_moves_per_sec as u64 {
            return true; // Speedhack erkannt
        }
    }
    false
}
