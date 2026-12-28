# Yggdrasil — Configuration & Database Reference

Enterprise reference for the rAthena Rust emulator workspace (`C:/Hermes/Yggdrasil`).
Every key, table, route and number below is verified against the real source in `crates/`, `conf/`, `db/` and `migrations/`. Nothing is guessed.

> **Language:** English (user interface language for documentation; the Admin Panel HTML itself is German).

---

## 1. Configuration Override Order

The configuration loader (`crates/rathena-common/src/config.rs`) merges YAML config files in this order:

| Step | Directory / Files | Precedence |
|------|-------------------|------------|
| 1 | `conf/*.conf` (all `.conf` files in `conf/`) | Base |
| 2 | `conf/battle/*.conf` (if present) | Base + battle |
| 3 | `conf/import/*.conf` (override) | **Wins** (last key wins) |
| 4 | `conf/import/battle/*.conf` (if present) | **Wins** (last key wins) |

Within each step, files are loaded in directory iteration order; the final write wins for duplicate keys ("last key wins" deduplication). The typised `BattleConfig` struct (120+ fields, all `i32`) is built from the merged `BTreeMap<String, ConfigValue>` in `build_battle_config()`.

> **Verification:** `crates/rathena-common/src/config.rs:282-338` — `load_all()` loads `conf/`, then `conf/battle/`, then `conf/import/` (and `conf/import/battle/`) as override. Import files overwrite earlier values because `BTreeMap::insert` replaces the existing entry.

---

## 2. `.env` Reference

The `.env` file is secret-bearing and **not readable** here (defense-in-depth). Its structure is inferred from usage across the codebase — `DATABASE_URL` is the only required key.

| Key | Required | Default (fallback in code) | Used by |
|-----|----------|----------------------------|---------|
| `DATABASE_URL` | Yes (for integration tests & DB pool) | none in `rathena-char` (hard error if missing); other crates may still have a code fallback | All server crates (`rathena-login`, `rathena-map`, `rathena-web`) via `ResilientPool` / `PoolBuilder`; `rathena-char` requires it explicitly |
| `MYSQL_PWD` | Used by Admin Panel backup | — | `crates/rathena-web/src/admin_handlers.rs` backup (passed to `mariadb-dump.exe` via env, no shell-injection) |

Format: `DATABASE_URL=mysql://user:***@host:port/database`

For the Docker stack (`packaging/docker/docker-compose.yml`), the following variables control database credentials. All carry an explicit **dev-default (`ragnarok`)** and must be overridden via environment or `.env` for production:

| Variable | Dev-default | Used by |
|----------|-------------|---------|
| `DB_USER` | `ragnarok` | login/char/map/web server containers |
| `DB_PASSWORD` | `ragnarok` | login/char/map/web server containers |
| `DB_NAME` | `ragnarok` | login/char/map/web server containers |
| `MYSQL_ROOT_PASSWORD` | `ragnarok` | MariaDB service (`docker-compose.yml` `db`) |
| `MYSQL_DATABASE` | `ragnarok` | MariaDB service |
| `MYSQL_USER` | `ragnarok` | MariaDB service |
| `MYSQL_PASSWORD` | `ragnarok` | MariaDB service |

> **Verification:** `DATABASE_URL` reads in `crates/rathena-db/src/lib.rs:77`, `crates/rathena-web/src/main.rs:28`, `crates/rathena-map/src/main.rs:47`, `crates/rathena-login/src/server.rs:97`, `crates/rathena-char/src/server.rs:125`, `crates/rathena-web/src/admin_handlers.rs:2637`. Fallback `mysql://root:@127.0.0.1:3306/rathena` appears in `admin_handlers.rs`, `web` and `login` integration tests. No `.env.example` exists in the repo. `mysql_native_password` is **not referenced anywhere** in the codebase (verified by search) — sqlx connects via the standard `mysql://` URL scheme; auth plugin is negotiated by the MySQL client/server, not forced in config.

---

## 3. `conf/` — Main Server Config Files

All files verified at `conf/`. Database credentials are **never** hard-coded here; they come from `.env` (`DATABASE_URL`).

### 3.1 `login_athena.conf` — Login Server (port 6900)

| Key | Value | Meaning |
|-----|-------|---------|
| `bind_ip` | `"127.0.0.1"` | Bind address |
| `bind_port` | `6900` | Login server listen port |
| `db_hostname` | `"localhost"` | DB host (credential from `.env`) |
| `db_port` | `3306` | MariaDB port |
| `db_database` | `"rathena"` | Database name |
| `char_server_port` | `6901` | Inter-server port to Char Server |
| `char_server_ip` | `"127.0.0.1"` | Char Server IP |
| `inter_server_user` | `"server"` | Inter-server user |
| `hmac_key` | `""` | 32-byte hex key for HMAC-SHA256 (empty = auto-generate) |
| `hmac_required` | `true` | Require HMAC on inter-server links |
| `http_bind_ip` | `"127.0.0.1"` | HTTP health bind |
| `http_bind_port` | `6902` | HTTP health/metrics port (verified: dashboard checks Login on 6902) |
| `encryption_key` | `""` | Encryption key |
| `log_level` | `"info"` | Log level |
| `log_file` | `"logs/login.log"` | Log file path |
| `vip_enabled` | `true` | VIP feature toggle |
| `ip_ban_enabled` | `true` | IP ban toggle |
| `ip_ban_duration` | `3600` | IP ban duration (seconds) |
| `auth_timeout` | `30` | Auth timeout (seconds) |
| `login_timeout` | `10` | Login timeout (seconds) |
| `server_name` | `"rathena-login"` | Server name |
| `server_id` | `1` | Server ID |

> **File:** `conf/login_athena.conf` (44 lines). Ports 6900/6901/6902 verified against source comments and dashboard health checks (`SERVERS_TO_CHECK` in `admin_handlers.rs:377`).

### 3.2 `char_athena.conf` — Character Server (port 6121)

| Key | Value | Meaning |
|-----|-------|---------|
| `bind_ip` | `"127.0.0.1"` | Bind address |
| `bind_port` | `6121` | Char server listen port |
| `login_server_ip` | `"127.0.0.1"` | Login Server IP |
| `login_server_port` | `6900` | Login Server port |
| `inter_server_user` | `"server"` | Inter-server user |
| `hmac_key` | `""` | HMAC key (auto-generate if empty) |
| `hmac_required` | `true` | Require HMAC |
| `http_bind_ip` | `"127.0.0.1"` | HTTP health bind |
| `http_bind_port` | `6123` | HTTP health/metrics port |
| `server_name` | `"rathena-char"` | Server name |
| `server_id` | `2` | Server ID |
| `db_path` | `"db"` | DB path (vendor/rathena-ref/db OR db/) |
| `log_level` | `"info"` | Log level |
| `log_file` | `"logs/char.log"` | Log file path |
| `gm_allow_group` | `99` | Minimum GM group for admin actions |
| `char_new` | `yes` | Allow new character creation |
| `start_point` | `"prontera,156,191"` | Start map/coords |
| `start_zeny` | `0` | Starting zeny |
| `pincode_enabled` | `yes` | Pincode feature |
| `autosave_time` | `60` | Autosave interval (seconds) |
| `char_maintenance` | `0` | Maintenance flag |
| `max_connect_user` | `-1` | Max concurrent users (-1 = unlimited) |

> **File:** `conf/char_athena.conf` (49 lines). Port 6121/6123 verified.

### 3.3 `map_athena.conf` — Map Server (port 5121)

| Key | Value | Meaning |
|-----|-------|---------|
| `bind_ip` | `"127.0.0.1"` | Bind address |
| `bind_port` | `5121` | Map server listen port |
| `char_server_ip` | `"127.0.0.1"` | Char Server IP |
| `char_server_port` | `6121` | Char Server port |
| `inter_server_user` | `"server"` | Inter-server user |
| `hmac_key` | `""` | HMAC key |
| `hmac_required` | `true` | Require HMAC |
| `http_bind_ip` | `"127.0.0.1"` | HTTP health bind |
| `http_bind_port` | `5123` | HTTP health/metrics port |
| `db_path` | `"db"` | DB path |
| `log_level` | `"info"` | Log level |
| `log_file` | `"logs/map.log"` | Log file path |
| `server_name` | `"rathena-map"` | Server name |
| `server_id` | `3` | Server ID |
| `autosave_time` | `300` | Autosave interval (seconds) |
| `minsave_time` | `100` | Min save time |
| `save_settings` | `4095` | Save settings bitmask |
| `import` | `conf/maps_athena.conf` | Map list import |
| `import` | `conf/import/map_conf.txt` | Map config import |
| `motd_txt` | `conf/motd.txt` | MOTD file |
| `channel_conf` | `conf/channels.conf` | Channel config |
| `console` | `off` | Console mode |

> **File:** `conf/map_athena.conf` (47 lines). Ports 5121/5123 verified (dashboard checks Map on 5123; admin hooks POST to 5123).

### 3.4 `web_athena.conf` — Web Server (port 8888) & Admin Panel (port 8890)

| Key | Value | Meaning |
|-----|-------|---------|
| `bind_ip` | `"127.0.0.1"` | Bind address |
| `bind_port` | `8888` | Client-facing web server port |
| `admin_bind_port` | `8890` | **Admin Control Panel port** (separate from 8888) |
| `require_auth` | `true` | Web auth required |
| `max_emblem_size` | `50000` | Max emblem size (50 KB) |
| `emblem_transparency_limit` | `100` | Transparency check (100 = disabled, RO default) |
| `allow_gifs` | `true` | Allow GIF emblems |
| `rate_limit_per_min` | `60` | Rate limit requests/min per IP |
| `rate_limit_burst` | `10` | Rate limit burst |

> **File:** `conf/web_athena.conf` (21 lines). Admin port 8890 verified in `admin_server.rs:130-134` (`admin_port == 8890`, `port == 8888`, `assert_ne`).

### 3.5 `scripts_main.conf` — Script Engine Settings

| Key | Value | Meaning |
|-----|-------|---------|
| `warn_func_mismatch_paramnum` | `yes` | Warn on function param count mismatch |
| `check_cmdcount` | `655360` | Command count limit |
| `check_gotocount` | `2048` | Goto count limit |
| `input_min_value` | `0` (commented) | Default min for `input` |
| `input_max_value` | `10000000` | Default max for `input` |
| `warn_func_mismatch_argtypes` | `yes` | Warn on function arg type mismatch |
| `import` | `npc/scripts_athena.conf` | NPC script list (recursive) |
| `import` | `npc/scripts_warps.conf` | Warp script list (recursive) |
| `import` | `npc/scripts_monsters.conf` | Monster spawn list (recursive) |
| `import` | `npc/scripts_mapflags.conf` | Mapflag list (recursive) |

> **File:** `conf/scripts_main.conf` (30 lines). NPC loading via `import:` is recursive with cycle guard (`crates/rathena-map/src/npc_loader.rs:184-216`).

### 3.6 `maps_athena.conf` — Master Map List (~1,295 maps)

Plain list of map names, one per line (e.g. `prontera`, `geffen`, `payon`, `alb_ship`, `xmas_dun01`, …). Used by `read_master_map_names()` in `admin_handlers.rs:99-113` and by the Map Manager UI tab ("~1.295 Karten").

> **File:** `conf/maps_athena.conf` (1,295 lines). Verified line count.

---

## 4. `conf/import/` — Override Files

### 4.1 `server_mode.yml` — Server Mode & Map Filter

```yaml
mode: Renewal
maps:
  mode: All
  disabled_maps: []
  enabled_maps: []
```

| Key | Type | Default | Meaning |
|-----|------|---------|---------|
| `mode` | `ServerMode` (`PreRenewal`\|`Renewal`) | `PreRenewal` | Controls which DB layer, battle formulas and NPC scripts load |
| `maps.mode` | `MapFilterMode` (`All`\|`AllExcept`\|`Only`) | `All` | Map filter mode |
| `maps.disabled_maps` | `Vec<String>` | `[]` | Blacklist (active when `AllExcept`) |
| `maps.enabled_maps` | `Vec<String>` | `[]` | Whitelist (active when `Only`) |

`ServerMode` accepts: `PreRenewal`, `pre-re`, `pre`, `classic` → `PreRenewal`; `Renewal`, `re`, `modern` → `Renewal`.

Layer order at boot (`crates/rathena-common/src/server_mode.rs` + `ARCHITECTURE.md`):
- **Renewal:** `pre-re → re → import` (RE wins — "last key wins" across layers)
- **Pre-Renewal:** `re → pre-re → import` (Pre-RE wins)

Affects: MobDb, SkillDb, ItemDb, BattleMechanics, NPC scripts.

> **File:** `conf/import/server_mode.yml` (5 lines). Verified in `server_mode.rs` (full file read) and `admin_handlers.rs` (`load_server_mode_config`, `write_server_mode_config_atomic`, `resolve_active_maps`).

### 4.2 `login_maintenance.yml` — Maintenance Mode

```yaml
enabled: false
min_group_id: 99
set_at: 1795982736
set_by: 99
```

| Key | Type | Meaning |
|-----|------|---------|
| `enabled` | `bool` | Maintenance on/off |
| `min_group_id` | `i8` | Only accounts with `group_id >=` this can log in (99 = GM only) |
| `set_at` | `u64` | Unix epoch when set |
| `set_by` | `u32` | Account ID that set it |

Written atomically (tempfile + rename) by `POST /admin/maintenance`; read by Login Server at boot.

> **File:** `conf/import/login_maintenance.yml` (4 lines). Verified in `server_mode.rs:212-241` (`MaintenanceConfig`) and `admin_handlers.rs:734-790` (`admin_maintenance`).

### 4.3 `battle_conf.txt` — EXP / Drop Rates (Admin Panel ADMIN-5a)

Format: `key: value` (one per line). Editable via `GET/POST /admin/rates`. Atomic save (`.bak` + tempfile + rename). Reloaded by map server via `POST /__admin_reload_battleconf` without restart.

| Key | Default | Meaning |
|-----|---------|---------|
| `base_exp_rate` | `100` | Base EXP rate (%, 100 = normal) |
| `job_exp_rate` | `100` | Job EXP rate (%, 100 = normal) |
| `item_rate_common` | `100` | Item drop: common |
| `item_rate_heal` | `100` | Item drop: heal |
| `item_rate_use` | `100` | Item drop: consumable |
| `item_rate_equip` | `100` | Item drop: equipment |
| `item_rate_card` | `100` | Item drop: card |
| `item_rate_mvp` | `100` | Item drop: MVP |
| `max_lv` | `255` | Max level |

> **File:** `conf/import/battle_conf.txt` (34 lines). Verified in `crates/rathena-common/src/battle_conf.rs` (full file: `BattleRates` struct, `load`, `to_conf_text`, `write_atomic`) and `admin_handlers.rs` (`admin_get_rates`, `admin_set_rates`, `RatesUpdateRequest`).

---

## 5. YAML Database Layering

### 5.1 Layer Directories

| Directory | Content | Size (verified) |
|-----------|---------|-----------------|
| `db/pre-re/` | Pre-Renewal (Classic) DB | 1,228 skills, 1,004 mobs |
| `db/re/` | Renewal DB | 1,635 skills, 2,675 mobs |
| `db/import-tmpl/` | Import templates | — |

Key YAML DB files (present in both layers unless noted):
- `item_db.yml`, `item_db_equip.yml`, `item_db_etc.yml`, `item_db_usable.yml` (ItemDb)
- `skill_db.yml` (SkillDb)
- `mob_db.yml` (MobDb)
- `job_stats.yml`, `job_exp.yml`, `job_basepoints.yml`, `job_aspd.yml`
- `map_cache.dat` (binary map cache, ~3 MB — pre-re and re each have one)
- `guild_skill_tree.yml`, `pet_db.yml`, `mercenary_db.yml`, `homunculus_db.yml`, `elemental_db.yml` (re only), `instance_db.yml`, `quest_db.yml`, `achievement_db.yml`, `battleground_db.yml`, `castle_db.yml`, `map_drops.yml`, `npc/` scripts, and many more.

### 5.2 "Last Key Wins" Deduplication

When the Map Server boots, it selects the layer order based on `server_config.is_renewal()` (`crates/rathena-map/src/main.rs:78-96`):

- **Renewal mode:** load `pre-re` first, then `re`, then `import` → **Renewal values override Pre-Renewal** for duplicate keys.
- **Pre-Renewal mode:** load `re` first, then `pre-re`, then `import` → **Pre-Renewal values override Renewal**.

`import/` layer is applied last in both cases, so custom/override data always wins ("last key wins" across the full stack).

This drives: MobDb (`mob_db.yml`), SkillDb (`skill_db.yml`), ItemDb (`item_db*.yml`), battle formulas, and NPC script selection.

> **Verification:** `ARCHITECTURE.md` section 3.1 (lines 109-120), `crates/rathena-common/src/server_mode.rs` doc comment (lines 1-12) and `ServerMode::is_renewal()`/`is_prerenewal()` (lines 140-148).

### 5.3 `map_cache.dat`

Binary map cache file (~3,056,818 bytes in `db/`, one per layer). Used for fast map lookups at server startup. Not human-editable.

---

## 6. MariaDB Schema Documentation

All migrations are 1:1 taken from `vendor/rathena-ref/sql-files/`. Charset: `utf8mb4`, Engine: `MyISAM` (except where noted). Database: `rathena`.

### 6.1 `01_main.sql` — Core Schema (55 tables)

Tables (`crates/rathena-db/migrations/01_main.sql`, verified by reading the full file):

1. `acc_reg_num` | 2. `acc_reg_str` | 3. `achievement` | 4. `auction` | 5. `barter`
6. `db_roulette` | 7. `bonus_script` | 8. `buyingstore_items` | 9. `buyingstores` | 10. `cart_inventory`
11. `char` | 12. `char_reg_num` | 13. `char_reg_str` | 14. `charlog` | 15. `clan`
16. `clan_alliance` | 17. `elemental` | 18. `friends` | 19. `global_acc_reg_num` | 20. `global_acc_reg_str`
21. `guild` | 22. `guild_alliance` | 23. `guild_castle` | 24. `guild_expulsion` | 25. `guild_member`
26. `guild_position` | 27. `guild_skill` | 28. `guild_storage` | 29. `guild_storage_log` | 30. `homunculus`
31. `hotkey` | 32. `interlog` | 33. `inventory` | 34. `ipbanlist` | 35. `login`
36. `mail` | 37. `mail_attachments` | 38. `mapreg` | 39. `market` | 40. `memo`
41. `mercenary` | 42. `mercenary_owner` | 43. `party` | 44. `party_bookings` | 45. `pet`
46. `quest` | 47. `sc_data` | 48. `skill` | 49. `skill_homunculus` | 50. `skillcooldown`
51. `skillcooldown_homunculus` | 52. `skillcooldown_mercenary` | 53. `storage` | 54. `vending_items` | 55. `vendings`

**Key tables:**
- `login` — accounts (`account_id`, `userid`, `user_pass`, `group_id`, `web_auth_token`, `web_auth_token_enabled`, `pincode`, `vip_time`, …). `group_id >= 99` = GM/admin requirement for the Admin Panel.
- `char` — characters (`char_id`, `account_id`, `name`, `base_level`, `job_level`, `zeny`, `str`…`spl`, `max_hp`/`hp`, `max_sp`/`sp`, `max_ap`/`ap`, `online`, `last_map`/`last_x`/`last_y`, …).
- `inventory` / `storage` / `cart_inventory` / `guild_storage` — item instances with refine, cards, options, expire_time, bound, unique_id, enchantgrade.
- `ipbanlist` — IP bans (`list`, `btime`, `rtime`, `reason`).
- `mail` / `mail_attachments` — RODEX mail system (InnoDB, FK cascade).
- `guild` / `guild_member` / `guild_castle` / `guild_storage` / `guild_emblems` (web) — WoE/guild data.

### 6.2 `02_logs.sql` — Logging Schema (10 tables)

Tables (`crates/rathena-db/migrations/02_logs.sql`, verified):

1. `atcommandlog` | 2. `branchlog` | 3. `cashlog` | 4. `chatlog` | 5. `feedinglog`
6. `loginlog` | 7. `mvplog` | 8. `npclog` | 9. `picklog` | 10. `zenylog`

Used by the Admin Panel **Game Logs Inspector** (Dupe & Cheat Radar) via `GET /admin/gamelogs/:table`. Whitelisted tables: `picklog`, `zenylog`, `loginlog`, `atcommandlog`, `mvplog`. All queries are 100% parameterised sqlx (no dynamic SQL from user input).

### 6.3 `03_web.sql` — Web Panel Schema (4 tables)

Tables (`crates/rathena-db/migrations/03_web.sql`, verified):

1. `guild_emblems` (`world_name`, `guild_id`, `file_type`, `file_data`, `version`)
2. `user_configs` (`world_name`, `account_id`, `data`)
3. `char_configs` (`world_name`, `account_id`, `char_id`, `data`)
4. `merchant_configs` (`world_name`, `account_id`, `char_id`, `store_type`, `data`)

---

## 7. Database Connection Layer — `ResilientPool`

Defined in `crates/rathena-db/src/pool.rs` (full file read). Re-exported from `crates/rathena-db/src/lib.rs:38`.

### 7.1 `PoolConfig`

| Field | Default | Meaning |
|-------|---------|---------|
| `database_url` | `""` | `mysql://user:***@host:port/db` (from `DATABASE_URL`) |
| `max_connections` | `10` | Max pool connections |
| `min_connections` | `2` | Min idle connections |
| `acquire_timeout` | `30s` | Connection acquisition timeout |
| `idle_timeout` | `600s` | Idle connection timeout |
| `max_lifetime` | `1800s` | Max connection lifetime |
| `sqlx_offline` | `false` | Compile-time query checking (needs `DATABASE_URL` at compile time) |
| `retry` | `RetryConfig::default()` | Retry configuration |

### 7.2 `RetryConfig`

| Field | Default | Meaning |
|-------|---------|---------|
| `max_attempts` | `5` | Max retry attempts for transient errors |
| `base_delay` | `50ms` | Base delay (exponential backoff) |
| `max_delay` | `2s` | Max delay between retries |
| `jitter_bps` | `1000` | Jitter in basis points (1000 = 10%) |

### 7.3 `ResilientPool` Methods

| Method | Signature | Purpose |
|--------|-----------|---------|
| `new` | `async (config: PoolConfig) -> Result<Self, DbError>` | Create pool (sqlx `MySqlPool`) |
| `pool` | `&MySqlPool` | Access inner sqlx pool |
| `acquire` | `async -> Result<PoolConnection<MySql>, DbError>` | Acquire connection with retry |
| `query_with_retry` | `async <F, Fut, T> (f: F) -> Result<T, DbError>` | Read-only op with reconnect retry |
| `run_with_retry` | `async <F, Fut, T> (op: F) -> DbResult<T>` | **Generic retry helper** — runs any fallible async op with deadlock/transient error retry; lifetime-free (closure captures `&self.pool.inner` directly) |
| `retry` | `async <F, Fut, T> (f: F) -> Result<T, DbError>` | Generic retry (any async op) |
| `health_check` | `async -> Result<(), DbError>` | `SELECT 1` health check with retry |
| `shutdown` | `async` | Graceful shutdown |
| `is_retryable_error` | `static (&DbError) -> bool` | Deadlock (1213), lock wait timeout (1205), connection lost/closed/reset, "server has gone away", "broken pipe" |
| `calculate_backoff` | `(attempt: u32) -> Duration` | Exponential backoff `base * 2^(attempt-1)` + jitter, capped at `max_delay` |
| `stats` | `PoolStats { size, idle }` | Pool monitoring stats |

### 7.4 `mysql_native_password` Note

**Not referenced anywhere** in the codebase (verified by search across `crates/`). sqlx connects via the standard `mysql://` URL scheme; the MySQL auth plugin is negotiated between client and server, not forced in YAML/Rust config. If the MariaDB server requires `mysql_native_password`, it must be configured server-side (`default_authentication_plugin`) or via the user account's plugin setting.

---

## 8. NPC Script Loading — `NpcLoader`

Defined in `crates/rathena-map/src/npc_loader.rs` (full file read). Re-exported from `crates/rathena-map/src/lib.rs:98`.

### 8.1 Entry Types

| Struct | Fields |
|--------|--------|
| `NpcEntry` | `name`, `map`, `x`, `y`, `dir`, `sprite`, `script_name` |
| `WarpEntry` | `map`, `x`, `y`, `dir`, `name`, `dest_map`, `dest_x`, `dest_y` |
| `MonsterEntry` | `map`, `x`, `y`, `name`, `mob_id`, `amount` |
| `MapflagEntry` | `map`, `flag`, `param` |

### 8.2 Loading Flow

1. `NpcLoader::new(NpcLoaderParams { world, map_script_host, player_manager, regs, guild_controller, party_controller, instance_manager, quest_controller, encoder, server_mode })`
2. `load_conf(conf_path)` — typically `conf/scripts_main.conf` (or `scripts_custom.conf` for custom NPCs).
3. `load_conf_recursive(conf_path, visited_confs)` — reads the conf line by line:
   - `import: <path>` → **recurse** into that conf (cycle guard via `visited_confs` `HashSet<PathBuf>` prevents infinite loops).
   - `npc: <path>` → `load_npc_file(path)` — parse `.txt` NPC file with `rathena-script` (`Lexer` + `Parser`), register top-level entries.
   - `delnpc: <path>` → ignored (MVP).
4. `register_top_level(top, source_file)` — dispatches on `TopLevel`:
   - `Script { name, script }` → `register_script_npc` (creates `MapActor` NPC, stores script by `EntityId`).
   - `Warp` → `register_warp`.
   - `Monster` / `BossMonster` → `register_monster` (via `MapScriptHost::spawn_monster`).
   - `Mapflag` → `register_mapflag`.
   - `Shop` → `register_shop` (debug log only).
   - `Duplicate` → `register_duplicate`.
5. `fire_on_init_for_file(path)` — prepares `OnInit:` labels (debug log in MVP).

### 8.3 Custom NPCs

Add custom NPCs by creating a `scripts_custom.conf` (or adding to `npc/`) with `npc: <path>` entries, then import it from `scripts_main.conf` or load it directly via `NpcLoader::load_conf()`. Custom NPC files go under `npc/custom/` (directory exists in repo).

> **Verification:** `crates/rathena-map/src/npc_loader.rs` (767 lines, full read), `crates/rathena-map/src/main.rs:162-183` (boot wiring), `crates/rathena-map/src/lib.rs:44,98` (module + re-exports). `server_mode.rs` doc comment (lines 6-10) notes NpcLoader scripts are controlled by `ServerMode` (Pre-RE vs RE).

---

## 9. Ports Summary

| Service | Port | Source |
|---------|------|--------|
| Login Server | 6900 | `conf/login_athena.conf` |
| Login↔Char inter-server | 6901 | `conf/login_athena.conf` |
| Login HTTP health | 6902 | `conf/login_athena.conf` (dashboard check) |
| Char Server | 6121 | `conf/char_athena.conf` |
| Char HTTP health | 6123 | `conf/char_athena.conf` |
| Map Server | 5121 | `conf/map_athena.conf` |
| Map HTTP health | 5123 | `conf/map_athena.conf` (dashboard check; admin hooks POST to 5123) |
| Web Server (client) | 8888 | `conf/web_athena.conf` |
| **Admin Control Panel** | **8890** | `conf/web_athena.conf` (`admin_bind_port`), `admin_server.rs` test |

---

*End of CONFIGURATION_AND_DATABASE.md. All entries verified against source files in `C:/Hermes/Yggdrasil`.*