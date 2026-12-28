1|1|1|# PROJECT HANDOFF SNAPSHOT — Yggdrasil (rust-athena)
2|2|2|
3|3|3|Kompakter, lückenloser Übergabe-Snapshot für neue KI-/Entwickler-Sessions.
4|4|4|Alle Angaben sind gegen den aktuellen Code auf der Platte verifiziert (keine Geheimnisse, keine Passwörter).
5|5|5|
6|6|6|---
7|7|7|
8|8|8|## 1. Projekt-Steckbrief
9|9|9|
10|10|10|| Feld | Wert |
11|11|11||------|------|
12|12|12|| Name | Yggdrasil (Rust rAthena Server Emulator) |
13|13|13|| Ziel-Client | RODecomp, PACKETVER = 20260219 (Single-Target, keine Legacy-Compat) |
14|14|14|| Stack | Rust Workspace (edition 2021), tokio, axum, sqlx (MariaDB), slotmap, tracing-json |
15|15|15|| DB | MariaDB, Port 3306 (`DATABASE_URL` via `.env`, nie im Repo) |
16|16|16|| Client-Patches | C++ Patches unter `patches/rodecomp/` (13× `.patch`, Nummerierung 0001–0013 mit doppelter 0010, + `UIMobLexiconWnd.cpp/.h`) |
17|17|17|| Branches | `master` (Entwicklung) + `github-clean` (1-Commit-Orphan, auf `main` gepusht) |
18|18|18|| Aktiver WP | `WP-15.1` als `done` in `docs/ai-roadmap/TRACKER.yaml` `work_packages` definiert und abgeschlossen; `mod_roadmap` = `ALL_COMPLETE_READY_FOR_GITHUB`, `perf_roadmap` = `PERF_3_COMPLETED`, `depth_roadmap` = `DEPTH_COMPLETED`) |
19|19|19|| Fertige WPs | WP-14.1 … WP-14.14 alle `done`; WP-15.1 `done`; PERF-1/2/3 `done`; MOD-0 … MOD-10 `done`; DEPTH-1 … DEPTH-3 `done`; FINAL-1 … FINAL-7 `done` |
20|20|20|| Governance | `SOUL.md` (Enterprise Framework), `scripts/check_gates.ps1` (Gates 0–4) |
21|21|21|| Quality Gate | `cargo fmt --all -- --check` + `cargo clippy --workspace --all-targets --all-features -- -D warnings` + `cargo test --workspace --all-features` + `cargo deny check` + `check_gates.ps1` → alle müssen `ALL GATES PASSED` (Exit 0) liefern |
22|22|22|| Letzter Commit | `fa649eb feat(rathena-tests): add 2-client black-box E2E TCP bot; remove char-server dev-mode auth bypass` (master, working tree sauber) |
23|23|23|
24|24|24|---
25|25|25|
26|26|26|## 2. Crates, Binaries & Ports
27|27|27|
28|28|28|### Crates (11)
29|29|29|`rathena-common`, `rathena-protocol`, `rathena-db`, `rathena-script`, `rathena-login`, `rathena-char`, `rathena-map`, `rathena-web`, `rathena-tests`, `rathena-tools`, `yggdrasil-launcher`
30|30|30|
31|31|31|### Release-Binaries (9 `.exe` in `dist/Yggdrasil/server/`)
32|32|32|`adduser.exe`, `csv2yaml.exe`, `mapcache.exe`, `map-server-generator.exe`, `rathena-char.exe`, `rathena-login.exe`, `rathena-map.exe`, `rathena-web.exe`, `yaml2sql.exe` + Client `Yggdrasil.exe` + Launcher `Yggdrasil-Launcher.exe`
33|33|33|
34|34|34|### TCP/HTTP-Ports (exakt, aus `crates/*/src/main.rs` verifiziert)
35|35|35|- Login: 6900 (client), 6901 (inter-server), 6902 (HTTP health/metrics)
36|36|36|- Char: 6121 (client), 6122 (inter-server), 6123 (HTTP health/metrics)
37|37|37|- Map: 5121 (client), 6122 (inter-server = `bind_port + 1001`), 5123 (HTTP health/metrics)
38|38|38|- Web: 8888 (client-API), 8890 (GM-99 Admin Panel)
39|39|39|- MariaDB: 3306
40|40|40|
41|41|41|---
42|42|42|
43|43|43|## 3. Server-Features
44|44|44|
45|45|45|### Protokoll & Netzwerk
46|46|46|- Exklusives PACKETVER 20260219, 1× pro Paket (C2S + S2C), byte-parität gegen `vendor/rodecomp-ref/`
47|47|47|- `encode_s2c_into` Zero-Copy Encoding, Tick-Coalescing, TCP_NODELAY auf allen Verbindungen
48|48|48|- `tokio-rustls` TLS 1.3 optional (clientseitig), Inter-Server immer Klartext + constant-time HMAC-SHA256 mit Replay-Schutz & Server-ID-Binding
49|49|49|- Strenger Bounds-Check aller 20260219-Opcodes (Max-Größe, Mindestlänge)
50|50|50|- Per-IP Rate Limiter (Token-Bucket) auf Accept- und Packet-Loop aller Server
51|51|51|
52|52|52|### Datenbank & Resilience
53|53|53|- `ResilientPool` (sqlx::MySqlPool-Wrapper): Auto-Reconnect, Deadlock-Retry (ER_LOCK_DEADLOCK 1213, Lock Wait Timeout 1205), Circuit Breaker, ReconnectQueue
54|54|54|- `LogBatcher`: gestaffeltes Multi-Row-INSERT (picklog, zenylog, atcommandlog), alle 500 ms oder ab 100 Einträgen
55|55|55|- Gestaffeltes Dirty-Save (SaveWorker): max. 2 reguläre Saves pro 100-ms-Tick = max. 20 DB-Writes/s; kritische Events (Disconnect, Level-Up) über Prioritäts-Kanal sofort
56|56|56|- `HotReloadTask` + `ConfigHandle`: conf/-Hot-Reload ohne Neustart, atomarer Snapshot, Graceful Degradation bei kaputter Syntax
57|57|57|- YAML-DB-Layer: Pre-RE vs RE Layer-Reihenfolge, alle statischen Game-DBs (items, mobs, skills, jobs, status, map, NPC, …)
58|58|58|
59|59|59|### Map-Server & Gameplay
60|60|60|- 11 Handler-Module: `atcommands`, `combat`, `connection`, `economy_shop_storage`, `economy_trade_vending_rodex`, `items`, `market_roulette`, `movement`, `npc`, `social`, `ui_and_companions`
61|61|61|- `ShardedWorldDirectory` (16 Shards, MapId-Hash): einzige WorldDirectory-Implementierung, kein altes Duplikat
62|62|62|- AOI: `view_area_size` 18 / 14 Zellen, cell-by-cell Server-Walk (`ZC_NOTIFY_PLAYERMOVE` 0x0087, `ZC_NOTIFY_MOVE` 0x0086)
63|63|63|- Battle-Formeln: 500+ C++ Battle-Orakel (Pre-RE & Renewal 1:1), Status-Change Engine (SC_* + Resistenzen), ItemBonusEngine
64|64|64|- Skills: 1.636+ Skill-IDs (Novice bis 4th Job), 3rd/4th-Job AP, MVP, Ground Skill Units
65|65|65|- Mobs: 2.676+ Einträge, Spawns/Drops aus `mob_db.yml`, `mob_skill_db`, Mob-AI, Tickets
66|66|66|- NPCs: 1.138+ Skripte, rAthena Script VM (Bytecode, Gas-Limit, Coroutine, close2), OnInit/OnClock/OnMinute/OnHour/OnPC*, Instanz-Cleanup
67|67|67|- Ökonomie: atomarer Trade, Vending, BuyingStore, SearchStore, CashShop, Barter, Stylist (0x0BF7), Kafra & Guild Storage, RODEX V2
68|68|68|- Soziales: Whisper, Friends, Party, Guild, WoE 1.0/SE, Battleground, Duel, Clan, Quest, Achievement, Attendance
69|69|69|- Companions: Pet, Homunculus, Mercenary, Elemental
70|70|70|- UI: Market (db_market), Roulette (db_roulette), @atcommands (GM 1–4), Anti-Cheat (Distanz/LoS/Speedhack), Argon2id Passwort-Hashing mit Legacy-Migration
71|71|71|
72|72|72|### Web & Admin-Panel
73|73|73|- Port 8888: Client-API (`/healthz`, `/readyz`, `/metrics`, `/emblem/*`, `/userconfig/*`, `/charconfig/*`, `/MerchantStore/*`, `/partybooking/*`, `/api/mob_info/*`), RAM-Cache, Rate-Limiting
74|74|74|- Port 8890: GM-99 Admin Panel (Tabs: Admin, Players, Guilds, Items, Skills, NPCs, Maps, Modes, Rates, Logs, WoE, Broadcast, Kick)
75|75|75|- `/metrics`: Prometheus-Text-Format (Counter, Gauge, Histogram)
76|76|76|- CorrelationId pro Request (JSON-Log, Span-Attribut `correlation_id`)
77|77|77|- 4-Phasen-ShutdownManager: StopAccepting → AbortTransactions → FlushState → CloseResources
78|78|78|
79|79|79|---
80|80|80|
81|81|81|## 4. Client (Yggdrasil.exe) & Launcher (Yggdrasil-Launcher.exe)
82|82|82|
83|83|83|### Client-Patches (`patches/rodecomp/`, 0001–0013)
84|84|84|
85|85|85|| Patch | Inhalt |
86|86|86||-------|--------|
87|87|87|| 0001 | 120 Hz Attack-Sprite-Timing-Fix (`RenderObjectState.h`) |
88|88|88|| 0002 | 4K UI-Scaling + Extended Zoom (`Camera.h`) |
89|89|89|| 0003a | Client3: Start borderless, Audio, Branding (`Launcher.cpp`) |
90|90|90|| 0003b | Client3: UTF-8 Camera (`Camera.h`) |
91|91|91|| 0004 | Client4a: HUD, Skill-Queue, Zeny64 (`Session.h`) |
92|92|92|| 0005 | Client4b: Schannel TLS + `UIMobLexiconWnd` (`Connection.h`, `UIMobLexiconWnd.cpp/.h`) |
93|93|93|| 0006 | `secur32.lib` für EXE-Build (`build_exe.py`) |
94|94|94|| 0007 | Client5a: LAA, Anisotropie, Smoothing, Alpha (`GameMode.cpp`) |
95|95|95|| 0008 | Client5b: Quick-Move + Mausrad (`UIEditCtrl.cpp`) |
96|96|96|| 0009 | Anti-Rubberbanding (`GameActor.cpp`) |
97|97|97|| 0010 (a) | Client6: Async GRF-Cache + DX9-Optimierung; `yggdrasil_client.ini`-Brücke |
98|98|98|| 0010 (b) | `yggdrasil_client.ini`-Lesung/Brücke (Client-Seite) |
99|99|99|| 0011 | Client4b Security-Hardening: `0xFFFF`-Bounds-Check (`PacketQueue.cpp`), strikte Paketlängen-Validierung, Schannel-Verifizierung aus INI |
100|100|100|| 0012 | `build_exe.py` Pfad-Handling (Leerzeichen in Toolchain-Pfaden) |
101|101|101|| 0013 | WP-14.14: Echte Schannel-Zertifikatsprüfung (`CertGetCertificateChain` + `CertVerifyCertificateChainPolicy(CERT_CHAIN_POLICY_SSL)`) + optionales SHA-256 Zertifikat-/SPKI-Pinning über `tls_cert_sha256` (fail-closed; Pin-Match authentisiert auch self-signed Dev-Zertifikate ohne `CERT_E_UNTRUSTEDROOT`) |
102|102|102|
103|103|103|**Beobachtung:** Die Nummerierung 0010 ist doppelt vergeben (`0010-client6-async-grf-cache` und `0010-client-read-yggdrasil-ini`). Bei Neu-Anlage fortlaufend nummerieren, um Verwechslungen zu vermeiden.
104|104|104|
105|105|105|### Launcher (`crates/yggdrasil-launcher/`)
106|106|106|- `app.rs`, `background.rs`, `gradient.rs`, `main.rs`, `particles.rs`, `settings.rs`, `tabs/` (Audio, Gameplay, Graphics, Home, Network)
107|107|107|- Schreibt `yggdrasil_client.ini` (`[Network] schannel_verification`, `tls_cert_sha256`; Defaults: `false` / `""`) und `clientinfo.xml`
108|108|108|- 60-FPS-Windblätter, eigenes UI-Framework
109|109|109|- `scripts/fetch_dxvk.ps1`: DXVK-Download für Wine/Linux-Compat
110|110|110|
111|111|111|---
112|112|112|
113|113|113|## 5. Test-Abdeckung & Doku
114|114|114|
115|115|115|### Unit-/E2E-/Parity-Test-Suiten
116|116|116|- `crates/rathena-common/tests/`: `correlation_json_log`, `hot_reload_integration`, `metrics_export_integration`, `shutdown_manager_order`
117|117|117|- `crates/rathena-map/tests/`: `admin1_mode`, `autosave_integration`, `combat_skill_e2e_test`, `comp1_aoi_events_tables_e2e`, `comp2a_events_anticheat_argon2_e2e`, `depth2_special_skills_mvp_e2e`, `differential/` (Battle-Orakel vs C++), `economy_shop_storage_stylist_e2e`, `final1_boot_spawn_drops_e2e`, `final2_atcommand_v2_e2e`, `final3_battle_differential_test`, `final4a_item_bonuses_e2e`, `final4b_status_effects_e2e`, `final5_db_persistence_logs_e2e`, `final6a_commands_v2_e2e`, `final6b_ui_systems_e2e`, `full_stack_e2e`, `gameplay_loop_e2e`, `generate_golden_vectors`, `hot_reload_db_integration_test`, `integration_test`, `net_opt1_walk_nodelay_e2e`, `npc_e2e_test`, `party_guild_woe_e2e`, `perf2_batch_cache_dirty_e2e`, `perf3_saveworker_burst_shutdown`, `script_host_complete_e2e`, `sharded_world_directory_integration`, `skill_coverage_test` (100% skill_db.yml), `social_endgame_e2e`, `trade_vending_rodex_e2e`, `verify_full_rathena_parity`, `verify_full_rodecomp_parity`
118|118|118|- `crates/rathena-char/tests/`: `integration_test`
119|119|119|- `crates/rathena-login/tests/`: `integration_test`
120|120|120|- `crates/rathena-web/tests/`: `admin_integration_test`, `integration_test`
121|121|121|- `crates/rathena-protocol/tests/`: `packet_registrations_parity`, `rate_limit_blockade_test`
122|122|122|- `crates/rathena-script/tests/`: `builtin_commands_test`, `npc_corpus_test` (100% vendor/rathena-ref/npc/), `vm_suspend_resume`
123|123|123|- `crates/rathena-tests/tests/`: `chaos_tests`, `dupe_tests`, `soak_tests`, `tls_e2e_tests`
124|124|124|- `crates/rathena-db/tests/`: `integration_tests`, `mob_db_count`, `skill_db_count`
125|125|125|- `tests/client4a_queue_ping_test.cpp` (C++ Client-Ping-Test)
126|126|126|
127|127|127|### Dokumentation (`docs/`)
128|128|128|`ADMIN_PANEL_USER_GUIDE.md`, `AGENT_SKILLS.md`, `ARCHITECTURE.md`, `CONFIGURATION_AND_DATABASE.md`, `DEVELOPER_AND_TESTING_GUIDE.md`, `OPERATIONS_AND_RUNBOOK.md`, `PROTOCOL_AND_CLIENT.md`, `SECURITY_AND_COMPLIANCE.md`, `adr/` (CLIENT-1…12, DEPTH-1…3, MOD-7…9, NET-OPT, P14-FIX-1, REM-5, WP-0.2…11), `ai-roadmap/` (TRACKER.yaml, Playbook, Standards, Bug-Matrix, Parity-Harness, Phase-Roadmap, Topologie), `superpowers/`
129|129|129|
130|130|130|### Skills (`.agents/skills/`)
131|131|131|`ai-micro-step-workflow`, `mariadb-sqlx-resilience`, `rathena-dual-source-gameplay`, `rodecomp-protocol-parity`, `rust-enterprise-zero-cheat-gates`, `yggdrasil-admin-panel-and-ops`
132|132|132|
133|133|133|---
134|134|134|
135|135|135|## 6. Security-Hardening (verifiziert)
136|136|136|- `server_id`-HMAC-Fix (Inter-Server Auth Login ↔ Char ↔ Map gegen Account-Spoofing, WP-14.2)
137|137|137|- Admin-Panel: CSRF-Schutz, Security-Header, Audit-Logging mit `correlation_id` (WP-14.8)
138|138|138|- Fuzz-Harnesses für Packet-Decoder (proptest >= 10.000 randomisierte Inputs, WP-14.10)
139|139|139|- Client: echte Schannel-Zertifikatsprüfung + SHA-256 Pinning (WP-14.14 / 0013), `0xFFFF`-Bounds-Check (0011), Obfuscation-Keys auditiert (WP-14.12), Memory-Safety SlotMap statt Raw Pointer (WP-14.13)
140|140|140|- Keine Secrets im Repo (`.env` gitignored, nie commiten)
141|141|141|
142|142|142|---
143|143|143|
144|144|144|## 7. Release & github-clean
145|145|145|- `master` = Entwicklungszweig (Arbeitszweig, hier committieren). **Nicht auf `github-clean/main` pushen.**
146|146|146|- `github-clean`: echter 1-Commit-Orphan (`git rev-list --count HEAD == 1`), auf `main` gepusht, trackt `origin/main`
147|147|147|- Release-Paket: `dist/Yggdrasil/server/` (9 `.exe`, keine `.env`, keine Quelldateien, keine `.obj/.pdb/.log`) + Client `Yggdrasil.exe` + Launcher
148|148|149|- Vor jedem Commit: `powershell -ExecutionPolicy Bypass -File .\scripts\check_gates.ps1` → **ALL GATES PASSED** (Exit 0)
149|149|150|- Conventional Commits, SemVer `MAJOR.MINOR.PATCH`, `CHANGELOG.md` (Added/Changed/Fixed/Security)
150|150|151|
151|151|152|---
152|152|153|
153|153|154|## 8. Offene / Optionale Next Steps
155|155|156|- Live-Playtest mit `data.grf` gegen RODecomp.exe (E2E: Login → Char-Create → Spawn → Combat → Relog)
156|156|157|- Smoke-Check für alle Server-Ports + `/healthz` / `/readyz` / `/metrics` automatisieren (`scripts/start_servers.ps1` deckt aktuell nur die 4 HTTP-Health-Ports ab)
157|157|158|- GitHub Actions CI-Pipeline aktivieren (`.github/workflows/ci.yml` existiert, Windows-latest)
158|159|160|
159|160|161|---