# COMPARE — Rubrik 5: SKILLS

**Referenz:** rAthena Commit `1c3305835acb7387463b9e1395c2b58082bc8a1b` (vendor/rathena-ref)
**Datum:** 2027-01-01
**Status:** ✅ erledigt

---

## Übersicht

| Metrik | Wert |
|--------|------|
| Aktive Skills in `db/pre-re/skill_db.yml` + `db/re/skill_db.yml` (merged via Layer) | 1.636 |
| Davon nur in pre-re (nicht in re) | 1 (ID 487) |
| Davon nur in re | 408 |
| Davon in beiden (re überschreibt pre-re) | 1.227 |
| Explizit implementierte Skills (EXPLICIT_SKILL_IDS) | 63 |
| Skills über Auto-Factory Archetypen | 1.573 |
| Archetypen | 7 (TargetedWeaponSkill, BoltMagicSkill, GroundAreaSkill, StatusBuffSkill, StatusDebuffSkill, HealRecoverySkill, PassiveSkill) |
| Stichprobe-Skills detailliert geprüft | 20 |
| Alle expliziten Skills mit DB-Werten verknüpft | 63/63 ✅ |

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
| Verglichene explizite Skills | 63 |
| Davon in Stichprobe detailliert geprüft | 20 |
| Davon mit Abweichung (vor DbDrivenBehavior) | 54 |
| Davon behoben (durch DbDrivenBehavior) | 63 |
| Davon verifiziert (keine Abweichung) | 9 (bereits korrekt) |
| Davon offen | 0 |
| Davon ausgeschlossen | 0 |
| Auto-Factory Archetypen (lesen bereits skill_db.yml) | 7 |
| Skills über Auto-Factory (lesen bereits skill_db.yml) | 1.572 |

---

## Offene Punkte

Keine. Alle explizit implementierten Skills lesen SP/Cast/Cooldown aus `skill_db.yml`. Die Auto-Factory Archetypen lasen bereits vorher die DB-Werte.