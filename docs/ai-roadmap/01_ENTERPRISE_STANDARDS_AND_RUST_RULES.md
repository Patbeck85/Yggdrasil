# 01 — Enterprise Standards & Verbindliche Rust-Regeln (v2)

## 1. Compiler-, Lint- & Memory-Safety-Regeln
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
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    rust_2018_idioms
)]
#![warn(missing_docs)]
**Präzisierung zu Gleitkommazahlen (float_arithmetic):**
- In rathena-protocol, rathena-db und allen Ökonomie-/Transaktions-Modulen (trade, vending, buyingstore, storage, cashshop, mail, barter) gilt zusätzlich #![deny(clippy::float_arithmetic)].
- In rathena-map::combat und rathena-map::path ist f64 explizit erlaubt (nur wo rAthena mathematisch sqrt/pow/Vektorgeometrie für 1:1-Parität benötigt).

## 2. Numerik & Domain Newtypes (Zero Primitive Obsession)
- AccountId(u32), CharId(u32), GuildId(u32), PartyId(u32), ClanId(u32), InstanceId(u32).
- EntityId(u32) — die wire-kompatible 32-Bit rAthena bl_id / GID / AID (Spieler = AccountId; Mobs/NPCs/Pets/Homunculi/Mercenaries/Elementals/FloorItems/SkillUnits aus kollisionsfreiem ID-Bereich).
- ItemId(u32), SkillId(u16), MapId(u16).
- Zeny(u64) mit MAX_ZENY-Prüfung (intern u64 gegen Zwischensummen-Overflow).
- Exp(u64), Hp(u64), Sp(u64), Ap(u32) (4th-Job Activity Points!), Weight(u32), GridCoord { x: u16, y: u16 }.
- Single PacketVer Constant: pub const TARGET_PACKETVER: u32 = 20260219;

## 3. Error Handling & DB-Resilience (sqlx)
- Library-Crates: thiserror; Binary-Crates: anyhow nur in main.
- Keine Panics im Packet-/Request-Loop: Ungültige Client-Pakete trennen nur die betroffene Session sauber und loggen strukturiert.
- Database Resilience: sqlx::MySqlPool mit Keepalive, Auto-Reconnect, Deadlock-Retry (ER_LOCK_DEADLOCK) und Dirty-Save-Queue. Bei sqlx::query!-Änderungen ist cargo sqlx prepare --workspace verpflichtend.

## 4. Concurrency- & State-Architektur (Dual-Identity + Deadlock-Freiheit)
- Dual-Identity: Jede Entity existiert in der slotmap::SlotMap<EntityKey, Entity> ihres aktuellen MapActor (Null-UAF, O(1)) und ist über ein zentrales WorldDirectory (EntityId -> EntityLocation { map_id, key }) global adressierbar (für attachrid, Whispers, Party, @recall, getvariableofnpc, unitwarp).
- Azyklische Message-Hierarchie: Kommunikation fließt strikt hierarchisch (GlobalCoordinator/Inter -> MapActor -> Entity). Ein MapActor blockiert niemals synchron auf einen anderen MapActor.
- Atomare Ökonomie: Trade, Vending, Buyingstore, Storage, Guild-Storage und RODEX nutzen Single-Writer-Locks + DB-Transaktionen (SELECT ... FOR UPDATE).

## 5. Observability, Security & Determinismus
- tracing (JSON-Logs, Secret<String> für Passwörter/Tokens), Prometheus (/metrics), /healthz, /readyz.
- Graceful Shutdown (Trades abbrechen -> Spieler + sc_data + reg atomar flushen -> Pool schließen).
- RngSource-Trait (ChaCha20Rng in Produktion, SeededTestRng in Tests).