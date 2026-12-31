# COMPARE — Rubrik 3: PETS

**Referenz:** rAthena Commit `1c3305835acb7387463b9e1395c2b58082bc8a1b` (vendor/rathena-ref)
**Datum:** 2026-12-31
**Status:** In Arbeit

---

## Vergleichstabelle

| # | Yggdrasil-Datei | Yggdrasil-Zeile | rAthena-Datei | rAthena-Zeile | Abweichung | Art der Abweichung |
|---|----------------|-----------------|---------------|---------------|------------|-------------------|
| 1 | `crates/rathena-map/src/handlers/ui_and_companions.rs` | 233–267 | `vendor/rathena-ref/src/map/clif.cpp` | 8357+ | **JA** | Packet-Format: ZC_PROPERTY_PET (0x01A2) Body-Struktur stimmt, aber `nLevel` ist hardcodiert auf 1 statt aus Pet-Daten |
| 2 | `crates/rathena-map/src/handlers/ui_and_companions.rs` | 271–309 | `vendor/rathena-ref/src/map/clif.cpp` | 8374+ | **JA** | Feed-Logik: Hardcodierte Werte `+10 intimacy, +10 hunger` statt pet_db.yml-Werte |
| 3 | `crates/rathena-map/src/handlers/ui_and_companions.rs` | 313–346 | `vendor/rathena-ref/src/map/pet.cpp` | 10855 | **JA** | Return-Egg: Setzt Pet auf `dead` statt in Ei-Status (rAthena: `pet_return_egg` entfernt Pet aus Map) |
| 4 | `crates/rathena-map/src/handlers/ui_and_companions.rs` | 350–406 | `vendor/rathena-ref/src/map/pet.cpp` | — | **JA** | Egg-Select: Pet-Entity-ID = `char_id + 1000` — kann mit anderen Entities kollidieren |
| 5 | `crates/rathena-map/src/pet_ai.rs` | 1–502 | `vendor/rathena-ref/src/map/pet.cpp` | 596+ | **JA** | Hunger-Timer fehlt: rAthena hat `pet_hungry` Timer (Zeile 830) der Hunger über Zeit senkt |
| 6 | `crates/rathena-map/src/pet_ai.rs` | — | `vendor/rathena-ref/src/map/pet.cpp` | 857–858 | **JA** | `hungry_delay` aus pet_db.yml wird nicht verwendet |
| 7 | `crates/rathena-map/src/pet_ai.rs` | — | `vendor/rathena-ref/db/re/pet_db.yml` | — | **JA** | pet_db.yml wird nicht geladen/verwendet (keine Pet-Stats, keine Food-Werte) |
| 8 | `crates/rathena-map/src/pet_ai.rs` | 223–237 | `vendor/rathena-ref/src/map/pet.cpp` | 708+ | **JA** | Feed: Hardcodierte `intimacy_gain`/`hunger_gain` statt pet_db.yml-Werte |
| 9 | — | — | `vendor/rathena-ref/src/map/pet.cpp` | 2029+ | **JA** | Pet-Skills fehlen (pet_skill_support_timer, pet_skill_bonus_timer) |
| 10 | — | — | `vendor/rathena-ref/src/map/pet.cpp` | — | **JA** | Pet-Boni fehlen (bonus->timer, s_skill->timer) |
| 11 | `crates/rathena-map/src/pet_ai.rs` | 9–30 | `vendor/rathena-ref/src/map/pet.hpp` | — | **NEIN** | Intimacy/Hunger Enums stimmen mit rAthena überein |
| 12 | `crates/rathena-map/src/pet_ai.rs` | 96–118 | `vendor/rathena-ref/src/map/pet.cpp` | — | **NEIN** | Intimacy/Hunger Grade Logik stimmt |

---

## Zusammenfassung

| Kategorie | Anzahl |
|-----------|--------|
| Verglichene Funktionen | 12 |
| Abweichungen gefunden | 10 |
| Davon behoben | 0 (in Arbeit) |
| Davon ausgeschlossen | 0 |
| Davon offen | 10 |

---

## Details zu den Abweichungen

### Abweichung 1: ZC_PROPERTY_PET nLevel hardcodiert

**Problem:** `ui_and_companions.rs:259` sendet `nLevel = 1` hardcodiert.
**rAthena-Referenz:** `clif.cpp:8374+` sendet das tatsächliche Pet-Level.
**Fix:** Level aus Pet-Daten lesen.

### Abweichung 2: Feed-Logik hardcodiert

**Problem:** `ui_and_companions.rs:299` verwendet `+10 intimacy, +10 hunger` hardcodiert.
**rAthena-Referenz:** `pet.cpp:708+` liest Food-Werte aus pet_db.yml.
**Fix:** Food-Werte aus pet_db.yml laden.

### Abweichung 3: Return-Egg setzt dead statt Ei-Status

**Problem:** `ui_and_companions.rs:334` setzt Pet auf `dead`.
**rAthena-Referenz:** `pet.cpp:10855` `pet_return_egg` entfernt Pet aus Map und speichert als Ei.
**Fix:** Pet in Ei-Status versetzen statt dead.

### Abweichung 4: Pet-Entity-ID Kollisionsgefahr

**Problem:** `ui_and_companions.rs:365` verwendet `char_id + 1000` als Pet-Entity-ID.
**rAthena-Referenz:** rAthena verwendet separate ID-Bereiche für Pets.
**Fix:** Separaten ID-Bereich für Pets verwenden.

### Abweichung 5: Hunger-Timer fehlt

**Problem:** Hunger wird nicht über Zeit reduziert.
**rAthena-Referenz:** `pet.cpp:830` `pet_hungry` Timer senkt Hunger über Zeit.
**Fix:** Hunger-Timer implementieren.

### Abweichung 6+7: pet_db.yml nicht verwendet

**Problem:** pet_db.yml wird nicht geladen — keine `hungry_delay`, keine Food-Werte, keine Pet-Stats.
**rAthena-Referenz:** `pet.cpp:857` liest `pet_db_ptr->hungry_delay`.
**Fix:** pet_db.yml laden und verwenden.

### Abweichung 8: Feed-Werte hardcodiert

**Problem:** `pet_ai.rs:223` `feed` verwendet hardcodierte Werte.
**rAthena-Referenz:** `pet.cpp:708+` liest Food-Werte aus pet_db.yml.
**Fix:** Food-Werte aus pet_db.yml laden.

### Abweichung 9+10: Pet-Skills und Boni fehlen

**Problem:** Keine Pet-Skills oder -Boni implementiert.
**rAthena-Referenz:** `pet.cpp:2029+` `pet_skill_support_timer`, `pet_skill_bonus_timer`.
**Fix:** Dokumentiert als offene Lücke — zu umfangreich für diese Rubrik.