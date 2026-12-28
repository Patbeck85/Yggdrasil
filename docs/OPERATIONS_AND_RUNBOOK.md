# Yggdrasil — Operations & Runbook

Enterprise operations manual for the **Yggdrasil rAthena Ragnarok Online emulator** (Rust, edition 2021, workspace with 11 crates).

> **Source-of-truth rule:** Every port, endpoint, flag, script behavior and metric below is verified against the source code under `crates/` and `scripts/`. Nothing is guessed or invented.

---

## 1. System overview at a glance

Yggdrasil runs four independent TCP game servers plus an administrative web panel, all persisting to a shared MariaDB via `sqlx`.

| Component | Crate | TCP bind | HTTP health | Role |
|---|---|---|---|---|
| Login Server | `rathena-login` | 127.0.0.1:6900 (client), 127.0.0.1:6901 (inter-server) | 127.0.0.1:6902 | Account auth, char-server handoff |
| Character Server | `rathena-char` | 127.0.0.1:6121 (client), 127.0.0.1:6122 (inter-server) | 127.0.0.1:6123 | Character selection, login↔char inter-server |
| Map Server | `rathena-map` | 127.0.0.1:5121 (client) | 127.0.0.1:5123 | World simulation, NPC, combat, char↔map inter-server |
| Web Service | `rathena-web` | 0.0.0.0:8888 (client-facing) | 0.0.0.0:8888 | Emblem, UserConfig, CharConfig, MerchantStore, PartyBooking |
| Admin Panel | `rathena-web` | 127.0.0.1:8890 (localhost only) | 127.0.0.1:8890 | GM-99 control panel |
| MariaDB | — | 127.0.0.1:3306 | — | Persistence (`DATABASE_URL` from `.env`) |

Inter-server links: Char → Login on **6900**; Map → Char inter-server on **6122**; Login inter-server listener on **6901**.

Source: `crates/rathena-login/src/main.rs:93-101`, `crates/rathena-char/src/main.rs:65-73`, `crates/rathena-map/src/main.rs:248-257`, `crates/rathena-web/src/main.rs:36-98`.

---

## 2. Release build (Windows)

All server binaries are produced in one workspace release build:

```powershell
cargo build --release --workspace
```

This emits, in `target/release/`:

* `rathena-login.exe`
* `rathena-char.exe`
* `rathena-map.exe`
* `rathena-web.exe`

Prerequisites:

1. MariaDB running on `127.0.0.1:3306` with the `rathena` database.
2. `.env` in the project root (secret — not checked in) containing at least `DATABASE_URL=mysql://<user>:<pass>@127.0.0.1:3306/rathena`.
3. The Rust toolchain (`cargo`, `rustc`).

---

## 3. Starting all servers — `scripts/start_servers.ps1`

**File:** `scripts/start_servers.ps1`  
**Invocation:** `.\scripts\start_servers.ps1` (or with `-NoWait` to exit after launching)

What the script does, verified from source:

1. Loads `.env` from the project root into the process environment (`DATABASE_URL`, etc.).
2. Verifies MariaDB is reachable on TCP `127.0.0.1:3306`; aborts with `exit 1` if not.
3. Ensures the `logs/` directory exists.
4. Checks that all four release binaries exist in `target/release/`; aborts if any is missing.
5. Starts each server with `Start-Process`, redirecting stdout to `logs/<name>.log`:
   * Login → `logs/login.log`
   * Char → `logs/char.log`
   * Web → `logs/web.log`
   * Map → `logs/map.log`
6. Waits 15 s, then polls **`/healthz`** and **`/readyz`** on each HTTP health port (up to 60 attempts, 1 s interval). Each server is considered healthy only when both return JSON with `status == "ok"` / `status == "ready"`.
7. If any server is unhealthy after 60 s, all processes are stopped and the script exits with `exit 1`.
8. Starts a background **Map-Server Reload Supervisor** job (`Start-Job`) which watches for `rathena-map.exe` termination. If the map process exits and the stop flag `logs/.stopping` does **not** exist, the supervisor restarts `rathena-map.exe` after 2 s. This enables zero-downtime config reload via `POST /__admin_reload` on the map server (port 5123).
9. Unless `-NoWait` is given, the script blocks until `STRG+C`, then stops the supervisor job and all four server processes.

Expected healthy output:

```
Login:  http://127.0.0.1:6902  (Health: /healthz, Ready: /readyz)
Char:   http://127.0.0.1:6123  (Health: /healthz, Ready: /readyz)
Web:    http://127.0.0.1:8888  (Health: /healthz, Ready: /readyz)
Map:    http://127.0.0.1:5123  (Health: /healthz, Ready: /readyz)
Admin:  http://127.0.0.1:8890  (GM-99 Control Panel, GET / -> UI)
```

Source: `scripts/start_servers.ps1` lines 17–217.

---

## 4. Stopping all servers — `scripts/stop_servers.ps1`

**File:** `scripts/stop_servers.ps1`

1. Creates the stop flag `logs/.stopping` so the Map-Server Reload Supervisor does **not** restart `rathena-map.exe`.
2. Sends `CloseMainWindow()` to all `rathena-login`, `rathena-char`, `rathena-web`, `rathena-map` processes, waits 5 s, force-kills if still alive.
3. Scans ports `6900, 6901, 6902, 6121, 6123, 8888, 5121, 5123` and warns if any is still bound.
4. Removes `logs/.stopping` so the supervisor works again on the next start.

Source: `scripts/stop_servers.ps1` lines 1–66.

---

## 5. Observability

### 5.1 Health / readiness endpoints

Every game server exposes an Axum HTTP listener with two endpoints:

| Endpoint | Method | Response | Meaning |
|---|---|---|---|
| `/healthz` | GET | `{"status":"ok","version":"<CARGO_PKG_VERSION>"}` | Process is alive |
| `/readyz` | GET | `{"status":"ready"}` | Process is ready to serve traffic |

Per server:

| Port | Server | `/healthz` | `/readyz` | Additional routes |
|---|---|---|---|---|
| 6902 | Login | ✓ | ✓ | `/metrics`, `POST /__admin/maintenance` (maintenance hook) |
| 6123 | Char | ✓ | ✓ | `/metrics` |
| 8888 | Web | ✓ | ✓ | `/metrics`, `/embulum/*`, `/userconfig/*`, `/charconfig/*`, `/MerchantStore/*`, `/partybooking/*` |
| 5123 | Map | ✓ | ✓ | `/metrics`, `POST /__admin_reload`, `POST /__admin_reload_battleconf`, `POST /__admin_broadcast`, `POST /__admin_kick` |

Source: `crates/rathena-login/src/main.rs:26-35,102-106`, `crates/rathena-char/src/main.rs:41-76`, `crates/rathena-map/src/main.rs:298-307,254-262`, `crates/rathena-web/src/server.rs:376-420`.

### 5.2 Metrics (Prometheus-compatible text / JSON)

| Port | Endpoint | Format | Metric names (verified from code) |
|---|---|---|---|
| 5123 | `/metrics` | Prometheus text | `map_server_up` (gauge), `tick_duration_ms` (histogram), `active_players` (gauge), `db_query_latency_seconds` (histogram), `save_worker_queue_depth` (gauge), `save_worker_batch_duration_seconds` (histogram), `save_worker_oldest_dirty_age_seconds` (gauge), `resilient_pool_deadlock_retries_total` (counter), `resilient_pool_circuit_breaker_state` (gauge) |
| 8888 | `/metrics` | JSON | `{"status":"ok","endpoints":13}` — exposes the count of web endpoints |
| 6902 | `/metrics` | Prometheus text | Same metric family as Map server (via shared `rathena-common::observability`) |
| 6123 | `/metrics` | Prometheus text | Same metric family as Map server (via shared `rathena-common::observability`) |

The `rathena-common::observability` crate defines a `MetricsExporter` trait with a `NoopMetricsExporter` placeholder (JSON logs, level INFO by default) pending the real exporter in WP-6.1.

Source: `crates/rathena-map/src/main.rs:309-314`, `crates/rathena-web/src/server.rs:415-420`, `crates/rathena-common/src/observability/mod.rs:64-79`.

### 5.3 Log Retention (picklog, zenylog, atcommandlog)

The `LogRetentionTask` (PERF-3) runs every 24h and deletes log entries older than `log_retention_days` (Default: 30, configurable in `conf/map_athena.conf`) from `picklog`, `zenylog` and `atcommandlog`. Deletions are executed in batched `DELETE ... LIMIT 1000` statements with deadlock retry (MariaDB 1213/1205) via `ResilientPool::query_with_retry`, so the DB pool is not blocked by long-running cleanup transactions. The task shuts down gracefully on `CancellationToken` and participates in the `FlushState` phase alongside `SaveWorker` and `LogBatcher`.

Source: `crates/rathena-db/src/log_retention.rs`, `crates/rathena-map/src/main.rs:678-690`, `conf/map_athena.conf`.

### 5.4 Logging

All servers use `tracing` with a JSON subscriber (`init_tracing`, `Level::INFO`, `json: true`, `with_ansi(false)`). Logs are written to `logs/<server>.log` via `start_servers.ps1` stdout redirection. Graceful shutdown is driven by `tokio-util::sync::CancellationToken` on `Ctrl+C`.

Source: `crates/rathena-common/src/observability/mod.rs:40-62`.

---

## 6. Backup & Disaster Recovery

### 6.1 One-click backup (`backups/*.sql` via `MYSQL_PWD`)

A one-click database backup produces `backups/*.sql` dumps. The MariaDB password is supplied through the `MYSQL_PWD` environment variable (never on the command line, never in the repository).

Example (adapt `DATABASE_URL` user/database as needed):

```powershell
$env:MYSQL_PWD="<mysql_password>"
mysqldump -u rathena -h 127.0.0.1 rathena > "backups/$(Get-Date -Format 'yyyyMMdd-HHmmss').sql"
```

The `backups/` directory exists in the repository root and is empty by default. `.env` holds `DATABASE_URL`; the backup script/operator extracts host, user and database from it.

### 6.2 Manual restore

```powershell
$env:MYSQL_PWD="<mysql_password>"
mysql -u rathena -h 127.0.0.1 rathena < backups/<file>.sql
```

Verify the restore by restarting all servers via `scripts/start_servers.ps1` and confirming `200 OK` on `/healthz` + `/readyz` for every HTTP health port.

### 6.3 Maintenance-mode workflow before updates

The Login Server exposes `POST /__admin/maintenance` on port **6902** (localhost only). It persists `conf/import/login_maintenance.yml`:

```powershell
# Enable maintenance mode (blocks new logins, min_group_id 99)
Invoke-RestMethod -Uri "http://127.0.0.1:6902/__admin/maintenance" -Method Post -ContentType "application/json" -Body '{"enabled":true}'

# ... perform database backup, schema migration, binary update ...

# Disable maintenance mode
Invoke-RestMethod -Uri "http://127.0.0.1:6902/__admin/maintenance" -Method Post -ContentType "application/json" -Body '{"enabled":false}'
```

The handler writes `enabled`, `min_group_id = 99`, `set_at` (Unix seconds) and `set_by = 0` (internal hook; the triggering admin is recorded in the web-panel audit log) to `conf/import/login_maintenance.yml`, then returns `200 OK "maintenance updated"`. If persisting `login_maintenance.yml` fails, it returns `500` and logs a warning.

Source: `crates/rathena-login/src/main.rs:37-78`; `conf/import/login_maintenance.yml` exists in the repository.

---

## 7. Troubleshooting playbook

### 7.1 MariaDB will not start — check via `Win32_Service.PathName`

If MariaDB is not reachable on port 3306, inspect the Windows service rather than guessing the binary path:

```powershell
Get-CimInstance Win32_Service | Where-Object { $_.Name -match 'maria' } | Select-Object Name, State, StartMode, PathName
```

Typical `PathName` example: `"C:\Program Files\MariaDB 13.0\bin\mysqld.exe" --defaults-file="..." --service`. Start the service manually (`Start-Service <name>` or via Services.msc), then re-run `Test-NetConnection 127.0.0.1 -Port 3306`. Gate 0 of `scripts/check_gates.ps1` performs exactly this TCP check.

Source: `scripts/check_gates.ps1` lines 34-42.

### 7.2 Corrupt MyISAM tables — `aria_chk -r` recovery

For MariaDB installations using Aria/MyISAM storage, perform a forced recovery with:

```bash
aria_chk -r /var/lib/mysql/<database>/<table>.ARI
# or, with safe-recover mode:
aria_chk -r -f /var/lib/mysql/<database>/<table>.ARI
```

Run only while the MariaDB server is stopped for the affected data directory, then restart the service and verify with `SELECT 1` via the web readiness endpoint (`/readyz` on port 8888 includes a database check).

Source: `crates/rathena-web/src/server.rs:395-407` (readiness runs `SELECT 1` against the pool).

### 7.3 Authentication plugin — `mysql_native_password` vs `auth_gssapi_client`

Yggdrasil connects to MariaDB through `sqlx` using `DATABASE_URL` from `.env`. Ensure the MariaDB user account uses an authentication plugin compatible with the connector:

* `mysql_native_password` — classic password hash, works with `mysql://user:pass@host/db` DSNs.
* `auth_gssapi_client` — Kerberos/GSSAPI plugin; **not** usable with a plain password DSN. If the account is set to `auth_gssapi_client`, `sqlx` will fail to authenticate. Switch the account to `mysql_native_password` (or configure Kerberos accordingly) before starting Yggdrasil.

Verify login:

```bash
mysql -u rathena -p -h 127.0.0.1 -e "SELECT 1"
```

### 7.4 Log analysis

Server logs live in `logs/`:

| File | Producer |
|---|---|
| `logs/login.log` | `rathena-login.exe` |
| `logs/char.log` | `rathena-char.exe` |
| `logs/map.log` | `rathena-map.exe` |
| `logs/web.log` | `rathena-web.exe` |

All logs are JSON (`tracing` subscriber, `json: true`). Search fields:

* `level` — INFO / WARN / ERROR
* `target` — crate/module origin
* `message` — structured event text

Typical checks:

* `level: ERROR` — failed binds, DB pool creation failures, SQL errors.
* `level: WARN` — maintenance-hook persist failures, missing NPC/skill/mob DB fallbacks, `login_maintenance.yml` write failures.
* Startup success markers: `rathena-login server started: client=..., inter=...`, `HTTP health endpoints on ...`, `Database pool created`, `Skill Registry geladen: N Skills`.

Graceful shutdown is confirmed by `... server stopped gracefully.` lines.

Source: `crates/rathena-common/src/observability/mod.rs:40-62`; `scripts/start_servers.ps1` (log redirection); `crates/rathena-map/src/main.rs` startup/shutdown info logs.

---

## 8. Release isolation

Production artifacts belong exclusively in `release_final/`. That directory may contain only final deliverables (binaries, installers, ZIP packages, handbook, license). Build intermediates (`.obj`, `.pdb`, `.tmp`, `.log`, `.cache`, `.debug`, `.scratch`), source code and test files are strictly forbidden there. Temporary work happens in `.workspace_temp/` (`temp_builds/`, `scratchpad/`, `benchmarks/`, `logs/`).

---

*Yggdrasil — MIT licensed. Built for RODecomp PACKETVER 20260219.*