# TODO-Inventar — Produktionscode unter `crates/`

Erstellt im Rahmen der Clean-up-Session (Punkt 5 der Aufgabenliste).
Alle TODO-Kommentare in `crates/` (ohne Test-Dateien), Datei, Zeile, Beschreibung,
Einschätzung der Spielrelevanz und Status.

Hinweis: Die vier Platzhalter-TODOs in `crates/rathena-login/src/account_reg.rs`
(Zeilen 226, 231, 405, 408) wurden im Zuge von Punkt 2 ersetzt (Länge/Count werden
aus dem tatsächlichen Payload berechnet, checked via `u16::try_from`).

| # | Datei | Zeile | Beschreibung | Spielrelevanz | Status |
|---|-------|-------|--------------|---------------|--------|
| 1 | `crates/rathena-char/src/handlers.rs` | 131 | Remaining days placeholder → 0 = immediate deletion, documented | Gering (Char-Paket-Feld) | **behoben (Punkt 1A)** |
| 2 | `crates/rathena-char/src/handlers.rs` | 167 | Length TODO → placeholder comment + checked length calculation | Mittel (Paketlänge) | **behoben (Punkt 1B)** |
| 3 | `crates/rathena-char/src/handlers.rs` | 251 | Length TODO in test → placeholder comment + length field assertion | Mittel (Paketlänge) | **behoben (Punkt 1B)** |
| 4 | `crates/rathena-login/src/lib.rs` | 223 | Login server loop noch nicht implementiert (`run()` stub) | Hoch (Login-Server startet nicht) | offen (architektonisch, benötigt eigenen WP) |
| 5 | `crates/rathena-login/src/lib.rs` | 225 | Gleicher Hinweis wie #4 (Kommentar im Stub-Body) | Hoch | offen (architektonisch, benötigt eigenen WP) |
| 6 | `crates/rathena-login/src/loginchrif.rs` | 529 | Length TODO → checked length calculation (`u16::try_from`) | Mittel (Inter-Server-Paket 0x2721) | **behoben (Punkt 3)** |
| 7 | `crates/rathena-login/src/loginclif.rs` | 348 | `client_ip = 0u32` → placeholder comment (Session hat kein IP-Feld) | Gering (Login-Log/IP) | **behoben (Punkt 4a)** |
| 8 | `crates/rathena-login/src/loginclif.rs` | 511 | Length TODO → checked length calculation (`u16::try_from`) | Mittel (Client-Paket 0x0069) | **behoben (Punkt 4b)** |
| 9 | `crates/rathena-map/src/handlers/combat.rs` | 328 | Drop-Name "Jellopy" hardcodiert statt aus mob_db.yml | Mittel (Mob-Drops) | offen (benötigt mob_db.yml Abfrage + Drop-Logik) |
| 10 | `crates/rathena-map/src/handlers/combat.rs` | 426 | Status-Change SIT (ZC_NOTIFY_ACT action=2) fehlt | Mittel (Combat-Status) | offen (benötigt ZC_NOTIFY_ACT Packet-Encoder) |
| 11 | `crates/rathena-map/src/handlers/combat.rs` | 432 | Status-Change STAND (ZC_NOTIFY_ACT action=3) fehlt | Mittel (Combat-Status) | offen (benötigt ZC_NOTIFY_ACT Packet-Encoder) |
| 12 | `crates/rathena-map/src/handlers/combat.rs` | 585 | Drop-Name "Jellopy" hardcodiert | Mittel (Mob-Drops) | offen (benötigt mob_db.yml Abfrage + Drop-Logik) |
| 13 | `crates/rathena-map/src/handlers/combat.rs` | 857 | Drop-Name "Jellopy" hardcodiert | Mittel (Mob-Drops) | offen (benötigt mob_db.yml Abfrage + Drop-Logik) |
| 14 | `crates/rathena-map/src/handlers/items.rs` | 1068 | Cart-Update-Paket an Client fehlt | Mittel (Cart In/Out) | **behoben (Punkt 5)** |
| 15 | `crates/rathena-map/src/handlers/items.rs` | 1235 | Cart-Update-Paket an Client fehlt | Mittel (Cart In/Out) | **behoben (Punkt 5)** |
| 16 | `crates/rathena-map/src/handlers/social.rs` | 405 | Paket an target_sess senden (über Session-Handle) | Mittel (Whisper/Direktnachricht) | **behoben (Punkt 5)** |
| 17 | `crates/rathena-map/src/handlers/social.rs` | 778 | Paket an target_sess senden | Mittel (Friends/Party-Notify) | **behoben (Punkt 5)** |
| 18 | `crates/rathena-map/src/handlers/social.rs` | 969 | Gilde-Nachricht an alle online Member (Sessions iterieren) | Mittel (Gildenchat) | **behoben (Punkt 5)** |
| 19 | `crates/rathena-map/src/server.rs` | 1462 | Skill-Results anwenden (Skill casten, Ziel wählen) | Hoch (Combat) | offen (benötigt Mob-Skill-AI Integration) |
| 20 | `crates/rathena-map/src/server.rs` | 1512 | Schaden am Spieler anwenden (HP reduzieren) | Hoch (Combat) | offen (benötigt Entity-HP-Mutation + ZC_NOTIFY_ACT) |
| 21 | `crates/rathena-map/src/server.rs` | 1531 | ZC_MSG_STATE_CHANGE für abgelaufene SC senden | Mittel (Status-Change) | offen (benötigt SC-Expiration-Paket) |
| 22 | `crates/rathena-map/src/server.rs` | 1535 | DoT-Damage auf Entity-HP anwenden | Mittel (Status-Change DoT) | offen (benötigt Entity-HP-Mutation) |
| 23 | `crates/rathena-map/src/server.rs` | 1540 | Ground-Unit-Schaden an nahegelegene Entitäten anwenden | Mittel (Ground Skills) | offen (benölt AOI-Iteration + Damage-Calc) |

Legende:
- **behoben (Punkt x)**: Umgesetzt in dieser Session, Conventional Commit erstellt, Gates grün.
- **offen**: Nicht durch vorhandene Session-Handles direkt lösbar oder erfordert neue Spieldaten/Logik (z. B. mob_db.yml-Drop-Anbindung für combat.rs, ZC_NOTIFY_ACT Packet-Encoder, Entity-HP-Mutation). Diese bleiben als offene Einträge im Backlog und dürfen erst mit entsprechender Spezifikation angegangen werden.

Nicht behebbare TODOs bleiben als offene Punkte im Backlog und dürfen erst mit entsprechender Spezifikation (z. B. mob_db.yml-Drop-Anbindung für combat.rs) angegangen werden.
