//! Spatial grid for proximity queries.
//! Partitions map space into a grid of cells for O(1) entity lookup by position.
//! Used for area-of-effect skills, player visibility, and mob aggro ranges.

use rathena_common::{EntityId, GridCoord, MapId};
use rustc_hash::FxHashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{debug, trace};

/// Default cell size in grid units (rAthena uses 16x16 cell grid)
pub const DEFAULT_CELL_SIZE: u16 = 16;

/// A cell in the spatial grid — contains the set of entities in that cell
#[derive(Debug, Clone, Default)]
pub struct GridCell {
    entities: Vec<EntityId>,
}

impl GridCell {
    /// Add an entity to this cell
    pub fn add(&mut self, entity_id: EntityId) {
        if !self.entities.contains(&entity_id) {
            self.entities.push(entity_id);
        }
    }

    /// Remove an entity from this cell
    pub fn remove(&mut self, entity_id: EntityId) {
        self.entities.retain(|e| *e != entity_id);
    }

    /// Check if this cell contains an entity
    pub fn contains(&self, entity_id: EntityId) -> bool {
        self.entities.contains(&entity_id)
    }

    /// Get all entity IDs in this cell
    pub fn entities(&self) -> &[EntityId] {
        &self.entities
    }

    /// Clear all entities from this cell
    pub fn clear(&mut self) {
        self.entities.clear();
    }
}

/// Spatial grid — partitions a map into a 2D grid of cells.
/// Each cell holds the EntityIds of actors currently in that cell.
#[derive(Debug, Clone)]
pub struct SpatialGrid {
    map_id: MapId,
    cell_size: u16,
    width_cells: u16,
    height_cells: u16,
    cells: Arc<RwLock<FxHashMap<GridCoord, GridCell>>>,
}

impl SpatialGrid {
    /// Create a new spatial grid for a map
    pub fn new(map_id: MapId, map_width: u16, map_height: u16, cell_size: u16) -> Self {
        let width_cells = map_width.div_ceil(cell_size);
        let height_cells = map_height.div_ceil(cell_size);
        Self {
            map_id,
            cell_size,
            width_cells,
            height_cells,
            cells: Arc::new(RwLock::new(FxHashMap::default())),
        }
    }

    /// Create with default cell size (16x16)
    pub fn with_default_cell_size(map_id: MapId, map_width: u16, map_height: u16) -> Self {
        Self::new(map_id, map_width, map_height, DEFAULT_CELL_SIZE)
    }

    /// Convert world coordinates to grid cell coordinates
    pub fn coord_to_cell(&self, coord: GridCoord) -> GridCoord {
        let cell_size = self.cell_size;
        GridCoord {
            x: coord.x.checked_div(cell_size).unwrap_or(0),
            y: coord.y.checked_div(cell_size).unwrap_or(0),
        }
    }

    /// Check if a cell coordinate is within grid bounds
    fn is_valid_cell(&self, cell: GridCoord) -> bool {
        cell.x < self.width_cells && cell.y < self.height_cells
    }

    /// Insert an entity into the grid at the given position
    pub async fn insert(&self, entity_id: EntityId, coord: GridCoord) {
        let cell = self.coord_to_cell(coord);
        if !self.is_valid_cell(cell) {
            trace!(
                "Entity {} at {:?} is outside grid bounds ({}x{} cells)",
                entity_id.0,
                coord,
                self.width_cells,
                self.height_cells
            );
            return;
        }

        let mut cells = self.cells.write().await;
        cells.entry(cell).or_default().add(entity_id);
        debug!("Inserted entity {} at {:?} -> cell {:?}", entity_id.0, coord, cell);
    }

    /// Remove an entity from its current cell
    pub async fn remove(&self, entity_id: EntityId, coord: GridCoord) {
        let cell = self.coord_to_cell(coord);
        let mut cells = self.cells.write().await;
        if let Some(cell_data) = cells.get_mut(&cell) {
            cell_data.remove(entity_id);
            // Clean up empty cells
            if cell_data.entities.is_empty() {
                cells.remove(&cell);
            }
        }
        trace!("Removed entity {} from cell {:?}", entity_id.0, cell);
    }

    /// Move an entity from old position to new position
    pub async fn move_entity(&self, entity_id: EntityId, old_coord: GridCoord, new_coord: GridCoord) {
        let old_cell = self.coord_to_cell(old_coord);
        let new_cell = self.coord_to_cell(new_coord);

        if old_cell == new_cell {
            return; // Same cell, no move needed
        }

        self.remove(entity_id, old_coord).await;
        self.insert(entity_id, new_coord).await;
    }

    /// Get all entity IDs in a specific cell
    pub async fn get_cell_entities(&self, cell: GridCoord) -> Vec<EntityId> {
        if !self.is_valid_cell(cell) {
            return Vec::new();
        }

        let cells = self.cells.read().await;
        cells.get(&cell).map(|c| c.entities().to_vec()).unwrap_or_default()
    }

    /// Get all entity IDs in a rectangular area (inclusive)
    pub async fn get_entities_in_area(&self, min_coord: GridCoord, max_coord: GridCoord) -> Vec<EntityId> {
        let min_cell = self.coord_to_cell(min_coord);
        let max_cell = self.coord_to_cell(max_coord);

        let mut result = Vec::new();
        let cells = self.cells.read().await;

        for cx in min_cell.x..=max_cell.x {
            for cy in min_cell.y..=max_cell.y {
                let cell = GridCoord { x: cx, y: cy };
                if self.is_valid_cell(cell) {
                    if let Some(cell_data) = cells.get(&cell) {
                        result.extend_from_slice(cell_data.entities());
                    }
                }
            }
        }

        result
    }

    /// Get all entity IDs in a circular area (by grid cell approximation)
    pub async fn get_entities_in_radius(&self, center_coord: GridCoord, radius_cells: u16) -> Vec<EntityId> {
        let cell_size = self.cell_size;
        let radius_world = radius_cells.saturating_mul(cell_size);

        let min_coord = GridCoord {
            x: center_coord.x.saturating_sub(radius_world),
            y: center_coord.y.saturating_sub(radius_world),
        };
        let max_coord = GridCoord {
            x: center_coord.x.saturating_add(radius_world),
            y: center_coord.y.saturating_add(radius_world),
        };

        self.get_entities_in_area(min_coord, max_coord).await
    }

    /// Get the grid dimensions in cells
    pub fn dimensions(&self) -> (u16, u16) {
        (self.width_cells, self.height_cells)
    }

    /// Get the cell size
    pub fn cell_size(&self) -> u16 {
        self.cell_size
    }

    /// Get the map ID this grid belongs to
    pub fn map_id(&self) -> MapId {
        self.map_id
    }

    /// Clear all cells
    pub async fn clear(&self) {
        let mut cells = self.cells.write().await;
        cells.clear();
    }
}

impl Default for SpatialGrid {
    fn default() -> Self {
        Self::with_default_cell_size(MapId(0), 100, 100)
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
    use rathena_common::{EntityId, GridCoord, MapId};

    #[test]
    fn test_grid_creation() {
        let grid = SpatialGrid::new(MapId(1), 100, 100, 16);
        assert_eq!(grid.map_id().0, 1);
        assert_eq!(grid.cell_size(), 16);
        let (w, h) = grid.dimensions();
        assert_eq!(w, 7); // 100 / 16 = 6.25 -> 7
        assert_eq!(h, 7);
    }

    #[test]
    fn test_grid_default_cell_size() {
        let grid = SpatialGrid::with_default_cell_size(MapId(2), 200, 200);
        assert_eq!(grid.cell_size(), DEFAULT_CELL_SIZE);
    }

    #[tokio::test]
    async fn test_insert_and_get_cell() {
        let grid = SpatialGrid::new(MapId(1), 100, 100, 16);
        grid.insert(EntityId(1), GridCoord { x: 10, y: 20 }).await;

        let cell = grid.coord_to_cell(GridCoord { x: 10, y: 20 });
        let entities = grid.get_cell_entities(cell).await;
        assert_eq!(entities, vec![EntityId(1)]);
    }

    #[tokio::test]
    async fn test_move_entity() {
        let grid = SpatialGrid::new(MapId(1), 100, 100, 16);
        grid.insert(EntityId(1), GridCoord { x: 10, y: 20 }).await;
        grid.move_entity(EntityId(1), GridCoord { x: 10, y: 20 }, GridCoord { x: 50, y: 60 })
            .await;

        let old_cell = grid.coord_to_cell(GridCoord { x: 10, y: 20 });
        let old_entities = grid.get_cell_entities(old_cell).await;
        assert!(old_entities.is_empty());

        let new_cell = grid.coord_to_cell(GridCoord { x: 50, y: 60 });
        let new_entities = grid.get_cell_entities(new_cell).await;
        assert_eq!(new_entities, vec![EntityId(1)]);
    }

    #[tokio::test]
    async fn test_remove_entity() {
        let grid = SpatialGrid::new(MapId(1), 100, 100, 16);
        grid.insert(EntityId(1), GridCoord { x: 10, y: 20 }).await;
        grid.remove(EntityId(1), GridCoord { x: 10, y: 20 }).await;

        let cell = grid.coord_to_cell(GridCoord { x: 10, y: 20 });
        let entities = grid.get_cell_entities(cell).await;
        assert!(entities.is_empty());
    }

    #[tokio::test]
    async fn test_get_entities_in_area() {
        let grid = SpatialGrid::new(MapId(1), 100, 100, 16);
        grid.insert(EntityId(1), GridCoord { x: 10, y: 10 }).await;
        grid.insert(EntityId(2), GridCoord { x: 30, y: 30 }).await;
        grid.insert(EntityId(3), GridCoord { x: 80, y: 80 }).await;

        let entities = grid
            .get_entities_in_area(GridCoord { x: 0, y: 0 }, GridCoord { x: 40, y: 40 })
            .await;
        assert!(entities.contains(&EntityId(1)));
        assert!(entities.contains(&EntityId(2)));
        assert!(!entities.contains(&EntityId(3)));
    }

    #[tokio::test]
    async fn test_get_entities_in_radius() {
        let grid = SpatialGrid::new(MapId(1), 100, 100, 16);
        grid.insert(EntityId(1), GridCoord { x: 50, y: 50 }).await;
        grid.insert(EntityId(2), GridCoord { x: 55, y: 55 }).await;
        grid.insert(EntityId(3), GridCoord { x: 90, y: 90 }).await;

        let entities = grid.get_entities_in_radius(GridCoord { x: 50, y: 50 }, 1).await;
        assert!(entities.contains(&EntityId(1)));
        assert!(entities.contains(&EntityId(2)));
        assert!(!entities.contains(&EntityId(3)));
    }

    #[tokio::test]
    async fn test_out_of_bounds() {
        let grid = SpatialGrid::new(MapId(1), 100, 100, 16);
        // Insert at very high coordinates - should not panic
        grid.insert(EntityId(1), GridCoord { x: 9999, y: 9999 }).await;
        let entities = grid.get_cell_entities(GridCoord { x: 0, y: 0 }).await;
        assert!(entities.is_empty());
    }

    #[tokio::test]
    async fn test_same_cell_move() {
        let grid = SpatialGrid::new(MapId(1), 100, 100, 16);
        grid.insert(EntityId(1), GridCoord { x: 10, y: 10 }).await;
        // Move within same cell (10,10) -> (15,15) both map to cell (0,0)
        grid.move_entity(EntityId(1), GridCoord { x: 10, y: 10 }, GridCoord { x: 15, y: 15 })
            .await;

        let cell = grid.coord_to_cell(GridCoord { x: 15, y: 15 });
        let entities = grid.get_cell_entities(cell).await;
        assert_eq!(entities, vec![EntityId(1)]);
    }

    #[tokio::test]
    async fn test_clear() {
        let grid = SpatialGrid::new(MapId(1), 100, 100, 16);
        grid.insert(EntityId(1), GridCoord { x: 10, y: 10 }).await;
        grid.insert(EntityId(2), GridCoord { x: 30, y: 30 }).await;
        grid.clear().await;

        let cell1 = grid.coord_to_cell(GridCoord { x: 10, y: 10 });
        let cell2 = grid.coord_to_cell(GridCoord { x: 30, y: 30 });
        assert!(grid.get_cell_entities(cell1).await.is_empty());
        assert!(grid.get_cell_entities(cell2).await.is_empty());
    }
}
