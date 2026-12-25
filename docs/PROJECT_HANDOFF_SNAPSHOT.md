# PROJECT HANDOFF SNAPSHOT — Yggdrasil (rust-athena)

Kompakter, lückenloser Übergabe-Snapshot für neue KI-/Entwickler-Sessions.
Alle Angaben sind gegen den aktuellen Code auf der Platte verifiziert (keine Geheimnisse, keine Passwörter).

---

## 1. Projekt-Steckbrief

| Feld | Wert |
|------|------|
| Name | Yggdrasil (Rust rAthena Server Emulator) |
| Ziel-Client | RODecomp, PACKETVER = 20260219 (Single-Target, keine Legacy-Compat) |
| Stack | Rust Workspace (edition 2021), tokio, axum, sqlx (MariaDB), slotmap, tracing-json |
| DB | MariaDB, Port 3306 (`DATABASE_URL` via `.env`, nie im Repo) |
| Client-Patches | C++ Patches unter `patches/rodecomp/` (13× `.patch`, Nummerierung 0001–0013 mit doppelter 0010, + `UIMobLexiconWnd.cpp/.h`) |
| Branches | `master` (Entwicklung) + `github-clean` (1-Commit-Orphan, auf `main` gepusht) |
| Aktiver WP | `WP-15.1` (als `current_active_wp` in `docs/ai-roadmap/TRACKER.yaml` gesetzt, aber in `work_packages` noch **nicht explizit definiert** — muss vor Weiterarbeit spezifiziert werden; `mod_roadmap` = `ALL_COMPLETE_READY_FOR_GITHUB`, `perf_roadmap` = `PERF_3_COMPLETED`, `depth_roadmap` = `DEPTH_COMPLETED`) |
| Fertige WPs | WP-14.1 … WP-14.14 alle `done`; PERF-1/2/3 `done`; MOD-0 … MOD-10 `done`; DEPTH-1 … DEPTH-3 `done`; FINAL-1 … FINAL-7 `done` |
| Governance | `SOUL.md` (Enterprise Framework), `scripts/check_gates.ps1` (Gates 0–4) |
| Quality Gate | `cargo fmt --all -- --check` + `cargo clippy --workspace --all-targets --all-features -- -D warnings` + `cargo test --workspace --all-features` + `cargo deny check` + `check_gates.ps1` → alle müssen `ALL GATES PASSED` (Exit 0) liefern |
| Letzter Commit | `08df89a docs: WP-14.14 done with commit_sha b97fe27` (master, working tree sauber) |

---

## 2. Crates, Binaries & Ports

### Crates (11)
`rathena-common`, `rathena-protocol`, `rathena-db`, `rathena-script`, `rathena-login`, `rathena-char`, `rathena-map`, `rathena-web`, `rathena-tests`, `rathena-tools`, `yggdrasil-launcher`

### Release-Binaries (9 `.exe` in `dist/Yggdrasil/server/`)
`adduser.exe`, `csv2yaml.exe`, `mapcache.exe`, `map-server-generator.exe`, `rathena-char.exe`, `rathena-login.exe`, `rathena-map.exe`, `rathena-web.exe`, `yaml2sql.exe` + Client `Yggdrasil.exe` + Launcher `Yggdrasil-Launcher.exe`

### TCP/HTTP-Ports (exakt, aus `crates/*/src/main.rs` verifiziert)
- Login: 6900 (client), 6901 (inter-server), 6902 (HTTP health/metrics)
- Char: 6121 (client), 6122 (inter-server), 6123 (HTTP health/metrics)
- Map: 5121 (client), 6122 (inter-server = `bind_port + 1001`), 5123 (HTTP health/metrics)
- Web: 8888 (client-API), 8890 (GM-99 Admin Panel)
- MariaDB: 3306

---

## 3. Server-Features

### Protokoll & Netzwerk
- Exklusives PACKETVER 20260219, 1× pro Paket (C2S + S2C), byte-parität gegen `vendor/rodecomp-ref/`
- `encode_s2c_into` Zero-Copy Encoding, Tick-Coalescing, TCP_NODELAY auf allen Verbindungen
- `tokio-rustls` TLS 1.3 optional (clientseitig), Inter-Server immer Klartext + constant-time HMAC-SHA256 mit Replay-Schutz & Server-ID-Binding
- Strenger Bounds-Check aller 20260219-Opcodes (Max-Größe, Mindestlänge)
- Per-IP Rate Limiter (Token-Bucket) auf Accept- und Packet-Loop aller Server

### Datenbank & Resilience
- `ResilientPool` (sqlx::MySqlPool-Wrapper): Auto-Reconnect, Deadlock-Retry (ER_LOCK_DEADLOCK 1213, Lock Wait Timeout 1205), Circuit Breaker, ReconnectQueue
- `LogBatcher`: gestaffeltes Multi-Row-INSERT (picklog, zenylog, atcommandlog), alle 500 ms oder ab 100 Einträgen
- Gestaffeltes Dirty-Save (SaveWorker): max. 2 reguläre Saves pro 100-ms-Tick = max. 20 DB-Writes/s; kritische Events (Disconnect, Level-Up) über Prioritäts-Kanal sofort
- `HotReloadTask` + `ConfigHandle`: conf/-Hot-Reload ohne Neustart, atomarer Snapshot, Graceful Degradation bei kaputter Syntax
- YAML-DB-Layer: Pre-RE vs RE Layer-Reihenfolge, alle statischen Game-DBs (items, mobs, skills, jobs, status, map, NPC, …)

### Map-Server & Gameplay
- 11 Handler-Module: `atcommands`, `combat`, `connection`, `economy_shop_storage`, `economy_trade_vending_rodex`, `items`, `market_roulette`, `movement`, `npc`, `social`, `ui_and_companions`
- `ShardedWorldDirectory` (16 Shards, MapId-Hash): einzige WorldDirectory-Implementierung, kein altes Duplikat
- AOI: `view_area_size` 18 / 14 Zellen, cell-by-cell Server-Walk (`ZC_NOTIFY_PLAYERMOVE` 0x0087, `ZC_NOTIFY_MOVE` 0x0086)
- Battle-Formeln: 500+ C++ Battle-Orakel (Pre-RE & Renewal 1:1), Status-Change Engine (SC_* + Resistenzen), ItemBonusEngine
- Skills: 1.636+ Skill-IDs (Novice bis 4th Job), 3rd/4th-Job AP, MVP, Ground Skill Units
- Mobs: 2.676+ Einträge, Spawns/Drops aus `mob_db.yml`, `mob_skill_db`, Mob-AI, Tickets
- NPCs: 1.138+ Skripte, rAthena Script VM (Bytecode, Gas-Limit, Coroutine, close2), OnInit/OnClock/OnMinute/OnHour/OnPC*, Instanz-Cleanup
- Ökonomie: atomarer Trade, Vending, BuyingStore, SearchStore, CashShop, Barter, Stylist (0x0BF7), Kafra & Guild Storage, RODEX V2
- Soziales: Whisper, Friends, Party, Guild, WoE 1.0/SE, Battleground, Duel, Clan, Quest, Achievement, Attendance
- Companions: Pet, Homunculus, Mercenary, Elemental
- UI: Market (db_market), Roulette (db_roulette), @atcommands (GM 1–4), Anti-Cheat (Distanz/LoS/Speedhack), Argon2id Passwort-Hashing mit Legacy-Migration

### Web & Admin-Panel
- Port 8888: Client-API (`/healthz`, `/readyz`, `/metrics`, `/emblem/*`, `/userconfig/*`, `/charconfig/*`, `/MerchantStore/*`, `/partybooking/*`, `/api/mob_info/*`), RAM-Cache, Rate-Limiting
- Port 8890: GM-99 Admin Panel (Tabs: Admin, Players, Guilds, Items, Skills, NPCs, Maps, Modes, Rates, Logs, WoE, Broadcast, Kick)
- `/metrics`: Prometheus-Text-Format (Counter, Gauge, Histogram)
- CorrelationId pro Request (JSON-Log, Span-Attribut `correlation_id`)
- 4-Phasen-ShutdownManager: StopAccepting → AbortTransactions → FlushState → CloseResources

---

## 4. Client (Yggdrasil.exe) & Launcher (Yggdrasil-Launcher.exe)

### Client-Patches (`patches/rodecomp/`, 0001–0013)

| Patch | Inhalt |
|-------|--------|
| 0001 | 120 Hz Attack-Sprite-Timing-Fix (`RenderObjectState.h`) |
| 0002 | 4K UI-Scaling + Extended Zoom (`Camera.h`) |
| 0003a | Client3: Start borderless, Audio, Branding (`Launcher.cpp`) |
| 0003b | Client3: UTF-8 Camera (`Camera.h`) |
| 0004 | Client4a: HUD, Skill-Queue, Zeny64 (`Session.h`) |
| 0005 | Client4b: Schannel TLS + `UIMobLexiconWnd` (`Connection.h`, `UIMobLexiconWnd.cpp/.h`) |
| 0006 | `secur32.lib` für EXE-Build (`build_exe.py`) |
| 0007 | Client5a: LAA, Anisotropie, Smoothing, Alpha (`GameMode.cpp`) |
| 0008 | Client5b: Quick-Move + Mausrad (`UIEditCtrl.cpp`) |
| 0009 | Anti-Rubberbanding (`GameActor.cpp`) |
| 0010 (a) | Client6: Async GRF-Cache + DX9-Optimierung; `yggdrasil_client.ini`-Brücke |
| 0010 (b) | `yggdrasil_client.ini`-Lesung/Brücke (Client-Seite) |
| 0011 | Client4b Security-Hardening: `0xFFFF`-Bounds-Check (`PacketQueue.cpp`), strikte Paketlängen-Validierung, Schannel-Verifizierung aus INI |
| 0012 | `build_exe.py` Pfad-Handling (Leerzeichen in Toolchain-Pfaden) |
| 0013 | WP-14.14: Echte Schannel-Zertifikatsprüfung (`CertGetCertificateChain` + `CertVerifyCertificateChainPolicy(CERT_CHAIN_POLICY_SSL)`) + optionales SHA-256 Zertifikat-/SPKI-Pinning über `tls_cert_sha256` (fail-closed; Pin-Match authentisiert auch self-signed Dev-Zertifikate ohne `CERT_E_UNTRUSTEDROOT`) |

**Beobachtung:** Die Nummerierung 0010 ist doppelt vergeben (`0010-client6-async-grf-cache` und `0010-client-read-yggdrasil-ini`). Bei Neu-Anlage fortlaufend nummerieren, um Verwechslungen zu vermeiden.

### Launcher (`crates/yggdrasil-launcher/`)
- `app.rs`, `background.rs`, `gradient.rs`, `main.rs`, `particles.rs`, `settings.rs`, `tabs/` (Audio, Gameplay, Graphics, Home, Network)
- Schreibt `yggdrasil_client.ini` (`[Network] schannel_verification`, `tls_cert_sha256`; Defaults: `false` / `""`) und `clientinfo.xml`
- 60-FPS-Windblätter, eigenes UI-Framework
- `scripts/fetch_dxvk.ps1`: DXVK-Download für Wine/Linux-Compat

---

## 5. Test-Abdeckung & Doku

### Unit-/E2E-/Parity-Test-Suiten
- `crates/rathena-common/tests/`: `correlation_json_log`, `hot_reload_integration`, `metrics_export_integration`, `shutdown_manager_order`
- `crates/rathena-map/tests/`: `admin1_mode`, `autosave_integration`, `combat_skill_e2e_test`, `comp1_aoi_events_tables_e2e`, `comp2a_events_anticheat_argon2_e2e`, `depth2_special_skills_mvp_e2e`, `differential/` (Battle-Orakel vs C++), `economy_shop_storage_stylist_e2e`, `final1_boot_spawn_drops_e2e`, `final2_atcommand_v2_e2e`, `final3_battle_differential_test`, `final4a_item_bonuses_e2e`, `final4b_status_effects_e2e`, `final5_db_persistence_logs_e2e`, `final6a_commands_v2_e2e`, `final6b_ui_systems_e2e`, `full_stack_e2e`, `gameplay_loop_e2e`, `generate_golden_vectors`, `hot_reload_db_integration_test`, `integration_test`, `net_opt1_walk_nodelay_e2e`, `npc_e2e_test`, `party_guild_woe_e2e`, `perf2_batch_cache_dirty_e2e`, `perf3_saveworker_burst_shutdown`, `script_host_complete_e2e`, `sharded_world_directory_integration`, `skill_coverage_test` (100% skill_db.yml), `social_endgame_e2e`, `trade_vending_rodex_e2e`, `verify_full_rathena_parity`, `verify_full_rodecomp_parity`
- `crates/rathena-char/tests/`: `integration_test`
- `crates/rathena-login/tests/`: `integration_test`
- `crates/rathena-web/tests/`: `admin_integration_test`, `integration_test`
- `crates/rathena-protocol/tests/`: `packet_registrations_parity`, `rate_limit_blockade_test`
- `crates/rathena-script/tests/`: `builtin_commands_test`, `npc_corpus_test` (100% vendor/rathena-ref/npc/), `vm_suspend_resume`
- `crates/rathena-tests/tests/`: `chaos_tests`, `dupe_tests`, `soak_tests`, `tls_e2e_tests`
- `crates/rathena-db/tests/`: `integration_tests`, `mob_db_count`, `skill_db_count`
- `tests/client4a_queue_ping_test.cpp` (C++ Client-Ping-Test)

### Dokumentation (`docs/`)
`ADMIN_PANEL_USER_GUIDE.md`, `AGENT_SKILLS.md`, `ARCHITECTURE.md`, `CONFIGURATION_AND_DATABASE.md`, `DEVELOPER_AND_TESTING_GUIDE.md`, `OPERATIONS_AND_RUNBOOK.md`, `PROTOCOL_AND_CLIENT.md`, `SECURITY_AND_COMPLIANCE.md`, `adr/` (CLIENT-1…12, DEPTH-1…3, MOD-7…9, NET-OPT, P14-FIX-1, REM-5, WP-0.2…11), `ai-roadmap/` (TRACKER.yaml, Playbook, Standards, Bug-Matrix, Parity-Harness, Phase-Roadmap, Topologie), `superpowers/`

### Skills (`.agents/skills/`)
`ai-micro-step-workflow`, `mariadb-sqlx-resilience`, `rathena-dual-source-gameplay`, `rodecomp-protocol-parity`, `rust-enterprise-zero-cheat-gates`, `yggdrasil-admin-panel-and-ops`

---

## 6. Security-Hardening (verifiziert)
- `server_id`-HMAC-Fix (Inter-Server Auth Login ↔ Char ↔ Map gegen Account-Spoofing, WP-14.2)
- Admin-Panel: CSRF-Schutz, Security-Header, Audit-Logging mit `correlation_id` (WP-14.8)
- Fuzz-Harnesses für Packet-Decoder (proptest >= 10.000 randomisierte Inputs, WP-14.10)
- Client: echte Schannel-Zertifikatsprüfung + SHA-256 Pinning (WP-14.14 / 0013), `0xFFFF`-Bounds-Check (0011), Obfuscation-Keys auditiert (WP-14.12), Memory-Safety SlotMap statt Raw Pointer (WP-14.13)
- Keine Secrets im Repo (`.env` gitignored, nie commiten)

---

## 7. Release & github-clean
- `master` = Entwicklungszweig (Arbeitszweig, hier committieren). **Nicht auf `github-clean/main` pushen.**
- `github-clean`: echter 1-Commit-Orphan (`git rev-list --count HEAD == 1`), auf `main` gepusht, trackt `origin/main`
- Release-Paket: `dist/Yggdrasil/server/` (9 `.exe`, keine `.env`, keine Quelldateien, keine `.obj/.pdb/.log`) + Client `Yggdrasil.exe` + Launcher
  - **Achtung:** `dist/Yggdrasil/client/` enthält aktuell noch `Ragexe.pdb` (89 MB) und `Ragexe.map` (24 MB) — diese verletzen SOUL.md RULE-001 (keine Build-/Debug-Artefakte im Release) und müssen vor einem Release bereinigt werden. `dist/` ist gitignored und wird daher nicht committet.
- Vor jedem Commit: `powershell -ExecutionPolicy Bypass -File .\scripts\check_gates.ps1` → **ALL GATES PASSED** (Exit 0)
- Conventional Commits, SemVer `MAJOR.MINOR.PATCH`, `CHANGELOG.md` (Added/Changed/Fixed/Security)

---

## 8. Offene / Optionale Next Steps
- `WP-15.1` in `TRACKER.yaml` `work_packages` spezifizieren (aktuell nur als `current_active_wp` referenziert, nicht definiert)
- Live-Playtest mit `data.grf` gegen RODecomp.exe (E2E: Login → Char-Create → Spawn → Combat → Relog)
- Smoke-Check für alle Server-Ports + `/healthz` / `/readyz` / `/metrics` automatisieren (`scripts/start_servers.ps1` deckt aktuell nur die 4 HTTP-Health-Ports ab)
- GitHub Actions CI-Pipeline aktivieren (`.github/workflows/ci.yml` existiert, Windows-latest)
- `dist/Yggdrasil/client/` von `.pdb`/`.map` säubern für Release

---
