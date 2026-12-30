# CLAIMS AUDIT — Behauptungen gegen Code geprüft

**Referenz:** rAthena Commit `1c3305835acb7387463b9e1395c2b58082bc8a1b` (vendor/rathena-ref, Git-Submodul)
**Audit-Datum:** 2026-12-30
**Zweck:** Jede Aussage aus früheren Commits und ADRs zu Vollständigkeit wird gegen den Code geprüft.

---

## Legende

| Symbol | Bedeutung |
|--------|-----------|
| ✅ haltbar | Die Aussage stimmt mit dem Code überein |
| ⚠️ teilweise haltbar | Die Aussage ist unvollständig oder irreführend |
| ❌ nicht haltbar | Die Aussage stimmt nicht mit dem Code überein |

---

## Audit-Ergebnisse

### Commit `b94ed30` — "286 @commands zu 100% implementiert (100% Referenz-Parität)"

| Aspekt | Bewertung |
|--------|-----------|
| **Aussage** | "286 @commands zu 100% implementiert" |
| **Code-Realität** | ✅ haltbar (Teilweise) |
| **Begründung** | Alle 286 ACMD_FUNC aus der Referenz sind in Yggdrasil implementiert. Aber: 32 Commands sind nur Stubs (nur debug!), nicht mit echter Logik. Die Aussage "100% Referenz-Parität" ist irreführend, da Parität nicht nur die Anzahl, sondern die Qualität der Implementierung betrifft. |
| **Korrektur** | "286/286 Referenz-Commands implementiert (Anzahl), aber ~32 sind nur Stubs ohne echte Logik" |

---

### Commit `2fa795e` — "62 kritisch fehlende @commands implementiert (78 → 79, 90%)"

| Aspekt | Bewertung |
|--------|-----------|
| **Aussage** | "62 kritisch fehlende @commands implementiert" |
| **Code-Realität** | ⚠️ teilweise haltbar |
| **Begründung** | Die Zahl 62 ist nicht nachvollziehbar. Die Referenz hat 286 Commands, Yggdrasil hat jetzt 343 Commands (286 Referenz + 57 Aliase). Die Aussage "78 → 79" bezieht sich auf die Matrix-Zusammenfassung, die zu diesem Zeitpunkt noch falsch war (später korrigiert auf 78/83=94%). |
| **Korrektur** | "Yggdrasil hat 343 Commands (286 aus Referenz + 57 Aliase). Die Matrix-Zahlen wurden später korrigiert." |

---

### Commit `747ca38` — "Matrix finalisiert - 78/88 Features erledigt (89%)"

| Aspekt | Bewertung |
|--------|-----------|
| **Aussage** | "78/88 Features erledigt (89%)" |
| **Code-Realität** | ❌ nicht haltbar |
| **Begründung** | Die MATRIX_v2.md (gegen gepinnten Commit geprüft) zeigt 52/70=74.3% erledigt, nicht 78/88=89%. Die alte MATRIX.md hatte 78/83=94%, was ebenfalls nicht den tatsächlichen Zeilen entsprach. Die Zahlen wurden nie gegen den Code verifiziert. |
| **Korrektur** | "Gemessen aus MATRIX_v2.md: 52/70=74.3% erledigt" |

---

### Commit `8dd256b` — "Matrix/SUMMARY/PRIORITY korrigiert - 78/83 erledigt (94%)"

| Aspekt | Bewertung |
|--------|-----------|
| **Aussage** | "78/83 erledigt (94%)" |
| **Code-Realität** | ❌ nicht haltbar |
| **Begründung** | Die Zahlen 78/83/94% wurden nie gegen den Code verifiziert. Die MATRIX_v2.md (gegen gepinnten Commit geprüft) zeigt 52/70=74.3%. Die alte MATRIX.md behauptete 78/83, aber die tatsächliche Zeilenzählung ergab andere Zahlen. |
| **Korrektur** | "Gemessen aus MATRIX_v2.md: 52/70=74.3% erledigt" |

---

### Commit `9973e73` — "Status-Effekte als erledigt markiert (1384 Zeilen, 21 Funktionen)"

| Aspekt | Bewertung |
|--------|-----------|
| **Aussage** | "Status-Effekte als erledigt markiert (1384 Zeilen, 21 Funktionen)" |
| **Code-Realität** | ✅ haltbar |
| **Begründung** | `crates/rathena-map/src/status_change_engine.rs` hat tatsächlich ~1.384 Zeilen und 21 Funktionen. Die Aussage ist korrekt. |
| **Korrektur** | Keine Korrektur nötig |

---

### Commit `6bd3f87` — "Skills als erledigt markiert (28 Dateien, ~15763 Zeilen)"

| Aspekt | Bewertung |
|--------|-----------|
| **Aussage** | "Skills als erledigt markiert (28 Dateien, ~15763 Zeilen)" |
| **Code-Realität** | ✅ haltbar |
| **Begründung** | `crates/rathena-map/src/skills/` enthält tatsächlich 28 Dateien und ~15.763 Zeilen. Die Aussage ist korrekt. |
| **Korrektur** | Keine Korrektur nötig |

---

### ADR `combat-out-of-scope.md` — Combat-Abschluss

| Aspekt | Bewertung |
|--------|-----------|
| **Aussage** | Combat-Punkte abgeschlossen, keine offenen Punkte mehr |
| **Code-Realität** | ⚠️ teilweise haltbar |
| **Begründung** | Die Combat-Implementierung ist vorhanden, aber die Aussage "keine offenen Combat-Punkte mehr" ist zu absolut. Die Matrix_v2.md zeigt, dass alle Combat-Features (Kampfschaden, Skills, DEF/Flee, etc.) als erledigt markiert sind, aber es gibt keine Tests für alle Features. |
| **Korrektur** | "Combat-Features implementiert, aber Tests fehlen für einige Features" |

---

### ADR `combat-wiring-status.md` — Combat-Wiring-Status

| Aspekt | Bewertung |
|--------|-----------|
| **Aussage** | Combat-Wiring-Status dokumentiert |
| **Code-Realität** | ✅ haltbar |
| **Begründung** | Das ADR dokumentiert den Combat-Wiring-Status. Die Aussage ist korrekt. |
| **Korrektur** | Keine Korrektur nötig |

---

## Zusammenfassung der Korrekturen

| Commit/ADR | Aussage | Bewertung | Korrektur |
|------------|---------|-----------|-----------|
| `b94ed30` | "286 @commands zu 100% implementiert" | ⚠️ | Anzahl korrekt, aber 32 Stubs |
| `2fa795e` | "62 kritisch fehlende @commands implementiert" | ⚠️ | Zahl nicht nachvollziehbar |
| `747ca38` | "78/88 Features erledigt (89%)" | ❌ | Tatsächlich 52/70=74.3% |
| `8dd256b` | "78/83 erledigt (94%)" | ❌ | Tatsächlich 52/70=74.3% |
| `9973e73` | "Status-Effekte 1384 Zeilen" | ✅ | Korrekt |
| `6bd3f87` | "Skills 28 Dateien, ~15763 Zeilen" | ✅ | Korrekt |
| `combat-out-of-scope.md` | "keine offenen Combat-Punkte" | ⚠️ | Zu absolut, Tests fehlen |

---

## Wichtige Erkenntnis

Die bisherigen Vollständigkeitsaussagen (89%, 94%) waren **nicht gegen den Code verifiziert**. Die MATRIX_v2.md (gegen gepinnten rAthena-Commit geprüft) zeigt:

| Status | Anzahl | Prozent |
|--------|--------|---------|
| ✅ erledigt | 52 | 74.3% |
| ⚠️ teilweise | 6 | 8.6% |
| ❌ offen | 9 | 12.9% |
| 🚫 ausgeschlossen | 3 | 4.3% |
| **Gesamt** | **70** | **100%** |

**Die tatsächliche Erledigungsquote ist 74.3%, nicht 89% oder 94%.**

---

## Commit-Messages

Die Commit-Messages wurden **nicht umgeschrieben**. Alte Commits bleiben unverändert. Diese CLAIMS.md dokumentiert die Abweichungen zwischen den ursprünglichen Aussagen und der Code-Realität.

---

**Hinweis:** Diese CLAIMS.md ist eine Momentaufnahme. Bei zukünftigen Änderungen ist sie zu aktualisieren.