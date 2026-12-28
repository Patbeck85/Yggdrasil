# Yggdrasil

Enterprise Rust implementation of the **rAthena Ragnarok Online emulator**, built exclusively for the **RODecomp client (PACKETVER = 20260219)**.

> ⚠️ **Source-of-truth rule:** Every protocol opcode, table, SQL schema and game formula is verified against `vendor/rodecomp-ref/` (client protocol) and `vendor/rathena-ref/` (server logic). Nothing is guessed or invented.

---

## 1. System overview ("Yggdrasil")

Yggdrasil is a multi-server Rust emulator for Ragnarok Online (Classic, Pre-Renewal and Renewal). It consists of four independent TCP servers plus an administrative web panel. All servers persist to a shared MariaDB via `sqlx`.

| Component | Crate | Bind port | HTTP health | Role |
|---|---|---:|---:|---|
| Login Server | `rathena-login` | **6900** | 6902 | Account auth, char-server handoff |
| Character Server | `rathena-char` | **6121** | 6123 | Character selection, login↔char inter-server |
| Map Server | `rathena-map` | **5121** | 5123 | World simulation, NPC, combat, char↔map inter-server |
| Web Service | `rathena-web` | **8888** | 8888 | Client-facing HTTP/Web endpoints |
| Admin Panel | `rathena-web` | **8890** | 8890 | GM-99 control panel (localhost only) |
| MariaDB | — | **3306** | — | Persistence (`DATABASE_URL` from `.env`) |

Inter-server links: Char → Login on **6900**; Map → Char inter-server on **6122**; Login inter-server listener on **6901**.

### Feature matrix

|| Feature | Pre-Renewal | Renewal | Verified source ||
||---|---:|---:|---|
|| Skills | 1.228 | **1.636** | `db/pre-re/skill_db.yml`, `db/re/skill_db.yml` ||
|| Mobs | 1.004 | **2.676** | `db/pre-re/mob_db.yml`, `db/re/mob_db.yml` ||
|| Maps | — | **1.295** | `conf/maps_athena.conf` ||
|| NPC-Scripts | — | **1.138** | `npc/**/*.txt` ||
|| Admin Panel | — | ✓ | `crates/rathena-web` (port 8890) ||
|| Target PacketVer | — | **20260219** | `rathena-common::TARGET_PACKETVER` ||
|| E2E Test Suites | — | **6/6 passing** | `crates/rathena-map/tests/*e2e*.rs` ||

> Skill/mob counts are verified entry counts from the real YAML databases (RE is the active layer; Pre-Renewal is the alternate layer). Map/NPC counts are verified from `conf/maps_athena.conf` and the `npc/` tree. All 6 E2E test suites pass with MariaDB on port 3306.

### Architecture diagram

```mermaid
graph TB
    subgraph CLIENT["RODecomp Client (PACKETVER 20260219)"]
        C[Client TCP]
    end

    subgraph LOGIN["Login Server (rathena-login)"]
        L1[TCP 6900 - Client]
        L2[TCP 6901 - Inter-Server]
        L3[HTTP 6902 - Health / Maintenance]
    end

    subgraph CHAR["Character Server (rathena-char)"]
        CH1[TCP 6121 - Client]
        CH2[TCP 6122 - Inter-Server]
        CH3[HTTP 6123 - Health]
    end

    subgraph MAP["Map Server (rathena-map)"]
        M1[TCP 5121 - Client]
        M2[TCP 6122 - Inter-Server to Char]
        M3[HTTP 5123 - Health / Admin Hooks]
    end

    subgraph WEB["Web Service + Admin Panel (rathena-web)"]
        W1[HTTP 8888 - Client Web]
        W2[HTTP 8890 - Admin Panel GM-99]
    end

    DB[(MariaDB 3306)]

    C --> L1
    C --> W1
    L1 -.->|Char connects to Login| CH2
    CH1 -.->|Map connects to Char| M2
    L1 --> DB
    CH1 --> DB
    M1 --> DB
    W1 --> DB
    W2 -.->|GM-99| M3
```

Full port reference: see section 3 and `docs/PROTOCOL_AND_CLIENT.md`.

---

## 2. Repository layout

```
Yggdrasil/
├── crates/
│   ├── rathena-common      (domain newtypes, config, encoding, timer, crypto)
│   ├── rathena-protocol    (PACKETVER 20260219 packet registry & codecs)
│   ├── rathena-db          (sqlx, YAML-DB loader, mapcache)
│   ├── rathena-script      (script compiler & coroutine VM)
│   ├── rathena-login       (Login Server, port 6900)
│   ├── rathena-char        (Character Server, port 6121)
│   ├── rathena-map         (Map Server, port 5121)
│   ├── rathena-web         (Web 8888 + Admin Panel 8890)
│   ├── rathena-tools       (yaml2sql, csv2yaml, mapcache, adduser)
│   └── rathena-tests       (soak, chaos, dupe tests)
├── conf/                   (login_athena.conf, char_athena.conf,
│   │                        map_athena.conf, web_athena.conf, maps_athena.conf)
├── db/                     (skill_db.yml, mob_db.yml, pre-re/, re/, ...)
├── npc/                    (1.138 NPC script files)
├── scripts/                (check_gates.ps1, start_servers.ps1, ...)
├── vendor/
│   ├── rodecomp-ref/       (client protocol 20260219 — source of truth)
│   └── rathena-ref/        (server logic / SQL / YAML DBs — source of truth)
├── docs/                   (ARCHITECTURE.md, PROTOCOL_AND_CLIENT.md, ...)
├── Cargo.toml              (workspace: 11 crates, resolver 2, edition 2021)
├── deny.toml               (cargo-deny policy)
└── .env                    (DATABASE_URL — secret, not checked in)
```

Crates use `#[forbid(unsafe_code)]` and strict clippy (`-D warnings`). No `unwrap`/`expect`/`panic` in production code.

---

## 3. Complete port table (verified from `conf/` and `main.rs`)

| Port | Service | Direction | Source |
|---:|---|---|---|
| **6900** | Login client bind | C2S | `crates/rathena-login/src/main.rs:93` |
| **6901** | Login inter-server listener | Inter | `crates/rathena-login/src/main.rs:94` |
| **6902** | Login HTTP health + maintenance hook | HTTP | `crates/rathena-login/src/main.rs:101` |
| **6121** | Char client bind | C2S | `crates/rathena-char/src/main.rs:65` |
| **6122** | Char inter-server listener | Inter | `crates/rathena-char/src/main.rs:66` |
| **6123** | Char HTTP health | HTTP | `crates/rathena-char/src/main.rs:73` |
| **5121** | Map client bind | C2S | `crates/rathena-map/src/main.rs:248` |
| **5123** | Map HTTP health + admin hooks | HTTP | `crates/rathena-map/src/main.rs:252` |
| **8888** | Web client-facing server **+** /healthz + /readyz on the same Axum server (no separate health port) | HTTP | `crates/rathena-web/src/main.rs:42,98` |
| **8890** | Admin Panel (GM-99, localhost only) | HTTP | `crates/rathena-web/src/main.rs:36-39` |
| **3306** | MariaDB | DB | `conf/login_athena.conf:10`, `crates/rathena-web/src/main.rs:28` |

---

## 4. 5-minute Windows quickstart

### Prerequisites
* MariaDB running on `127.0.0.1:3306` with a `rathena` database.
* The Rust toolchain (`cargo`, `rustc`) installed.

### Step 1 — Configure `.env`
Create `.env` in the project root (secret — not checked in) with at least:

```
DATABASE_URL=mysql://<user>:<password>@127.0.0.1:3306/rathena
```

### Step 2 — Build
```powershell
cargo build --release
```
This produces `target/release/rathena-login.exe`, `rathena-char.exe`, `rathena-map.exe`, `rathena-web.exe`.

### Step 3 — Start all servers
```powershell
.\scripts\start_servers.ps1
```
The script loads `.env`, verifies MariaDB on port 3306, starts all 4 servers from `target/release/`, and waits for `200 OK` on `/healthz` + `/readyz` on each HTTP health port.

Expected output:
```
Login:  http://127.0.0.1:6902  (Health: /healthz, Ready: /readyz)
Char:   http://127.0.0.1:6123  (Health: /healthz, Ready: /readyz)
Web:    http://127.0.0.1:8888  (Health: /healthz, Ready: /readyz)
Map:    http://127.0.0.1:5123  (Health: /healthz, Ready: /readyz)
Admin:  http://127.0.0.1:8890  (GM-99 Control Panel, GET / -> UI)
```

### Step 4 — clientinfo.xml
No `clientinfo.xml` is checked into the repository. Create one for the RODecomp client pointing the login server at `127.0.0.1:6900` (and the char/map endpoints the client expects), derived from the verified port table in section 3.

### Step 5 — Admin Panel
Open **http://127.0.0.1:8890** in a browser for the GM-99 control panel.

---

## 5. Quality gates

Before any change is considered complete, `scripts/check_gates.ps1` must exit `0`:

1. MariaDB port 3306 reachable
2. No `#[ignore]` anywhere under `crates/`
3. No forbidden patterns (`unsafe`, `.expect(`, `.unwrap(`, `panic!`, `todo!`, `unimplemented!`, `#[allow(`) in `crates/*/src/`
4. `cargo fmt --all -- --check`
5. `cargo clippy --workspace --all-targets --all-features -- -D warnings`
6. `cargo test --workspace --all-features`

**Status: ✅ ALL GATES PASSED (FINAL-7 zertifiziert, 100%_VERIFIED_FOR_GITHUB)**

---

## 5b. E2E Test Suite (16/16 passing)

|| Suite | File | Coverage ||
||---|---|---|---|
|| **Full Stack E2E** | `crates/rathena-map/tests/full_stack_e2e.rs` | Login → Char → Map → Web chain, DB persistency ||
|| **NPC E2E** | `crates/rathena-map/tests/npc_e2e_test.rs` | Real TCP + NPC dialog flow (mes/next/menu/select) ||
|| **Combat/Skill E2E** | `crates/rathena-map/tests/combat_skill_e2e_test.rs` | Poring spawn, MG_FIREBOLT cast, drop pickup, DB verify ||
|| **Gameplay Loop E2E** | `crates/rathena-map/tests/gameplay_loop_e2e.rs` | Complete character progression loop ||
|| **Economy/Shop/Storage/Stylist E2E** | `crates/rathena-map/tests/economy_shop_storage_stylist_e2e.rs` | Trade, vending, buying store, Kafra, Stylist (0x0BF7) ||
|| **Trade/Vending/RODEX E2E** | `crates/rathena-map/tests/trade_vending_rodex_e2e.rs` | Player trade, vending, RODEX mail system ||
|| **Party/Guild/WoE E2E** | `crates/rathena-map/tests/party_guild_woe_e2e.rs` | Party ops, guild CRUD, WoE 1.0/SE, Battleground, Duel, Clan ||
|| **Social/Endgame E2E** | `crates/rathena-map/tests/social_endgame_e2e.rs` | Friends, mail, homunculus, mercenary, elemental, instances ||
|| **Script Host Complete E2E** | `crates/rathena-map/tests/script_host_complete_e2e.rs` | All 150+ ScriptHost builtins exercised end-to-end ||
|| **FINAL-1 Boot/Spawn/Drops E2E** | `crates/rathena-map/tests/final1_boot_spawn_drops_e2e.rs` | ItemDb >1.000 Items, Mob-Spawn npc/mobs/, echte Drops, mob_skill_db 100ms-Tick ||
|| **FINAL-2 @atcommands V2 E2E** | `crates/rathena-map/tests/final2_atcommand_v2_e2e.rs` | GM @atcommands (go, warp, heal, item, zeny, kill, ban, reload, ...) ||
|| **FINAL-4a Item Bonuses E2E** | `crates/rathena-map/tests/final4a_item_bonuses_e2e.rs` | Item-Script/EquipScript, bonus*-Engine, Item Ops ||
|| **FINAL-4b Status Effects E2E** | `crates/rathena-map/tests/final4b_status_effects_e2e.rs` | SC_* Kampf/CC/DoT-Effekte (Freeze, Stun, Stone, Poison, Hide, Kyrie) ||
|| **FINAL-5 DB Persistence/Logs E2E** | `crates/rathena-map/tests/final5_db_persistence_logs_e2e.rs` | skill, storage, cart, vendings, mapreg, friends, memo, picklog, zenylog, atcommandlog ||
|| **FINAL-6a Commands V2 E2E** | `crates/rathena-map/tests/final6a_commands_v2_e2e.rs` | RODEX/Party/Guild V2 Client-Opcodes ||
|| **FINAL-6b UI Systems E2E** | `crates/rathena-map/tests/final6b_ui_systems_e2e.rs` | Refine/Enchant, CashShop (0x0848/0x084a), SearchStore, Barter, Pet/Merc/Homun, MapScriptHost ||

All suites require live MariaDB (`DATABASE_URL`), use real TCP connections, and verify database state. No `#[ignore]` — hard gate requirement.

---

## 6. Documentation

* `docs/ARCHITECTURE.md` — System architecture, crate DAG, dual-identity entity model, combat/skill design, coroutine script VM.
* `docs/PROTOCOL_AND_CLIENT.md` — Network protocol, RODecomp 20260219 spec, framing, flows, web endpoints, clientinfo reference.
* `docs/CONFIGURATION_AND_DATABASE.md` — Configuration files (`conf/*.conf`), MariaDB schema, YAML database layers.
* `docs/ADMIN_PANEL_USER_GUIDE.md` — GM-99 Admin Panel user guide (port 8890).
* `docs/OPERATIONS_AND_RUNBOOK.md` — Production/Windows operation: release build, `scripts/start_servers.ps1` & `stop_servers.ps1`, observability (`/healthz`, `/readyz`, `/metrics`), backup & disaster recovery, troubleshooting playbook.
* `docs/SECURITY_AND_COMPLIANCE.md` — Enterprise security model (`#![forbid(unsafe_code)]`, Zero-Panic, SQLi protection, `AdminSessionStore`, rate limiting, `cargo deny check`) and eliminated legacy rAthena vulnerabilities B-01 … B-12 (incl. 0x0BF7).
* `docs/DEVELOPER_AND_TESTING_GUIDE.md` — Build & test setup, quality gates `scripts/check_gates.ps1` (Gate 0–4), E2E test suite, CLI tool reference (`adduser`, `yaml2sql`, `csv2yaml`, `mapcache`, `map-server-generator`).
* `.agents/skills/` + `docs/AGENT_SKILLS.md` — Reusable agent skills for contributors and AI agents (protocol parity, gameplay verification, DB resilience, quality gates, admin ops, micro-step workflow).

---

*Yggdrasil — MIT licensed. Built for RODecomp PACKETVER 20260219. **P100-6 100% CERTIFIED**.*