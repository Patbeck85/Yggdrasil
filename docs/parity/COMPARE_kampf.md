# COMPARE — Rubrik 1: KAMPF

**Referenz:** rAthena Commit `1c3305835acb7387463b9e1395c2b58082bc8a1b` (vendor/rathena-ref)
**Datum:** 2027-01-01 (neu ermittelt gegen den Code, siehe docs/parity/CLAIMS.md)
**Status:** Abgeschlossen

---

## Vergleichstabelle

| # | Yggdrasil-Datei | Yggdrasil-Zeile | rAthena-Datei | rAthena-Zeile | Abweichung | Art der Abweichung | Status |
|---|----------------|-----------------|---------------|---------------|------------|-------------------|--------|
| 1 | `crates/rathena-map/src/combat_wiring.rs` | 68–69 | — | — | **JA** | Falscher Typ / Fehlerbehandlung: `u16::try_from(agg.bonus.b_def.max(0)).unwrap_or(0)` — Overflow wurde still zu `0`, kein Log, kein Skip | ✅ behoben (`2d60ecb` + `f0dd80b`) |
| 2 | `crates/rathena-map/src/combat_wiring.rs` | 268–269 | — | — | **JA** | Identisch zu #1 im Mob-Skill-Pfad | ✅ behoben (`2d60ecb` + `f0dd80b`) |
| 3 | `crates/rathena-map/src/handlers/combat.rs` | 581 | `vendor/rathena-ref/src/map/battle.cpp` | 3017–3060 | **JA** | Falscher Wert: `calc_critical_chance_bp(attacker_crit_bp, 0, false)` — `target_luk=0` bedeutete, dass die LUK-Strafe nie angewendet wurde | ✅ behoben (`c224819`) — `MobCombatStats.luk` vorhanden, Handler übergibt `stats.luk` (Zeile 584) |
| 4 | `crates/rathena-game/src/combat.rs` | 1242–1253 | `vendor/rathena-ref/src/map/battle.cpp` | 6340+ | **JA** | Formel/Typ: `as f64`-Casts in `calc_misc_damage` verstoßen gegen Enterprise-Regel (keine as-Casts bei Schaden). Formel selbst stimmt mit rAthena HT_LANDMINE etc. überein | ✅ behoben (`f0dd80b`) — alle as-Casts entfernt, `NumCast::from(i64)` / `f64::from()` |
| 5 | `crates/rathena-map/src/ground_units.rs` | 355–361 | `vendor/rathena-ref/src/map/battle.cpp` | 6290+ | **JA** | Fehlende Logik: `ground_skill_base_damage` nutzte hardcodierte Werte (89→10, 115→5) statt `calc_misc_damage` | ✅ behoben (`c224819`) — `calc_misc_damage` mit Caster-Stats aus `GroundUnitEntry` |
| 6 | — | — | `vendor/rathena-ref/src/map/battle.cpp` | 4274–4340 | **JA** | Fehlende Logik: Doppelschlag (TF_DOUBLE) nicht implementiert | ✅ behoben (`82d45f7`) — `div_multiplier` in DamageResult, Doppelschlag-Logik in `calc_physical_damage`, `tf_double_hit_count()` |
| 7 | — | — | `vendor/rathena-ref/src/map/battle.cpp` | 5424 | **JA** | Fehlende Logik: flee2 / Lucky Dodge nicht implementiert | ✅ behoben (`38b7a2b`) — `target_flee2` in DamageCalcParams, `lucky_dodge` in DamageResult, `MobCombatStats.flee2` |
| 8 | `crates/rathena-game/src/combat.rs` | 777–781 | `vendor/rathena-ref/src/map/battle.cpp` | 4810–4812 | **JA** | Formel: Pre-RE `calc_vit_def_pre_re_pc` fehlte der zufällige Anteil `rnd_value(0, max(0, (def2*def2)/150 - (3*def2)/10 - 1))` | ✅ behoben (`d64de26`) — `calc_vit_def_pre_re_pc_with_rng` mit `PhysicalDamageParams.rng_seed` |
| 9 | `crates/rathena-game/src/combat.rs` | 784–786 | `vendor/rathena-ref/src/map/battle.cpp` | 4814 | **NEIN** | Renewal `calc_vit_def_renewal(def2) = def2` stimmt exakt | ✅ verifiziert |
| 10 | `crates/rathena-game/src/combat.rs` | 798–811 | `vendor/rathena-ref/src/map/battle.cpp` | 4867 | **NEIN** | Renewal `defense_reduction_renewal`: `damage * (4000 + def1) / (4000 + 10 * def1) - vit_def` stimmt exakt | ✅ verifiziert |
| 11 | `crates/rathena-game/src/combat.rs` | 1234–1239 | `vendor/rathena-ref/src/map/battle.cpp` | 3017–3060 | **NEIN** | `calc_critical_chance_bp`-Formel selbst korrekt (`cri -= luk * 2/3`, clamp 0..1000). Aufrufer übergibt jetzt `stats.luk` statt `luk=0` | ✅ verifiziert |
| 12 | `crates/rathena-map/src/item_bonus_engine.rs` | 236–265 | `vendor/rathena-ref/src/map/status.cpp` | 7748+ | **JA** | Equipment-Anteile: `b_def`/`b_flee` aggregiert nur `bonus bDef`/`bonus bFlee` + Karten-Boni. Basis-Equip-DEF und Refine-ATK fehlten | ✅ behoben (`2710dfd` + `308b6d9`) — `b_base_def`/`b_base_flee`/`b_base_mdef` zu `ItemBonus` hinzugefügt, `item_data_to_bonus_set()` erstellt, Equip/Takeoff binden Engine an, `b_refine_atk` via `refine_atk_bonus(refine_level)` angebunden |
| 13 | `crates/rathena-map/src/item_bonus_engine.rs` | 42, 190–193, 276–277, 302–303 | `vendor/rathena-ref/src/map/status.cpp` | 4014–4015, 4096 | **JA** | Refine-DEF auf Rüstungen fehlte: `ItemBonus` kannte kein `b_refine_def`-Feld, `apply_item_bonus` addierte keinen Refine-DEF-Bonus | ✅ behoben (`fa298c6`) — `ItemBonus.b_refine_def` hinzugefügt, `apply_item_bonus(refine_level)` addiert `refine_def_bonus(refine_level)` (Armor-Bonus aus refine.yml), Unit-Test gegen Referenzwert (Stufe 7 → 10 = (1000+50)/100) |

---

## Zusammenfassung

| Kategorie | Anzahl |
|-----------|--------|
|| Verglichene Funktionen | 13 |
| Abweichungen gefunden | 10 |
| Davon behoben | 10 (#1, #2, #3, #4, #5, #6, #7, #8, #12, #13) |
| Davon verifiziert (keine Abweichung) | 3 (#9, #10, #11) |
| Davon ausgeschlossen | 0 |
| Davon offen | 0 |

---

## Details zu den Abweichungen

### Abweichung 1+2: `unwrap_or(0)` in combat_wiring.rs
**Problem:** `u16::try_from(agg.bonus.b_def.max(0)).unwrap_or(0)` konvertierte Overflow still zu `0`.
**rAthena-Referenz:** Kein direktes Gegenstück — dies ist eine Enterprise-Regel (keine stillen Fehler).
**Fix:** `unwrap_or(0)` ersetzt durch `match` mit `warn!`-Log und Angriff/Skill-Überspringen (Commit `2d60ecb`); alle weiteren stillen `as`-Casts in `combat.rs` entfernt (Commit `f0dd80b`).

### Abweichung 3: Crit-LUK-Strafe
**Problem:** `calc_critical_chance_bp(attacker_crit_bp, 0, false)` übergab `target_luk=0`.
**rAthena-Referenz:** `battle.cpp:3017–3060` (`is_attack_critical`): `cri -= tstatus->luk * ((!sd && tsd) ? 3 : 2)`.
**Fix:** `MobCombatStats.luk` ergänzt, Handler übergibt `stats.luk` (`handlers/combat.rs:584`, Commit `c224819`). Keine Datenlücke mehr.

### Abweichung 4: `as f64`-Casts in calc_misc_damage
**Problem:** `base_level as f64 / 100.0f64` etc. verstoßen gegen Enterprise-Regel.
**rAthena-Referenz:** `battle.cpp:6340+`: `(int64)(skill_lv * sstatus->dex * (3.0 + (float)status_get_lv(src) / 100.0) * (1.0 + (float)sstatus->int_ / 35.0))`.
**Fix:** `as f64` entfernt durch `f64::from()` / `NumCast::from()` (identische Bits, Rundung unverändert); alle restlichen `as`-Casts in `combat.rs` (Schaden, DEF, Flee, Level, IDs, Koordinaten) durch checked Arithmetik / `From` / `try_with unwrap_or` ersetzt (Commit `f0dd80b`, Grep-Check: 0 Treffer in Nicht-Test-Code).

### Abweichung 5: Bodenzonen-Schaden
**Problem:** `ground_skill_base_damage` gab hardcodierte Werte zurück (10, 5) statt `calc_misc_damage`.
**rAthena-Referenz:** `battle.cpp:6290+`: `battle_calc_misc_attack` nutzt skill_db-Werte und Skill-Formeln.
**Fix:** `calc_misc_damage` mit Caster-Stats aus `GroundUnitEntry` (Commit `c224819`).

### Abweichung 6: Doppelschlag (TF_DOUBLE)
**Problem:** TF_DOUBLE nicht implementiert.
**rAthena-Referenz:** `battle.cpp:4274–4340`: `battle_calc_multi_attack` mit `max_rate = max(7 * skill_lv, sd->bonus.double_rate)` (Renewal).
**Fix:** `div_multiplier` in `DamageResult`, Doppelschlag-Logik in `calc_physical_damage`, `tf_double_hit_count()` (Commit `82d45f7`).

### Abweichung 7: flee2 / Lucky Dodge
**Problem:** Lucky Dodge (flee2) nicht implementiert.
**rAthena-Referenz:** `battle.cpp:5424`: `if ((!skill_id || skill_id == PA_SACRIFICE) && tstatus->flee2 && rnd()%1000 < tstatus->flee2)`.
**Fix:** `target_flee2` in `DamageCalcParams`, `lucky_dodge` in `DamageResult`, `MobCombatStats.flee2` (Commit `38b7a2b`).

### Abweichung 8: Pre-RE vit_def ohne Zufallskomponente
**Problem:** `calc_vit_def_pre_re_pc` fehlte `rnd_value(0, max(0, (def2*def2)/150 - (3*def2)/10 - 1))`.
**rAthena-Referenz:** `battle.cpp:4810–4812`.
**Fix:** `calc_vit_def_pre_re_pc_with_rng` mit `PhysicalDamageParams.rng_seed`; `rng_seed == 0` bleibt deterministisch (Commit `d64de26`).

### Abweichung 12: Equipment-Boni
**Problem:** `b_def`/`b_flee` in `ItemBonusEngine` aggregierten nur `bonus bDef`/`bonus bFlee` + Karten. Basis-Equip-DEF und Refine-Boni fehlten.
**rAthena-Referenz:** `status.cpp:7748+`: `status_calc_def` nutzt Equipment-Basiswerte; `status.cpp:3965–3966`: `patk/smatk += refine * 2`.
**Fix:** `b_base_def`/`b_base_flee`/`b_base_mdef` zu `ItemBonus` hinzugefügt, `item_data_to_bonus_set()` erstellt, Equip/Takeoff binden Engine an (Commit `2710dfd`). `b_refine_atk` via `apply_item_bonus(refine_level)` + `refine_atk_bonus()` angebunden, Unit-Test gegen Referenzwert (Stufe 7 → 14 = refine*2, Commit `308b6d9`).
