01 — Enterprise Standards & Verbindliche Rust-Regeln

1. Compiler-, Lint- & Memory-Safety-Regeln

In jeder lib.rs und main.rs des Workspace gilt am Dateikopf:

#![forbid(unsafe_code)]
#![deny(
    clippy::all,
    clippy::pedantic,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::float_arithmetic,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    rust_2018_idioms,
    missing_docs
)]

2. Numerik & Domain Newtypes (Zero Primitive Obsession)

  - AccountId(u32), CharId(u32), GuildId(u32), PartyId(u32), EntityId(u32),
    ItemId(u32), SkillId(u16), MapId(u16).
  - Zeny(u64) mit MAX_ZENY-Prüfung (intern u64 gegen Zwischensummen-Overflow).
  - Exp(u64), Hp(u64), Sp(u64) (keine i32-Truncation!).
  - Weight(u32) (Zehntel-Einheiten), GridCoord { x: u16, y: u16 }.
  - Single PacketVer Constant: pub const TARGET_PACKETVER: u32 = 20260219;
    (keine Laufzeit- oder Compile-Verzweigung für veraltete Client-Versionen).

3. Error Handling & Resilience

  - Library-Crates: thiserror; Binary-Crates: anyhow nur in main.
  - Keine Panics im Packet-/Request-Loop: Ein ungültiges Paket trennt nur die
    betroffene Client-Session sauber und loggt strukturiert.
  - Database Resilience: sqlx::MySqlPool mit Keepalive, Auto-Reconnect,
    Deadlock-Retry (ER_LOCK_DEADLOCK) und Dirty-Save-Queue.

4. Concurrency- & State-Architektur

  - Map-Actors: Jede Map läuft isoliert; Inter-Map-Kommunikation über typisierte
    tokio::sync::mpsc-Channels.
  - Entity-Referenzen: slotmap::SlotMap<EntityKey, Entity> statt Raw Pointers
    (block_list*). Use-After-Free ist strukturell unmöglich.
  - Atomare Ökonomie: Trade, Vending, Buyingstore, Storage, Guild-Storage und
    RODEX nutzen Single-Writer-Locks + DB-Transaktionen (SELECT ... FOR UPDATE).

5. Observability, Security & Determinismus

- tracing (JSON-Logs, Secret<String> für Passwörter/Tokens), Prometheus
    (/metrics), /healthz, /readyz.
  - Graceful Shutdown auf SIGTERM/SIGINT/Ctrl+C (Trades abbrechen -> Spieler
    atomar speichern -> Pool schließen).
  - RngSource-Trait (ChaCha20Rng in Produktion, SeededTestRng für Tests).