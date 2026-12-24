# MOD-7 Notes: Extraktion von economy_trade_vending_rodex.rs

## Ziel
Extraktion aller Trade-, Vending-, BuyingStore- und RODEX-Handler aus `crates/rathena-map/src/server.rs` in ein eigenes Modul `crates/rathena-map/src/handlers/economy_trade_vending_rodex.rs` (MOD-7 der mod_roadmap).

## Vorgehen
1. Neue Datei `handlers/economy_trade_vending_rodex.rs` erstellt mit allen 14 Packet-Handlern (CZ_REQ_EXCHANGE_ITEM, CZ_ACK_EXCHANGE_ITEM, CZ_ADD_EXCHANGE_ITEM, CZ_CONCLUDE_EXCHANGE_ITEM, CZ_CANCEL_EXCHANGE_ITEM, CZ_EXEC_EXCHANGE_ITEM, CZ_OPEN_ALL_RODEX, CZ_REQ_READ_RODEX, CZ_REQ_SEND_RODEX2, CZ_REQ_ZENY_FROM_RODEX, CZ_REQ_ITEM_FROM_RODEX, CZ_REQ_DELETE_RODEX, CZ_REQ_OPENSTORE2, CZ_PC_PURCHASE_ITEMLIST_FROMMC, CZ_REQ_OPEN_BUYING_STORE, CZ_REQ_TRADE_BUYING_STORE) und den zugehörigen atomaren DB-Transaktions-Hilfsfunktionen (`execute_atomic_trade`, `execute_atomic_rodex_send`, `execute_atomic_rodex_claim`, `execute_atomic_vending_purchase`, `execute_atomic_buyingstore_sell`, `insert_inventory_item`).
2. Alle Packet-ID-Konstanten (CZ_ und ZC_) in das neue Modul verschoben und über `use` in `server.rs` re-importiert.
3. Alle Handler-Funktionen über `pub use` in `server.rs` re-exportiert, damit die `handle_packet`-Dispatch-Match-Arme unverändert funktionieren.
4. Doppelter Code in `server.rs` entfernt (Konstanten, Structs, Handler, Hilfsfunktionen) — 0 Verhaltensänderung.

## Enterprise-Regeln eingehalten
- Kein `unsafe`, kein `unwrap`/`expect`/`panic` in Produktion
- Keine `#[allow]`/`#[expect]` Attribute
- Geprüfte Arithmetik (`checked_*`) für alle Zeny- und Item-Mengen-Berechnungen
- Alle DB-Operationen in Transaktionen (`BEGIN`/`COMMIT`/`ROLLBACK`) mit `FOR UPDATE`
- Alle `pub`-Items dokumentiert
- Deterministische Fehlerbehandlung mit `MapError`

## Qualität Gates
- `cargo fmt --all -- --check`: PASSED
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`: PASSED
- `cargo build --release --workspace`: PASSED
- `cargo test --workspace --all-features`: PASSED (via check_gates.ps1 Gate 4)
- `check_gates.ps1` (ALL GATES): PASSED, Exit 0

## Commit
- `57b3d76` refactor(map): extract economy_trade_vending_rodex.rs from server.rs (MOD-7)
- `cc90439` docs: set MOD-7 commit_sha

## Nächster Schritt
MOD-8: `handlers/social.rs` (Whisper, Friends, Party, Guild, Battleground, Quest/Achievement/Attendance)
