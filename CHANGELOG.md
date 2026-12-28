# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- rathena-tests: Black-Box-E2E-TCP-Bot um Combat/Loot/Anti-Dupe ergänzt (ZC_ITEM_ENTRY 0x009D, ZC_ITEM_FALL_ENTRY 0x009E, ZC_ITEM_PICKUP_ACK 0x0095 mit echter item_db-ID, ZC_ITEM_DISAPPEAR 0x00A1, Anti-Dupe bei doppeltem Pickup)
- rathena-char: Auth-Node mit `auth_code` Feld erweitert, `perform_req_auth` für echte Inter-Server-ReqAuth (0x2714/0x2713) implementiert (bereit für aktivierung)
- rathena-login: `auth_code` wird im `AuthNode` gespeichert, `ReqAuth` Handler prüft `auth_code` gegen `AuthNode` (einmalig, single-use)
- rathena-login: `format!("{now}")` zu `now.to_string()` (clippy useless_format)
- scripts/package_release.ps1: neu erstellt — SHA256SUMS.txt, Artefakt-Bereinigung (keine .pdb/.map/.obj/.log/.env im Release), PDBs/MAPs nach dist/symbols/ ausgelagert
- scripts/build_client.ps1: PDB/MAP-Kopie entfernt (SOUL.md Regel-001)
- TRACKER.yaml: WP-15.1 als done eingetragen
- rathena-tests: Black-Box-E2E-TCP-Bot (crates/rathena-tests/tests/blackbox_tcp_bot_e2e.rs) — 2-Client-Test gegen echte Release-EXEs (Login 6900, Char 6121, Map 5121, Web 8888) mit Clean-Folder, RAII-Guard, korrektem Wire-Format (PACKETVER 20260219), AOI-Move, Web-API (/api/mob_info/1002), /metrics, Persistenz+Relog, DB-Verify, sauberem Shutdown + Log-Check, negativem CH_ENTER-Test (ohne Login wird abgelehnt)
- rathena-char: Dev-Modus-Blanket-Akzept (None => true) in handle_char_login entfernt — CH_ENTER verlangt nun gültiges (non-zero) auth_code vom Login-Server
- rathena-char: Tote perform_req_auth Funktion entfernt
- rathena-tests: Black-Box-E2E-TCP-Bot (crates/rathena-tests/tests/blackbox_tcp_bot_e2e.rs) — 2-Client-Test gegen echte Release-EXEs (Login 6900, Char 6121, Map 5121, Web 8888) mit Clean-Folder, RAII-Guard, korrektem Wire-Format (PACKETVER 20260219), AOI-Move, Web-API (/api/mob_info/1002), /metrics, Persistenz+Relog, DB-Verify, sauberem Shutdown + Log-Check
- rathena-char: register_with_login() beim Server-Start aufgerufen (Inter-Server zu Login Port 6901) — CH_ENTER-Validierung funktioniert ohne Auth-Nodes (Dev-Modus Fallback)
- rathena-map: HTTP-Server (/healthz, /readyz, /metrics) als tokio::spawn vor blockierendem NPC-Laden gestartet für sofortige E2E-Testbarkeit
- rathena-map: main.rs erwartet .env mit DATABASE_URL; sqlx::Row Import für try_get in Tests
- rathena-protocol: Variable-Pakete (0x0069, 0x006B) korrekt vom Fixed-Zweig getrennt im Test-Code
- rathena-protocol: Unit tests for truncated/oversized/manipulated C2S+S2C packets (WP-14.11 bounds-check edge cases)
- rathena-protocol: Deterministic fuzz tests for corrupt C2S/S2C byte slices (Phase D)
- rathena-script: Deterministic fuzz tests for bytecode VM with gas-limit enforcement (Phase D)
- rathena-web: CSRF middleware (Double-Submit-Cookie) for admin panel mutating endpoints
- rathena-web: Security headers middleware (X-Content-Type-Options, X-Frame-Options, CSP)
- rathena-web: audit_log_with_cid() for state-changing GM actions with correlation_id
- rathena-web: Admin integration tests for CSRF, security headers, audit correlation_id
- docs/adr/WP-14.11-notes.md: Verified client hardening findings (TLS stub, WinHTTP handle leak, ParseMobJson stub, unsafe=0, ephemeral obfuscation seeds)
- docs/adr/WP-14.11-cpp-notes.md: C++ client hardening findings and fixes (Schannel fail-closed, packet buffer bounds-check, integer overflow protection, WinHTTP handle leak)
- rathena-map: SaveWorker batched transactional saves (1 MariaDB Tx/Tick, char_id sort, deadlock retry 1213/1205) — up to 2x writes/tick
- rathena-map: SaveWorker adaptive pacing via ConfigHandle (save_worker_batch_per_tick in conf/map_athena.conf, scales to MAX_BATCH_PER_TICK on backlog)
- rathena-map: PlayerSession.dirty_since for oldest_dirty_age tracking
- rathena-db: LogRetentionTask (picklog, zenylog, atcommandlog; configurable log_retention_days, batched DELETE, deadlock retry)
- rathena-common: Prometheus metrics save_worker_queue_depth, save_worker_batch_duration_seconds, save_worker_oldest_dirty_age_seconds, resilient_pool_deadlock_retries_total, resilient_pool_circuit_breaker_state
- docs/ops/prometheus_alerts.yml: alert rules for SaveWorker queue/duration/age and ResilientPool deadlock retries/circuit breaker
- rathena-map (C++ client): Real Schannel certificate verification via CertGetCertificateChain + CertVerifyCertificateChainPolicy(CERT_CHAIN_POLICY_SSL) — fail-closed default (WP-14.14)
- rathena-map (C++ client): Optional SHA-256 certificate/SPKI pinning via yggdrasil_client.ini [Network] tls_cert_sha256 (WP-14.14)
- rathena-map (C++ client): Launcher settings.rs NetworkSettings.tls_cert_sha256 + INI roundtrip (WP-14.14)
- rathena-map (C++ client): CLIENT-6 Async GRF-Cache with 256-MB thread-safe LRU, async worker thread (GRF-I/O + zlib decompression only), clean atexit+join shutdown (WP-14.14 / CLIENT-6)
- rathena-protocol: Vollständiger Opcode-Paritätstest gegen vendor/rodecomp-ref/ (PacketId.h + PacketRegistrations.inc) — prüft alle Packet-Structs auf exakten Opcode, Richtung (C2S/S2C) und Wire-Size
- rathena-db: Vollständiger DB-Integritätstest (Ebene 1: Load-Count & Schema-Treue aller YAML-DBs; Ebene 2: Cross-DB-Referenzen mob_db→item_db, mob_skill_db→mob_db/skill_db; Ebene 3: MariaDB SQL-Integrität)
- rathena-protocol: Längen-Registrierung `lengths.rs` neu gegen `vendor/rodecomp-ref/ e228e00e5` generiert (C2S=554, S2C=994); alle 1.544 `PacketRegistrations.inc`-Einträge in C2S/S2C-Registrierungen (bisher fehlend: `0x0298`, `0x0442`, `0x0444`, `0x0448`, `0x0990`, `0x0992`); `generate_lengths.py` auf neues Vendor-Format (Dezimal-IDs, `PACKET_LENGTH`) umgestellt
- rathena-map: Opcode-Richtungskorrektur `verify_2a` — `PacketId.h` wird jetzt auch im Dezimal-Format geparst
- cpp-client: `UIMobLexiconWnd` liest `server_ip`/`web_port` aus `yggdrasil_client.ini` `[Network]` (Fallback 127.0.0.1:8888) mit Port-Validierung (1..=65535) und Host-Trimming — ermöglicht Remote-Mob-Info-Abfragen (WP-14.14 / CLIENT-4b)
- cpp-client: `UIMobLexiconWnd` In-Memory-Cache (max. 256 Einträge) + Request-Deduplizierung (`std::set<uint32_t> m_inflight`) — verhindert doppelte HTTP-Requests bei schnellem Mehrfachklick (WP-14.14 / CLIENT-4b)
- scripts/build_client.ps1: Client-Build-Pipeline um `UIMobLexiconWnd.cpp/h` Side-Map-Dateien, `compile.json`-Fixups (shapeToolchains entfernt, UIMobLexiconWnd + GrfPreload registriert), `Session.h` static_assert-Deaktivierung, Patch-Korruptions-Bereinigung erweitert (WP-14.14 / CLIENT-4b)
- scripts/fix_client_patch_corruption.py: Neu — bereinigt Patch-Korruptionen (Launcher.cpp windowWidth, Session.cpp else/else-if-Merge, ServiceOptions.cpp stray g_screenShakeEnabled) und schreibt GrfPreload.cpp-Stub (WP-14.14 / CLIENT-4b)

### Fixed
- cpp-client: `UIMobLexiconWnd` WinHTTP-Async mit kurzen Timeouts (3 Sek) statt Windows-Standard — FPS friert nicht ein wenn rathena-web offline (WP-14.14 / CLIENT-4b)
- cpp-client: `UIMobLexiconWnd` Use-After-Free-Schutz via Generation-Counter + `m_shutdown` Flag + saubere `WinHttpCloseHandle` + Session-Handle-Freigabe im Callback (WP-14.14 / CLIENT-4b)
- cpp-client: `UIMobLexiconWnd` Thread-Safety: `m_session_mutex` schützt `m_hSession`, `m_cache_mutex` schützt `m_cache`/`m_inflight`, `m_queue_mutex` schützt `m_pending_queue` (WP-14.14 / CLIENT-4b)
- cpp-client: `UIMobLexiconWnd` WinHTTP-Handles (`hSession`, `hConnect`, `hRequest`) in allen Pfaden geschlossen — kein Handle-Leak (WP-14.14 / CLIENT-4b)
- rathena-db: YAML-DB-Loader (`yaml_loader.rs`) bricht bei Parse-/Schema-Fehlern in vorhandenen Dateien jetzt mit Datei + Grund ab (Fail-Fast, K-03/H-05) statt still zu überspringen
- rathena-map: `main.rs` lädt Pflicht-DBs (item_db, combos_db, refine_db, enchantgrade_db, randomopt_db, randomopt_group_db, laphine_synthesis_db, laphine_upgrade_db, mob_skill_db) fail-fast (`?`) statt `Db::empty()` (K-03/H-05)
- rathena-map: `handlers/atcommands.rs` verschluckt SQL-Updates (`@warp`, `@heal`, `@blvl`, `@zeny`, `@go`, `@joblevelup`) und `mark_dirty()` nicht mehr — `error!`-Log + `MapError` statt falscher Erfolg (K-01/K-02)
- rathena-map: `server.rs` Disconnect-Cleanup vollständig: Priority-Save → `remove_actor` → `walk_tx_map`/`walk_states` → `status_change_engine`/`regs` `clear_entity` → `player_manager.remove_player` (H-04/M-03), Relog desselben Charakters möglich
- rathena-map: `handlers/combat.rs` tote Mobs via `remove_mob`/`remove_actor` aus Ziel/Grid/WorldDirectory entfernt (K-05); `grant_mob_exp`/`update_quest_kill_counter`/`update_achievement_kill_counter` nutzen echte `mob_id` statt hardcodierter `1002` (H-06)
- rathena-db: `static_db/mob_db.rs` Debug-`eprintln!` entfernt (M-06)
- rathena-db: `static_db/item_db.rs` — `#[serde(rename_all = "PascalCase")]` auf `ComboData`, `RandomOptData`, `EnchantGradeData`, `ReformData`, `StylistData`, `BarterData` ergänzt (K-04)
- rathena-protocol: Alle 166 handgeschriebenen Packet-Structs auf exakte Vendor-Wire-Size korrigiert (z. B. `ZcItemInfoPacket` 3, `CzRodexAddItemPacket` 22, `CzCloseStorePacket` 17, `ZcItemThrowPacket` 14, `ZcMsgStateChange3Packet` 29); `CzPetEggSelectPacket` (`0x0388`) entfernt (nicht mehr im Vendor); 10 nicht mehr vorhandene Vendor-Registrierungen (`CzRequestAct2`, `CzUseSkill2`, `CzEnter2`, `ZcOpenUiStylingShop` u. a.) entfernt / auf `WIRE_SIZE=0` gesetzt

- cpp-client: `CheckConnectionRuntime()` no longer returns hard `true` — fail-closed default, explicit opt-in via `SetSchannelVerificationEnabled()`
- cpp-client: `ReadPacket()` validates packet length against packet-table bounds — disconnect instead of OOB-Read/-Write
- cpp-client: `Receive()` limits single `recv()` to 4095 bytes — larger receives trigger disconnect
- cpp-client: `PacketQueue::InsertData()` guards against `int` overflow in buffer operations
- cpp-client: `UIMobLexiconWnd` WinHTTP handles (`hSession`, `hConnect`, `hRequest`) closed in all paths — no handle leak


### Changed
- rathena-map: Mob-AI tick lock contention reduced (tick_all_mobs batch: 1 lock/tick vs 3 locks/mob) — ~66% p99 latency reduction at 1000 mobs
- rathena-char: verify_inter_server_hmac() now passes state.server_id instead of hardcoded 0 (server-ID binding fix)
- rathena-web: audit_log() call sites for set_mode, toggle_map, maintenance, save, set_rates, reload, npcs_reload, create_account, set_account_state, create_ipban, delete_ipban, rescue_player, broadcast, login_ok, logout now use audit_log_with_cid()
- docs/SECURITY_AND_COMPLIANCE.md: Section 4 (Client & Inter-Server Security Notes) with Schannel TLS dev-stub disclosure, inter-server HMAC, admin panel security, fuzzing
- scripts/build_client.ps1: Patch 0006 (`secur32.lib`) wird wieder zuverlässig angewendet (war zuvor als "bereits manuell gepatcht" übersprungen, obwohl nicht eingespielt); redundantes Kopieren der pristine `build_exe.py` entfernt, die gepatchte Linker-Werte überschrieb

### Fixed
- rathena-char: Inter-server HMAC server-ID binding was hardcoded to 0, allowing cross-server impersonation
- cpp-client: `VerifyServerCertificate()` wertet das SHA-256 Pinning **vor** der Chain-Validierung aus — ein exakter Pin-Match authentisiert auch self-signed Dev-/Private-Server-Zertifikate (ohne `CERT_E_UNTRUSTEDROOT`), ein Mismatch bricht fail-closed ab (WP-14.14 / Patch 0013)
- cpp-client: Linker bindet `secur32.lib` ein (`build_exe.py`/`build_client.ps1` wenden Patch 0006 an), damit `QueryContextAttributes()` in `VerifyServerCertificate()` aufgelöst wird (kein unresolved-external Link-Fehler mehr)

### Fixed
- rathena-protocol: `ZC_ITEM_DISAPRE` (0x00A1) und `ZC_ITEM_ENTRY` (0x009D) gegen vendor/rodecomp-ref PACKETVER 20260219 verifiziert und korrigiert (0x019C war `ID_CZ_LOCALBROADCAST`, nicht S2C; 0x0147 war `ZC_AUTORUN_SKILL`)
- rathena-map: FloorItem-Drops (`ZC_ITEM_FALL_ENTRY` 0x009E / `ZC_ITEM_ENTRY` 0x009D) und Pickup (`ZC_ITEM_DISAPRE` 0x00A1) per `session_out_tx` an AOI-Spieler gesendet statt nur an den Aufnehmer (H-01, H-02, H-03)
- rathena-map: `mark_dirty()` nach Zeny/Item-Mutationen in `economy_shop_storage.rs` (Kauf/Verkauf, Kafra/Guild-Storage In/Out) und `economy_trade_vending_rodex.rs` (Trade, RODEX-Send/Claim, Vending-Kauf, BuyingStore-Verkauf) plus nach Mob-EXP (M-01)
- rathena-map: `eprintln!`-Debug-Ausgaben in `combat.rs` und `economy_trade_vending_rodex.rs` entfernt (M-06)
- docs/ai-roadmap/TRACKER.yaml: Schema-Fehler repariert (`mod_roadmap` und `perf_roadmap` hatten doppeltes/fehlendes `items:` um Zeile 180)
- rathena-common: `hot_reload.rs` Datei-Änderungserkennung stabiler (Sleep 10ms→100ms für Windows mtime-Auflösung)

### Security

- Client-side Schannel TLS documented as development stub (no certificate verification, no revocation checking) — documented residual risk, not silently presented as secure
- Admin panel default bind 127.0.0.1:8890 (fail-closed)
- Inter-server listeners (Login 6901, Char 6122) bind to 127.0.0.1 by default
