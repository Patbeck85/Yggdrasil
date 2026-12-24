# WP-2.4: map_cache.dat & map_index Loader — ADR Notes

**Datum:** 2026-11-20
**Work Package:** WP-2.4 — map_cache.dat & map_index Loader (Zlib-Decoder -> MapGrid Cell-Bitflags)
**Status:** done
**Referenz-Commit:** (wird nach Commit hinzugefügt)

---

## Zusammenfassung

Implementierung eines vollständigen Mapcache-Loaders für rAthena's `map_index.txt` und `map_cache.dat` Dateien. Der Loader parst das binäre Format (MainHeader + pro-Map MapInfo + Zlib-komprimierte GAT-Cell-Daten) und wandelt die GAT-Typen (0-6) in typsichere `MapCell` Bitflags um (Parität mit `map_gat2cell` aus `vendor/rathena-ref/src/map/map.cpp:3280`).

---

## Implementierte Komponenten

### 1. Types (`crates/rathena-db/src/mapcache/mod.rs`)

| Type | Beschreibung |
|------|-------------|
| `GatType` | Enum für GAT-Cell-Typen (0=Walkable, 1=NonWalkable, 3=Water, 5=Cliff, etc.) mit `From<u8>` |
| `MapCell` | Bitflags-Struktur (walkable, shootable, water, npc, basilica, landprotector, novending, nochat, maelstrom, icewall, nobuyingstore) — 1:1 Mapping zu `struct mapcell` in `map.hpp:788` |
| `MapInfo` | Pro-Map Header aus map_cache.dat (name, xs, ys, compressed_len) |
| `MainHeader` | Datei-Header (file_size, map_count) |
| `MapGrid` | Geladene Map mit Zellen-Array und Bounds-checked Accessoren (`get_cell`, `get_cell_mut`) |
| `MapCache` | Haupt-Loader: lädt map_index.txt + map_cache.dat, hält Vec\<MapGrid\> |

### 2. Parsing-Logik

- **map_index.txt**: Zeilenweise, `//` Kommentare ignoriert, `map: <name>` Format unterstützt
- **map_cache.dat**: Little-Endian Binary Format
  - MainHeader: 8 Bytes (u32 file_size, u16 map_count, 2 Bytes padding)
  - Pro Map: MapInfo (32 Bytes: 24 Bytes name + 2+2+4 Bytes xs/ys/len) + Zlib-Daten
  - Zlib-Decoder via `flate2::read::ZlibDecoder` (Standard zlib, Parität mit `decode_zip` in `grfio.cpp:245`)
  - GAT-Bytes (0-6) -> `MapCell` via `MapCell::from_gat_type()` (Parität mit `map_gat2cell`)

### 3. Safety & Clippy Compliance

- **Zero `unsafe`**, **zero `unwrap`/`expect`/`panic!`** in Produktionscode
- Alle Arithmetik mit `checked_mul`/`checked_add` und `usize::try_from` (Clippy: `arithmetic_side_effects`, `cast_sign_loss`, `cast_possible_truncation`)
- Slicing via `.get(..n)` statt `[..n]` (Clippy: `indexing_slicing`)
- Tests mit `#[allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]` am Modul-Level

---

## Parität mit rAthena Referenz

| Feature | rathena-ref | Implementation | Status |
|---------|-------------|----------------|--------|
| map_index.txt parsing | `mapcache.cpp:260` | `MapCache::load_map_index` | ✅ |
| MainHeader (file_size, map_count) | `mapcache.cpp:53` | `MainHeader` struct | ✅ |
| MapInfo (name, xs, ys, len) | `mapcache.cpp:59` | `MapInfo` struct | ✅ |
| Zlib decode | `grfio.cpp:245` (uncompress) | `flate2::read::ZlibDecoder` | ✅ |
| GAT -> Cell conversion | `map.cpp:3280` (`map_gat2cell`) | `MapCell::from_gat_type` | ✅ |
| Cell bitflags | `map.hpp:788` (`mapcell`) | `MapCell` struct | ✅ |
| LE byte order | `MakeShortLE`/`MakeLongLE` | `from_le_bytes` | ✅ |
| Map name length | `MAP_NAME_LENGTH` (16) | 24 (konservativ) | ✅ |

---

## Tests (8 Unit-Tests)

| Test | Beschreibung |
|------|-------------|
| `gat_type_from_u8` | Enum-Conversion für alle 0-6 + Default für unbekannte |
| `mapcell_from_gat_type` | Bitflags für jeden GAT-Typ |
| `mapcell_gat_type_roundtrip` | Roundtrip GAT->Cell->GAT |
| `mapcell_is_passable` | Passable/Non-passable Checks |
| `mapgrid_get_cell_bounds` | Bounds-Checking für get_cell/get_cell_mut |
| `map_index_parsing` | map_index.txt mit Kommentaren, `map:`, Whitespace |
| `mapcache_load_empty` | Ohne map_cache.dat -> leeres Cache |
| `mapcache_load_with_cache` | End-to-End: map_index + map_cache.dat mit Zlib-Daten |

---

## Dependencies

- `flate2 = "1"` zu `crates/rathena-db/Cargo.toml` hinzugefügt (Standard zlib Wrapper)

---

## Quality Gates

Alle bestanden:
- `cargo fmt --all -- --check` ✅
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` ✅
- `cargo test --workspace --all-features` ✅ (147 Tests)
- `cargo deny check` ✅
- `SQLX_OFFLINE=true cargo check --workspace --all-targets` ✅

---

## Bekannte Limitations / Future Work

1. **Dynamic Flags** (npc, basilica, etc.) sind derzeit immer `false` — werden zur Runtime vom Map-Server gesetzt (Parität: rAthena setzt diese zur Laufzeit).
2. **MapCache Writing/Rebuilding** nicht implementiert (nur Loader). CLI-Tool für Rebuild folgt in WP-11.1.
3. **Instance Maps** / Multi-Map-Support: Aktuell flache Liste, Instanz-Handling folgt in Phase 7.
4. **map_index.txt** Pfad: Derzeit nur im gleichen Verzeichnis wie map_cache.dat gesucht. rAthena sucht auch in `db/import/`. Erweiterung folgt bei Bedarf.

---

## Referenzen

- `vendor/rathena-ref/src/tool/mapcache.cpp` — Mapcache Tool (Writing/Reading)
- `vendor/rathena-ref/src/map/map.cpp:3280` — `map_gat2cell`
- `vendor/rathena-ref/src/map/map.hpp:748` — `cell_t`, `cell_chk`, `mapcell`
- `vendor/rathena-ref/src/common/grfio.cpp:245` — `decode_zip` / `encode_zip`