# Yggdrasil — Developer & Testing Guide

Build setup, quality gates, integration/E2E test suite and CLI tool reference for the **Yggdrasil rAthena Ragnarok Online emulator**.

> **Source-of-truth rule:** Every gate, test name, CLI flag and path below is verified against the source code under `crates/` and `scripts/`. Nothing is guessed or invented.

---

## 1. Build & test setup

### 1.1 Prerequisites

* Rust toolchain (edition 2021, resolver 2) — `cargo`, `rustc`
* MariaDB on `127.0.0.1:3306` with database `rathena`
* `.env` in the project root with `DATABASE_URL=mysql://<user>:<pass>@127.0.0.1:3306/rathena` (secret, not checked in)

### 1.2 Build

```powershell
cargo build --release --workspace
```

Produces `target/release/rathena-login.exe`, `rathena-char.exe`, `rathena-map.exe`, `rathena-web.exe` plus the CLI tools under `crates/rathena-tools/target/release/`.

Workspace crates: `rathena-common`, `rathena-protocol`, `rathena-db`, `rathena-script`, `rathena-login`, `rathena-char`, `rathena-map`, `rathena-web`, `rathena-tools`, `rathena-tests` (11 crates incl. root workspace).

Source: `Cargo.toml`; `README.md` section 2.

---

## 2. Quality gates — `scripts/check_gates.ps1`

All five gates must pass (`exit 0`) before any change is considered complete. The script is executed with **PowerShell** (not `pwsh`):

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\check_gates.ps1
```

| Gate | Check | Pass condition | Source |
|---|---|---|---|
| Gate 0 | MariaDB port 3306 reachable on `127.0.0.1` | `Test-NetConnection` succeeds | `scripts/check_gates.ps1` lines 34-42 |
| Gate 1A | No `#[ignore]` anywhere under `crates/` (including `tests/`) | 0 matches | `scripts/check_gates.ps1` lines 45-74 |
| Gate 1B | No forbidden patterns in production code (`crates/*/src/`, before `#[cfg(test)]`) | 0 matches for `unsafe` (real), `.expect(` (except `self.expect(`), `todo!(`, `unimplemented!(`, `.unwrap(`, `panic!(`, `#[allow(` | `scripts/check_gates.ps1` lines 77-170 |
| Gate 2 | `cargo fmt --all -- --check` | exit 0 | `scripts/check_gates.ps1` lines 173-185 |
| Gate 3 | `cargo clippy --workspace --all-targets --all-features -- -D warnings` | exit 0 | `scripts/check_gates.ps1` lines 188-200 |
| Gate 4 | `cargo test --workspace --all-features` | exit 0 | `scripts/check_gates.ps1` lines 203-215 |

Gate logs are written to `%TEMP%\gate2_output.txt`, `gate3_output.txt`, `gate4_output.txt` on failure. On full success the script prints `ALL GATES PASSED` and `exit 0`.

Source: `scripts/check_gates.ps1` (full file, 223 lines).

---

## 3. Integration / E2E test suite

### 3.1 `full_stack_e2e` — `crates/rathena-map/tests/full_stack_e2e.rs`

Full 4-server chain test: Login → Char → Map → Web. Starts all 4 servers on `127.0.0.1:0` against the same MariaDB (port 3306), simulates exactly one client through the complete chain with `PacketDecoder`/`PacketEncoder`, verifies DB persistency and cleans up test data. Packet IDs verified against the wire: `CA_LOGIN 0x0064`, `CH_ENTER 0x0065`, `CZ_ENTER2 0x0436`, etc. Timeout 15 s.

### 3.2 `npc_e2e_test` — `crates/rathena-map/tests/npc_e2e_test.rs`

Real TCP map server + MariaDB + NPC dialog flow. Verifies: `CZ_ENTER2 → ZC_AID/ZC_ACCEPT_ENTER → CZ_NOTIFY_ACTORINIT → CZ_CONTACTNPC → ZC_SAY_DIALOG/ZC_WAIT_DIALOG → CZ_REQ_NEXT_SCRIPT → ZC_MENU_LIST → CZ_CHOOSE_MENU`. Afterwards checks item in `inventory` and new position in `char`. Requires running MariaDB (`DATABASE_URL`). Fixture: `crates/rathena-map/tests/npc_e2e_test.txt`.

### 3.3 `combat_skill_e2e_test` — `crates/rathena-map/tests/combat_skill_e2e_test.rs`

Combat/mob/skill E2E over TCP + MariaDB. Requires `DATABASE_URL`, `skill_db.yml` and `mob_db.yml`. Fails hard if no DB is available (no `#[ignore]`!). Flow: start map server with SkillRegistry + MobDb + Poring spawn; TCP client connects, `CZ_ENTER2 → ZC_AID + ZC_ACCEPT_ENTER`, `CZ_NOTIFY_ACTORINIT`, cast `MG_FIREBOLT` (skill 19) until the mob dies, `CZ_ITEM_PICKUP` for the drop, then verify in MariaDB: base/job EXP increased + item in inventory. Uses `CzUseSkillPacket` from `rathena_protocol::gameplay_packets`.

### 3.4 `gameplay_loop_e2e` — `crates/rathena-map/tests/gameplay_loop_e2e.rs`

Complete character progression loop over TCP + MariaDB. Tests: character create → login → map enter → basic movement → NPC interaction → skill cast → combat → item pickup → storage → logout save. Verifies all DB state transitions persist correctly. Requires `DATABASE_URL`.

### 3.5 `economy_shop_storage_stylist_e2e` — `crates/rathena-map/tests/economy_shop_storage_stylist_e2e.rs`

Economy & shop systems E2E: player-to-player trade, buying store, vending, Kafra storage (account + character), stylist shop (0x0BF7 LOOK_BODY2). All operations verified against MariaDB inventory/char tables. Requires `DATABASE_URL`, `item_db.yml`.

### 3.6 `trade_vending_rodex_e2e` — `crates/rathena-map/tests/trade_vending_rodex_e2e.rs`

Trade, vending, buying store, and RODEX mail system end-to-end. Tests: trade request/accept/cancel, vending open/close/buy, RODEX send/receive/attach zeny/items. All verified in DB (`trade_log`, `vending`, `mail` tables). Requires `DATABASE_URL`.

### 3.7 `party_guild_woe_e2e` — `crates/rathena-map/tests/party_guild_woe_e2e.rs`

Party, Guild, WoE 1.0/SE, Battleground, Duel, Clan E2E. Tests: party create/invite/kick/expire, guild create/join/leave/break/emblem, WoE castle occupation, battleground queue/join, duel challenge/accept, clan invite/kick. All state verified in DB. Requires `DATABASE_URL`.

### 3.8 `social_endgame_e2e` — `crates/rathena-map/tests/social_endgame_e2e.rs`

Social & endgame systems: friend list add/remove/block, mail send/read/delete, homunculus AI, mercenary contract, elemental spirit, instance create/enter/destroy, quest/achievement/reputation/attendance. Verified in DB. Requires `DATABASE_URL`.

### 3.9 `script_host_complete_e2e` — `crates/rathena-map/tests/script_host_complete_e2e.rs`

Complete ScriptHost builtin coverage E2E. Exercises all 150+ ScriptHost operations (mes/next/close/close2/menu/select/prompt/input/sleep2/progressbar, spawn/kill/mob_count, instance, NPC timer/enable/disable, party/guild/regs, warp, item/skill/status, etc.) against a real map server with MariaDB. Verifies each returns expected `Ok` or `NotSupported` without panics. Requires `DATABASE_URL`.

### 3.10 `skill_coverage_test` — `crates/rathena-map/tests/skill_coverage_test.rs`

100 % coverage gate: every active skill ID from the real `vendor/rathena-ref/db/re/skill_db.yml` (and pre-re) must be registered in the `SkillRegistry` and executable. No `#[ignore]` — part of the hard quality gates. Asserts `>= 1500` RE skill entries. Loads skill IDs via `YamlDbConfig` with layers and builds the merged `SkillDb` from `vendor/rathena-ref/db`.

### 3.11 `npc_corpus_test` — `crates/rathena-script/tests/npc_corpus_test.rs`

Parses 100 % of the real `npc/` corpus with zero syntax errors. Collects every command/function identifier called in the parsed AST and reports those that are neither user functions/labels nor registered builtins. Verifies every `.txt` file (including mapflag/mob/warp/shop/duplicate) parses into real `TopLevel` AST types — not skipped as text. Claims all 432 non-script files yield real AST types.

### 3.12 `admin_integration_test` — `crates/rathena-web/tests/admin_integration_test.rs`

Integration tests for the GM-99 admin control panel (port 8890). Tests: `401` without auth token, `403` for `group_id = 0` (normal player), `200` for GM-99 (`testgm`), Pre-RE ↔ RE switch writes valid `conf/import/server_mode.yml`, map toggle writes valid `conf/import/server_mode.yml`. Starts `start_admin_server` on a free `127.0.0.1` port against MariaDB port 3306. No `#[ignore]`, no silent skip. File writes to `conf/import/*.yml` are serialised via `FILE_TEST_LOCK` (`LazyLock<Mutex<()>>`). References `conf/import/login_maintenance.yml`.

**All 12 integration/E2E test suites pass (Gate 4 requirement). No `#[ignore]` anywhere.**

Source for all tests: the respective files under `crates/rathena-map/tests/` and `crates/rathena-script/tests/` and `crates/rathena-web/tests/`.

---

## 4. CLI tools — `crates/rathena-tools/`

All tools are `clap`-based, zero `unsafe_code`, strict clippy (`-D warnings`), deterministic by default.

### 4.1 `adduser` — `crates/rathena-tools/src/adduser/main.rs`

Creates rAthena login accounts.

| Flag | Type | Default | Meaning |
|---|---|---|---|
| `--username` / `-u` | String | (required) | Username for the new account |
| `--password` / `-p` | String | (required) | Password for the new account |
| `--email` / `-e` | String | (required) | Email address for the account |
| `--group` / `-g` | String | `"Player"` | Account group (e.g. `"Player"`, `"GM"`) |
| `--dry-run` | switch | false | Validate without creating |

Validation: username 1–24 chars (alphanumeric, `_`, `-`), password 6–64 chars, email contains exactly one `@` with non-empty parts. Returns `AccountExists` on duplicates; `created: false` in dry-run.

### 4.2 `yaml2sql` — `crates/rathena-tools/src/yaml2sql/main.rs`

Converts rAthena YAML DB files to SQL `INSERT` statements.

| Flag | Type | Default | Meaning |
|---|---|---|---|
| `--input` / `-i` | String | (required) | Input YAML file path |
| `--output` / `-o` | String | stdout | Output SQL file path |
| `--table` / `-t` | String | `"items"` | Target SQL table name |
| `--dry-run` | switch | false | Validate YAML without generating SQL |

Generates deterministic `INSERT INTO \`table\` (...) VALUES (...);` statements, sorted by key, with SQL-escaped string values (`'` → `''`).

### 4.3 `csv2yaml` — `crates/rathena-tools/src/csv2yaml/main.rs`

Converts CSV files to rAthena YAML DB format.

| Flag | Type | Default | Meaning |
|---|---|---|---|
| `--input` / `-i` | String | (required) | Input CSV file path |
| `--output` / `-o` | String | stdout | Output YAML file path |
| `--delimiter` | char | `","` | CSV field delimiter |
| `--has-header` | bool | `"true"` | Whether the CSV has a header row |

Rows are emitted as `BTreeMap` YAML sequences; without a header, columns are named `field_0`, `field_1`, …

### 4.4 `mapcache` — `crates/rathena-tools/src/mapcache/main.rs`

Parses rAthena `map_cache.dat` into a spatial grid (YAML).

| Flag | Type | Default | Meaning |
|---|---|---|---|
| `--input` / `-i` | String | (required) | Input `map_cache.dat` file path |
| `--output` / `-o` | String | stdout | Output YAML file path |
| `--validate` | switch | false | Validate the map cache file without generating output |

Binary format: magic `MAPC`, name length (u16 LE), name, width (u16 LE), height (u16 LE), then `width * height` cell bytes. Cell flags: bit 0 walkable, bit 1 shootable, bit 2 background, bit 3 water.

### 4.5 `map-server-generator` — `crates/rathena-tools/src/map_server_generator/main.rs`

Generates rAthena map server configuration files.

| Flag | Type | Default | Meaning |
|---|---|---|---|
| `--template-dir` | String | (optional) | Template directory |
| `--output-dir` | String | `"./"` | Output directory for generated config files |
| `--port-login` | u16 | `6900` | Login server port |
| `--port-char` | u16 | `6901` | Character server port |
| `--port-map` | u16 | `6902` | Map server port |
| `--bind-ip` | String | `"127.0.0.1"` | IP address to bind to |
| `--login-only` | switch | false | Generate only login server config |
| `--char-only` | switch | false | Generate only char server config |
| `--map-only` | switch | false | Generate only map server config |

If none of `login-only`/`char-only`/`map-only` is given, all three configs are generated. Output filenames are `login_athena.conf` / `char_athena.conf` / `map_athena.conf` inside `--output-dir`.

---

## 5. Coding standards (enforced)

* `#![forbid(unsafe_code)]` + `#![deny(clippy::all, clippy::pedantic, clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing, clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_possible_wrap, rust_2018_idioms)]` in every `lib.rs`/`main.rs`
* `#![warn(missing_docs)]`; additional `#![deny(clippy::float_arithmetic)]` in economy/transaction modules
* Error handling: `thiserror` in libraries, `anyhow` only in `main` of binaries
* No panics in the packet/request loop; invalid client packets disconnect only the affected session
* Concurrency: `SlotMap` + `WorldDirectory` dual-identity model; single-writer locks + `SELECT ... FOR UPDATE` for economy
* Observability: `tracing` (JSON), `Secret<String>` for passwords/tokens, graceful shutdown via `CancellationToken`

Source: `docs/ai-roadmap/01_ENTERPRISE_STANDARDS_AND_RUST_RULES.md`; `crates/rathena-web/src/main.rs:5`; `crates/rathena-char/src/main.rs:5`.

*Yggdrasil — MIT licensed. Built for RODecomp PACKETVER 20260219.*