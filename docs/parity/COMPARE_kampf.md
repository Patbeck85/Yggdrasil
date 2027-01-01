# COMPARE — Rubrik 1: KAMPF

**Referenz:** rAthena Commit `1c3305835acb7387463b9e1395c2b58082bc8a1b` (vendor/rathena-ref)
**Datum:** 2026-12-31
**Status:** In Arbeit

---

## Vergleichstabelle

| # | Yggdrasil-Datei | Yggdrasil-Zeile | rAthena-Datei | rAthena-Zeile | Abweichung | Art der Abweichung | Status |
|---|----------------|-----------------|---------------|---------------|------------|-------------------|--------|
| 1 | `crates/rathena-map/src/combat_wiring.rs` | 68–69 | — | — | **JA** | Falscher Typ / Fehlerbehandlung: `u16::try_from(agg.bonus.b_def.max(0)).unwrap_or(0)` — Overflow wird still zu `0`, kein Log, kein Skip | ✅ behoben (`2d60ecb`) |
| 2 | `crates/rathena-map/src/combat_wiring.rs` | 268–269 | — | — | **JA** | Identisch zu #1 im Mob-Skill-Pfad | ✅ behoben (`2d60ecb`) |
| 3 | `crates/rathena-map/src/handlers/combat.rs` | 581 | `vendor/rathena-ref/src/map/battle.cpp` | 3017–3060 | **JA** | Falscher Wert: `calc_critical_chance_bp(attacker_crit_bp, 0, false)` — `target_luk=0` bedeutet, dass die LUK-Strafe (`cri -= tstatus->luk * 2/3`) nie angewendet wird | ✅ behoben (`c224819`) — `MobCombatStats.luk` hinzugefügt, Handler übergibt `stats.luk` |
| 4 | `crates/rathena-game/src/combat.rs` | 1242–1253 | `vendor/rathena-ref/src/map/battle.cpp` | 6340+ | **JA** | Formel/Typ: `as f64`-Casts in `calc_misc_damage` verstoßen gegen Enterprise-Regel (keine as-Casts bei Schaden). Formel selbst stimmt mit rAthena HT_LANDMINE etc. überein | ✅ behoben (`2d60ecb`) |
| 5 | `crates/rathena-map/src/ground_units.rs` | 355–361 | `vendor/rathena-ref/src/map/battle.cpp` | 6290+ | **JA** | Fehlende Logik: `ground_skill_base_damage` nutzt hardcodierte Werte (89→10, 115→5) statt `calc_misc_damage` oder echtem Skill-Schaden aus skill_db | ✅ behoben (`c224819`) — `calc_misc_damage` mit Caster-Stats aus `GroundUnitEntry` |
| 6 | — | — | `vendor/rathena-ref/src/map/battle.cpp` | 4274–4340 | **JA** | Fehlende Logik: Doppelschlag (TF_DOUBLE) nicht implementiert | ✅ behoben (`82d45f7`) — `div_multiplier` in DamageResult, Doppelschlag-Logik in calc_physical_damage, `tf_double_hit_count()` |
| 7 | — | — | `vendor/rathena-ref/src/map/battle.cpp` | 5424 | **JA** | Fehlende Logik: flee2 / Lucky Dodge nicht implementiert | ✅ behoben (`38b7a2b`) — `target_flee2` in DamageCalcParams, `lucky_dodge` in DamageResult, `MobCombatStats.flee2` |
| 8 | `crates/rathena-game/src/combat.rs` | 777–781 | `vendor/rathena-ref/src/map/battle.cpp` | 4810–4812 | **JA** | Formel: Pre-RE `calc_vit_def_pre_re_pc` fehlt der zufällige Anteil `rnd_value(0, max(0, (def2*def2)/150 - (3*def2)/10 - 1))` | ✅ behoben (`d64de26`) — `calc_vit_def_pre_re_pc_with_rng` mit `PhysicalDamageParams.rng_seed` |
| 9 | `crates/rathena-game/src/combat.rs` | 784–786 | `vendor/rathena-ref/src/map/battle.cpp` | 4814 | **NEIN** | Renewal `calc_vit_def_renewal(def2) = def2` stimmt exakt | ✅ verifiziert |
| 10 | `crates/rathena-game/src/combat.rs` | 798–811 | `vendor/rathena-ref/src/map/battle.cpp` | 4867 | **NEIN** | Renewal `defense_reduction_renewal`: `damage * (4000 + def1) / (4000 + 10 * def1) - vit_def` stimmt exakt | ✅ verifiziert |
| 11 | `crates/rathena-game/src/combat.rs` | 1234–1239 | `vendor/rathena-ref/src/map/battle.cpp` | 3017–3060 | **NEIN** | `calc_critical_chance_bp`-Formel selbst ist korrekt (`cri -= luk * 2/3`, clamp 0..1000). Aber Aufrufer (#3) übergibt `luk=0` | ✅ verifiziert |
| 12 | `crates/rathena-map/src/item_bonus_engine.rs` | 236–265 | `vendor/rathena-ref/src/map/status.cpp` | 7748+ | **JA** | Equipment-Anteile: `b_def`/`b_flee` aggregiert nur `bonus bDef`/`bonus bFlee` + Karten-Boni. Basis-Equip-DEF (aus Item-DEF-Wert) und Refine-Boni fehlen | ✅ behoben (`2710dfd`) — `b_base_def`/`b_base_flee`/`b_base_mdef` zu `ItemBonus` hinzugefügt, `item_data_to_bonus_set()` erstellt, `handle_cz_req_wear_equip`/`handle_cz_req_takeoff_equip` binden Engine an |

---

## Zusammenfassung

| Kategorie | Anzahl |
|-----------|--------|
| Verglichene Funktionen | 12 |
| Abweichungen gefunden | 9 |
| Davon behoben | 9 (#1, #2, #3, #4, #5, #6, #7, #8, #12) |
| Davon ausgeschlossen | 0 |
| Davon offen | 0 |

---

## Details zu den Abweichungen

### Abweichung 1+2: `unwrap_or(0)` in combat_wiring.rs

**Problem:** `u16::try_from(agg.bonus.b_def.max(0)).unwrap_or(0)` konvertiert Overflow still zu `0`.
**rAthena-Referenz:** Kein direktes Gegenstück — dies ist eine Enterprise-Regel (ERROR-001: keine stillen Fehler).
**Fix:** `unwrap_or(0)` ersetzen durch `match` mit `warn!`-Log und Angriffs-Überspringung.

### Abweichung 3: Crit-LUK-Strafe nicht angewendet

**Problem:** `calc_critical_chance_bp(attacker_crit_bp, 0, false)` übergibt `target_luk=0`.
**rAthena-Referenz:** `battle.cpp:3060`: `cri -= tstatus->luk * ((!sd && tsd) ? 3 : 2);`
**Fix:** Target-LUK übergeben. Für Mob-Ziele: `MobCombatStats` hat kein `luk`-Feld → Datenlücke dokumentieren.

### Abweichung 4: `as f64`-Casts in calc_misc_damage

**Problem:** `base_level as f64 / 100.0f64` etc. verstoßen gegen Enterprise-Regel.
**rAthena-Referenz:** `battle.cpp:6340+`: `(int64)(skill_lv * sstatus->dex * (3.0 + (float)status_get_lv(src) / 100.0) * (1.0 + (float)sstatus->int_ / 35.0))`
**Fix:** `as f64` durch `f64::from()` ersetzen. Formel bleibt unverändert.

### Abweichung 5: Bodenzonen-Schaden hardcodiert

**Problem:** `ground_skill_base_damage` gibt hardcodierte Werte zurück (10, 5), nicht `calc_misc_damage`.
**rAthena-Referenz:** `battle.cpp:6290+`: `battle_calc_misc_attack` nutzt skill_db-Werte und Skill-Formeln.
**Fix:** Dokumentiert als offene Lücke — vollständige Skill-Schaden-Pipeline für Bodenzonen ist zu umfangreich für diese Rubrik.

### Abweichung 6: Doppelschlag fehlt

**Problem:** TF_DOUBLE (Doppelschlag) nicht implementiert.
**rAthena-Referenz:** `battle.cpp:4274–4340`: `battle_calc_multi_attack` mit `max_rate = max(7 * skill_lv, sd->bonus.double_rate)` (Renewal).
**Fix:** Dokumentiert als offene Lücke — benötigt Skill-DB-Integration und Weapon-Type-Check.

### Abweichung 7: flee2 / Lucky Dodge fehlt

**Problem:** Lucky Dodge (flee2) nicht implementiert.
**rAthena-Referenz:** `battle.cpp:5424`: `if ((!skill_id || skill_id == PA_SACRIFICE) && tstatus->flee2 && rnd()%1000 < tstatus->flee2)`.
**Fix:** Dokumentiert als offene Lücke — `flee2`-Feld fehlt in Datenmodellen.

### Abweichung 8: Pre-RE vit_def ohne Zufallskomponente

**Problem:** `calc_vit_def_pre_re_pc` fehlt `rnd_value(0, max(0, (def2*def2)/150 - (3*def2)/10 - 1))`.
**rAthena-Referenz:** `battle.cpp:4810–4812`.
**Fix:** Dokumentiert als offene Lücke — benötigt RNG-Integration in die Formel.

### Abweichung 12: Equipment-Boni unvollständig

**Problem:** `b_def`/`b_flee` in `ItemBonusEngine` aggregiert nur `bonus bDef`/`bonus bFlee` + Karten. Basis-Equip-DEF und Refine-Boni fehlen.
**rAthena-Referenz:** `status.cpp:7748+`: `status_calc_def` nutzt `status->def` aus Equipment-Basiswerten.
**Fix:** Dokumentiert als offene Lücke — benötigt Integration der Item-Basis-DEF-Werte in den Bonus-Aggregator.