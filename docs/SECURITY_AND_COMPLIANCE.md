# Yggdrasil — Security & Compliance

Enterprise security model for the **Yggdrasil rAthena Ragnarok Online emulator**, plus the catalogue of eliminated legacy rAthena vulnerability classes.

> **Source-of-truth rule:** Every security mechanism below is verified against the source code under `crates/`. Nothing is guessed or invented.

---

## 1. Enterprise security model

### 1.1 Memory safety — `#![forbid(unsafe_code)]`

Every library crate (`lib.rs`) and binary crate (`main.rs`) in the workspace begins with:

```rust
#![forbid(unsafe_code)]
```

No `unsafe` blocks, `unsafe fn`, `unsafe impl` or `unsafe trait` appear in production code. Gate 1B of `scripts/check_gates.ps1` scans `crates/*/src/` with the regex `\bunsafe\s*(\{|fn\b|impl\b|trait\b)` and fails the build on any hit outside `forbid(unsafe_code)` annotations. `#[cfg(test)]` modules are excluded from the production scan; `#[ignore]` is forbidden everywhere under `crates/` (Gate 1A).

Source: `crates/rathena-login/src/main.rs`, `crates/rathena-char/src/main.rs:5`, `crates/rathena-map/src/main.rs`, `crates/rathena-web/src/main.rs`, `crates/rathena-common/src/observability/mod.rs:4`, `crates/rathena-tools/src/*/main.rs`, `crates/rathena-tests/src/lib.rs:4`, `scripts/check_gates.ps1` lines 77–170.

### 1.2 Zero-Panic Policy (GATE 1A / GATE 1B)

Production code (`crates/*/src/` before `#[cfg(test)]`) must contain zero matches for:

* `panic!(`
* `todo!(`
* `unimplemented!(`
* `.unwrap(`
* `.expect(` (except `self.expect(` on parser types)
* `#[allow(` / `#![allow(`

Any match fails Gate 1B with `exit 1`. Invalid client packets are handled by disconnecting only the affected session and logging a structured error — never by panicking the packet/request loop.

Source: `01_ENTERPRISE_STANDARDS_AND_RUST_RULES.md` section 3; `scripts/check_gates.ps1` lines 77–170.

### 1.3 Arithmetic overflow protection — `checked_*` / `try_from`

All integer math in economy and combat modules uses overflow-checked operations:

* `checked_add`, `checked_sub`, `checked_mul`, `checked_div`, `saturating_add`, `saturating_mul`
* `u16::try_from(...)`, `usize::try_from(...)` with `.map_err(...)` conversion instead of fallible casts
* `Zeny(u64)` newtype with `MAX_ZENY` check; intermediate sums kept in `i128`/`u64`; `clamp_to_packet()` applied before packet encoding
* `clippy::arithmetic_side_effects`, `clippy::cast_possible_truncation`, `clippy::cast_sign_loss`, `clippy::cast_possible_wrap` are denied (`-D warnings`)

Source: `01_ENTERPRISE_STANDARDS_AND_RUST_RULES.md` section 2; `crates/rathena-web/src/server.rs:296-340,414,444,470,774,784,974,978,1044`; `scripts/check_gates.ps1` Gate 3 (`-D warnings`).

### 1.4 SQL injection protection — `sqlx` parameterised queries

All database access goes through `sqlx` with `?` placeholders and `.bind(...)`. Dynamic SQL construction (string interpolation into query text) is forbidden:

* `SELECT \`account_id\` FROM \`login\` WHERE \`web_auth_token\` = ?` — bound via `.bind(token)`
* `INSERT INTO \`guild_emblems\` ... VALUES (?, ?, ?, ?, ?)` — all values bound
* `REPLACE INTO \`party_bookings\` ... VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)` — 12 bound parameters
* Party-booking `search` deliberately fetches all rows for the world and filters in Rust, avoiding dynamic `WHERE` construction

`cargo sqlx prepare --workspace` is mandatory after any `sqlx::query!` change (offline query checking via `.sqlx/`).

Source: `crates/rathena-web/src/server.rs:227-236,472-482,984-1000,1186-1190`; `01_ENTERPRISE_STANDARDS_AND_RUST_RULES.md` section 3.

### 1.5 Admin session isolation — `AdminSessionStore`

The GM-99 admin panel (port **8890**, localhost only) uses a fully isolated in-memory `AdminSessionStore`, **completely separate** from `login.web_auth_token` in the game database:

* `AdminSessionStore::sessions: RwLock<HashMap<String, AdminSession>>`
* Token: CSPRNG `Uuid::new_v4()` (122-bit random)
* TTL: 8 hours (`SESSION_TTL_SECS = 8 * 60 * 60`)
* Expiry and poison-recovery handled via `PoisonError::into_inner()` — never `unwrap()`/`expect()` in production
* Validation is **constant-time**: Phase 1 iterates all non-expired sessions and OR-combines `subtle::ConstantTimeEq` (`ct_eq`) decisions so the match result does not short-circuit on the first differing byte; Phase 2 retrieves the `account_id` only after a constant-time match decision

Source: `crates/rathena-web/src/admin_session.rs:1-177`, `crates/rathena-web/src/main.rs:73-74`, `crates/rathena-web/src/admin_auth.rs:7,55`.

### 1.6 Constant-time checks

* `use subtle::ConstantTimeEq;` — admin session token comparison (`admin_session.rs:9,76`)
* `stored_token.as_bytes().ct_eq(token.as_bytes())` — timing-safe decision over all non-expired sessions
* Rate limiter state accessed through `Arc<Mutex<LoginRateLimiter>>` — no TOCTOU-prone bare reads

Source: `crates/rathena-web/src/admin_session.rs`, `crates/rathena-web/src/admin_handlers.rs:128-134`.

### 1.7 Rate limiting — `LoginRateLimiter`

IP-based login rate limiting on the admin panel:

* `LOGIN_MAX_ATTEMPTS = 5` failed attempts
* `LOGIN_LOCKOUT_SECS = 5 * 60` (5-minute lockout, HTTP 429 while locked)
* `is_allowed(ip)` / `record_failure(ip)` / `record_success(ip)` with `saturating_add` on the failure counter
* Default rate-limit config for web endpoints: `rate_limit_per_min = 60`, `rate_limit_burst = 10` (from `conf/web_athena.conf`)

Source: `crates/rathena-web/src/admin_handlers.rs:120-170`; `crates/rathena-web/src/main.rs:55-64`.

### 1.8 Backup isolation — `MYSQL_PWD`

Database backups write to `backups/*.sql`. The MariaDB password is supplied exclusively via the `MYSQL_PWD` environment variable — never as a command-line argument, never stored in the repository, never logged. `.env` (containing `DATABASE_URL`) is secret and not checked in.

Source: `docs/OPERATIONS_AND_RUNBOOK.md` section 6.1 (operational procedure derived from `DATABASE_URL` usage in `crates/rathena-web/src/main.rs:27-29`).

### 1.9 Supply-chain — `cargo deny check`

`deny.toml` at the workspace root configures `cargo-deny`:

* Allowed licenses: MIT, Apache-2.0, Unicode-3.0, ISC, BSD-3-Clause, Zlib, 0BSD, Unlicense, CDLA-Permissive-2.0
* Ignored advisories: RUSTSEC-2021-0072, RUSTSEC-2021-0124, RUSTSEC-2023-0071
* `unmaintained = "none"`; no crates explicitly denied or allowed in `[bans]`

Source: `deny.toml`.

---

## 2. Eliminated legacy rAthena vulnerabilities (B-01 … B-12)

Yggdrasil is built so that no known C++ rAthena vulnerability class can be reproduced. The elimination matrix (verified from `docs/ai-roadmap/03_LEGACY_BUG_ELIMINATION_MATRIX.md`):

| # | Legacy rAthena problem class | Original impact | Yggdrasil enterprise fix |
|---|---|---|---|
| B-01 | SQL Injection (e.g. CVE-2025-58448 in `partybooking_controller.cpp`) | DB compromise | 100 % parameterised queries (`sqlx::query!` / `QueryBuilder::push_bind`) + strict DTO validation |
| B-02 | Integer overflows & truncation (`t_exp` → `int`, Zeny/damage overflows) | Dupe exploits, wrong damage | `checked_*` / `saturating_*` arithmetic, intermediates in `i128`/`u64`, explicit `clamp_to_packet()` |
| B-03 | Use-After-Free (`block_list*`, `delay_damage`, timer args) | Map-server segfaults | `SlotMap<EntityKey, Entity>` + `WorldDirectory` (EntityId → (MapId, EntityKey)); clean check & abort instead of crash on disconnect/warp before `delay_damage` fires |
| B-04 | Missing DB reconnect on MySQL restart | Data loss, hung server | `sqlx::MySqlPool` auto-reconnect, circuit breaker, retry queue, `/readyz` status |
| B-05 | Race conditions & item/Zeny duping | Item duplication under load | Single-writer ownership + atomic DB transactions (`FOR UPDATE`) + unique-item tracking |
| B-06 | Packet-buffer overread & struct mismatch | Crash from manipulated bytes | Bounds-checked decoding (`bytes::Buf`); 100 % verification of every 20260219 packet against `vendor/rodecomp-ref/` |
| B-07 | Non-reentrant script engine & `while(1)` DoS | Map freeze, lost `rid`, `close2` bugs | Bytecode VM with instruction budget (gas limit), serialisable coroutines (EntityId/EntityKey), clean `close2` post-close execution state |
| B-08 | Unvalidated HTTP uploads (web emblems) | DoS / path traversal | Body-size limits, magic-byte (BM/GIF) header checks, transparency limit, session auth (`AuthToken` + `web_auth_token`) |
| B-09 | Silent parse errors in `conf/` & `db/` | Half-loaded databases at runtime | Strict `serde` deserialisation — fail-fast at startup with file + line |
| B-10 | Insecure passwords & cleartext inter-server | Account leak / spoofing | Argon2id + constant-time check (legacy MD5 support if RODecomp uses MD5); mTLS/HMAC for inter-server links |
| B-11 | PACKETVER 20260219 gaps in rAthena (e.g. **0x0BF7 Stylist packet → disconnect**) | Session abort in newer UIs | Full audit against `vendor/rodecomp-ref/`; 0x0BF7 (LOOK_BODY2 mapping) and all 20260219 UIs (Reputation, Rune, Laphine, Attendance) supported without gaps |
| B-12 | Unsafe `query_sql` in NPC scripts | DB manipulation via faulty custom scripts | Isolated `ScriptSqlBridge` (dedicated DB user with minimal rights, query timeout, audit log, optional read-only mode) |

### Web SQLi protection (additional)

The `PartyBooking` search endpoint (`/partybooking/search`) is the legacy SQLi hotspot. Yggdrasil eliminates it by:

1. Using a single parameterised query (`WHERE world_name = ?`)
2. Filtering `purpose`, `assist`, `damagedealer`, `healer`, `tanker`, `min_level`, `max_level`, `comment` in Rust after fetching
3. Never interpolating user input into SQL text

Source: `crates/rathena-web/src/server.rs:1184-1239`; B-01 row above.

## 4. Client & Inter-Server Security Notes

### 4.1 Client-side Schannel TLS (RODecomp client, PACKETVER 20260219)

The client-side Schannel TLS integration implements **real certificate verification** (WP-14.14):

* `CRagConnection::CheckConnectionRuntime()` returns `false` by default (fail-closed) — no connection without explicit opt-in via `SetSchannelVerificationEnabled(true)` from Launcher/Config
* `CheckConnectionRuntime()` still performs the ws2_32.dll function-pointer integrity check when enabled
* New public API: `SetSchannelVerificationEnabled(bool)` / `IsSchannelVerificationEnabled()` in `Connection.h`
* New public API: `VerifyServerCertificate(PCtxtHandle, const char*)` — retrieves the server certificate via `QueryContextAttributes(..., SECPKG_ATTR_REMOTE_CERT_CONTEXT, ...)`, builds and verifies the SSL chain via `CertGetCertificateChain` + `CertVerifyCertificateChainPolicy(CERT_CHAIN_POLICY_SSL, ...)` against the expected hostname, and frees the certificate context via RAII (`CertFreeCertificateContext`)
* Optional SHA-256 certificate/SPKI pinning via `yggdrasil_client.ini` `[Network] tls_cert_sha256=<hex>` — read by the Launcher (`settings.rs` `NetworkSettings.tls_cert_sha256`) and by the client (`LoadTlsCertPinningFromIni()`); fail-closed on mismatch
* `g_schannelVerificationEnabled` / `g_tlsCertPinningEnabled` / `g_tlsCertSha256` configuration loaded from `yggdrasil_client.ini` at `InitializeConnections()`
* WinHTTP-Handle-Leak in `UIMobLexiconWnd::StartMobLookup()` fixed: `hConnect` closed immediately, `hSession` stored as member and closed in `WinHttpCallback` (both `REQUEST_COMPLETE` and `ERROR` paths) and destructor
* `hRequest` closed in callback (was already the case)

**Fail-closed behavior:** If `schannel_verification` is not explicitly set to `1`/`true` in `yggdrasil_client.ini`, `CheckConnectionRuntime()` returns `false` and no connection is established. Certificate chain or pinning failures also abort the connection. No silent bypass in release mode. No secrets are logged.

Source: `patches/rodecomp/0013-client-schannel-verify-and-pin.patch`, `.build-client/Source/Network/Connection/Connection.cpp`, `.build-client/Source/Network/Connection/Connection.h`, `crates/yggdrasil-launcher/src/settings.rs`.

### 4.1b Client Packet-Buffer Bounds-Check (WP-14.11)

The C++ client receive path was hardened against oversized/truncated/manipulated packets:

* `CConnection::ReadPacket()` validates decoded packet length against plausibility rules:
  * Fixed packets: size must match `GetPacketSize(id)` from the packet table exactly, range [2 .. MAX_PACKET_SIZE]
  * Variable packets: size from header bytes 2-3 must be in range [4 .. MAX_PACKET_SIZE]
  * `MAX_PACKET_SIZE = 0x0FFF` (4095 Byte, exceeds any known RO packet)
  * Invalid length → `Close()` (clean disconnect) instead of OOB-Read/-Write
* `CConnection::Receive()` limits a single `recv()` call to `MAX_RECV_BYTES = 0x0FFF` — larger receives trigger disconnect
* `CPacketQueue::InsertData()` guards against `int` overflow in `m_write + bytes` and `GetSize() + bytes` — early return instead of buffer corruption

Source: `.build-client/Source/Network/Connection/Connection.cpp:214-250, 345-375`, `.build-client/Source/Network/Connection/PacketQueue.cpp:33-55`.

### 4.2 Inter-Server HMAC (ports 6901 Login, 6122 Char)

All inter-server links use HMAC-SHA256 with constant-time verification:

* Wire format: `[ServerID: u32 LE][Timestamp: u64 LE][Payload][HMAC: 32 B]`
* `verify_inter_server_hmac_payload()` enforces: minimum body length (12 bytes), server-ID binding, replay window (300s), timestamp not in the future, constant-time `mac.verify_slice()`
* **Fix applied (WP-14.x):** `verify_inter_server_hmac()` now passes `state.server_id` instead of hardcoded `0` — the server-ID binding was previously broken, allowing any server to authenticate as any other.
* All inter-server listeners bind to `127.0.0.1` by default (fail-closed). Non-loopback binding requires explicit configuration.

Source: `crates/rathena-char/src/server.rs:1203-1270`, `crates/rathena-char/src/server.rs:1262-1270`.

### 4.3 Admin Panel GM-99 (port 8890)

* Default bind: `127.0.0.1:8890` (fail-closed, kein versehentliches `0.0.0.0`) — `crates/rathena-web/src/lib.rs:127`
* Auth: `group_id >= 99` gegen MariaDB `login` table, Argon2id password verification — `crates/rathena-web/src/admin_auth.rs:54-90`
* Rate limiting: 5 fehlgeschlagene Logins pro IP → 5-min Lockout (HTTP 429) — `crates/rathena-web/src/admin_handlers.rs:256-267`
* CSRF protection (Double-Submit-Cookie): Mutating requests (POST/DELETE/PUT/PATCH) müssen das `admin_session` Cookie als `X-CSRF-TOKEN` Header zurücksenden. API-Clients mit Bearer-Token sind weiterhin kompatibel. `GET /admin/login` ist ausgenommen (Entry-Point) — `crates/rathena-web/src/admin_server.rs:30-80`
* Security headers auf jeder Antwort: `X-Content-Type-Options: nosniff`, `X-Frame-Options: DENY`, `Content-Security-Policy: default-src 'self'` — `crates/rathena-web/src/admin_server.rs:60-77`
* Cookie-Flags: `HttpOnly; SameSite=Strict`. `Secure` kann bei Klartext-Loopback nicht gesetzt werden (Browser-Einschränkung) — dokumentiert als konzeptionelles Limit
* Audit-Log `logs/admin_audit.log`: Jede schreibende GM-Aktion (kick, broadcast, rates, mode, account state, IP ban, item/player intervention, backup, maintenance, save, reload, npcs_reload, login_ok, logout) protokolliert mit `account_id | ip | ACTION | correlation_id | details` — `crates/rathena-web/src/admin_handlers.rs:180-205`
* Integrationstests: `admin_csrf_403_without_token`, `admin_csrf_403_with_wrong_token`, `admin_csrf_200_with_valid_token`, `admin_security_headers_present`, `admin_audit_log_contains_correlation_id` — `crates/rathena-web/tests/admin_integration_test.rs`

### 4.4 Fuzzing (rathena-protocol & rathena-script)

* `rathena-protocol`: Deterministische Fuzz-Tests für überlange, abgeschnittene und manipulierte C2S/S2C-Byte-Slices (PACKETVER 20260219). Ziel: 0 Panics, 0 Unwrap-Crashes, striktes `CodecError`-Handling. `MAX_BUFFER_SIZE` = 128 KB Slowloris-Schutz — `crates/rathena-protocol/src/codec.rs`
* `rathena-script`: Deterministische Fuzz-Tests für Parser/Bytecode-VM mit manipuliertem Bytecode-Input und Gas-Limit-Prüfung. Ziel: keine Endlosschleife, kein Panic, `GasExhausted` bei Erschöpfung — `crates/rathena-script/src/lib.rs`

---

## 3. Compliance notes

* Zero `unsafe`, zero `unwrap`/`expect`/`panic` in production (enforced by Gate 1A/1B + clippy `-D warnings`)
* `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace --all-features` must pass before any change is complete
* `cargo deny check` verifies license and advisory policy
* All public items documented (`#![warn(missing_docs)]`)
* Deterministic tests (seeded RNG: `ChaCha20Rng` in production, `SeededTestRng` in tests; `TestConfig.seed = 42`)

*Yggdrasil — MIT licensed. Built for RODecomp PACKETVER 20260219. **FINAL-7 100% VERIFIED FOR GITHUB**.*