# TODO-Inventar — Produktionscode unter `crates/`

Erstellt im Rahmen der Clean-up-Session (Punkt 5 der Aufgabenliste).
Alle TODO-Kommentare in `crates/` (ohne Test-Dateien), Datei, Zeile, Beschreibung,
Einschätzung der Spielrelevanz und Status.

Hinweis: Die vier Platzhalter-TODOs in `crates/rathena-login/src/account_reg.rs`
(Zeilen 226, 231, 405, 408) wurden im Zuge von Punkt 2 ersetzt (Länge/Count werden
aus dem tatsächlichen Payload berechnet, checked via `u16::try_from`).

| # | Datei | Zeile | Beschreibung | Spielrelevanz | Status |
|---|-------|-------|--------------|---------------|--------|
| 1 | `crates/rathena-char/src/handlers.rs` | 131 | `buf.put_u8(0)` — Remaining days placeholder | Gering (Char-Paket-Feld) | offen |
| 2 | `crates/rathena-char/src/handlers.rs` | 167 | `buf.put_u16_le(0)` — Length TODO | Mittel (Paketlänge) | offen |
| 3 | `crates/rathena-char/src/handlers.rs` | 251 | `buf.put_u16_le(0)` — Length TODO | Mittel (Paketlänge) | offen |
| 4 | `crates/rathena-login/src/lib.rs` | 223 | Login server loop noch nicht implementiert (`run()` stub) | Hoch (Login-Server startet nicht) | offen |
| 5 | `crates/rathena-login/src/lib.rs` | 225 | Gleicher Hinweis wie #4 (Kommentar im Stub-Body) | Hoch | offen |
| 6 | `crates/rathena-login/src/loginchrif.rs` | 529 | `buf.put_u16_le(0)` — TODO Länge | Mittel (Inter-Server-Paket) | offen |
| 7 | `crates/rathena-login/src/loginclif.rs` | 348 | `client_ip = 0u32` — soll aus Session kommen | Gering (Login-Log/IP) | offen |
| 8 | `crates/rathena-login/src/loginclif.rs` | 511 | `buf.put_u16_le(0)` — Length TODO | Mittel (Client-Paket) | offen |
| 9 | `crates/rathena-map/src/handlers/combat.rs` | 328 | Drop-Name "Jellopy" hardcodiert statt aus mob_db.yml | Mittel (Mob-Drops) | offen |
| 10 | `crates/rathena-map/src/handlers/combat.rs` | 426 | Status-Change SIT (ZC_NOTIFY_ACT action=2) fehlt | Mittel (Combat-Status) | offen |
| 11 | `crates/rathena-map/src/handlers/combat.rs` | 432 | Status-Change STAND (ZC_NOTIFY_ACT action=3) fehlt | Mittel (Combat-Status) | offen |
| 12 | `crates/rathena-map/src/handlers/combat.rs` | 585 | Drop-Name "Jellopy" hardcodiert | Mittel (Mob-Drops) | offen |
| 13 | `crates/rathena-map/src/handlers/combat.rs` | 857 | Drop-Name "Jellopy" hardcodiert | Mittel (Mob-Drops) | offen |
| 14 | `crates/rathena-map/src/handlers/items.rs` | 1068 | Cart-Update-Paket an Client fehlt | Mittel (Cart In/Out) | **behoben (Punkt 5)** |
| 15 | `crates/rathena-map/src/handlers/items.rs` | 1235 | Cart-Update-Paket an Client fehlt | Mittel (Cart In/Out) | **behoben (Punkt 5)** |
| 16 | `crates/rathena-map/src/handlers/social.rs` | 405 | Paket an target_sess über Session-Handle senden | Mittel (Whisper/Direktnachricht) | **behoben (Punkt 5)** |
| 17 | `crates/rathena-map/src/handlers/social.rs` | 778 | Paket an target_sess über Session-Handle senden | Mittel (Friends/Party-Notify) | **behoben (Punkt 5)** |
| 18 | `crates/rathena-map/src/handlers/social.rs` | 969 | Gilde-Nachricht an alle online Member (Sessions iterieren) | Mittel (Gildenchat) | **behoben (Punkt 5)** |
| 19 | `crates/rathena-map/src/server.rs` | 1462 | Skill-Results anwenden (Skill casten, Ziel wählen) | Hoch (Combat) | offen |
| 20 | `crates/rathena-map/src/server.rs` | 1512 | Schaden am Spieler anwenden (HP reduzieren) | Hoch (Combat) | offen |
| 21 | `crates/rathena-map/src/server.rs` | 1531 | ZC_MSG_STATE_CHANGE für abgelaufene SC senden | Mittel (Status-Change) | offen |
| 22 | `crates/rathena-map/src/server.rs` | 1535 | DoT-Damage auf Entity-HP anwenden | Mittel (Status-Change DoT) | offen |
| 23 | `crates/rathena-map/src/server.rs` | 1540 | Ground-Unit-Schaden an nahegelegene Entitäten | Mittel (Ground Skills) | offen |

Legende:
- **offen**: Nicht durch vorhandene Session-Handles direkt lösbar oder erfordert neue Spieldaten/Logik — nur aufgelistet, nicht angefasst.
- **behoben (Punkt 5)**: Paketversand-bezogen, über vorhandene Session-Handles direkt lösbar — umgesetzt in dieser Session.

Nicht behebbare TODOs bleiben als offene Punkte im Backlog und dürfen erst mit entsprechender Spezifikation (z. B. mob_db.yml-Drop-Anbindung für combat.rs) angegangen werden.
