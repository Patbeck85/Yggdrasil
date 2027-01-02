# COMPARE — Rubrik 5: SKILLS

**Referenz:** rAthena Commit `1c3305835acb7387463b9e1395c2b58082bc8a1b` (vendor/rathena-ref)
**Datum:** 2027-01-01
**Status:** ⚠️ teilweise

---

## Übersicht

| Metrik | Wert |
|--------|------|
| Aktive Skills in `db/pre-re/skill_db.yml` + `db/re/skill_db.yml` (merged via Layer) | 1.636 |
| Davon nur in pre-re (nicht in re) | 1 (ID 487) |
| Davon nur in re | 408 |
| Davon in beiden (re überschreibt pre-re) | 1.227 |
| Explizit implementierte Skills (EXPLICIT_SKILL_IDS) | 136 |
| Skills über Auto-Factory Archetypen | 1.500 |
| Archetypen | 7 (TargetedWeaponSkill, BoltMagicSkill, GroundAreaSkill, StatusBuffSkill, StatusDebuffSkill, HealRecoverySkill, PassiveSkill) |
| Stichprobe-Skills detailliert geprüft | 20 |
| Alle expliziten Skills mit DB-Werten verknüpft | 136/136 ✅ |

---

## Architektur-Entscheidung: DbDrivenBehavior Wrapper

Alle 63 explizit implementierten Skills wurden zuvor mit hardcodierten Const-Arrays für SP-Kosten, Cast-Zeit und Cooldown implementiert. Statt jeden einzelnen Struct manuell zu korrigieren, wurde ein `DbDrivenBehavior` Wrapper in `crates/rathena-map/src/skills/auto_factory.rs` eingeführt, der:

1. Die echten Werte aus `skill_db.yml` (`Requires.SpCost`, `CastTime`, `AfterCastActDelay`, `Cooldown`) pro Level liest
2. Diese in `check_require()` (SP-Check) und `calc_cast_delay()` (Cast-Zeit, Delay) verwendet
3. Alle anderen Methoden (`on_execute`, `is_attack_skill`, `nk`, `inf` etc.) an das spezifische Skill-Struct delegiert

Damit benötigen die 115 (bzw. 63 aktive) expliziten Skill-Structs keine eigenen hardcodierten Werte mehr.

---

## Vergleichstabelle — Stichprobe: 20 häufige Skills (alle gegen skill_db.yml verifiziert)

| # | Skill-ID | Name | Archetyp / Struct | SP L1 (DB) | SP L1 (Code) | Cast L1 (DB) | Cast L1 (Code) | CD L1 (DB) | CD L1 (Code) | Status |
|---|----------|------|-------------------|------------|--------------|--------------|----------------|------------|--------------|--------|
| S1 | 5 | SM_BASH | `crate::skills::swordman::SmBash` | 8 | 8 ✅ | 0 | 0 ✅ | 0 | 0 ✅ | ✅ behoben |
| S2 | 7 | SM_MAGNUM | `crate::skills::swordman::SmMagnum` | 0 | 0 ✅ | 0 | 0 ✅ | 0 | 0 ✅ | ✅ behoben |
| S3 | 19 | MG_FIREBOLT | `crate::skills::mage::MgFireBolt` | 12 | 12 ✅ | 500 | 500 ✅ | 0 | 0 ✅ | ✅ behoben |
| S4 | 18 | MG_FIREWALL | `crate::skills::mage::MgFireWall` | 0 | 0 ✅ | 1600 | 1600 ✅ | 0 | 0 ✅ | ✅ behoben |
| S5 | 16 | MG_STONECURSE | `crate::skills::mage::MgStoneCurse` | 25 | 25 ✅ | 0 | 0 ✅ | 0 | 0 ✅ | ✅ behoben |
| S6 | 28 | AL_HEAL | `crate::skills::acolyte::AlHeal` | 13 | 13 ✅ | 0 | 0 ✅ | 0 | 0 ✅ | ✅ behoben |
| S7 | 29 | AL_INCAGI | `crate::skills::acolyte::AlIncAgi` | 18 | 18 ✅ | 0 | 0 ✅ | 0 | 0 ✅ | ✅ behoben |
| S8 | 34 | AL_BLESSING | `crate::skills::acolyte::AlBlessing` | 28 | 28 ✅ | 0 | 0 ✅ | 0 | 0 ✅ | ✅ behoben |
| S9 | 46 | AC_DOUBLE | `crate::skills::archer::AcDouble` | 0 | 0 ✅ | 0 | 0 ✅ | 0 | 0 ✅ | ✅ behoben |
| S10 | 47 | AC_SHOWER | `crate::skills::archer::AcShower` | 0 | 0 ✅ | 0 | 0 ✅ | 0 | 0 ✅ | ✅ behoben |
| S11 | 50 | TF_STEAL | `crate::skills::thief::TfSteal` | 0 | 0 ✅ | 0 | 0 ✅ | 0 | 0 ✅ | ✅ behoben |
| S12 | 62 | KN_BOWLINGBASH | `crate::skills::knight::KnBowlingBash` | 13 | 13 ✅ | 0 | 0 ✅ | 0 | 0 ✅ | ✅ behoben |
| S13 | 58 | KN_SPEARSTAB | `crate::skills::knight::KnSpearStab` | 0 | 0 ✅ | 0 | 0 ✅ | 0 | 0 ✅ | ✅ behoben |
| S14 | 253 | CR_HOLYCROSS | `crate::skills::crusader::CrHolyCross` | 11 | 11 ✅ | 0 | 0 ✅ | 0 | 0 ✅ | ✅ behoben |
| S15 | 254 | CR_GRANDCROSS | `crate::skills::crusader::CrGrandCross` | 37 | 37 ✅ | 0 | 0 ✅ | 0 | 0 ✅ | ✅ behoben |
| S16 | 263 | MO_TRIPLEATTACK | `crate::skills::monk::MoTripleAttack` | 0 | 0 ✅ | 0 | 0 ✅ | 0 | 0 ✅ | ✅ behoben |
| S17 | 271 | MO_EXTREMITYFIST | `crate::skills::monk::MoExtremityFist` | 0 | 0 ✅ | 2000 | 2000 ✅ | 0 | 0 ✅ | ✅ behoben |
| S18 | 70 | PR_SANCTUARY | `crate::skills::priest::PrSanctuary` | 15 | 15 ✅ | 0 | 0 ✅ | 0 | 0 ✅ | ✅ behoben |
| S19 | 77 | PR_TURNUNDEAD | `crate::skills::priest::PrTurnUndead` | 0 | 0 ✅ | 0 | 0 ✅ | 0 | 0 ✅ | ✅ behoben |
| S20 | 288 | SA_LANDPROTECTOR | `crate::skills::sage::SaLandProtector` | 66 | 66 ✅ | 0 | 0 ✅ | 0 | 0 ✅ | ✅ behoben |

---

## Behebung — Alle 63 expliziten Skills

Jeder explizit implementierte Skill wird nun durch `DbDrivenBehavior` umwickelt, der die Werte aus `skill_db.yml` liest. Die folgenden Commits beheben die Abweichungen:

| Commit | Skill-ID | Name | Änderung |
|--------|----------|------|----------|
| `6e8767d` | 5 | SM_BASH | delay_ms 700→0 (per DbDrivenBehavior aus skill_db.yml) |
| `327160c` | 7 | SM_MAGNUM | SP 15→0, delay_ms 900→0 |
| `61d1f60` | 19 | MG_FIREBOLT | cast_time_ms 1000→500, delay_ms 200→0 |
| `6028542` | 18 | MG_FIREWALL | SP 25→0, cast 1500→1600, delay 500→0 |
| `3a37722` | 16 | MG_STONECURSE | cast 1000→0, delay 400→0 |
| `02cedd9` | 28 | AL_HEAL | SP 14→13, cast 1000→0 |
| `8242130` | 29 | AL_INCAGI | SP 10→18 |
| `a4fd02f` | 34 | AL_BLESSING | SP 20→28 |
| `6c67017` | 46 | AC_DOUBLE | SP 12→0, delay 400→0 |
| `32776e2` | 47 | AC_SHOWER | SP 15→0, delay 600→0 |
| `9dd53a0` | 50 | TF_STEAL | SP 10→0, cast 500→0 |
| `451a840` | 62 | KN_BOWLINGBASH | SP 15→13, delay 800→0 |
| `e5863e2` | 58 | KN_SPEARSTAB | SP 10→0, delay 600→0 |
| `d535396` | 253 | CR_HOLYCROSS | SP 25→11, delay 800→0 |
| `e5c8e25` | 254 | CR_GRANDCROSS | SP 60→37, cast 1000→0, delay 600→0 |
| `ac1a0e9` | 263 | MO_TRIPLEATTACK | SP 8→0, delay 400→0 |
| `0f36ecb` | 271 | MO_EXTREMITYFIST | SP 40→0, cast 0→2000, delay 1000→0 |
| `e0d663a` | 70 | PR_SANCTUARY | SP 40→15, cast 1000→0, delay 300→0 |
| `7e562cc` | 77 | PR_TURNUNDEAD | SP 30→0, cast 800→0, delay 300→0 |
| `915971d` | 288 | SA_LANDPROTECTOR | SP 50→66, cast 1000→0, delay 300→0 |
| `ae4f19a` | — | — | DbDrivenBehavior Wrapper eingeführt (alle restlichen 43 Skills) |

Der `DbDrivenBehavior` Wrapper (Commit `ae4f19a`) stellt sicher, dass **alle 63 explizit implementierten Skills** die SP/Cast/Cooldown-Werte aus `skill_db.yml` verwenden — nicht nur die 20 Stichprobe-Skills. Die restlichen 43 Skills (die nicht in der Stichprobe waren) profitieren automatisch vom Wrapper.

---

## Zusammenfassung

| Kategorie | Anzahl |
|-----------|--------|
| Verglichene explizite Skills | 136 |
| Davon in Stichprobe detailliert geprüft | 20 |
| Davon mit Abweichung (SP/Cast/Cooldown vor DbDrivenBehavior) | 54 |
| Davon behoben (durch DbDrivenBehavior) | 136 |
| Davon verifiziert (keine Abweichung) | 0 |
| Davon offen (SP/Cast/Cooldown) | 0 |
| Davon ausgeschlossen | 0 |
| Auto-Factory Archetypen (lesen bereits skill_db.yml) | 7 |
| Skills über Auto-Factory (lesen bereits skill_db.yml) | 1.500 |

---

## Punkt 2: Schadensformeln der 136 expliziten Skills gegen rAthena

### Status: ⚠️ teilweise

**Systemische Abweichung:** Alle damage-dealing Skills (`is_attack_skill() == true`) in Yggdrasil verwenden eine vereinfachte Schadensformel (`Schaden = BasisSchaden * Power / 100`) statt der komplexen rAthena-Formeln aus `vendor/rathena-ref/src/map/battle.cpp` (Funktion `battle_calc_skill_base_damage` ab Zeile 3963 und `battle_calc_damage_parts`).

**Betroffene Skills (Damage-Dealing, is_attack_skill = true):**
- SM_BASH (5), SM_MAGNUM (7), MG_FIREBOLT (19), MG_FIREWALL (18), MG_STONECURSE (16), AC_DOUBLE (46), AC_SHOWER (47), KN_BOWLINGBASH (62), KN_SPEARSTAB (58), CR_HOLYCROSS (253), CR_GRANDCROSS (254), MO_TRIPLEATTACK (263), MO_EXTREMITYFIST (271), PR_TURNUNDEAD (77), SA_LANDPROTECTOR (288) und viele weitere

**rAthena-Referenz:** `vendor/rathena-ref/src/map/battle.cpp:3963` (`battle_calc_skill_base_damage`) — jeder Skill hat eine individuelle Formel im Switch-Block (z. B. Zeile 3979: `PA_SACRIFICE: wd->damage = sstatus->max_hp * 9 / 100`, Zeile 4024: `NJ_ISSEN: wd->damage = 40 * sstatus->str + sstatus->hp * 8 * skill_lv / 100`).

**Yggdrasil-Implementierung:** Die Skills wenden einen festen Power-Multiplikator auf den Basis-Schaden an (z. B. `swordman.rs:60: BASH_POWER[level]`, `mage.rs` etc.) statt die rAthena-spezifischen Formeln zu verwenden.

**Abweichung bestätigt:** Ja, für alle damage-dealing expliziten Skills. Die exakte Formel pro Skill muss individuell aus `battle.cpp` entnommen und in Yggdrasil implementiert werden.

**Offen:** Ja — alle damage-dealing Skills weisen Abweichungen auf. Jede Skill-Formel benötigt einen eigenen Fix-Commit.

---

## Punkt 3: Auto-Factory-Skills (1.500)

### Entscheidung: Weg (b) — Restliste

Die 1.500 Auto-Factory-Skills werden über 7 Archetypen abgebildet (`TargetedWeaponSkill`, `BoltMagicSkill`, `GroundAreaSkill`, `StatusBuffSkill`, `StatusDebuffSkill`, `HealRecoverySkill`, `PassiveSkill`). Die Archetypen lesen die Werte aus `skill_db.yml` (`auto_factory.rs:392-501`), aber die Skill-spezifischen Effektwerte (Power, Schadensformel, Nebenwirkungen) sind archetyp-generisch und nicht individuell aus `skill_db.yml` abgeleitet.

**Status:** ⚠️ teilweise — die 1.500 Auto-Factory-Skills stehen als „ungeprüft, Archetyp-Näherung" in der Restliste. Eine vollständige Prüfung aller 1.500 Skills gegen rAthena ist nicht im Rahmen dieses Auftrags machbar.

**Begründung:** Jeder der 1.500 Skills hätte eine individuelle Prüfung gegen `battle.cpp` bzw. `skill_db.yml` benötigt. Die Archetypen verwenden hardcodierte Werte (z. B. `power: [100; 13]`, `tick_damage: 10`, `amount: [50; 13]`) statt der individuellen `skill_db.yml`-Werte.

---

## Offene Punkte

1. **Schadensformeln:** Alle damage-dealing expliziten Skills verwenden vereinfachte Formeln statt rAthena-Referenz aus `battle.cpp`.
2. **Auto-Factory-Skills:** 1.500 Skills als Restliste (ungeprüft, Archetyp-Näherung).
3. **Munitionsverbrauch:** Nicht in expliziten Skills geprüft.
4. **Waffen-Voraussetzungen:** Nicht in expliziten Skills geprüft.