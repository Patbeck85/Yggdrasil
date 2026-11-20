//! Line-of-sight module — Bresenham's line algorithm for visibility checks.
//! Determines whether two grid coordinates have a clear line of sight
//! by checking if any cell along the line is blocked.

use rathena_common::GridCoord;
use tracing::debug;

/// Result of a line-of-sight check
#[derive(Debug, Clone)]
pub struct LineOfSightResult {
    /// Whether line of sight is clear
    pub visible: bool,
    /// The first blocking cell, if any
    pub blocked_at: Option<GridCoord>,
    /// All cells along the line (including endpoints)
    pub cells: Vec<GridCoord>,
}

impl LineOfSightResult {
    /// Create a clear result
    pub fn clear(cells: Vec<GridCoord>) -> Self {
        Self {
            visible: true,
            blocked_at: None,
            cells,
        }
    }

    /// Create a blocked result
    pub fn blocked(blocked_at: GridCoord, cells: Vec<GridCoord>) -> Self {
        Self {
            visible: false,
            blocked_at: Some(blocked_at),
            cells,
        }
    }
}

/// Check line of sight between two coordinates
/// `is_blocked` returns true if a cell is impassable
pub fn has_line_of_sight<F>(start: GridCoord, end: GridCoord, is_blocked: F) -> LineOfSightResult
where
    F: Fn(GridCoord) -> bool,
{
    debug!("Line-of-sight check from {:?} to {:?}", start, end);

    let cells = bresenham_line(start, end);

    for cell in &cells {
        if is_blocked(*cell) {
            debug!("Line of sight blocked at {:?}", cell);
            return LineOfSightResult::blocked(*cell, cells);
        }
    }

    debug!("Line of sight clear");
    LineOfSightResult::clear(cells)
}

/// Generate a line of grid cells between two points using Bresenham's algorithm.
/// Includes both endpoints.
#[allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
fn bresenham_line(start: GridCoord, end: GridCoord) -> Vec<GridCoord> {
    let mut cells = Vec::new();

    let x0 = start.x as i32;
    let y0 = start.y as i32;
    let x1 = end.x as i32;
    let y1 = end.y as i32;

    let dx = (x1 - x0).abs();
    let dy = (y1 - y0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx - dy;

    let mut x = x0;
    let mut y = y0;

    loop {
        cells.push(GridCoord {
            x: x as u16,
            y: y as u16,
        });

        if x == x1 && y == y1 {
            break;
        }

        let e2 = 2 * err;
        if e2 > -dy {
            err -= dy;
            x += sx;
        }
        if e2 < dx {
            err += dx;
            y += sy;
        }
    }

    cells
}

/// Check if two points have line of sight (simplified boolean API)
pub fn can_see<F>(start: GridCoord, end: GridCoord, is_blocked: F) -> bool
where
    F: Fn(GridCoord) -> bool,
{
    has_line_of_sight(start, end, is_blocked).visible
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::cast_possible_truncation)]
mod tests {
    use super::*;

    #[test]
    fn test_same_point() {
        let start = GridCoord { x: 5, y: 5 };
        let result = has_line_of_sight(start, start, |_| false);
        assert!(result.visible);
        assert_eq!(result.cells, vec![start]);
        assert!(result.blocked_at.is_none());
    }

    #[test]
    fn test_clear_line() {
        let start = GridCoord { x: 0, y: 0 };
        let end = GridCoord { x: 5, y: 5 };
        let result = has_line_of_sight(start, end, |_| false);
        assert!(result.visible);
        assert!(!result.cells.is_empty());
        assert_eq!(result.cells[0], start);
        assert_eq!(*result.cells.last().unwrap(), end);
    }

    #[test]
    fn test_blocked_line() {
        let start = GridCoord { x: 0, y: 0 };
        let end = GridCoord { x: 5, y: 5 };
        let result = has_line_of_sight(start, end, |coord| coord.x == 2 && coord.y == 2);
        assert!(!result.visible);
        assert_eq!(result.blocked_at, Some(GridCoord { x: 2, y: 2 }));
    }

    #[test]
    fn test_horizontal_line() {
        let start = GridCoord { x: 0, y: 3 };
        let end = GridCoord { x: 5, y: 3 };
        let result = has_line_of_sight(start, end, |_| false);
        assert!(result.visible);
        assert_eq!(result.cells.len(), 6);
        for (i, cell) in result.cells.iter().enumerate() {
            assert_eq!(*cell, GridCoord { x: i as u16, y: 3 });
        }
    }

    #[test]
    fn test_vertical_line() {
        let start = GridCoord { x: 3, y: 0 };
        let end = GridCoord { x: 3, y: 5 };
        let result = has_line_of_sight(start, end, |_| false);
        assert!(result.visible);
        assert_eq!(result.cells.len(), 6);
        for (i, cell) in result.cells.iter().enumerate() {
            assert_eq!(*cell, GridCoord { x: 3, y: i as u16 });
        }
    }

    #[test]
    fn test_blocked_at_start() {
        let start = GridCoord { x: 0, y: 0 };
        let end = GridCoord { x: 5, y: 5 };
        let result = has_line_of_sight(start, end, |coord| coord == start);
        assert!(!result.visible);
        assert_eq!(result.blocked_at, Some(start));
    }

    #[test]
    fn test_blocked_at_end() {
        let start = GridCoord { x: 0, y: 0 };
        let end = GridCoord { x: 5, y: 5 };
        let result = has_line_of_sight(start, end, |coord| coord == end);
        assert!(!result.visible);
        assert_eq!(result.blocked_at, Some(end));
    }

    #[test]
    fn test_can_see_clear() {
        assert!(can_see(GridCoord { x: 0, y: 0 }, GridCoord { x: 3, y: 3 }, |_| false));
    }

    #[test]
    fn test_can_see_blocked() {
        assert!(!can_see(
            GridCoord { x: 0, y: 0 },
            GridCoord { x: 3, y: 3 },
            |coord| coord == GridCoord { x: 1, y: 1 }
        ));
    }

    #[test]
    fn test_bresenham_steep_line() {
        let start = GridCoord { x: 0, y: 0 };
        let end = GridCoord { x: 1, y: 10 };
        let cells = bresenham_line(start, end);
        assert_eq!(cells[0], start);
        assert_eq!(*cells.last().unwrap(), end);
        // All cells should have x of 0 or 1
        for cell in &cells {
            assert!(cell.x <= 1);
        }
    }

    #[test]
    fn test_bresenham_shallow_line() {
        let start = GridCoord { x: 0, y: 0 };
        let end = GridCoord { x: 10, y: 1 };
        let cells = bresenham_line(start, end);
        assert_eq!(cells[0], start);
        assert_eq!(*cells.last().unwrap(), end);
        // All cells should have y of 0 or 1
        for cell in &cells {
            assert!(cell.y <= 1);
        }
    }

    #[test]
    fn test_line_of_sight_result_clear() {
        let cells = vec![GridCoord { x: 0, y: 0 }];
        let result = LineOfSightResult::clear(cells.clone());
        assert!(result.visible);
        assert!(result.blocked_at.is_none());
        assert_eq!(result.cells, cells);
    }

    #[test]
    fn test_line_of_sight_result_blocked() {
        let cells = vec![GridCoord { x: 0, y: 0 }, GridCoord { x: 1, y: 1 }];
        let blocked = GridCoord { x: 1, y: 1 };
        let result = LineOfSightResult::blocked(blocked, cells.clone());
        assert!(!result.visible);
        assert_eq!(result.blocked_at, Some(blocked));
        assert_eq!(result.cells, cells);
    }

    #[test]
    fn test_diagonal_through_corners() {
        // Line from (0,0) to (2,2) passes through (1,1)
        let start = GridCoord { x: 0, y: 0 };
        let end = GridCoord { x: 2, y: 2 };
        let result = has_line_of_sight(start, end, |coord| coord == GridCoord { x: 1, y: 1 });
        assert!(!result.visible);
        assert_eq!(result.blocked_at, Some(GridCoord { x: 1, y: 1 }));
    }
}
