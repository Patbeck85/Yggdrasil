# ADR-WP-2.2: Generic YAML Database Loader

## Status
Accepted

## Context
Work Package 2.2 implements a generic YAML database loader for rAthena game data files. rAthena stores static game data (items, mobs, skills, etc.) in YAML files organized in three precedence layers:
- `db/pre-re/` — Pre-Renewal (classic) databases
- `db/re/` — Renewal (modern) databases
- `db/import/` — Server-specific overrides (highest precedence)

Each YAML file has a Header (Type, Version, Description) and Body (entries keyed by ID). Entries support `Copy` (inheritance from another entry) and `Clear` (field reset) operations.

## Decision
Created `yaml_loader` module in `rathena-db` crate with:

### Core Types
- `YamlHeader` — Header metadata (Type, Version, Description)
- `YamlEntry<T>` — Generic entry with ID, optional Copy, optional Clear, and data fields
- `YamlDatabase<T>` — Header + Body entries (raw Values for resolution)
- `YamlDbConfig` — Configuration for root directory and layer precedence
- `YamlDb<T>` — Main loader with resolved entries

### Loading Pipeline
1. **Per-layer loading**: Each `.yml` file in layer directories is parsed
2. **Layer merging**: Later layers override earlier ones (pre-re → re → import)
3. **Copy resolution**: Topological resolution of `Copy` references with circular detection
4. **Clear handling**: Fields listed in `Clear` are removed from final data
5. **Final extraction**: `Copy`/`Clear` fields stripped from stored data

### Features
- Generic over `T` (supports integer IDs `u32` and string IDs `String`)
- Circular `Copy` detection with descriptive errors
- Configurable layer precedence via `YamlDbConfig::with_layers()`
- Convenience function `load_yaml_db()` for default config
- Full error handling via `DbError` (no `panic!`/`unwrap`/`expect` in prod code)
- Comprehensive test coverage (9 unit tests)

### Implementation Details
- Manual `Deserialize` impl for `YamlEntry<T>` to handle `#[serde(flatten)]` ID extraction
- Deserializes Body as `HashMap<T, Value>` then converts to `BTreeMap`
- Copy resolution uses DFS with `visiting` set for cycle detection
- Clear fields removed during final data extraction
- `Default` bound on `T` required for deserialization

## Security Considerations
- No `unsafe_code`, no `panic!`/`unwrap()`/`expect()` in production code
- All errors returned as `DbError` variants
- File I/O errors wrapped in `DbError::Serialization`/`Config`
- Path traversal not possible (only reads `.yml` files from configured directories)

## Compliance
- Zero `unsafe_code`
- All public items documented
- Clippy clean (`-D warnings`)
- Enterprise rules followed (wrapping arithmetic, no indexing panics)
- All 131 workspace tests pass
- `cargo deny check` Exit 0
- `SQLX_OFFLINE=true cargo check` Exit 0

## References
- rAthena YAML database format
- rAthena db/pre-re/, db/re/, db/import/ layer structure