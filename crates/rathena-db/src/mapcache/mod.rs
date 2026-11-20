//! Mapcache loader: map_index.txt & map_cache.dat (Zlib -> MapGrid Cell-Bitflags).
//! Zero unsafe_code, strict clippy, parity with vendor/rathena-ref/src/map/map.cpp.

use crate::error::{DbError, DbResult};
use flate2::read::ZlibDecoder;
use std::io::Read;
use std::path::Path;

/// Maximum map name length (matches rathena MAP_NAME_LENGTH = 16, but we use 24 for safety).
const MAP_NAME_LENGTH: usize = 24;

/// GAT cell types from rathena (0-6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum GatType {
    /// Walkable ground.
    Walkable = 0,
    /// Non-walkable ground (wall).
    NonWalkable = 1,
    /// Unknown / reserved.
    Unknown2 = 2,
    /// Walkable water.
    Water = 3,
    /// Unknown / reserved.
    Unknown4 = 4,
    /// Cliff / gap (snipable).
    Cliff = 5,
    /// Unknown / reserved.
    Unknown6 = 6,
}

impl From<u8> for GatType {
    fn from(value: u8) -> Self {
        match value {
            0 => GatType::Walkable,
            1 => GatType::NonWalkable,
            2 => GatType::Unknown2,
            3 => GatType::Water,
            4 => GatType::Unknown4,
            5 => GatType::Cliff,
            6 => GatType::Unknown6,
            _ => GatType::Walkable, // Default to walkable for unknown (matches rathena warning behavior)
        }
    }
}

/// MapCell bitflags matching rathena's `struct mapcell` (map.hpp).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MapCell {
    // Terrain flags (from GAT)
    pub walkable: bool,
    pub shootable: bool,
    pub water: bool,
    // Dynamic flags (runtime)
    pub npc: bool,
    pub basilica: bool,
    pub landprotector: bool,
    pub novending: bool,
    pub nochat: bool,
    pub maelstrom: bool,
    pub icewall: bool,
    pub nobuyingstore: bool,
}

impl MapCell {
    /// Converts a GAT type byte to MapCell terrain flags (parity with map_gat2cell).
    #[must_use]
    pub fn from_gat_type(gat: u8) -> Self {
        match GatType::from(gat) {
            GatType::Walkable => MapCell {
                walkable: true,
                shootable: true,
                water: false,
                ..Default::default()
            },
            GatType::NonWalkable => MapCell {
                walkable: false,
                shootable: false,
                water: false,
                ..Default::default()
            },
            GatType::Unknown2 => MapCell {
                walkable: true,
                shootable: true,
                water: false,
                ..Default::default()
            },
            GatType::Water => MapCell {
                walkable: true,
                shootable: true,
                water: true,
                ..Default::default()
            },
            GatType::Unknown4 => MapCell {
                walkable: true,
                shootable: true,
                water: false,
                ..Default::default()
            },
            GatType::Cliff => MapCell {
                walkable: false,
                shootable: true,
                water: false,
                ..Default::default()
            },
            GatType::Unknown6 => MapCell {
                walkable: true,
                shootable: true,
                water: false,
                ..Default::default()
            },
        }
    }

    /// Checks if cell is passable (walkable and not cliff).
    #[must_use]
    pub fn is_passable(&self) -> bool {
        self.walkable && !matches!(GatType::from(self.gat_type()), GatType::Cliff)
    }

    /// Checks if cell is non-passable (wall or cliff).
    #[must_use]
    pub fn is_non_passable(&self) -> bool {
        !self.walkable
    }

    /// Returns the original GAT type for this cell's terrain.
    #[must_use]
    pub fn gat_type(&self) -> u8 {
        match (self.walkable, self.shootable, self.water) {
            (true, true, false) => 0,   // Walkable
            (false, false, false) => 1, // NonWalkable
            (true, true, true) => 3,    // Water
            (false, true, false) => 5,  // Cliff
            _ => 0,                     // Default to walkable
        }
    }
}

/// Map info header from map_cache.dat (per-map entry).
#[derive(Debug, Clone)]
pub struct MapInfo {
    pub name: String,
    pub xs: i16,
    pub ys: i16,
    pub compressed_len: u32,
}

/// Main header of map_cache.dat.
#[derive(Debug, Clone)]
pub struct MainHeader {
    pub file_size: u32,
    pub map_count: u16,
}

/// A single map grid loaded from map_cache.dat.
#[derive(Debug, Clone)]
pub struct MapGrid {
    pub name: String,
    pub xs: i16,
    pub ys: i16,
    pub cells: Vec<MapCell>,
}

impl MapGrid {
    /// Returns the total number of cells.
    #[must_use]
    pub fn cell_count(&self) -> usize {
        self.cells.len()
    }

    /// Gets a cell at (x, y) with bounds checking.
    #[must_use]
    pub fn get_cell(&self, x: i16, y: i16) -> Option<&MapCell> {
        if x >= 0 && x < self.xs && y >= 0 && y < self.ys {
            let y_usize = usize::try_from(y).ok()?;
            let x_usize = usize::try_from(x).ok()?;
            let xs_usize = usize::try_from(self.xs).ok()?;
            let idx = y_usize.checked_mul(xs_usize)?.checked_add(x_usize)?;
            self.cells.get(idx)
        } else {
            None
        }
    }

    /// Gets a mutable cell at (x, y) with bounds checking.
    pub fn get_cell_mut(&mut self, x: i16, y: i16) -> Option<&mut MapCell> {
        if x >= 0 && x < self.xs && y >= 0 && y < self.ys {
            let y_usize = usize::try_from(y).ok()?;
            let x_usize = usize::try_from(x).ok()?;
            let xs_usize = usize::try_from(self.xs).ok()?;
            let idx = y_usize.checked_mul(xs_usize)?.checked_add(x_usize)?;
            self.cells.get_mut(idx)
        } else {
            None
        }
    }
}

/// MapCache: loads map_index.txt and map_cache.dat, provides map grids.
#[derive(Debug, Default)]
pub struct MapCache {
    grids: Vec<MapGrid>,
}

impl MapCache {
    /// Creates a new empty MapCache.
    #[must_use]
    pub fn new() -> Self {
        Self { grids: Vec::new() }
    }

    /// Loads map_index.txt and map_cache.dat from the given directory.
    ///
    /// # Errors
    /// Returns `DbError` if files are missing, corrupted, or I/O fails.
    pub fn load(map_cache_dir: &Path) -> DbResult<Self> {
        let map_index_path = map_cache_dir.join("map_index.txt");
        let map_cache_path = map_cache_dir.join("map_cache.dat");

        // Load map index (list of map names)
        let map_names = Self::load_map_index(&map_index_path)?;

        // Load map cache (binary Zlib-compressed grids)
        let mut cache = Self::new();
        if map_cache_path.exists() {
            cache.load_map_cache(&map_cache_path, &map_names)?;
        }

        Ok(cache)
    }

    /// Loads map_index.txt (one map name per line, // comments ignored).
    fn load_map_index(path: &Path) -> DbResult<Vec<String>> {
        let content =
            std::fs::read_to_string(path).map_err(|e| DbError::Config(format!("Failed to read map_index.txt: {e}")))?;

        let names: Vec<String> = content
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with("//"))
            .map(|line| {
                // Handle "map: <name>" format
                if let Some(name) = line.strip_prefix("map:") {
                    name.trim().to_string()
                } else {
                    line.split_whitespace().next().unwrap_or(line).to_string()
                }
            })
            .filter(|name| !name.is_empty())
            .collect();

        Ok(names)
    }

    /// Loads map_cache.dat binary file.
    fn load_map_cache(&mut self, path: &Path, map_names: &[String]) -> DbResult<()> {
        let mut file =
            std::fs::File::open(path).map_err(|e| DbError::Config(format!("Failed to open map_cache.dat: {e}")))?;

        // Read main header (8 bytes: u32 file_size, u16 map_count, u16 padding? No, packed)
        let mut header_buf = [0u8; 8];
        file.read_exact(&mut header_buf)
            .map_err(|e| DbError::Config(format!("Failed to read main header: {e}")))?;

        let header = MainHeader {
            file_size: u32::from_le_bytes([header_buf[0], header_buf[1], header_buf[2], header_buf[3]]),
            map_count: u16::from_le_bytes([header_buf[4], header_buf[5]]),
        };

        // Read each map entry
        for _ in 0..header.map_count {
            // Read map_info header (24 + 2 + 2 + 4 = 32 bytes)
            let mut info_buf = [0u8; 32];
            file.read_exact(&mut info_buf)
                .map_err(|e| DbError::Config(format!("Failed to read map_info header: {e}")))?;

            // Parse name (24 bytes, null-terminated)
            let name_end = info_buf[..MAP_NAME_LENGTH]
                .iter()
                .position(|&b| b == 0)
                .unwrap_or(MAP_NAME_LENGTH);
            let name = String::from_utf8_lossy(info_buf.get(..name_end).unwrap_or_default()).to_string();

            let xs = i16::from_le_bytes([info_buf[24], info_buf[25]]);
            let ys = i16::from_le_bytes([info_buf[26], info_buf[27]]);
            let compressed_len = u32::from_le_bytes([info_buf[28], info_buf[29], info_buf[30], info_buf[31]]);

            // Read compressed data
            let compressed_len_usize = usize::try_from(compressed_len)
                .map_err(|_| DbError::Config("Compressed length exceeds usize::MAX".to_string()))?;
            let mut compressed = vec![0u8; compressed_len_usize];
            file.read_exact(&mut compressed)
                .map_err(|e| DbError::Config(format!("Failed to read compressed data for {name}: {e}")))?;

            // Decompress with Zlib
            let mut decoder = ZlibDecoder::new(&compressed[..]);
            let xs_usize = usize::try_from(xs)
                .ok()
                .filter(|&v| v > 0)
                .ok_or_else(|| DbError::Config("Invalid map width".to_string()))?;
            let ys_usize = usize::try_from(ys)
                .ok()
                .filter(|&v| v > 0)
                .ok_or_else(|| DbError::Config("Invalid map height".to_string()))?;
            let expected_size = xs_usize
                .checked_mul(ys_usize)
                .ok_or_else(|| DbError::Config("Map size exceeds usize::MAX".to_string()))?;
            let mut decompressed = Vec::with_capacity(expected_size);
            decoder
                .read_to_end(&mut decompressed)
                .map_err(|e| DbError::Config(format!("Zlib decode failed for {name}: {e}")))?;

            if decompressed.len() != expected_size {
                return Err(DbError::Config(format!(
                    "Decompressed size mismatch for {name}: expected {expected_size}, got {}",
                    decompressed.len()
                )));
            }

            // Convert GAT bytes to MapCells
            let cells: Vec<MapCell> = decompressed.into_iter().map(MapCell::from_gat_type).collect();

            // Only add if map is in map_index.txt (or accept all if list is empty)
            if map_names.is_empty() || map_names.iter().any(|n| n == &name) {
                self.grids.push(MapGrid { name, xs, ys, cells });
            }
        }

        Ok(())
    }

    /// Returns all loaded map grids.
    #[must_use]
    pub fn grids(&self) -> &[MapGrid] {
        &self.grids
    }

    /// Finds a map grid by name.
    #[must_use]
    pub fn get_grid(&self, name: &str) -> Option<&MapGrid> {
        self.grids.iter().find(|g| g.name == name)
    }

    /// Returns the number of loaded maps.
    #[must_use]
    pub fn len(&self) -> usize {
        self.grids.len()
    }

    /// Returns true if no maps are loaded.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.grids.is_empty()
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::tempdir;

    #[test]
    fn gat_type_from_u8() {
        assert_eq!(GatType::from(0), GatType::Walkable);
        assert_eq!(GatType::from(1), GatType::NonWalkable);
        assert_eq!(GatType::from(3), GatType::Water);
        assert_eq!(GatType::from(5), GatType::Cliff);
        assert_eq!(GatType::from(99), GatType::Walkable); // Default
    }

    #[test]
    fn mapcell_from_gat_type() {
        let cell = MapCell::from_gat_type(0);
        assert!(cell.walkable);
        assert!(cell.shootable);
        assert!(!cell.water);

        let cell = MapCell::from_gat_type(1);
        assert!(!cell.walkable);
        assert!(!cell.shootable);
        assert!(!cell.water);

        let cell = MapCell::from_gat_type(3);
        assert!(cell.walkable);
        assert!(cell.shootable);
        assert!(cell.water);

        let cell = MapCell::from_gat_type(5);
        assert!(!cell.walkable);
        assert!(cell.shootable);
        assert!(!cell.water);
    }

    #[test]
    fn mapcell_gat_type_roundtrip() {
        for gat in 0..=6u8 {
            let cell = MapCell::from_gat_type(gat);
            let back = cell.gat_type();
            // Note: 2,4,6 all map to walkable ground (0) in roundtrip
            let expected = match gat {
                0 => 0,
                1 => 1,
                2 => 0,
                3 => 3,
                4 => 0,
                5 => 5,
                6 => 0,
                _ => 0,
            };
            assert_eq!(back, expected, "gat={gat}");
        }
    }

    #[test]
    fn mapcell_is_passable() {
        assert!(MapCell::from_gat_type(0).is_passable()); // walkable
        assert!(MapCell::from_gat_type(3).is_passable()); // water
        assert!(!MapCell::from_gat_type(1).is_passable()); // wall
        assert!(!MapCell::from_gat_type(5).is_passable()); // cliff
    }

    #[test]
    fn map_index_parsing() {
        let dir = tempdir().expect("tempdir");
        let index_path = dir.path().join("map_index.txt");
        let mut file = std::fs::File::create(&index_path).expect("create");
        writeln!(file, "prontera").expect("write");
        writeln!(file, "// comment").expect("write");
        writeln!(file, "map: geffen").expect("write");
        writeln!(file, "   ").expect("write");
        writeln!(file, "payon").expect("write");
        drop(file);

        let names = MapCache::load_map_index(&index_path).expect("load");
        assert_eq!(names, vec!["prontera", "geffen", "payon"]);
    }

    #[test]
    fn mapcache_load_empty() {
        let dir = tempdir().expect("tempdir");
        let index_path = dir.path().join("map_index.txt");
        std::fs::write(&index_path, "prontera\ngeffen\n").expect("write");

        let cache = MapCache::load(dir.path()).expect("load");
        assert!(cache.is_empty()); // No map_cache.dat -> empty
    }

    #[test]
    fn mapcache_load_with_cache() {
        let dir = tempdir().expect("tempdir");
        let index_path = dir.path().join("map_index.txt");
        std::fs::write(&index_path, "testmap\n").expect("write");

        let cache_path = dir.path().join("map_cache.dat");
        let mut file = std::fs::File::create(&cache_path).expect("create");

        // Create compressed data first to know its length
        use flate2::write::ZlibEncoder;
        use flate2::Compression;
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(&[0u8, 0, 0, 0]).expect("encode");
        let compressed = encoder.finish().expect("finish");
        #[allow(clippy::cast_possible_truncation)]
        let compressed_len = compressed.len() as u32;

        // Main header: file_size = 8 (header) + 32 (map_info) + compressed_len, map_count=1
        let file_size = 8 + 32 + compressed_len;
        file.write_all(&file_size.to_le_bytes()).expect("write");
        file.write_all(&1u16.to_le_bytes()).expect("write");
        // Padding to 8 bytes
        file.write_all(&[0u8, 0]).expect("write");

        // Map info: name="testmap", xs=2, ys=2, len=compressed_len
        let mut name_buf = [0u8; MAP_NAME_LENGTH];
        name_buf[..7].copy_from_slice(b"testmap");
        file.write_all(&name_buf).expect("write");
        file.write_all(&2i16.to_le_bytes()).expect("write"); // xs
        file.write_all(&2i16.to_le_bytes()).expect("write"); // ys
        file.write_all(&compressed_len.to_le_bytes()).expect("write"); // compressed_len

        // Compressed data
        file.write_all(&compressed).expect("write");

        drop(file);

        let cache = MapCache::load(dir.path()).expect("load");
        assert_eq!(cache.len(), 1);
        let grid = cache.get_grid("testmap").expect("grid");
        assert_eq!(grid.xs, 2);
        assert_eq!(grid.ys, 2);
        assert_eq!(grid.cell_count(), 4);
        // All cells should be walkable ground (gat=0)
        for y in 0..2 {
            for x in 0..2 {
                let cell = grid.get_cell(x, y).expect("cell");
                assert!(cell.walkable);
                assert!(cell.shootable);
                assert!(!cell.water);
            }
        }
    }

    #[test]
    fn mapgrid_get_cell_bounds() {
        let grid = MapGrid {
            name: "test".to_string(),
            xs: 3,
            ys: 2,
            cells: vec![MapCell::default(); 6],
        };
        assert!(grid.get_cell(0, 0).is_some());
        assert!(grid.get_cell(2, 1).is_some());
        assert!(grid.get_cell(3, 0).is_none()); // x out of bounds
        assert!(grid.get_cell(0, 2).is_none()); // y out of bounds
        assert!(grid.get_cell(-1, 0).is_none()); // negative
    }
}
