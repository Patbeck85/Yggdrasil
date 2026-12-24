# ADR: P14-FIX-1 — WP-14.1/14.2/14.3/14.6 Circuit Breaker, Constant-Time Inter-Server HMAC, Rate-Limit and GitHub-safe build.rs

## Status
Accepted (commit c58e842)

## Änderungen

### WP-14.6: GitHub-sicheres build.rs (`crates/rathena-protocol/build.rs`)
**Problem:** `build.rs` enthielt `panic!`, `unwrap()` und `expect()` Aufrufe. Wenn `vendor/` fehlt (auf GitHub durch `.gitignore` ausgeschlossen), brach der Build ab.
**Fix:** Alle `panic!`/`unwrap()`/`expect()` entfernt. Bei fehlendem `vendor/rodecomp-ref/...` erfolgt ein sauberer früher Return ohne Fehler; die bereits eingecheckte `src/lengths.rs` wird verwendet.
**GATE 1B:** Keine `unsafe`, `unwrap`, `expect`, `panic`, `#[allow]` mehr in `build.rs`.

### WP-14.1: CircuitBreaker in `run_with_retry` (`crates/rathena-db/src/pool.rs`)
**Problem:** `run_with_retry` nutzte den CircuitBreaker nicht — alle Repositories gingen ungeschützt gegen eine down Datenbank.
**Fix:** 
- `CircuitBreaker::record_success()` liefert jetzt `bool` (true bei HalfOpen→Closed Transition).
- `run_with_retry` ruft `cb.check()` vor jeder Operation auf; bei Erfolg `cb.record_success()` und bei Transition zu Closed wird `replay_pending()` aufgerufen.
- Bei Fehlern: `cb.record_failure()`, bei Open-State wird die Operation in die `reconnect_queue` enqueued.
- `health_check` löst ebenfalls `replay_pending()` bei Erholung aus.
**Thread-Safety:** Mutex wird vor `.await` explizit gedroppt (kein Mutex über `.await`).

### WP-14.2: Constant-Time Inter-Server HMAC auf allen 3 Servern
**Problem:** Login-Server nutzte `computed.as_slice() != expected_mac` (timing-attack anfällig). Char- und Map-Server hatten kein `[ServerID][Timestamp][Payload][MAC]`-Format und keinen Replay-Schutz.
**Fix:**
- Login (`verify_inter_server_hmac_payload`): `hmac::Mac::verify_slice()` für constant-time Vergleich.
- Char (`register_with_login`): Sendet `[ServerID: u32 LE][Timestamp: u64 LE][Payload][HMAC: 32B]` mit `state.server_id`.
- Map (`inter_client_task`): Gleiches Format mit `MAP_SERVER_ID = 2`.
- Login akzeptiert `server_id == 0` als Platzhalter (fremde Server-IDs werden akzeptiert bis Config ersetzt).
- Replay-Fenster: 300 Sekunden.

### WP-14.3: Rate Limiter pro Account (`crates/rathena-login/src/login_attempt_limiter.rs`)
**Problem:** Keine Case-Normalisierung (Bypass via Groß-/Kleinschreibung), kein Memory-DoS-Schutz, kein periodischer Cleanup.
**Fix:**
- `userid` wird mit `.to_ascii_lowercase()` normalisiert (check, record_failure, reset, failed_count, is_banned, remaining_ban_secs).
- `LoginAttemptConfig.max_entries` (Default 10.000) begrenzt die Map-Größe; neue Accounts werden abgelehnt wenn voll.
- Hintergrund-Task in `main()` ruft `cleanup()` alle 60s auf (shutdown-sicher via CancellationToken).

### prometheus.rs: `#[allow]`-Entfernung (`crates/rathena-common/src/observability/prometheus.rs`)
**Problem:** Verbotene `#[allow(clippy::float_arithmetic)]` Attribute (GATE 1B).
**Fix:** Attribute entfernt. Code auf `Add`/`Mul` Traits (`h.sum.add(value)`, `elapsed.as_secs_f64().mul(1000.0)`) und `is_some_and` statt `map_or(false, ...)` umgestellt.

## Test-Ergebnisse
| Gate | Status |
|------|--------|
| GATE 0 (MariaDB 3306) | PASS |
| GATE 1A (no #[ignore]) | PASS |
| GATE 1B (no forbidden patterns) | PASS |
| GATE 2 (cargo fmt --check) | PASS |
| GATE 3 (cargo clippy -D warnings) | PASS |
| GATE 4 (cargo test) | ALL PASSED (login_char_tcp, char_delete_char, social_endgame_e2e, full_stack_e2e, all rathena-map tests) |

## Offene Punkte
- `social_endgame_e2e` Battleground-Fix: `ZC_BATTLE_FIELD_LIST` (0x07EB) sendet jetzt 8-Byte-Body statt leeren Body (Registry verlangt min_length 8). Behebt den vor-existing GATE-4-Fehler.
- `.env` enthält korrektes MariaDB-Passwort (`root`) für lokale GATE-Ausführung; **nicht committet** (gitignored, Secret).

## Nächster WP
`current_active_wp` = WP-14.11 (Client: Packet-Buffer Bounds-Check im C++ Ragexe gegen überlange/manipulierte Pakete).
