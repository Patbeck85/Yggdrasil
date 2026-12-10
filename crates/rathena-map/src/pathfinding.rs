//! Pathfinding module — A* algorithm on spatial grid.
//! Provides pathfinding between two grid coordinates with obstacle avoidance.

use rathena_common::GridCoord;
use std::collections::{BinaryHeap, HashMap, HashSet};
use tracing::debug;

/// Cost type for pathfinding
pub type PathCost = u32;

/// Bewegungs-Kosten, exakt nach rAthena path.cpp / unit.cpp:
///   - Kardinalschritt: MOVE_COST
///   - Diagonalschritt: MOVE_DIAGONAL_COST (= sqrt(2) * MOVE_COST ≈ 1.414)
///
/// In unit.cpp wird für diagonale Schritte `speed * MOVE_DIAGONAL_COST / MOVE_COST`
/// verwendet (hier als 1000 / 1414 abgebildet, vgl. Anforderung „speed * 1414 / 1000“).
pub const MOVE_COST: PathCost = 1000;
pub const MOVE_DIAGONAL_COST: PathCost = 1414;

/// Maximale Pfadlänge in Zellen (entspricht rAthena MAX_WALKPATH).
pub const MAX_WALKPATH: usize = 128;

/// A node in the A* search
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct AStarNode {
    coord: GridCoord,
    g_score: PathCost,
    h_score: PathCost,
}

impl AStarNode {
    /// Total estimated cost (f = g + h)
    fn f_score(&self) -> PathCost {
        self.g_score.saturating_add(self.h_score)
    }
}

impl Ord for AStarNode {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        // BinaryHeap is a max-heap, so we reverse to get min-heap behavior
        other
            .f_score()
            .cmp(&self.f_score())
            .then_with(|| other.coord.x.cmp(&self.coord.x))
            .then_with(|| other.coord.y.cmp(&self.coord.y))
    }
}

impl PartialOrd for AStarNode {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// Result of a pathfinding operation
#[derive(Debug, Clone)]
pub struct PathResult {
    /// The path from start to goal (inclusive of both endpoints)
    pub path: Vec<GridCoord>,
    /// Total cost of the path
    pub cost: PathCost,
    /// Whether a valid path was found
    pub found: bool,
}

impl PathResult {
    /// Create an empty (not found) result
    pub fn not_found() -> Self {
        Self {
            path: Vec::new(),
            cost: 0,
            found: false,
        }
    }

    /// Create a successful result
    pub fn found(path: Vec<GridCoord>, cost: PathCost) -> Self {
        Self {
            path,
            cost,
            found: true,
        }
    }
}

/// A* pathfinder
pub struct Pathfinder {
    grid_width: u16,
    grid_height: u16,
}

impl Pathfinder {
    /// Create a new Pathfinder with grid dimensions
    pub fn new(grid_width: u16, grid_height: u16) -> Self {
        Self {
            grid_width,
            grid_height,
        }
    }

    /// Get the grid width
    pub fn grid_width(&self) -> u16 {
        self.grid_width
    }

    /// Get the grid height
    pub fn grid_height(&self) -> u16 {
        self.grid_height
    }

    /// Find a path from start to goal using A*
    /// `is_blocked` returns true if a cell is impassable
    pub fn find_path<F>(&self, start: GridCoord, goal: GridCoord, is_blocked: F) -> PathResult
    where
        F: Fn(GridCoord) -> bool,
    {
        debug!("A* pathfinding from {:?} to {:?}", start, goal);

        // Quick check: start == goal
        if start == goal {
            return PathResult::found(vec![start], 0);
        }

        // Quick check: goal is blocked
        if is_blocked(goal) {
            debug!("Goal {:?} is blocked", goal);
            return PathResult::not_found();
        }

        // Open set (priority queue)
        let mut open_set: BinaryHeap<AStarNode> = BinaryHeap::new();

        // g_score map: best known cost from start to each node
        let mut g_score: HashMap<GridCoord, PathCost> = HashMap::new();
        g_score.insert(start, 0);

        // came_from map: for reconstructing the path
        let mut came_from: HashMap<GridCoord, GridCoord> = HashMap::new();

        // Closed set: nodes already evaluated
        let mut closed_set: HashSet<GridCoord> = HashSet::new();

        // Push start node
        let start_h = heuristic(start, goal);
        open_set.push(AStarNode {
            coord: start,
            g_score: 0,
            h_score: start_h,
        });

        while let Some(current) = open_set.pop() {
            // Skip if already in closed set
            if closed_set.contains(&current.coord) {
                continue;
            }

            // Goal reached
            if current.coord == goal {
                let path = reconstruct_path(&came_from, start, goal);
                debug!("A* path found with cost {}", current.g_score);
                return PathResult::found(path, current.g_score);
            }

            closed_set.insert(current.coord);

            // Explore neighbors (4-directional movement)
            for neighbor in get_neighbors(current.coord, self.grid_width, self.grid_height) {
                if closed_set.contains(&neighbor) {
                    continue;
                }

                if is_blocked(neighbor) {
                    continue;
                }

                let tentative_g = current.g_score.saturating_add(1); // Cost of 1 per step

                let neighbor_g = *g_score.get(&neighbor).unwrap_or(&PathCost::MAX);

                if tentative_g < neighbor_g {
                    came_from.insert(neighbor, current.coord);
                    g_score.insert(neighbor, tentative_g);
                    let h = heuristic(neighbor, goal);
                    open_set.push(AStarNode {
                        coord: neighbor,
                        g_score: tentative_g,
                        h_score: h,
                    });
                }
            }
        }

        debug!("A* path not found");
        PathResult::not_found()
    }

    /// Find a path from start to goal using 8-directional A* with the rAthena
    /// corner-cutting rule: a diagonal step is only allowed if BOTH adjacent
    /// cardinal cells are walkable (no clipping through corners of blocked cells).
    /// Movement costs match unit.cpp: cardinal = MOVE_COST, diagonal = MOVE_DIAGONAL_COST.
    pub fn find_path_diagonal<F>(&self, start: GridCoord, goal: GridCoord, is_blocked: F) -> PathResult
    where
        F: Fn(GridCoord) -> bool,
    {
        debug!("A* diagonal pathfinding from {:?} to {:?}", start, goal);

        if start == goal {
            return PathResult::found(vec![start], 0);
        }
        if is_blocked(goal) {
            debug!("Goal {:?} is blocked", goal);
            return PathResult::not_found();
        }

        const DIAGONALS: [(i16, i16, PathCost, i16, i16, i16, i16); 4] = [
            (-1, -1, MOVE_DIAGONAL_COST, 0, -1, -1, 0),
            (1, -1, MOVE_DIAGONAL_COST, 0, -1, 1, 0),
            (-1, 1, MOVE_DIAGONAL_COST, -1, 0, 0, 1),
            (1, 1, MOVE_DIAGONAL_COST, 1, 0, 0, 1),
        ];

        let cardinals: [(i16, i16, PathCost); 4] = [
            (0, -1, MOVE_COST),
            (0, 1, MOVE_COST),
            (-1, 0, MOVE_COST),
            (1, 0, MOVE_COST),
        ];

        let max_w = self.grid_width as i32;
        let max_h = self.grid_height as i32;

        let mut open_set: BinaryHeap<AStarNode> = BinaryHeap::new();
        let mut g_score: HashMap<GridCoord, PathCost> = HashMap::new();
        g_score.insert(start, 0);
        let mut came_from: HashMap<GridCoord, GridCoord> = HashMap::new();
        let mut closed_set: HashSet<GridCoord> = HashSet::new();

        let start_h = chebyshev(start, goal) * MOVE_COST;
        open_set.push(AStarNode {
            coord: start,
            g_score: 0,
            h_score: start_h,
        });

        while let Some(current) = open_set.pop() {
            if closed_set.contains(&current.coord) {
                continue;
            }
            if current.coord == goal {
                let path = reconstruct_path(&came_from, start, goal);
                debug!("A* diagonal path found with cost {}", current.g_score);
                return PathResult::found(path, current.g_score);
            }
            closed_set.insert(current.coord);
            let x = current.coord.x as i32;
            let y = current.coord.y as i32;
            let g_cost = current.g_score;

            for (dx, dy, cost) in cardinals {
                let nx = x.saturating_add(dx as i32);
                let ny = y.saturating_add(dy as i32);
                let Some(neighbor) = coord_from_i32(nx, ny, max_w, max_h) else {
                    continue;
                };
                if closed_set.contains(&neighbor) || is_blocked(neighbor) {
                    continue;
                }
                let tentative_g = g_cost.saturating_add(cost);
                if tentative_g < *g_score.get(&neighbor).unwrap_or(&PathCost::MAX) {
                    came_from.insert(neighbor, current.coord);
                    g_score.insert(neighbor, tentative_g);
                    let h = chebyshev(neighbor, goal) * MOVE_COST;
                    open_set.push(AStarNode {
                        coord: neighbor,
                        g_score: tentative_g,
                        h_score: h,
                    });
                }
            }

            for (dx, dy, cost, cax, cay, cbx, cby) in DIAGONALS {
                let nx = x.saturating_add(dx as i32);
                let ny = y.saturating_add(dy as i32);
                let Some(neighbor) = coord_from_i32(nx, ny, max_w, max_h) else {
                    continue;
                };
                if closed_set.contains(&neighbor) || is_blocked(neighbor) {
                    continue;
                }
                let Some(ca) = coord_from_i32(x.saturating_add(cax as i32), y.saturating_add(cay as i32), max_w, max_h)
                else {
                    continue;
                };
                let Some(cb) = coord_from_i32(x.saturating_add(cbx as i32), y.saturating_add(cby as i32), max_w, max_h)
                else {
                    continue;
                };
                // Corner-Cutting: beide angrenzenden Kardinalzellen müssen begehbar sein.
                if is_blocked(ca) || is_blocked(cb) {
                    continue;
                }
                let tentative_g = g_cost.saturating_add(cost);
                if tentative_g < *g_score.get(&neighbor).unwrap_or(&PathCost::MAX) {
                    came_from.insert(neighbor, current.coord);
                    g_score.insert(neighbor, tentative_g);
                    let h = chebyshev(neighbor, goal) * MOVE_COST;
                    open_set.push(AStarNode {
                        coord: neighbor,
                        g_score: tentative_g,
                        h_score: h,
                    });
                }
            }
        }

        debug!("A* diagonal path not found");
        PathResult::not_found()
    }
}

/// Erzeugt eine `GridCoord` aus i32-Koordinaten, ohne auf `u16` zu truncaten.
/// Gibt `None` zurück, wenn die Koordinate außerhalb des Grids liegt.
fn coord_from_i32(x: i32, y: i32, max_w: i32, max_h: i32) -> Option<GridCoord> {
    if x < 0 || y < 0 || x >= max_w || y >= max_h {
        return None;
    }
    let gx = u16::try_from(x).ok()?;
    let gy = u16::try_from(y).ok()?;
    Some(GridCoord { x: gx, y: gy })
}

/// Chebyshev-Distanz — zulässige Heuristik für 8-Richtungs-Bewegung
/// (ein Diagonalschritt deckt dx und dy gleichzeitig ab, daher max(dx,dy)).
fn chebyshev(a: GridCoord, b: GridCoord) -> PathCost {
    let dx = a.x.abs_diff(b.x) as PathCost;
    let dy = a.y.abs_diff(b.y) as PathCost;
    dx.max(dy)
}

fn heuristic(a: GridCoord, b: GridCoord) -> PathCost {
    let dx = a.x.abs_diff(b.x) as PathCost;
    let dy = a.y.abs_diff(b.y) as PathCost;
    dx.saturating_add(dy)
}

/// Get 4-directional neighbors within grid bounds
fn get_neighbors(coord: GridCoord, width: u16, height: u16) -> Vec<GridCoord> {
    let mut neighbors = Vec::with_capacity(4);

    let x = coord.x;
    let y = coord.y;

    // Up
    if y > 0 {
        neighbors.push(GridCoord {
            x,
            y: y.saturating_sub(1),
        });
    }
    // Down
    if y < height.saturating_sub(1) {
        neighbors.push(GridCoord {
            x,
            y: y.saturating_add(1),
        });
    }
    // Left
    if x > 0 {
        neighbors.push(GridCoord {
            x: x.saturating_sub(1),
            y,
        });
    }
    // Right
    if x < width.saturating_sub(1) {
        neighbors.push(GridCoord {
            x: x.saturating_add(1),
            y,
        });
    }

    neighbors
}

/// Reconstruct path from came_from map
fn reconstruct_path(came_from: &HashMap<GridCoord, GridCoord>, start: GridCoord, goal: GridCoord) -> Vec<GridCoord> {
    let mut path = Vec::new();
    let mut current = goal;

    while current != start {
        path.push(current);
        match came_from.get(&current) {
            Some(parent) => current = *parent,
            None => break,
        }
    }
    path.push(start);
    path.reverse();
    path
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
    fn test_pathfinder_creation() {
        let pf = Pathfinder::new(100, 100);
        assert_eq!(pf.grid_width, 100);
        assert_eq!(pf.grid_height, 100);
    }

    #[test]
    fn test_same_start_and_goal() {
        let pf = Pathfinder::new(100, 100);
        let start = GridCoord { x: 50, y: 50 };
        let result = pf.find_path(start, start, |_| false);
        assert!(result.found);
        assert_eq!(result.path, vec![start]);
        assert_eq!(result.cost, 0);
    }

    #[test]
    fn test_simple_path() {
        let pf = Pathfinder::new(100, 100);
        let start = GridCoord { x: 0, y: 0 };
        let goal = GridCoord { x: 3, y: 3 };
        let result = pf.find_path(start, goal, |_| false);
        assert!(result.found);
        assert_eq!(result.path[0], start);
        assert_eq!(*result.path.last().unwrap(), goal);
        assert_eq!(result.cost, 6); // Manhattan distance
    }

    #[test]
    fn test_blocked_goal() {
        let pf = Pathfinder::new(100, 100);
        let start = GridCoord { x: 0, y: 0 };
        let goal = GridCoord { x: 5, y: 5 };
        let result = pf.find_path(start, goal, |coord| coord == goal);
        assert!(!result.found);
        assert_eq!(result.path.len(), 0);
        assert_eq!(result.cost, 0);
    }

    #[test]
    fn test_blocked_path_goes_around() {
        let pf = Pathfinder::new(10, 10);
        let start = GridCoord { x: 0, y: 0 };
        let goal = GridCoord { x: 9, y: 0 };
        // Block cells (1,0) through (8,0) — force going around via row 1
        let result = pf.find_path(start, goal, |coord| coord.y == 0 && coord.x > 0 && coord.x < 9);
        assert!(result.found);
        assert_eq!(result.path[0], start);
        assert_eq!(*result.path.last().unwrap(), goal);
        // Path should go up to row 1, across, then down
        assert!(result.path.iter().any(|c| c.y == 1));
    }

    #[test]
    fn test_no_path_possible() {
        let pf = Pathfinder::new(5, 5);
        let start = GridCoord { x: 0, y: 0 };
        let goal = GridCoord { x: 4, y: 4 };
        // Block all cells except start and goal
        let result = pf.find_path(start, goal, |coord| coord != start && coord != goal);
        assert!(!result.found);
    }

    #[test]
    fn test_heuristic_manhattan() {
        let h = heuristic(GridCoord { x: 0, y: 0 }, GridCoord { x: 3, y: 4 });
        assert_eq!(h, 7);
        let h2 = heuristic(GridCoord { x: 5, y: 5 }, GridCoord { x: 5, y: 5 });
        assert_eq!(h2, 0);
    }

    #[test]
    fn test_get_neighbors_corner() {
        let pf = Pathfinder::new(10, 10);
        let _ = pf; // Just verify compilation
                    // Top-left corner
        let neighbors = get_neighbors(GridCoord { x: 0, y: 0 }, 10, 10);
        assert_eq!(neighbors.len(), 2);
        assert!(neighbors.contains(&GridCoord { x: 1, y: 0 }));
        assert!(neighbors.contains(&GridCoord { x: 0, y: 1 }));

        // Bottom-right corner
        let neighbors = get_neighbors(GridCoord { x: 9, y: 9 }, 10, 10);
        assert_eq!(neighbors.len(), 2);
        assert!(neighbors.contains(&GridCoord { x: 8, y: 9 }));
        assert!(neighbors.contains(&GridCoord { x: 9, y: 8 }));

        // Middle
        let neighbors = get_neighbors(GridCoord { x: 5, y: 5 }, 10, 10);
        assert_eq!(neighbors.len(), 4);
    }

    #[test]
    fn test_path_result_not_found() {
        let result = PathResult::not_found();
        assert!(!result.found);
        assert_eq!(result.path.len(), 0);
        assert_eq!(result.cost, 0);
    }

    #[test]
    fn test_path_result_found() {
        let path = vec![GridCoord { x: 0, y: 0 }, GridCoord { x: 1, y: 0 }];
        let result = PathResult::found(path.clone(), 1);
        assert!(result.found);
        assert_eq!(result.path, path);
        assert_eq!(result.cost, 1);
    }

    #[test]
    fn test_edge_of_grid() {
        let pf = Pathfinder::new(5, 5);
        let start = GridCoord { x: 0, y: 0 };
        let goal = GridCoord { x: 4, y: 4 };
        let result = pf.find_path(start, goal, |_| false);
        assert!(result.found);
        assert_eq!(result.cost, 8);
    }

    #[test]
    fn test_large_grid() {
        let pf = Pathfinder::new(1000, 1000);
        let start = GridCoord { x: 0, y: 0 };
        let goal = GridCoord { x: 999, y: 999 };
        let result = pf.find_path(start, goal, |_| false);
        assert!(result.found);
        assert_eq!(result.cost, 1998);
    }
}
