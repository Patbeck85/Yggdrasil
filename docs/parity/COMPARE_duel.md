# COMPARE — Rubrik 5: DUEL

**Referenz:** rAthena Commit `1c3305835acb7387463b9e1395c2b58082bc8a1b` (vendor/rathena-ref)
**Datum:** 2026-12-31
**Status:** In Arbeit

---

## Vergleichstabelle

| # | Yggdrasil-Datei | Yggdrasil-Zeile | rAthena-Datei | rAthena-Zeile | Abweichung | Art der Abweichung |
|---|----------------|-----------------|---------------|---------------|------------|-------------------|
| 1 | `crates/rathena-map/src/social_systems.rs` | 898–1000 | `vendor/rathena-ref/src/map/duel.cpp` | — | **JA** | Zustandsmaschine fehlt: rAthena hat `DUEL_STATE_*` (NONE, STANDBY, START, END), Yggdrasil hat nur `members_count`/`invites_count` |
| 2 | `crates/rathena-map/src/social_systems.rs` | 921–932 | `vendor/rathena-ref/src/map/duel.cpp` | — | **JA** | Fehlende Logik: `create_duel` erstellt Duell, aber kein Start-Trigger (rAthena: `duel_invite` → `duel_accept` → `duel_start`) |
| 3 | `crates/rathena-map/src/social_systems.rs` | 940–950 | `vendor/rathena-ref/src/map/duel.cpp` | — | **JA** | Fehlende Logik: `invite` erhöht nur `invites_count`, keine Player-ID-Validierung |
| 4 | `crates/rathena-map/src/social_systems.rs` | 953–965 | `vendor/rathena-ref/src/map/duel.cpp` | — | **JA** | Fehlende Logik: `accept` decreases `invites_count`, aber keine Player-Zuweisung |
| 5 | — | — | `vendor/rathena-ref/src/map/duel.cpp` | — | **JA** | Fehlende Logik: Todes-Handling (rAthena: Duell endet wenn ein Spieler stirbt) |
| 6 | — | — | `vendor/rathena-ref/src/map/duel.cpp` | — | **JA** | Fehlende Logik: Distanz-Prüfung (rAthena: Duell endet wenn Spieler zu weit weg) |
| 7 | — | — | `vendor/rathena-ref/src/map/duel.cpp` | — | **JA** | Fehlende Logik: Zeitlimit (rAthena: Duell hat Time-Limit) |
| 8 | `crates/rathena-map/src/handlers/atcommands.rs` | 3247 | `vendor/rathena-ref/src/map/atcommand.cpp` | 9260 | **NEIN** | `@duel` Atcommand ist implementiert und ruft `create_duel(2)` auf |
| 9 | — | — | `vendor/rathena-ref/src/map/clif.cpp` | — | **JA** | Fehlende Packet-Handler: CZ_DUEL_CREATE, CZ_DUEL_INVITE, CZ_DUEL_ACCEPT, CZ_DUEL_LEAVE |
| 10 | `crates/rathena-map/src/social_systems.rs` | 865–884 | `vendor/rathena-ref/src/map/duel.hpp` | — | **NEIN** | `DuelData` Struktur ist vorhanden (duel_id, members_count, invites_count, max_players_limit) |

---

## Zusammenfassung

| Kategorie | Anzahl |
|-----------|--------|
| Verglichene Funktionen | 10 |
| Abweichungen gefunden | 8 |
| Davon behoben | 0 (in Arbeit) |
| Davon ausgeschlossen | 0 |
| Davon offen | 8 |

---

## Details zu den Abweichungen

### Abweichung 1: Zustandsmaschine fehlt

**Problem:** `social_systems.rs:898` `DuelController` hat nur `members_count`/`invites_count`, keine Zustandsmaschine.

**rAthena-Referenz:** `duel.cpp` hat `DUEL_STATE_NONE`, `DUEL_STATE_STANDBY`, `DUEL_STATE_START`, `DUEL_STATE_END`.

**Fix:** Zustandsmaschine implementieren.

### Abweichung 2: Kein Start-Trigger

**Problem:** `create_duel` erstellt Duell, aber es gibt keinen Start-Trigger.

**rAthena-Referenz:** `duel.cpp` hat `duel_invite` → `duel_accept` → `duel_start` Sequenz.

**Fix:** Start-Trigger nach Accept implementieren.

### Abweichung 3+4: Invite/Accept ohne Player-Zuweisung

**Problem:** `invite` und `accept` verwalten nur Counter, keine Player-IDs.

**rAthena-Referenz:** `duel.cpp` weist Player-IDs zu und validiert.

**Fix:** Player-ID-Verwaltung implementieren.

### Abweichung 5: Todes-Handling fehlt

**Problem:** Duell endet nicht wenn ein Spieler stirbt.

**rAthena-Referenz:** `duel.cpp` endet Duell bei Tod.

**Fix:** Todes-Handling implementieren.

### Abweichung 6: Distanz-Prüfung fehlt

**Problem:** Duell endet nicht wenn Spieler zu weit weg sind.

**rAthena-Referenz:** `duel.cpp` prüft Distanz.

**Fix:** Distanz-Prüfung implementieren.

### Abweichung 7: Zeitlimit fehlt

**Problem:** Duell hat kein Time-Limit.

**rAthena-Referenz:** `duel.cpp` hat Time-Limit.

**Fix:** Time-Limit implementieren.

### Abweichung 9: Packet-Handler fehlen

**Problem:** Keine CZ_DUEL_* Packet-Handler (nur @duel Atcommand).

**rAthena-Referenz:** `clif.cpp` hat CZ_DUEL_CREATE, CZ_DUEL_INVITE, CZ_DUEL_ACCEPT, CZ_DUEL_LEAVE.

**Fix:** Packet-Handler implementieren.