# ADR — WP-1.4: Observability, Metrics & Graceful Shutdown

## Kontext
Work Package WP-1.4 ("Observability, Metrics & Graceful Shutdown", Phase 1, rathena-common).
Neues Subsystem in `rathena-common` — bisher gab es kein Observability-Modul im Codebase.

## Entscheidungen

### Module
- `observability/mod.rs` — `TracingConfig` (JSON-Subscriber via `tracing-subscriber`), `init_tracing()` (einmalig, `AtomicBool`-Guard), `MetricsExporter` Trait + `NoopMetricsExporter` (Platzhalter bis WP-6.1 `rathena-web` den echten Prometheus-Exporter liefert)
- `health/mod.rs` — `HealthStatus` Enum (Healthy/Degraded/Unhealthy mit `severity()` und `worst()`), `HealthChecker` Trait, `CompositeHealthChecker` (schlechtester gewinnt), `StaticHealthChecker` (für Tests/Platzhalter)
- `graceful_shutdown/mod.rs` — `ShutdownCoordinator` (broadcast-Kanal, `subscribe()`, `trigger()` einmalig, `is_shutting_down()`), `spawn_signal_handler()` (SIGTERM via `#[cfg(unix)]`, SIGINT/Ctrl+C cross-platform über `tokio::signal::ctrl_c()`)

### Design-Entscheidungen
- `init_tracing()` ist idempotent-geschützt: zweiter Aufruf liefert `Err(AlreadyInitialized)` (kein Überschreiben des globalen Subscribers)
- `MetricsExporter` ist ein Trait, keine konkrete Implementierung — die HTTP-Exposition (/metrics) kommt erst in WP-6.1 mit `rathena-web` (axum)
- `CompositeHealthChecker::check_all()` liefert `Healthy` wenn keine Checks registriert sind (fail-safe für frühe Startphasen)
- Signal-Handler klont den Coordinator und ruft `trigger()` auf (kein direkter Kanal-Zugriff im Handler)
- Keine `panic!`/`unwrap`/`expect` im Produktionspfad; Mutex/Atomic-Operationen ohne Vergiftungs-Risiko
- Alle `pub`-Items dokumentiert (`missing_docs` unter `-D warnings`)

### Abweichungen zum ursprünglichen Entwurf
- `wait_for_shutdown()` ist eine associated function (kein `self`), da der Receiver consumed wird
- `HealthStatus::Default` via `#[derive(Default)]` + `#[default]` auf `Healthy` statt manuellem `impl Default` (clippy::derivable_impls)
- `tokio` als direkte Dependency in `rathena-common` (Features: `full`, inkl. `signal`)

### Qualitätstore (alle grün)
- `cargo fmt --all -- --check` ✅
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` ✅
- `cargo test --workspace --all-features` ✅ (70 Tests in rathena-common, Workspace-weit alle grün)
- `cargo deny check` ✅ (tokio 0.3.7 Advisories via tokio-test ignoriert: RUSTSEC-2021-0072, RUSTSEC-2021-0124)
- `SQLX_OFFLINE=true cargo check --workspace --all-features` ✅

### Nächster Schritt
TRACKER.yaml: WP-1.4 auf `status: done` mit `commit_sha`, `current_active_wp` auf `WP-1.5` ("Legacy & Modern Crypto").
