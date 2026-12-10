# MOD-8 Notes: Extraktion von handlers/social.rs

## Ziel
Extraktion aller Social-Packet-Handler aus `crates/rathena-map/src/server.rs` in ein eigenes Modul `crates/rathena-map/src/handlers/social.rs` (MOD-8 der mod_roadmap). Covers: Whisper (0x0096), Friends (0x0202/0x0203), Party (0x00F9/0x00FC/0x02C4/0x00FF/0x02C7/0x0100/0x0103/0x0108), Guild (0x0165/0x0168/0x0916/0x016B/0x0159/0x015B/0x017E/0x0151/0x014F/0x014D), Quest (0x02B6/0x0BF3), Achievement (0x0A25), Attendance (0x0AEF), Battleground (0x07EA/0x07EC/0x07EE/0x07F0).

## Vorgehen
1. Neue Datei `crates/rathena-map/src/handlers/social.rs` erstellt mit allen 28 Packet-Handler-Funktionen, 2 Helper-Funktionen (`build_zc_all_quest_list3`, `build_zc_req_ach_reward_ack`), 6 MariaDB-Persistence-Funktionen (`load_quests_from_db`, `save_quest_to_db`, `load_achievements_from_db`, `save_achievement_to_db`, `update_quest_kill_counter`, `update_achievement_kill_counter`) und 2 Structs (`QuestRow`, `AchievementRow`) — 1:1 aus `server.rs` kopiert, 0 Verhaltensänderung.
2. Alle ZC_Packet-ID-Konstanten in das neue Modul verschoben; CZ_Konstanten bleiben in `server.rs` (werden in `handle_packet`-Dispatch-Match-Armen verwendet).
3. Alle Social-Handler über `pub use` in `server.rs` re-exportiert, damit die `handle_packet`-Dispatch-Match-Arme und E2E-Test-Importe unverändert funktionieren.
4. `update_quest_kill_counter` / `update_achievement_kill_counter` über `pub use` re-exportiert (benutzt von `handlers/combat.rs` via `crate::server::...`).
5. Doppelter Code in `server.rs` entfernt (Konstanten, Structs, Handler, Hilfsfunktionen, DB-Persistence) — 0 Verhaltensänderung.
6. `pub mod social;` in `handlers/mod.rs` registriert.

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
- `PENDING` refactor(map): extract social.rs from server.rs (MOD-8)
- `PENDING` docs(tracker): set MOD-8 commit_sha, activate MOD-9

## Nächster Schritt
MOD-9: `handlers/ui_and_companions.rs` (Stylist 0x0BF7, Refine/Enchant, Pet/Mercenary/Homunculus)
