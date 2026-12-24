# Yggdrasil — Admin Panel User Guide & REST API Reference

Yggdrasil rAthena Rust emulator — Admin Control Panel.
**URL:** `http://127.0.0.1:8890` (separate from the client-facing web server on port 8888).
**Documentation language:** English (the embedded UI is German).

Every endpoint, tab, security rule and JSON schema below is verified against `crates/rathena-web/src/admin_server.rs`, `admin_handlers.rs`, `admin_auth.rs`, `admin_session.rs` and `admin_panel.html`. Nothing is guessed.

---

## 1. Authentication & Security

### 1.1 Access Requirement — GM-99

The Admin Panel is restricted to accounts with `group_id >= 99` (GM level). This is enforced on **every** authenticated endpoint via `require_admin()` → `check_admin_auth()`:

1. Session token extracted from `Authorization: Bearer <token>` header or `Cookie: admin_session=<token>` (`Bearer` preferred).
2. Token validated against the in-memory `AdminSessionStore` (constant-time comparison via `subtle::ConstantTimeEq`).
3. `group_id` checked against the MariaDB `login` table. `group_id < 99` → **HTTP 403** ("admin privileges required (group_id >= 99)").
4. Missing/invalid/expired token → **HTTP 401**.

> **Verification:** `admin_auth.rs` (full file), `admin_handlers.rs` (`require_admin` called in every handler; `admin_login` checks `group_id < 99` at line 300).

### 1.2 Session Store — `AdminSessionStore`

- **Token:** CSPRNG `Uuid::new_v4()` (UUID v4 string).
- **TTL:** 8 hours (`SESSION_TTL_SECS = 8 * 60 * 60 = 28800`).
- **Storage:** in-memory `RwLock<HashMap<String, AdminSession>>`.
- **Comparison:** timing-safe (`ct_eq`) over all non-expired sessions in phase 1, then direct lookup in phase 2.
- **Poison recovery:** `RwLock` poison errors are recovered via `into_inner()` — no `unwrap()`/`expect()` in production.
- **Separate from game auth:** The admin session is **not** stored in `login.web_auth_token`; it never collides with game client logins.
- **Cleanup:** `cleanup_expired()` removes sessions past `expires_at`.

> **Verification:** `admin_session.rs` (full file).

### 1.3 Login Rate Limiting — 5 Attempts → 5-Minute Lockout

`POST /admin/login` is IP rate-limited **before any database work**:

| State | Threshold | Consequence |
|-------|-----------|-------------|
| Allowed | < 5 failures | Login attempt proceeds |
| Lockout | ≥ 5 failures | 5-minute lockout (`LOGIN_LOCKOUT_SECS = 300`), HTTP 429 |
| Reset | Successful login | Counter reset to 0 |

Per-IP state (`IpLoginState { fail_count, lockout_until }`) is kept in `LoginRateLimiter` (in-memory, `HashMap<String, IpLoginState>` behind a lock in `AppState`).

> **Verification:** `admin_handlers.rs:119-170` (`LoginRateLimiter`, `LOGIN_MAX_ATTEMPTS = 5`, `LOGIN_LOCKOUT_SECS = 5 * 60`) and `admin_login` (lines 243-323).

### 1.4 Audit Log — `logs/admin_audit.log`

Every **write** action is appended to `logs/admin_audit.log` (file-based, not SQL):

Format: `ISO8601_timestamp | account_id=<id|-> | ip=<ip> | ACTION=<action> | <details>`

Logged actions: `login_ok`, `login_failed`, `login_locked`, `login_rate_limited`, `login_forbidden`, `logout`, `set_mode`, `toggle_map`, `maintenance`, `save`, `set_rates`, `create_account`, `set_account_state`, `create_ipban`, `delete_ipban`, `rescue_player`, `kick_player`, `broadcast`, `rodex_send`, `backup_create`, `reload`, `npcs_reload`, `woe`.

> **Verification:** `admin_handlers.rs:176-192` (`audit_log` function, `AUDIT_LOG_PATH = "logs/admin_audit.log"`) and call sites throughout.

---

## 2. UI Tabs (Embedded HTML UI)

The UI is a single-page application served as `include_str!("admin_panel.html")` at `GET /`. Tabs are toggled via JavaScript (`openTab`).

### 2.1 Dashboard (`GET /admin/dashboard`)
Live status of 4 servers + counts + pending-reload flag.

| Field | Source |
|-------|--------|
| `mode` | `server_mode.yml` (`PreRenewal` / `Renewal`) |
| `map_count` | Non-comment lines in `db/map_index.txt` (~1,295) |
| `mob_count` | YAML entries in `db/<pre-re|re>/mob_db.yml` |
| `skill_count` | YAML entries in `db/<pre-re|re>/skill_db.yml` |
| `npc_count` | File count in `npc/` directory |
| `servers[]` | Health checks on Login 6902, Char 6123, Web 8888, Map 5123 (`GET /healthz`, 2s timeout) |
| `pending_reload` | Atomic flag set after mode/map/save/reload changes |

Server health: TCP `GET /healthz` → expect HTTP 200. Implemented with raw `tokio::net::TcpStream` (no reqwest dependency).

### 2.2 Server Mode Switch (`GET/POST /admin/mode`)
Toggle `PreRenewal` ↔ `Renewal`. Writes `conf/import/server_mode.yml` atomically (tempfile + rename + `.bak` backup), sets `pending_reload = true`. Affects MobDb/SkillDb/ItemDb layer, battle formulas and NPC scripts.

Mode values accepted: `PreRenewal`, `Renewal`.

### 2.3 Map Manager — Blacklist/Whitelist (`GET/POST /admin/maps`, `POST /admin/maps/:name/toggle`)
Master map list from `db/map_index.txt` (~1,295 maps). Three filter modes:

| Mode | Behaviour |
|------|-----------|
| `All` | Every map from the master list is active |
| `AllExcept` (blacklist) | All maps **except** `disabled_maps`. Deleting one map never empties the rest |
| `Only` (whitelist) | **Only** `enabled_maps` (intersected with master list) |

Toggle endpoint validates the map name against `db/map_index.txt` (400 if unknown) and sanitises against path traversal (`alphanumeric + underscore only`, max 64 chars, no `..`/`/`/`\`).

Writes `server_mode.yml` atomically; sets `pending_reload = true`.

### 2.4 Battle Rates Editor (`GET/POST /admin/rates`)
Reads/writes `conf/import/battle_conf.txt` (EXP/Drop rates).

| Field | Default | Range (UI) |
|-------|---------|------------|
| Base EXP Rate | 100 | 0–10000 |
| Job EXP Rate | 100 | 0–10000 |
| Item Rate: Common | 100 | 0–10000 |
| Item Rate: Heal | 100 | 0–10000 |
| Item Rate: Use | 100 | 0–10000 |
| Item Rate: Equip | 100 | 0–10000 |
| Item Rate: Card | 100 | 0–10000 |
| Item Rate: MVP | 100 | 0–10000 |
| Max Level | 255 | 1–255 |

Partial update: unset fields remain unchanged. Atomic save (`.bak` + tempfile + rename). Map server reloaded via `POST 127.0.0.1:5123/__admin_reload_battleconf` (best-effort, no restart). Audit-logged.

### 2.5 Accounts & IP Bans (`GET/POST /admin/accounts`, `POST /admin/accounts/:id/state`, `GET/POST/DELETE /admin/ipbans`)

**Accounts:** search `login` table by `userid` LIKE (pagination, limit ≤ 500). Create account (userid 1–24 chars, password 1–32 chars, email, sex M/F, group_id 0–99 in UI; DB column is `TINYINT signed` despite migration showing `INT UNSIGNED`). Set account state (ban/unban via `state` + `unban_time`, password reset, `group_id` change).

**IP Bans:** list active bans from `ipbanlist` (`rtime > NOW()`). Create ban: IPv4 parsed, `/24` subnet pattern inserted (`NOW() + INTERVAL ? MINUTE`), duration default 60 min. Delete: removes exact IP plus `/24`, `/16`, `/8` patterns. All audit-logged.

### 2.6 Player Support & RODEX (`GET /admin/players`, `POST /admin/players/:char_id/rescue`, `POST /admin/players/:char_id/kick`, `POST /admin/rodex/send`)

**Player list:** search `char` table by name (pagination). Each entry shows char_id, account_id, name, base/job level, zeny, cashpoints (`#CASHPOINTS` from `acc_reg_num`), last map/coords, online flag, inventory count, storage count.

**Rescue:** sets position to `prontera,156,191` and notifies map server kick (`POST 127.0.0.1:5123/__admin_kick`).

**Kick:** notifies map server kick (best-effort).

**RODEX:** sends mail via `mail` + `mail_attachments` tables atomically. Sender "Admin", dest name 1–24 chars, title 1–80 chars, message ≤ 4000 chars, optional zeny + item_id/amount attachment. Works online and offline.

### 2.7 Broadcast & Live Logs (`POST /admin/broadcast`, `GET /admin/logs/:name`)

**Broadcast:** sends ingame `ZC_BROADCAST` via `POST 127.0.0.1:5123/__admin_broadcast`. Message 1–255 chars.

**Live Log Viewer:** whitelisted logs only: `map.log`, `login.log`, `char.log`, `web.log`, `admin_audit.log`. Path traversal blocked (`/`, `\`, `..` → 400). Returns last N lines (default 200, max 1000).

### 2.8 Game Logs — Dupe & Cheat Radar (`GET /admin/gamelogs/:table`)
`GET /admin/economy/top-zeny`

Whitelisted log tables (from `02_logs.sql` schema):

| Table | char_id filter | nameid filter | Order column |
|-------|---------------|---------------|--------------|
| `picklog` | ✓ | ✓ | `id` |
| `zenylog` | ✓ | ✗ | `id` |
| `loginlog` | ✗ | ✗ | `time` |
| `atcommandlog` | ✓ | ✗ | `atcommand_id` |
| `mvplog` | ✓ (kill_char_id) | ✗ | `mvp_id` |

All filters parameterised sqlx (`? IS NULL OR col = ?` pattern, exactly 5 bindings). Limit ≤ 1000. Top-Zeny: `SELECT name, zeny FROM char ORDER BY zeny DESC LIMIT 10`.

### 2.9 Item / Mob / Skill / Guild / WoE / NPC Browser

| Tab | Endpoint | Source |
|-----|----------|--------|
| Items | `GET /admin/items` | `db/<layer>/item_db*.yml` (ID, AegisName, Name, Type, Slots, Weight, Buy, Sell) |
| Skills | `GET /admin/skills` | `db/<layer>/skill_db.yml` (ID, Name, Description, MaxLevel, SP cost) |
| Mobs | `GET /admin/mobs` | `db/<layer>/mob_db.yml` (ID, Name, Level, HP, EXP) |
| Guilds | `GET /admin/guilds` | MariaDB `guild` + `guild_member` count + `guild_castle` owner |
| WoE | `POST /admin/woe` | `POST 127.0.0.1:5123/__admin_woe` (start/stop) |
| NPCs | `GET /admin/npcs` | `conf/scripts_*.conf` (`npc:` / `import:` entries); reload via `POST /admin/npcs/reload` → `127.0.0.1:5123/__admin_reload_scripts` |

Layer (`pre-re` / `re`) follows `server_mode.yml`.

### 2.10 1-Click MariaDB Backup (`POST /admin/backup`, `GET /admin/backups`)

**Create:** finds `mariadb-dump.exe`/`mysqldump.exe` in common MariaDB 13.0 install paths, parses `DATABASE_URL` (`mysql://user:pass@host:port/db`), runs dump with `MYSQL_PWD` env var (no shell-injection), output to `backups/rathena_YYYYMMDD_HHMMSS.sql`. Audit-logged with file name and size.

**List:** lists `*.sql` files in `backups/` sorted by modified time (newest first), with size and timestamp.

---

## 3. Complete REST API Reference

Base URL: `http://127.0.0.1:8890`. All endpoints require authentication (`group_id >= 99`) unless noted. All write actions are audit-logged to `logs/admin_audit.log`.

Content-Type: `application/json` for request/response bodies. `GET /` returns `text/html` (embedded UI).

| # | Method | Path | Auth | Description | Request JSON | Response JSON |
|---|--------|------|------|-------------|--------------|---------------|
| 1 | GET | `/` | No | Embedded HTML UI | — | `text/html` |
| 2 | POST | `/admin/login` | No (rate-limited) | Create admin session (IP rate limit: 5 failures → 5 min lockout; `group_id >= 99` required) | `{ "userid": "string", "password": "string" }` | `{ "token": "uuid", "account_id": 123 }` |
| 3 | POST | `/admin/logout` | Yes | Remove admin session | — | `200 OK` |
| 4 | GET | `/admin/dashboard` | Yes | Live server status, counts, pending reload | — | `{ "mode": "Renewal", "map_count": 1295, "mob_count": N, "skill_count": N, "npc_count": N, "servers": [{ "name": "Login", "host": "127.0.0.1", "port": 6902, "online": true }, …], "pending_reload": false }` |
| 5 | GET | `/admin/mode` | Yes | Get current server mode | — | `{ "mode": "PreRenewal" }` |
| 6 | POST | `/admin/mode` | Yes | Set server mode (atomic write + `.bak`) | `{ "mode": "PreRenewal" \| "Renewal" }` | `{ "status": "ok", "mode": "Renewal" }` |
| 7 | GET | `/admin/maps` | Yes | List all maps with enabled flag | — | `{ "maps": [{ "name": "prontera", "enabled": true }, …] }` |
| 8 | POST | `/admin/maps/:name/toggle` | Yes | Enable/disable a single map (blacklist/whitelist) | `{ "enabled": true }` | `{ "status": "ok", "map": "prontera", "enabled": true }` |
| 9 | GET | `/admin/mobs` | Yes | Searchable mob table from MobDb layer | — | `{ "mobs": [{ "id": 1002, "name": "Poring", "level": 1, "hp": 350, "exp": 25 }], … }` |
| 10 | POST | `/admin/maintenance` | Yes | Maintenance mode on/off (writes `login_maintenance.yml`, notifies login:6902) | `{ "enabled": true }` | `{ "status": "ok", "enabled": true }` |
| 11 | POST | `/admin/save` | Yes | Atomically write `server_mode.yml` (tempfile + rename) | — | `{ "status": "saved", "path": "../../conf/import/server_mode.yml" }` |
| 12 | POST | `/admin/reload` | Yes | Save config + notify map server reload (`127.0.0.1:5123/__admin_reload`) | — | `{ "status": "reloaded", "message": "…" }` or `{ "status": "saved", "message": "… restart manually" }` |
| 13 | GET | `/admin/rates` | Yes | Read EXP/Drop rates from `battle_conf.txt` | — | `{ "status": "ok", "rates": { "base_exp_rate": 100, "job_exp_rate": 100, "item_rate_common": 100, "item_rate_heal": 100, "item_rate_use": 100, "item_rate_equip": 100, "item_rate_card": 100, "item_rate_mvp": 100, "max_lv": 255 } }` |
| 14 | POST | `/admin/rates` | Yes | Partial update of rates (atomic write + `.bak`, notify map server `/__admin_reload_battleconf`) | `{ "base_exp_rate?": 200, "job_exp_rate?": 150, "item_rate_common?": 100, "item_rate_heal?": 100, "item_rate_use?": 100, "item_rate_equip?": 100, "item_rate_card?": 100, "item_rate_mvp?": 100, "max_lv?": 255 }` | `{ "status": "saved", "path": "conf/import/battle_conf.txt", "rates": { … } }` |
| 15 | GET | `/admin/gamelogs/:table` | Yes | Rows from a whitelisted log table (picklog, zenylog, loginlog, atcommandlog, mvplog) | Query: `?char_id=&nameid=&limit=100` | `{ "table": "picklog", "count": N, "entries": [ { …row as JSON… } ] }` |
| 16 | GET | `/admin/economy/top-zeny` | Yes | Top-10 characters by zeny | — | `{ "top_zeny": [{ "name": "…", "zeny": 12345 }, …] }` |
| 17 | POST | `/admin/maintenance` | Yes | *(see #10)* | — | — |
| 18 | GET | `/admin/accounts` | Yes | Search accounts (userid LIKE, pagination limit ≤ 500) | Query: `?search=&limit=&offset=` | `{ "accounts": [{ "account_id": 1, "userid": "…", "group_id": 0, "state": 0, "email": "…", "last_ip": "…", "logincount": 0 }], "count": N }` |
| 19 | POST | `/admin/accounts` | Yes | Create account in `login` table | `{ "userid": "…", "password": "…", "email": "…", "sex?": "M\|F", "group_id?": 0 }` | `{ "status": "ok", "account_id": 123, "userid": "…" }` |
| 20 | POST | `/admin/accounts/:id/state` | Yes | Ban/unban, password reset, change group_id | `{ "state?": 0, "unban_time?": 0, "password?": "…", "group_id?": 0 }` | `{ "status": "ok", "account_id": 123 }` |
| 21 | GET | `/admin/ipbans` | Yes | Active IP bans from `ipbanlist` | — | `{ "ipbans": [{ "list": "192.168.1.*", "btime": "…", "rtime": "…", "reason": "Admin ban" }] }` |
| 22 | POST | `/admin/ipbans` | Yes | Ban IP (/24 subnet pattern) | `{ "ip": "192.168.1.100", "duration_minutes?": 60, "reason?": "Admin ban" }` | `{ "status": "ok", "ip": "192.168.1.100", "subnet": "192.168.1.*", "duration_minutes": 60 }` |
| 23 | DELETE | `/admin/ipbans/:ip` | Yes | Remove IP ban (exact + /24 + /16 + /8 patterns) | — | `{ "status": "ok", "ip": "192.168.1.100", "deleted": 1 }` |
| 24 | GET | `/admin/players` | Yes | Player list with stats, zeny, cashpoints, inventory/storage counts | Query: `?search=&limit=&offset=` | `{ "players": [{ "char_id": 1, "account_id": 1, "name": "…", "base_level": 99, "job_level": 50, "zeny": 1000000, "cashpoints": 0, "last_map": "prontera", "last_x": 156, "last_y": 191, "online": true, "inventory_count": 20, "storage_count": 0 }], "count": N }` |
| 25 | POST | `/admin/players/:char_id/rescue` | Yes | Set position to prontera,156,191 + notify map kick | — | `{ "status": "ok", "char_id": 1, "map": "prontera", "x": 156, "y": 191, "kick_notified": true }` |
| 26 | POST | `/admin/players/:char_id/kick` | Yes | Notify map server to kick character | — | `{ "status": "ok", "char_id": 1, "kick_notified": true }` |
| 27 | POST | `/admin/broadcast` | Yes | Ingame broadcast via map server hook | `{ "message": "Hello players" }` | `{ "status": "ok", "message": "Hello players", "notified": true }` |
| 28 | POST | `/admin/rodex/send` | Yes | Send RODEX mail (mail + mail_attachments, atomic) | `{ "dest_name": "…", "title": "…", "message": "…", "zeny?": 0, "item_id?": 123, "amount?": 1 }` | `{ "status": "ok", "mail_id": 456 }` |
| 29 | GET | `/admin/logs/:name` | Yes | Live log viewer (whitelist: map.log, login.log, char.log, web.log, admin_audit.log) | Query: `?lines=200` | `{ "log": "admin_audit.log", "lines": 50, "content": "…" }` |
| 30 | GET | `/admin/items` | Yes | ItemDb browser from active layer | Query: `?search=&limit=&offset=` | `{ "items": [{ "id": 1, "aegis_name": "…", "name": "…", "type": "…", "slots": 0, "weight": 0, "buy": 0, "sell": 0 }], "count": N, "total": N }` |
| 31 | GET | `/admin/skills` | Yes | SkillDb browser from active layer | Query: `?search=&limit=&offset=` | `{ "skills": [{ "id": 1, "name": "…", "description": "…", "max_level": 10, "sp_cost": "5" }], "count": N, "total": N }` |
| 32 | GET | `/admin/guilds` | Yes | Guild list from MariaDB (member count, castle owner, emblem URL) | — | `{ "guilds": [{ "guild_id": 1, "name": "…", "master": "…", "guild_level": 5, "member_count": 12, "castle_owner": false, "emblem_url": "/emblem/download?guild_id=1" }], "count": N }` |
| 33 | POST | `/admin/woe` | Yes | Start/stop WoE via map server hook (`127.0.0.1:5123/__admin_woe`) | `{ "action": "start" \| "stop" }` | `{ "status": "ok", "action": "start", "notified": true }` |
| 34 | GET | `/admin/npcs` | Yes | List NPC files from `conf/scripts_*.conf` | — | `{ "npcs": [{ "path": "npc/cities/prontera.txt", "referenced_from": "scripts_athena.conf" }], "count": N }` |
| 35 | POST | `/admin/npcs/reload` | Yes | Reload NPC scripts via map server hook (`127.0.0.1:5123/__admin_reload_scripts`) | — | `{ "status": "ok", "notified": true }` |
| 36 | POST | `/admin/backup` | Yes | 1-click MariaDB backup (`mariadb-dump.exe`, `MYSQL_PWD` env, `backups/rathena_YYYYMMDD_HHMMSS.sql`) | — | `{ "status": "ok", "file": "rathena_20261130_120000.sql", "size": 123456 }` |
| 37 | GET | `/admin/backups` | Yes | List backup files sorted by modified (newest first) | — | `{ "backups": [{ "file_name": "…", "size": 123456, "modified": 1795982736 }], "count": N }` |

### 3.1 Error Responses

All errors return JSON with status code:

```json
{ "error": "invalid userid or password" }
```

Common codes:
- `401` — missing/invalid/expired session token
- `403` — `group_id < 99` (admin privileges required)
- `404` — account not found / log not found
- `429` — login rate-limited / locked out
- `500` — database error / config write error / mariadb-dump not found

### 3.2 Security Notes

- Tokens are compared in constant time (`subtle::ConstantTimeEq`).
- Session TTL is 8 hours; expired sessions are skipped during validation.
- IP rate limiter is per-IP and resets after lockout expiry or successful login.
- Map names are sanitised (alphanumeric + underscore, ≤ 64 chars, no traversal) and validated against `db/map_index.txt`.
- Log names are whitelisted; path traversal characters are rejected.
- All SQL queries use parameterised sqlx — no dynamic SQL from user input (gamelogs table/column names come from a fixed Rust constant, never from request parameters).
- Backup password is passed via `MYSQL_PWD` environment variable to `mariadb-dump.exe` (no command-line password exposure).
- Admin session is fully separate from `login.web_auth_token` (game client auth).

---

## 4. Ports & Endpoints Overview

| Component | Port | Source |
|-----------|------|--------|
| Admin Control Panel (HTTP) | `8890` | `conf/web_athena.conf` (`admin_bind_port`), `admin_server.rs` test (`admin_port == 8890`) |
| Client Web Server | `8888` | `conf/web_athena.conf` (`bind_port`) |
| Login Server | `6900` | `conf/login_athena.conf` |
| Login↔Char inter-server | `6901` | `conf/login_athena.conf` |
| Login HTTP health | `6902` | `conf/login_athena.conf` |
| Char Server | `6121` | `conf/char_athena.conf` |
| Char HTTP health | `6123` | `conf/char_athena.conf` |
| Map Server | `5121` | `conf/map_athena.conf` |
| Map HTTP health / admin hooks | `5123` | `conf/map_athena.conf` |

Admin Panel hooks to map server (best-effort, 5s timeout):
- `POST 127.0.0.1:5123/__admin_reload` — config reload
- `POST 127.0.0.1:5123/__admin_reload_battleconf` — battle_conf reload
- `POST 127.0.0.1:5123/__admin_reload_scripts` — NPC script reload
- `POST 127.0.0.1:5123/__admin_woe` — WoE start/stop
- `POST 127.0.0.1:5123/__admin_broadcast` — ingame broadcast
- `POST 127.0.0.1:5123/__admin_kick` — kick character
- `POST 127.0.0.1:6902/__admin/maintenance` — maintenance toggle (login server)

---

*End of ADMIN_PANEL_USER_GUIDE.md. All endpoints, tabs and security rules verified against `crates/rathena-web/src/` source files in `C:/Hermes/Yggdrasil`.*