---
name: yggdrasil-admin-panel-and-ops
description: "Admin Panel + Ops: ports 8888 vs 8890, AdminSessionStore, Map-Blacklist, battle_conf Hot-Reload, MariaDB --defaults-file/aria_chk"
version: "1.0.0"
author: Hermes Agent
license: MIT
trigger: "Admin Panel (GM-99, port 8890), Web Service (port 8888), server operations, or MariaDB service management on Windows"
metadata:
  hermes:
    tags: [admin-panel, ops, web, 8888, 8890, session-store, mariadb, hot-reload]
    related_skills: [mariadb-windows-service, rust-enterprise-zero-cheat-gates]
platforms:
  - windows
always_on_rules:
  - "Admin Panel is port 8890 (localhost only, GM-99); Web Service is port 8888 (client-facing) — never confuse"
  - "AdminSessionStore for GM-99 sessions — constant-time token comparison (subtle crate)"
  - "battle_conf Hot-Reload via Supervisor — config changes applied without restart"
  - "Map-Blacklist for resolve_active_maps() — blacklist/allowlist logic verified by unit tests"
  - "MariaDB via official Windows service only — Start-Service MariaDB, never manual mysqld.exe without --defaults-file"
  - "MariaDB --defaults-file from Win32_Service.PathName; aria_chk -r for Aria table repair"
---
# Yggdrasil Admin Panel & Operations

**Trigger:** Admin Panel (GM-99, port 8890), Web Service (port 8888), server operations, or MariaDB service management on Windows. Use when modifying admin endpoints, session management, hot-reload, or DB operations.

## Core Principle

Yggdrasil runs 4 TCP servers + 1 web service. The Admin Panel (GM-99) is strictly localhost-only on port 8890. The Web Service (client-facing) is on port 8888. All operations follow SOUL.md zero-cheat rules.

## Port Reference

| Port | Service | Direction | Source |
|------|---------|-----------|--------|
| 6900 | Login client bind | C2S | `rathena-login/src/main.rs:93` |
| 6901 | Login inter-server | Inter | `rathena-login/src/main.rs:94` |
| 6902 | Login HTTP health | HTTP | `rathena-login/src/main.rs:101` |
| 6121 | Char client bind | C2S | `rathena-char/src/main.rs:65` |
| 6122 | Char inter-server | Inter | `rathena-char/src/main.rs:66` |
| 6123 | Char HTTP health | HTTP | `rathena-char/src/main.rs:73` |
| 5121 | Map client bind | C2S | `rathena-map/src/main.rs:248` |
| 5123 | Map HTTP health + admin hooks | HTTP | `rathena-map/src/main.rs:252` |
| **8888** | Web client-facing | HTTP | `rathena-web/src/main.rs:42,98` |
| **8890** | Admin Panel GM-99 (localhost only) | HTTP | `rathena-web/src/main.rs:36-39` |
| 3306 | MariaDB | DB | `conf/login_athena.conf:10` |

## Admin Panel (GM-99, Port 8890)

- **localhost only** — not exposed to external clients
- **GM-99 control panel** — GET / returns UI
- **AdminSessionStore** — session management with constant-time token comparison
- Uses `subtle` crate (v2.6) for constant-time comparison to prevent timing attacks

## Web Service (Port 8888)

- Client-facing HTTP/Web endpoints
- Health: `/healthz`, Ready: `/readyz`
- Multipart support for file uploads
- WebSocket via `tokio-tungstenite`

## battle_conf Hot-Reload + Supervisor

- Configuration changes applied via Supervisor without server restart
- `battle_conf` module loads from YAML config files
- Unit tests verify defaults, parse, and roundtrip (`test_to_conf_text_roundtrip`)
- `import_overrides_main_config` — import directives override main config values

## Map-Blacklist

`resolve_active_maps()` supports:
- `resolve_active_maps_all` — all maps active
- `resolve_active_maps_blacklist_disabled` / `_empty` — blacklist disabled means all
- `resolve_active_maps_enabled_allowlist` — only allowlisted maps
- `resolve_active_maps_blacklist_keeps_all_other_maps` — blacklist doesn't remove non-blacklisted
- `validate_map_names_accepts_known_maps` / `_rejects_unknown_maps` — map name validation

## MariaDB Windows Service Management

**Always use the official Windows service:**

```powershell
# Check status
Get-Service MariaDB | Select-Object Name, Status, StartType

# Start
Start-Service MariaDB
Start-Sleep -Seconds 4
Get-Service MariaDB | Select-Object Name, Status, StartType

# Verify
Test-NetConnection 127.0.0.1 -Port 3306 | Select-Object TcpTestSucceeded
```

**Never start `mysqld.exe` manually** — always use `Start-Service MariaDB`, which reads `--defaults-file` from `Win32_Service`. Manual starts cause Aria-Plugin errors.

**If Start-Service fails** with `OpenError` (needs Administrator), stop and report — do not workaround with manual `mysqld.exe`.

**Aria table repair** (only if `.err` log shows Aria recovery failure):

```bash
find "<datadir>" -name "*.MAI" -exec "<mariadb_bin>/aria_chk.exe" -r {} \;
```

Never delete `aria_log` or `.MAI` files.

**`--defaults-file` extraction** (only with explicit user authorization):

```powershell
(Get-CimInstance Win32_Service | Where-Object Name -match 'maria').PathName
```

Start with `--defaults-file` only (no service name argument — that causes "Too many arguments").

## References

- `crates/rathena-web/src/main.rs` — port bindings (8888, 8890)
- `crates/rathena-web/src/admin_handlers.rs` — GM-99 handlers
- `crates/rathena-web/src/admin_session.rs` — AdminSessionStore
- `crates/rathena-common/src/battle_conf.rs` — battle config + Hot-Reload
- `crates/rathena-common/src/server_mode.rs` — Map-Blacklist logic
- `scripts/check_gates.ps1` — GATE 0 (MariaDB port 3306)
- `docs/OPERATIONS_AND_RUNBOOK.md` — operations runbook
- `docs/ADMIN_PANEL_USER_GUIDE.md` — Admin Panel user guide