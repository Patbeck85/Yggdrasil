# COMPARE — Rubrik 6: ATCOMMANDS

**Referenz:** rAthena Commit `1c3305835acb7387463b9e1395c2b58082bc8a1b` (vendor/rathena-ref)
**Datum:** 2026-12-31
**Status:** In Arbeit

---

## Kernfragen

### 1. Wie viele Atcommand-Commits haben keine Testdatei?

**Antwort:** 39 Atcommand-Commits (siehe `docs/parity/AUDIT_atcommands.md`). Keiner dieser Commits fügt eine Testdatei hinzu oder verändert eine bestehende.

### 2. Wie viele Befehle sind runtime-ausführbar?

**Antwort:** Nur 31 von 327 Match-Armen in `execute_atcommand` sind über den `AtCommandController` in `main.rs:285-478` registriert und damit ausführbar.

### 3. Welche Referenz-Commands fehlen komplett?

**Antwort:** 9 Referenz-Commands fehlen:
- `kamib`
- `lkami`
- `param`
- `partyoption`
- `reloadbattleconf`
- `reloaditemdb`
- `reloadmobdb`
- `reloadscript`
- `stats`

---

## Vergleichstabelle (Stichprobe 20 Befehle)

| # | Befehl | Yggdrasil | rAthena-Referenz | Abweichung | Art der Abweichung |
|---|--------|-----------|------------------|------------|-------------------|
| 1 | @hide | `atcommands.rs` — OPTION_INVISIBLE 0x40, ZC_STATE_CHANGE 0x00BB | `atcommand.cpp:ACMD_FUNC(hide)` | **JA** | Keine Testdatei |
| 2 | @monster | `atcommands.rs` — Mob-Spawn + MapActor | `atcommand.cpp:ACMD_FUNC(monster)` | **JA** | Keine Testdatei |
| 3 | @option | `atcommands.rs` — opt1/opt2/opt3, ZC_STATE_CHANGE 0x00BB | `atcommand.cpp:ACMD_FUNC(option)` | **JA** | Keine Testdatei |
| 4 | @resetcooltime | `atcommands.rs` — ScType::Cooldown + remove_all_sc_of_type | `atcommand.cpp:ACMD_FUNC(resetcooltime)` | **JA** | Keine Testdatei |
| 5 | @pvpon/@pvpoff | `atcommands.rs` — MapState::pvp_enabled AtomicBool | `atcommand.cpp:ACMD_FUNC(pvpon/off)` | **JA** | Keine Testdatei |
| 6 | @jail/@unjail | `atcommands.rs` — Stub | `atcommand.cpp:ACMD_FUNC(jail/unjail)` | **JA** | Stub ohne echte Logik, keine Testdatei |
| 7 | @mute/@unmute | `atcommands.rs` — Stub | `atcommand.cpp:ACMD_FUNC(mute/unmute)` | **JA** | Stub ohne echte Logik, keine Testdatei |
| 8 | @recall/@recallall | `atcommands.rs` — Stub | `atcommand.cpp:ACMD_FUNC(recall/recallall)` | **JA** | Stub ohne echte Logik, keine Testdatei |
| 9 | @kill/@killmonster | `atcommands.rs` — Stub | `atcommand.cpp:ACMD_FUNC(kill/killmonster)` | **JA** | Stub ohne echte Logik, keine Testdatei |
| 10 | @raise/@raiseall | `atcommands.rs` — Stub | `atcommand.cpp:ACMD_FUNC(raise/raiseall)` | **JA** | Stub ohne echte Logik, keine Testdatei |
| 11 | @broadcast | `atcommands.rs` — Stub | `atcommand.cpp:ACMD_FUNC(broadcast)` | **JA** | Stub ohne echte Logik, keine Testdatei |
| 12 | @sound | `atcommands.rs` — Stub | `atcommand.cpp:ACMD_FUNC(sound)` | **JA** | Stub ohne echte Logik, keine Testdatei |
| 13 | @effect | `atcommands.rs` — Stub | `atcommand.cpp:ACMD_FUNC(effect)` | **JA** | Stub ohne echte Logik, keine Testdatei |
| 14 | @duel | `atcommands.rs` — ruft create_duel(2) auf | `atcommand.cpp:9260 ACMD_FUNC(duel)` | **JA** | Keine Testdatei |
| 15 | @pet | `atcommands.rs` — Stub | `atcommand.cpp:ACMD_FUNC(pet)` | **JA** | Stub ohne echte Logik, keine Testdatei |
| 16 | @homun | `atcommands.rs` — Stub | `atcommand.cpp:ACMD_FUNC(homun)` | **JA** | Stub ohne echte Logik, keine Testdatei |
| 17 | @item | `atcommands.rs` — Stub | `atcommand.cpp:ACMD_FUNC(item)` | **JA** | Stub ohne echte Logik, keine Testdatei |
| 18 | @storage | `atcommands.rs` — Stub | `atcommand.cpp:ACMD_FUNC(storage)` | **JA** | Stub ohne echte Logik, keine Testdatei |
| 19 | @stats | **FEHLT** | `atcommand.cpp:ACMD_FUNC(stats)` | **JA** | Befehl fehlt komplett |
| 20 | @param | **FEHLT** | `atcommand.cpp:ACMD_FUNC(param)` | **JA** | Befehl fehlt komplett |

---

## Zusammenfassung

| Kategorie | Anzahl |
|-----------|--------|
| Verglichene Befehle (Stichprobe) | 20 |
| Abweichungen gefunden | 20 |
| Davon behoben | 0 (in Arbeit) |
| Davon ausgeschlossen | 0 |
| Davon offen | 20 |

---

## Statistiken (aus AUDIT_atcommands.md und MATRIX_v2.md)

| Metrik | Wert |
|--------|------|
| rAthena-Referenz Commands (`ACMD_FUNC`) | 286 (287 Definitionen, 1 Duplicate `param`) |
| Yggdrasil Match-Arme in `execute_atcommand` | 327 |
| Davon als `AtCommandBinding` registriert (runtime-ausführbar) | 31 |
| Fehlende Referenz-Commands | 9 |
| Yggdrasil-eigene Commands/Aliase (nicht in Referenz) | 50 |
| Bindings ohne Match-Arm (laufen in Catch-All) | 7 |
| Atcommand-Commits ohne Testdatei | 39 |
| Stubs (nur `debug!`) | nicht automatisiert exakt zählbar |

---

## Details zu den Abweichungen

### Abweichung: Keine Testdateien für 39 Atcommand-Commits

**Problem:** Alle 39 Atcommand-Commits (siehe `AUDIT_atcommands.md`) haben keine begleitenden Tests. Die Commit-Messages verweisen auf `test ✅ (839 passed)`, aber die Dateiliste enthält niemals eine Datei unter `tests/`.

**rAthena-Referenz:** rAthena hat keine Tests für Atcommands, aber Yggdrasil sollte diese haben (Enterprise-Standard).

**Fix:** Tests für mindestens 20 häufige Atcommands schreiben.

### Abweichung: Nur 31 von 327 Befehlen runtime-ausführbar

**Problem:** `main.rs:285-478` registriert nur 31 `AtCommandBinding`-Einträge. Die restlichen 296 Match-Arme laufen in den Catch-All.

**rAthena-Referenz:** Alle `ACMD_FUNC` sind über `atcommand.cpp` verfügbar.

**Fix:** Alle 327 Match-Arme als `AtCommandBinding` registrieren.

### Abweichung: 9 Referenz-Commands fehlen komplett

**Problem:** `kamib`, `lkami`, `param`, `partyoption`, `reloadbattleconf`, `reloaditemdb`, `reloadmobdb`, `reloadscript`, `stats` fehlen.

**rAthena-Referenz:** `atcommand.cpp` hat alle diese Commands.

**Fix:** Fehlende Commands implementieren.

### Abweichung: ~32 Stubs ohne echte Logik

**Problem:** Viele Commands sind nur `debug!`-Stubs ohne echte Nebenwirkung (z. B. @jail, @mute, @recall, @kill, @raise, @broadcast, @sound, @effect, @pet, @homun, @item, @storage).

**rAthena-Referenz:** `atcommand.cpp` hat echte Logik für alle diese Commands.

**Fix:** Echte Logik für Stub-Commands implementieren.