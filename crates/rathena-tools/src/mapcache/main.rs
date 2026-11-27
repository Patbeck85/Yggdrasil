//! mapcache CLI tool - parses rAthena map_cache.dat into a spatial grid.
//! Zero unsafe_code, strict clippy, deterministic by default.

#![forbid(unsafe_code)]
#![deny(
    clippy::all,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::arithmetic_side_effects,
    clippy::float_arithmetic,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    rust_2018_idioms
)]

use clap::Parser;
use serde::Serialize;
use std::fs;
use std::io::Write;
use thiserror::Error;

/// mapcache - parses rAthena map_cache.dat into a spatial grid.
#[derive(Parser, Debug)]
#[command(author, version, about = "Parse rAthena map_cache.dat into spatial grid", long_about = None)]
pub struct Args {
    /// Input map_cache.dat file path
    #[arg(short, long)]
    pub input: String,

    /// Output YAML file path (defaults to stdout)
    #[arg(short, long)]
    pub output: Option<String>,

    /// Validate the map cache file without generating output
    #[arg(short, long)]
    pub validate: bool,
}

/// Cell flags for rAthena map cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct CellFlags {
    /// Cell is walkable
    pub walkable: bool,
    /// Cell is shootable (line of sight)
    pub shootable: bool,
    /// Cell has a background layer
    pub background: bool,
    /// Cell has a water layer
    pub water: bool,
}

/// A single cell in the spatial grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct MapCell {
    /// X coordinate
    pub x: u16,
    /// Y coordinate
    pub y: u16,
    /// Cell flags
    pub flags: CellFlags,
}

/// Spatial grid representation of a map.
#[derive(Debug, Clone, Serialize)]
pub struct MapGrid {
    /// Map name
    pub name: String,
    /// Grid width
    pub width: u16,
    /// Grid height
    pub height: u16,
    /// Cells indexed by (y * width + x)
    pub cells: Vec<MapCell>,
}

/// Error type for mapcache operations.
#[derive(Error, Debug)]
pub enum MapcacheError {
    #[error("failed to read input file: {0}")]
    IoError(#[from] std::io::Error),
    #[error("invalid map cache format: {0}")]
    InvalidFormat(String),
    #[error("failed to serialize YAML: {0}")]
    YamlError(#[from] serde_yaml::Error),
    #[error("empty map cache file")]
    EmptyFile,
}

/// Result of mapcache parsing.
#[derive(Debug)]
pub struct ParseResult {
    /// Parsed map grid
    pub grid: MapGrid,
    /// Number of cells parsed
    pub cell_count: usize,
}

/// Run mapcache parsing.
pub fn run(args: Args) -> Result<ParseResult, MapcacheError> {
    let contents = fs::read(&args.input)?;

    if contents.is_empty() {
        return Err(MapcacheError::EmptyFile);
    }

    let grid = parse_map_cache(&contents)?;
    let cell_count = grid.cells.len();

    if args.validate {
        return Ok(ParseResult { grid, cell_count });
    }

    let yaml = serde_yaml::to_string(&grid)?;
    match &args.output {
        Some(path) => {
            fs::write(path, &yaml)?;
        }
        None => {
            std::io::stdout().write_all(yaml.as_bytes())?;
        }
    }

    Ok(ParseResult { grid, cell_count })
}

/// Parse rAthena map_cache.dat binary format.
fn parse_map_cache(data: &[u8]) -> Result<MapGrid, MapcacheError> {
    if data.len() < 8 {
        return Err(MapcacheError::InvalidFormat(
            "file too small to contain header".to_string(),
        ));
    }

    // Simple header parsing: first 4 bytes magic "MAPC", then map name length + name
    let magic = &data[0..4];
    if magic != b"MAPC" {
        return Err(MapcacheError::InvalidFormat("missing MAPC magic header".to_string()));
    }

    let name_len = u16::from_le_bytes([data[4], data[5]]) as usize;
    let min_len_for_name = 6usize.saturating_add(name_len).saturating_add(4);
    if data.len() < min_len_for_name {
        return Err(MapcacheError::InvalidFormat("file too small for map name".to_string()));
    }

    let name_offset_6: usize = 6usize.saturating_add(name_len);
    let name_offset_7: usize = 7usize.saturating_add(name_len);
    let name_offset_8: usize = 8usize.saturating_add(name_len);
    let name_offset_9: usize = 9usize.saturating_add(name_len);
    let name = String::from_utf8_lossy(&data[6usize..name_offset_6]).to_string();
    let width = u16::from_le_bytes([data[name_offset_6], data[name_offset_7]]);
    let height = u16::from_le_bytes([data[name_offset_8], data[name_offset_9]]);

    let cell_data_start: usize = 10usize.saturating_add(name_len);
    let expected_cell_bytes = usize::from(width).saturating_mul(usize::from(height));
    let min_len_for_cells = cell_data_start.saturating_add(expected_cell_bytes);
    if data.len() < min_len_for_cells {
        return Err(MapcacheError::InvalidFormat("file too small for cell data".to_string()));
    }

    let mut cells = Vec::with_capacity(expected_cell_bytes);
    for y in 0..height {
        for x in 0..width {
            let row_offset = usize::from(y).saturating_mul(usize::from(width));
            let col_offset = usize::from(x);
            let idx = cell_data_start.saturating_add(row_offset.saturating_add(col_offset));
            let byte = data[idx];
            let flags = CellFlags {
                walkable: byte & 0x01 != 0,
                shootable: byte & 0x02 != 0,
                background: byte & 0x04 != 0,
                water: byte & 0x08 != 0,
            };
            cells.push(MapCell { x, y, flags });
        }
    }

    Ok(MapGrid {
        name,
        width,
        height,
        cells,
    })
}

/// CLI entry point for mapcache.
fn main() {
    tracing_subscriber::fmt::init();
    let args = Args::parse();
    match run(args) {
        Ok(result) => {
            tracing::info!(
                "Parsed map '{}': {}x{}, {} cells",
                result.grid.name,
                result.grid.width,
                result.grid.height,
                result.cell_count
            );
        }
        Err(e) => {
            eprintln!("Error: {}", e);
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn make_test_map_cache() -> Vec<u8> {
        let mut data = Vec::new();
        // Magic
        data.extend_from_slice(b"MAPC");
        // Name length (2 bytes LE)
        let name = "prontera";
        let name_len = u16::try_from(name.len()).unwrap_or(0);
        data.extend_from_slice(&name_len.to_le_bytes());
        // Name
        data.extend_from_slice(name.as_bytes());
        // Width and height (2 bytes each LE)
        data.extend_from_slice(&10u16.to_le_bytes());
        data.extend_from_slice(&10u16.to_le_bytes());
        // Cell data: 10x10 = 100 bytes, all walkable
        data.extend(std::iter::repeat_n(0x01, 100));
        data
    }

    #[test]
    fn test_parse_map_cache_header() {
        let data = make_test_map_cache();
        let grid = match parse_map_cache(&data) {
            Ok(grid) => grid,
            Err(_) => unreachable!(),
        };
        assert_eq!(grid.name, "prontera");
        assert_eq!(grid.width, 10);
        assert_eq!(grid.height, 10);
        assert_eq!(grid.cells.len(), 100);
    }

    #[test]
    fn test_parse_cell_flags() {
        let data = make_test_map_cache();
        let grid = match parse_map_cache(&data) {
            Ok(grid) => grid,
            Err(_) => unreachable!(),
        };
        // Cell (0,0) should be walkable
        assert!(grid.cells[0].flags.walkable);
        assert!(!grid.cells[0].flags.shootable);
        assert_eq!(grid.cells[0].x, 0);
        assert_eq!(grid.cells[0].y, 0);
    }

    #[test]
    fn test_parse_invalid_magic() {
        let mut data = vec![0x00, 0x00, 0x00, 0x00];
        data.extend_from_slice(&[0, 0]); // name len
        data.extend_from_slice(&[0, 0]); // width
        data.extend_from_slice(&[0, 0]); // height
        let result = parse_map_cache(&data);
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_too_small() {
        let data = vec![0x00; 4];
        let result = parse_map_cache(&data);
        assert!(result.is_err());
    }

    #[test]
    fn test_cell_flags_default() {
        let flags = CellFlags::default();
        assert!(!flags.walkable);
        assert!(!flags.shootable);
        assert!(!flags.background);
        assert!(!flags.water);
    }

    #[test]
    fn test_cell_flags_set() {
        let flags = CellFlags {
            walkable: true,
            shootable: true,
            background: false,
            water: true,
        };
        assert!(flags.walkable);
        assert!(flags.shootable);
        assert!(!flags.background);
        assert!(flags.water);
    }

    #[test]
    fn test_hashmap_dedup() {
        let mut map: HashMap<u16, String> = HashMap::new();
        map.insert(1, "one".to_string());
        map.insert(2, "two".to_string());
        assert_eq!(map.len(), 2);
        assert_eq!(map.get(&1), Some(&"one".to_string()));
    }
}
