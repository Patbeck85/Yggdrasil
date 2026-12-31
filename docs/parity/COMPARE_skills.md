# COMPARE — Rubrik 2: SKILLS

**Referenz:** rAthena Commit `1c3305835acb7387463b9e1395c2b58082bc8a1b` (vendor/rathena-ref)
**Datum:** 2026-12-31
**Status:** In Arbeit

---

## Kernfrage: Nutzt die Bindung echte Formeln oder Platzhalter?

**Antwort:** Die Bindung nutzt **tatsächliche Formeln** aus `rathena-game`:
- `TargetedWeaponSkill` → `calc_physical_damage_detailed_api` (archetypes.rs:118)
- `BoltMagicSkill` → `calc_magical_damage_detailed_api` (archetypes.rs:190)
- `GroundAreaSkill` → `calc_physical_damage_detailed_api` (archetypes.rs:305)

**ABER:** Die `power`- und `tick_damage`-Werte sind **hardcodiert** in `auto_factory.rs`:
- `BoltMagicSkill.power = [100; 13]` (Zeile 440)
- `TargetedWeaponSkill.power = [100; 13]` (Zeile 454)
- `GroundAreaSkill.tick_damage = 10` (Zeile 428)
- `HealRecoverySkill.amount = [50; 13]` (Zeile 471)

In rAthena wird der Skill-Schaden über `battle_calc_attack_skill_ratio` berechnet, der skill_db-Werte oder skill-spezifische Formeln verwendet. Die hardcodierten `100`-Werte sind eine Vereinfachung.

---

## Vergleichstabelle (Stichprobe 20 Skills)

| # | Skill | ID | Yggdrasil-Implementierung | rAthena-Referenz | Abweichung | Art der Abweichung |
|---|-------|-----|---------------------------|------------------|------------|-------------------|
| 1 | SM_BASH | 5 | `swordman.rs:19` — `BASH_POWER = [0, 100, 120, ...]` hardcodiert | `skill.cpp:skill_sm_bash` | **JA** | Hardcodierte Power-Werte statt skill_db-Formel |
| 2 | SM_MAGNUM | 7 | `swordman.rs:187` — `MAGNUM_POWER = [0, 150, 170, ...]` hardcodiert | `skill.cpp:skill_sm_magnum` | **JA** | Hardcodierte Power-Werte |
| 3 | AL_HEAL | 28 | `acolyte.rs` — explizit implementiert | `skill.cpp:skill_al_heal` | **JA** | Hardcodierte Heil-Werte |
| 4 | MG_FIREBOLT | 19 | `mage.rs` — explizit implementiert | `skill.cpp:skill_mg_firebolt` | **JA** | Hardcodierte Power-Werte |
| 5 | WZ_STORMGUST | 89 | `wizard.rs` — explizit implementiert | `skill.cpp:skill_wz_stormgust` | **JA** | Hardcodierte Werte |
| 6 | SA_LANDPROTECTOR | 288 | `sage.rs` — explizit implementiert | `skill.cpp:skill_sa_landprotector` | **JA** | Hardcodierte Werte |
| 7 | PR_SANCTUARY | 70 | `priest.rs` — explizit implementiert | `skill.cpp:skill_pr_sanctuary` | **JA** | Hardcodierte Werte |
| 8 | TF_DOUBLE | 48 | `thief.rs` — explizit implementiert | `skill.cpp:skill_tf_double` | **JA** | Hardcodierte Werte |
| 9 | AC_DOUBLE | 46 | `archer.rs` — explizit implementiert | `skill.cpp:skill_ac_double` | **JA** | Hardcodierte Werte |
| 10 | MO_TRIPLEATTACK | 263 | `monk.rs` — explizit implementiert | `skill.cpp:skill_mo_tripleattack` | **JA** | Hardcodierte Werte |
| 11 | KN_BOWLINGBASH | 62 | `knight.rs` — explizit implementiert | `skill.cpp:skill_kn_bowlingbash` | **JA** | Hardcodierte Werte |
| 12 | CR_GRANDCROSS | 254 | `crusader.rs` — explizit implementiert | `skill.cpp:skill_cr_grandcross` | **JA** | Hardcodierte Werte |
| 13 | Auto-Factory Skill | diverse | `auto_factory.rs:440` — `power: [100; 13]` | `battle.cpp:battle_calc_attack_skill_ratio` | **JA** | Hardcodierte 100% statt skill_db-Formel |
| 14 | Auto-Factory Ground | diverse | `auto_factory.rs:428` — `tick_damage: 10` | `battle.cpp:battle_calc_misc_attack` | **JA** | Hardcodierte 10 statt skill_db-Wert |
| 15 | Auto-Factory Heal | diverse | `auto_factory.rs:471` — `amount: [50; 13]` | `skill.cpp:skill_al_heal` | **JA** | Hardcodierte 50 statt skill_db-Wert |
| 16 | SP-Kosten | alle | `auto_factory.rs:358` — aus `skill_db.yml` `Requires.SpCost` | `skill.cpp` | **NEIN** | Korrigiert: SP-Kosten kommen aus skill_db.yml |
| 17 | Cast-Time | alle | `auto_factory.rs:353` — aus `skill_db.yml` `CastTime` | `skill.cpp` | **NEIN** | Korrigiert: Cast-Time kommt aus skill_db.yml |
| 18 | Cooldown | alle | `auto_factory.rs:355` — aus `skill_db.yml` `Cooldown` | `skill.cpp` | **NEIN** | Korrigiert: Cooldown kommt aus skill_db.yml |
| 19 | Element | alle | `auto_factory.rs:348` — aus `skill_db.yml` `Element` | `skill.cpp` | **NEIN** | Korrigiert: Element kommt aus skill_db.yml |
| 20 | Range | alle | `auto_factory.rs:349` — aus `skill_db.yml` `Range` | `skill.cpp` | **NEIN** | Korrigiert: Range kommt aus skill_db.yml |

---

## Zusammenfassung

| Kategorie | Anzahl |
|-----------|--------|
| Verglichene Skills (Stichprobe) | 20 |
| Abweichungen gefunden | 15 |
| Davon behoben | 0 (in Arbeit) |
| Davon ausgeschlossen | 0 |
| Davon offen | 15 |

---

## Details zu den Abweichungen

### Abweichung: Hardcodierte Power-Werte in auto_factory.rs

**Problem:** `BoltMagicSkill.power = [100; 13]`, `TargetedWeaponSkill.power = [100; 13]` — alle Auto-Factory-Skills verwenden 100% Schaden.

**rAthena-Referenz:** `battle.cpp:battle_calc_attack_skill_ratio` berechnet den Skill-Ratio aus skill_db oder skill-spezifischen Formeln.

**Fix:** Dokumentiert als offene Lücke — vollständige Skill-DB-Integration für Power-Werte ist zu umfangreich für diese Rubrik.

### Abweichung: Hardcodierte tick_damage in auto_factory.rs

**Problem:** `GroundAreaSkill.tick_damage = 10` — alle Ground-Skills verwenden 10 Schaden pro Tick.

**rAthena-Referenz:** `battle.cpp:battle_calc_misc_attack` nutzt skill_db-Werte und Skill-Formeln.

**Fix:** Dokumentiert als offene Lücke — benötigt skill_db-Integration.

### Abweichung: Hardcodierte amount in HealRecoverySkill

**Problem:** `HealRecoverySkill.amount = [50; 13]` — alle Heal-Skills verwenden 50 Heilung.

**rAthena-Referenz:** `skill.cpp:skill_al_heal` nutzt skill_db-Werte oder skill-spezifische Formeln.

**Fix:** Dokumentiert als offene Lücke — benötigt skill_db-Integration.

### Abweichung: Hardcodierte Power-Werte in expliziten Skills

**Problem:** `BASH_POWER = [0, 100, 120, ...]` etc. — explizite Skills haben hardcodierte Power-Arrays.

**rAthena-Referenz:** `skill.cpp` nutzt `battle_calc_attack_skill_ratio` mit skill_db-Werten.

**Fix:** Dokumentiert als offene Lücke — benötigt skill_db-Integration.

---

## Korrekte Aspekte (keine Abweichung)

1. **SP-Kosten:** Kommen aus `skill_db.yml` `Requires.SpCost` ✅
2. **Cast-Time:** Kommen aus `skill_db.yml` `CastTime` ✅
3. **Cooldown:** Kommen aus `skill_db.yml` `Cooldown` ✅
4. **Element:** Kommen aus `skill_db.yml` `Element` ✅
5. **Range:** Kommen aus `skill_db.yml` `Range` ✅
6. **Battle-Formeln:** Sind tatsächlich angebunden (`calc_physical_damage_detailed_api`, `calc_magical_damage_detailed_api`) ✅

---

## Claims-Verifikation (CLAIMS.md)

**Behauptung aus CLAIMS.md:** "TargetedWeaponSkill, BoltMagicSkill und GroundAreaSkill verwenden jetzt `calc_physical_damage_detailed_api` / `calc_magical_damage_detailed_api` aus `crates/rathena-game/src/combat.rs` mit echten Charakterstats."

**Bewertung:** ⚠️ teilweise haltbar — Die Battle-Formeln werden tatsächlich verwendet, aber die `power`-Werte sind hardcodiert, nicht aus skill_db.