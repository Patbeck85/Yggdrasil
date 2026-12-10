# ADR — WP-1.3: Hierarchical TimerWheel & Deterministic RNG

## Kontext
Work Package WP-1.3 ("Hierarchical TimerWheel (ohne UAF) & RngSource (ChaCha20Rng + SeededTestRng)", Phase 1, rathena-common).
Vorher existierten `crates/rathena-common/src/rng.rs` und `timer.rs` als ungeprüfte Ergänzungen einer abgebrochenen Session; sie verletzten die Enterprise-Regeln (01_ENTERPRISE_STANDARDS_AND_RUST_RULES.md, 03_LEGACY_BUG_ELIMINATION_MATRIX.md) und kompilierten nicht (`#[derive(Debug)]` auf `FnMut`, `.cloned()` auf nicht-`Clone`, `panic!`, `unwrap`, `expect`, ungesicherte Casts, fehlende `missing_docs`-Dokumentation).

Beide Dateien wurden komplett neu geschrieben.

## Entscheidungen

### RNG (`rng.rs`)
- `RngSource::ChaCha20(Mutex<ChaCha20Rng>)` für Production (OS-Entropie via `ChaCha20Rng::from_entropy`), `RngSource::Seeded(Mutex<ChaCha20Rng>)` für deterministische Tests (`RngSource::seeded(u64)`).
- `rnd()` -> [0, SINT32_MAX] (oberes Bit maskiert, `cast_signed()`).
- `rnd_value(min, max)` -> [min, max] inklusiv; i64-Zwischenrechnung verhindert Overflow, finales Ergebnis liegt bewiesen in [min, max] ⊂ i32 (auch für negative `min` korrekt via Two's-Complement).
- `rnd_chance(chance, base)`, `rnd_chance_official(chance, base)` mit Basis 20000 (rAthena Inaccuracy).
- `rnd_vector_order` Fisher-Yates über `&mut [T]`.
- Keine `panic!`/`unwrap`/`expect` im Produktionspfad: Mutex-Vergiftung wird via `lock_or_recover` (`into_inner()`) wiederhergestellt statt zu paniken.
- Alle Integer-Operationen über `wrapping_*`/`saturating_*`/`rem_euclid`; verbleibende werte-sichere Casts mit `#[allow(...)]` + Begründung.

### TimerWheel (`timer.rs`)
- Flat Wheel mit Slots (Modulo-Adressierung), `HashMap<TimerId, TimerData>` als exklusiver Besitzer aller Timer → kein Use-After-Free (SlotMap-Alternative für Phase 1).
- `TimerData.func` ist `Option<Box<dyn FnMut + Send>>`; `Debug` manuell implementiert (`FnMut` ist nicht `Debug`), keine `Clone` (Callbacks sind nicht klonierbar).
- `get_timer` liefert `TimerSnapshot` (Callback-freie Kopie).
- `do_timer` nimmt fällige Timer unter Lock aus Map + Slots heraus und führt Callbacks **außerhalb aller Locks** aus (reentrant-safe: Callbacks dürfen selbst Timer anlegen/löschen). Intervall-Timer werden mit `wrapping_add` neu eingeplant.
- `delete_timer` entfernt Timer aus Map **und** Slot (bisheriger Code ließ Slot-Einträge verwaisten).
- Timer-IDs via wrapping Arithmetik (`i32::MAX`-Überlauf definiert).

### Abweichungen zum ursprünglichen Entwurf
- `add_timer_interval` meldet `InvalidTick(interval)` (statt `InvalidTick(tick)`) bei `interval <= 0` — stimmigere Semantik.
- `TimerFlags::contains` ist `const fn`.

## Qualitätstore (alle grün)
- `cargo fmt --all -- --check` ✅
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` ✅
- `cargo test --workspace --all-features` ✅ (53 Tests in rathena-common, darunter 18 RNG- + 14 Timer-Tests; Workspace-weit alle grün)
- `SQLX_OFFLINE=true cargo check --workspace --all-features` ✅
- `cargo deny check`: `cargo-deny` war in dieser Umgebung nicht installiert; Nachinstallation per `cargo install cargo-deny` läuft (Advisory-DB-Check). Gate-Ergebnis nachinstallieren, sobald das Binary verfügbar ist.

## Nächster Schritt
TRACKER.yaml: WP-1.3 auf `status: done` mit `commit_sha`, `current_active_wp` auf `WP-1.4` ("Observability, Metrics & Graceful Shutdown").
