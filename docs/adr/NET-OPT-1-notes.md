# ADR-NET-OPT-1: Server-seitiges Zell-fuer-Zell-Walk-Stepping (Anti-Rubberbanding)

## Status
Akzeptiert

## Kontext
Der Original-rAthena-Client (RODecomp PACKETVER 20260219) erwartet server-autoritatives
Zell-fuer-Zell-Stepping. Der Client sendet CZ_REQUEST_MOVE (0x0085) bzw.
CZ_REQUEST_MOVE2 (0x035F) mit Zielkoordinaten. Der Server muss:
1. Ein A*-Pfad finden (ab aktueller Spielerposition)
2. Den Spieler Zelle fuer Zelle schreiten lassen (speed ms pro Schritt)
3. ZC_NOTIFY_PLAYERMOVE (0x0087) an Self senden (mit Start-Tick + packed 6B Coords)
4. ZC_NOTIFY_MOVE (0x0086) an AOI-Nachbarn senden
5. Kein ZC_STOPMOVE (0x0088) bei Re-Pathing senden (nahtloser Pfadwechsel ab aktueller Zelle)

## Entscheidung
- **TCP_NODELAY**: Wurde bereits bei allen 3 Servern (login/char/map) im Accept-Loop gesetzt. Keine Aenderung noetig.
- **WalkState**: Neuer Struct pro Spieler mit Pfad, next_idx, speed_ms, last_step_tick, start_tick, dest coords, active-Flag, last_path_request_tick.
- **Walk-Tick-Loop**: Läuft im 10ms-Raster (tokio::time::interval). Tickt alle aktiven Walks, schreitet Zelle fuer Zelle wenn speed_ms abgelaufen ist.
- **Outbound-Kanal**: `walk_tx_map` (mpsc::UnboundedSender pro EntityId) sammelt alle ausgehenden Walk-Pakete und schreibt sie serialisiert über `write_half` im `client_handler` (vermeidet doppeltes Mutable-Borrowing von `write_half`).
- **Re-Pathing**: Bei neuem Walk-Klick wird der A*-Pfad ab der aktuellen Zwischen-Zelle neu berechnet. Kein ZC_STOPMOVE-Snap-Back. Klicks enger als 50ms werden ignoriert (Anti-Cheat).
- **Anti-Cheat**: Der Server schreitet selbst mit `player.speed` vor. Der Client kann nicht schneller laufen als vom Server erlaubt.
- **Server-Tick**: Einer monotoner `SystemTime::UNIX_EPOCH`-basierter u64-ms-Tick wird fuer ZC_NOTIFY_TIME (0x007F) und ZC_NOTIFY_PLAYERMOVE (0x0087) verwendet (u32-Wrap-around wie C++ `client_tick`).

## Dateien aendert
- `crates/rathena-protocol/src/map_packets.rs`: `ZcNotifyPlayerMovePacket` (0x0087, Fixed 12) hinzugefügt
- `crates/rathena-map/src/pathfinding.rs`: `find_path_diagonal` (8-dir A*, Corner-Cutting), `MOVE_COST=1000`, `MOVE_DIAGONAL_COST=1414`, `MAX_WALKPATH=128`
- `crates/rathena-map/src/handlers/movement.rs`: `WalkState`, `initiate_walk`, `handle_cz_request_move`/`2` Rewrite, `server_tick_ms()`, `pack_move_data()`, `build_notify_move()`, `is_cell_blocked()`
- `crates/rathena-map/src/server.rs`: `walk_tx_map`, `walk_states` MapState-Felder, `walk_tick_loop`, `tick_all_walks`, `tick_walk`, Outbound-Kanal in `client_handler`
- `crates/rathena-map/src/test_helpers.rs`: `walk_tx_map`, `walk_states` in `for_test`
- `crates/rathena-map/src/main.rs`: `walk_tx_map`, `walk_states` in `MapState`-Konstruktion
- `crates/rathena-map/tests/net_opt1_walk_nodelay_e2e.rs`: E2E-Test (3 Tests: Zell-fuer-Zell, Re-Pathing, Diagonal-Paritaet)

## Alternativen betrachtet
- Client-seitiges Stepping (Client teleportiert sofort): Abgelehnt, fuehrt zu Rubberbanding und erlaubt Speedhacks.
- ZC_STOPMOVE bei jedem Re-Path: Abgelehnt, fuehrt zu sichtbarer Unterbrechung (Snap-Back).

## Nachteile
- Erhoherte Server-Last durch 10ms Tick-Loop pro aktiven Walk (akzeptabel bei typischer Spielerzahl pro Map).
- `WalkState` wird nie explizit entfernt (wird aber durch `active: false` deaktiviert; Memory-Leak bei sehr vielen Spielern moeglich — kann spaeter bereinigt werden).

## Tests
- `net_opt1_walk_cell_by_cell_e2e`: 10-Zellen-Walk schreitet zell-fuer-zell (nicht sofort am Ziel)
- `net_opt1_repath_without_stopmove_e2e`: Re-Pathing nach 100ms funktioniert ohne ZC_STOPMOVE
- `net_opt1_diagonal_pathfinding_parity_e2e`: Diagonal-Pfadfindung stimmt mit path.cpp/Corner-Cutting ueberein

## Quality Gates
- `cargo fmt --all -- --check`: PASSED
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`: PASSED
- `cargo test --workspace --all-features`: PASSED (inkl. final2, final6b)
- `cargo build --release --workspace`: 9 .exe in `dist/Yggdrasil/server/`
