# MOD-9 Notes: Extraktion von handlers/ui_and_companions.rs

## Ziel
Extraktion aller UI- und Begleiter-Packet-Handler aus `crates/rathena-map/src/server.rs` in ein eigenes Modul `crates/rathena-map/src/handlers/ui_and_companions.rs` (MOD-9 der mod_roadmap). Covers: Stylist UI (CZ_REQ_STYLE_CHANGE_V3 0x0BF7, CZ_CLOSE_UI_STYLINGSHOP 0x0A48), Refine / Enchant UI (CZ_REQ_REFINE 0x0AA1, CZ_REQ_REFINE_TRY 0x0AA3, CZ_REQ_RANDOM_ENCHANT 0x0B9B), Pet / Mercenary / Homunculus (0x01A1, 0x022D, 0x02A0, 0x0388, 0x07FA, 0x07FB, 0x09A1, 0x09A2).

## Vorgehen
1. Neue Datei `crates/rathena-map/src/handlers/ui_and_companions.rs` erstellt mit allen 15 Packet-Handler-Funktionen und 2 Helper-Funktionen (`calculate_style_change_cost`, `get_look_sprite`) — 1:1 aus `server.rs` verschoben (nicht kopiert), 0 Verhaltensänderung.
2. CZ_Packet-ID-Konstanten bleiben in `server.rs` (werden in `handle_packet`-Dispatch-Match-Armen verwendet).
3. Alle UI/Begleiter-Handler über `use` / `pub use` in `server.rs` importiert/re-exportiert, damit die `handle_packet`-Dispatch-Match-Arme unverändert funktionieren.
4. Doppelter Code in `server.rs` entfernt (Handler, Hilfsfunktionen) — 0 Verhaltensänderung.
5. `pub mod ui_and_companions;` in `handlers/mod.rs` registriert.
6. Nicht mehr benötigte Imports aus `server.rs` entfernt (`MapScriptHostParams`, `rathena_protocol::stylist_packets`).

## Enterprise-Regeln eingehalten
- Kein `unsafe`, kein `unwrap`/`expect`/`panic` in Produktion
- Keine `#[allow]`/`#[expect]` Attribute
- Keine `#[expect(unused_imports)]` in `handlers/mod.rs` (Imports werden genutzt)
- Alle `pub`-Items dokumentiert
- Deterministische Fehlerbehandlung mit `MapError`
- `check_gates.ps1` (ALL GATES): PASSED, Exit 0

## Qualität Gates
- `cargo fmt --all -- --check`: PASSED
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`: PASSED
- `cargo build --release --workspace`: PASSED
- `cargo test --workspace --all-features`: PASSED (via check_gates.ps1 Gate 4)
- `check_gates.ps1` (ALL GATES): PASSED, Exit 0

## Commit
- `PENDING` refactor(map): extract ui_and_companions.rs from server.rs (MOD-9)
- `PENDING` docs(tracker): set MOD-9 commit_sha, activate MOD-10

## Nächster Schritt
MOD-10: `handlers/atcommands.rs` (Chat 0x008C + alle @atcommands) & finales schlankes server.rs (~300–500 Zeilen Router/Tick/Accept)
