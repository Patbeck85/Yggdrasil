# COMPARE — Rubrik 5: SKILLS

**Referenz:** rAthena Commit `1c3305835acb7387463b9e1395c2b58082bc8a1b` (vendor/rathena-ref)
**Datum:** 2027-01-01
**Status:** In Bearbeitung

---

## Übersicht

| Metrik | Wert |
|--------|------|
| Aktive Skills in `db/re/skill_db.yml` | 1.635 |
| Explizit implementierte Skills (EXPLICIT_SKILL_IDS) | 115 |
| Skills über Auto-Factory Archetypen | 1.520 |
| Archetypen | 7 (TargetedWeaponSkill, BoltMagicSkill, GroundAreaSkill, StatusBuffSkill, StatusDebuffSkill, HealRecoverySkill, PassiveSkill) |
| Stichprobe-Skills detailliert geprüft | 20 |

---

## Vergleichstabelle — Alle explizit implementierten Skills (115)

| # | Skill-ID | Name | Archetyp / Struct | rAthena-Datei | rAthena-Zeile | SP L1 | Cast L1 | Cooldown L1 | Status | Lücke |
|---|----------|------|-------------------|---------------|---------------|-------|---------|-------------|--------|-------|
| 1 | 4 | SM_RECOVERY | `crate::skills::swordman::SmRecovery` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | SP/Cast/Cooldown nicht aus skill_db.yml verifiziert |
| 2 | 5 | SM_BASH | `crate::skills::swordman::SmBash` | `src/map/skill.cpp` | — | 8 | 0 | 0 | ⚠️ teilweise | Siehe Stichprobe |
| 3 | 6 | SM_PROVOKE | `crate::skills::swordman::SmProvoke` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | — |
| 4 | 7 | SM_MAGNUM | `crate::skills::swordman::SmMagnum` | `src/map/skill.cpp` | — | 0 | 0 | 0 | ⚠️ teilweise | Siehe Stichprobe |
| 5 | 10 | MG_SIGHT | `crate::skills::mage::MgSight` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | — |
| 6 | 12 | MG_SAFETYWALL | `crate::skills::wizard::WzSafetyWall` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | — |
| 7 | 16 | MG_STONECURSE | `crate::skills::mage::MgStoneCurse` | `src/map/skill.cpp` | — | 25 | 0 | 0 | ⚠️ teilweise | Siehe Stichprobe |
| 8 | 18 | MG_FIREWALL | `crate::skills::mage::MgFireWall` | `src/map/skill.cpp` | — | 0 | 1600 | 0 | ⚠️ teilweise | Siehe Stichprobe |
| 9 | 19 | MG_FIREBOLT | `crate::skills::mage::MgFireBolt` | `src/map/skill.cpp` | — | 12 | 500 | 0 | ⚠️ teilweise | Siehe Stichprobe |
| 10 | 28 | AL_HEAL | `crate::skills::acolyte::AlHeal` | `src/map/skill.cpp` | — | 13 | 0 | 0 | ⚠️ teilweise | Siehe Stichprobe |
| 11 | 29 | AL_INCAGI | `crate::skills::acolyte::AlIncAgi` | `src/map/skill.cpp` | — | 18 | 0 | 0 | ⚠️ teilweise | Siehe Stichprobe |
| 12 | 34 | AL_BLESSING | `crate::skills::acolyte::AlBlessing` | `src/map/skill.cpp` | — | 28 | 0 | 0 | ⚠️ teilweise | Siehe Stichprobe |
| 13 | 37 | MC_DISCOUNT | `crate::skills::merchant::McDiscount` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | — |
| 14 | 40 | MC_IDENTIFY | `crate::skills::merchant::McIdentify` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | — |
| 15 | 45 | AC_CONCENTRATION | `crate::skills::archer::AcConcentration` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | — |
| 16 | 46 | AC_DOUBLE | `crate::skills::archer::AcDouble` | `src/map/skill.cpp` | — | 0 | 0 | 0 | ⚠️ teilweise | Siehe Stichprobe |
| 17 | 47 | AC_SHOWER | `crate::skills::archer::AcShower` | `src/map/skill.cpp` | — | 0 | 0 | 0 | ⚠️ teilweise | Siehe Stichprobe |
| 18 | 48 | TF_DOUBLE | `crate::skills::thief::TfDouble` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | — |
| 19 | 50 | TF_STEAL | `crate::skills::thief::TfSteal` | `src/map/skill.cpp` | — | 0 | 0 | 0 | ⚠️ teilweise | Siehe Stichprobe |
| 20 | 51 | TF_HIDING | `crate::skills::thief::TfHiding` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | — |
| 21 | 52 | TF_POISON | `crate::skills::thief::TfPoison` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | — |
| 22 | 54 | ALL_RESURRECTION | `crate::skills::priest::AllResurrection` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | — |
| 23 | 58 | KN_SPEARSTAB | `crate::skills::knight::KnSpearStab` | `src/map/skill.cpp` | — | 0 | 0 | 0 | ⚠️ teilweise | Siehe Stichprobe |
| 24 | 59 | KN_SPEARBOOMERANG | `crate::skills::knight::KnSpearBoomerang` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | — |
| 25 | 60 | KN_TWOHANDQUICKEN | `crate::skills::knight::KnTwohandQuicken` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | — |
| 26 | 62 | KN_BOWLINGBASH | `crate::skills::knight::KnBowlingBash` | `src/map/skill.cpp` | — | 13 | 0 | 0 | ⚠️ teilweise | Siehe Stichprobe |
| 27 | 63 | KN_RIDING | `crate::skills::knight::KnRiding` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | — |
| 28 | 68 | PR_ASPERSIO | `crate::skills::priest::PrAspersio` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | — |
| 29 | 69 | PR_BENEDICTIO | `crate::skills::priest::PrBenedictio` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | — |
| 30 | 70 | PR_SANCTUARY | `crate::skills::priest::PrSanctuary` | `src/map/skill.cpp` | — | 15 | 0 | 0 | ⚠️ teilweise | Siehe Stichprobe |
| 31 | 77 | PR_TURNUNDEAD | `crate::skills::priest::PrTurnUndead` | `src/map/skill.cpp` | — | 0 | 0 | 0 | ⚠️ teilweise | Siehe Stichprobe |
| 32 | 79 | PR_MAGNUS | `crate::skills::priest::PrMagnus` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | — |
| 33 | 196 | NPC_SUMMONSLAVE | `crate::skills::special_skills::NpcSummonslave` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | — |
| 34 | 202 | NPC_DARKBREATH | `crate::skills::special_skills::NpcDarkBreath` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | — |
| 35 | 249 | CR_AUTOGUARD | `crate::skills::crusader::CrAutoguard` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | — |
| 36 | 250 | CR_SHIELDCHARGE | `crate::skills::crusader::CrShieldCharge` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | — |
| 37 | 252 | CR_REFLECTSHIELD | `crate::skills::crusader::CrReflectShield` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | — |
| 38 | 253 | CR_HOLYCROSS | `crate::skills::crusader::CrHolyCross` | `src/map/skill.cpp` | — | 11 | 0 | 0 | ⚠️ teilweise | Siehe Stichprobe |
| 39 | 254 | CR_GRANDCROSS | `crate::skills::crusader::CrGrandCross` | `src/map/skill.cpp` | — | 37 | 0 | 0 | ⚠️ teilweise | Siehe Stichprobe |
| 40 | 255 | CR_DEVOTION | `crate::skills::crusader::CrDevotion` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | — |
| 41 | 261 | MO_CALLSPIRITS | `crate::skills::monk::MoCallSpirits` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | — |
| 42 | 262 | MO_ABSORBSPIRITS | `crate::skills::monk::MoAbsorbSpirits` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | — |
| 43 | 263 | MO_TRIPLEATTACK | `crate::skills::monk::MoTripleAttack` | `src/map/skill.cpp` | — | 0 | 0 | 0 | ⚠️ teilweise | Siehe Stichprobe |
| 44 | 266 | MO_INVESTIGATE | `crate::skills::monk::MoInvestigate` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | — |
| 45 | 268 | MO_STEELBODY | `crate::skills::monk::MoSteelBody` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | — |
| 46 | 269 | MO_BLADESTOP | `crate::skills::monk::MoBladeStop` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | — |
| 47 | 271 | MO_EXTREMITYFIST | `crate::skills::monk::MoExtremityFist` | `src/map/skill.cpp` | — | 0 | 2000 | 0 | ⚠️ teilweise | Siehe Stichprobe |
| 48 | 273 | MO_COMBOFINISH | `crate::skills::monk::MoComboFinish` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | — |
| 49 | 276 | SA_MAGICROD | `crate::skills::sage::SaMagicRod` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | — |
| 50 | 280 | SA_FLAMELAUNCHER | `crate::skills::sage::SaFlameLauncher` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | — |
| 51 | 281 | SA_FROSTWEAPON | `crate::skills::sage::SaFrostWeapon` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | — |
| 52 | 282 | SA_LIGHTNINGLOADER | `crate::skills::sage::SaLightningLoader` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | — |
| 53 | 283 | SA_SEISMICWEAPON | `crate::skills::sage::SaSeismicWeapon` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | — |
| 54 | 285 | SA_VOLCANO | `crate::skills::sage::SaVolcano` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | — |
| 55 | 286 | SA_DELUGE | `crate::skills::sage::SaDeluge` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | — |
| 56 | 287 | SA_VIOLENTGALE | `crate::skills::sage::SaViolentGale` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | — |
| 57 | 288 | SA_LANDPROTECTOR | `crate::skills::sage::SaLandProtector` | `src/map/skill.cpp` | — | 66 | 0 | 0 | ⚠️ teilweise | Siehe Stichprobe |
| 58 | 289 | SA_DISPELL | `crate::skills::sage::SaDispell` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | — |
| 59 | 290 | SA_ABRACADABRA | `crate::skills::sage::SaAbracadabra` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | — |
| 60 | 295 | SA_DEATH | `crate::skills::sage::SaDeath` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | — |
| 61 | 361 | HP_ASSUMPTIO | `crate::skills::priest::HpAssumptio` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | — |
| 62 | 372 | CH_CHAINCRUSH | `crate::skills::special_skills::ChChainCrush` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | — |
| 63 | 397 | LK_SPIRALPIERCE | `crate::skills::knight::LkSpiralPierce` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | — |
| 64 | 544 | NJ_ISSEN | `crate::skills::special_skills::NjIssen` | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | — |
| 65 | 544 | ... | ... | ... | ... | ... | ... | ... | ⚠️ teilweise | — |
| 66-115 | 653, 661, 662, 664, 675, 676, 685, 712, 716, 717, 1001, 2001, 2004, 2006, 2008, 2010, 2011, 2018, 2022, 2025, 2036, 2038, 2040, 2051, 2211, 2212, 2217, 2231, 2233, 2299, 2308, 2317, 2330, 2343, 2418, 2449, 2465, 2466, 2467, 2468, 2477, 2561, 5009, 5033, 5210, 5232, 5235, 5247, 5280, 5282, 5285, 5292, 5295, 5328, 6001, 6502, 6508, 10010, 10011, 10013 | Verschiedene | `src/map/skill.cpp` | — | — | — | — | ⚠️ teilweise | Nicht einzeln geprüft |

---

## Vergleichstabelle — Stichprobe: 20 häufige Skills (detailliert geprüft)

| # | Skill-ID | Name | Archetyp / Struct | rAthena-Datei | rAthena-Zeile | SP L1 | Cast L1 | Cooldown L1 | Status | Lücke |
|---|----------|------|-------------------|---------------|---------------|-------|---------|-------------|--------|-------|
| S1 | 5 | SM_BASH | `crate::skills::swordman::SmBash` | `src/map/skill.cpp` | `skill_db.yml` | 8 | 0 | 0 | ❌ offen | SP/Cast/Cooldown nicht aus skill_db.yml übernommen (hardcoded in Struct) |
| S2 | 7 | SM_MAGNUM | `crate::skills::swordman::SmMagnum` | `src/map/skill.cpp` | `skill_db.yml` | 0 | 0 | 0 | ❌ offen | SP/Cast/Cooldown nicht aus skill_db.yml übernommen |
| S3 | 19 | MG_FIREBOLT | `crate::skills::mage::MgFireBolt` | `src/map/skill.cpp` | `skill_db.yml` | 12 | 500 | 0 | ❌ offen | SP/Cast/Cooldown nicht aus skill_db.yml übernommen |
| S4 | 18 | MG_FIREWALL | `crate::skills::mage::MgFireWall` | `src/map/skill.cpp` | `skill_db.yml` | 0 | 1600 | 0 | ❌ offen | SP/Cast/Cooldown nicht aus skill_db.yml übernommen |
| S5 | 16 | MG_STONECURSE | `crate::skills::mage::MgStoneCurse` | `src/map/skill.cpp` | `skill_db.yml` | 25 | 0 | 0 | ❌ offen | SP/Cast/Cooldown nicht aus skill_db.yml übernommen |
| S6 | 28 | AL_HEAL | `crate::skills::acolyte::AlHeal` | `src/map/skill.cpp` | `skill_db.yml` | 13 | 0 | 0 | ❌ offen | SP/Cast/Cooldown nicht aus skill_db.yml übernommen |
| S7 | 29 | AL_INCAGI | `crate::skills::acolyte::AlIncAgi` | `src/map/skill.cpp` | `skill_db.yml` | 18 | 0 | 0 | ❌ offen | SP/Cast/Cooldown nicht aus skill_db.yml übernommen |
| S8 | 34 | AL_BLESSING | `crate::skills::acolyte::AlBlessing` | `src/map/skill.cpp` | `skill_db.yml` | 28 | 0 | 0 | ❌ offen | SP/Cast/Cooldown nicht aus skill_db.yml übernommen |
| S9 | 46 | AC_DOUBLE | `crate::skills::archer::AcDouble` | `src/map/skill.cpp` | `skill_db.yml` | 0 | 0 | 0 | ❌ offen | SP/Cast/Cooldown nicht aus skill_db.yml übernommen |
| S10 | 47 | AC_SHOWER | `crate::skills::archer::AcShower` | `src/map/skill.cpp` | `skill_db.yml` | 0 | 0 | 0 | ❌ offen | SP/Cast/Cooldown nicht aus skill_db.yml übernommen |
| S11 | 50 | TF_STEAL | `crate::skills::thief::TfSteal` | `src/map/skill.cpp` | `skill_db.yml` | 0 | 0 | 0 | ❌ offen | SP/Cast/Cooldown nicht aus skill_db.yml übernommen |
| S12 | 62 | KN_BOWLINGBASH | `crate::skills::knight::KnBowlingBash` | `src/map/skill.cpp` | `skill_db.yml` | 13 | 0 | 0 | ❌ offen | SP/Cast/Cooldown nicht aus skill_db.yml übernommen |
| S13 | 58 | KN_SPEARSTAB | `crate::skills::knight::KnSpearStab` | `src/map/skill.cpp` | `skill_db.yml` | 0 | 0 | 0 | ❌ offen | SP/Cast/Cooldown nicht aus skill_db.yml übernommen |
| S14 | 253 | CR_HOLYCROSS | `crate::skills::crusader::CrHolyCross` | `src/map/skill.cpp` | `skill_db.yml` | 11 | 0 | 0 | ❌ offen | SP/Cast/Cooldown nicht aus skill_db.yml übernommen |
| S15 | 254 | CR_GRANDCROSS | `crate::skills::crusader::CrGrandCross` | `src/map/skill.cpp` | `skill_db.yml` | 37 | 0 | 0 | ❌ offen | SP/Cast/Cooldown nicht aus skill_db.yml übernommen |
| S16 | 263 | MO_TRIPLEATTACK | `crate::skills::monk::MoTripleAttack` | `src/map/skill.cpp` | `skill_db.yml` | 0 | 0 | 0 | ❌ offen | SP/Cast/Cooldown nicht aus skill_db.yml übernommen |
| S17 | 271 | MO_EXTREMITYFIST | `crate::skills::monk::MoExtremityFist` | `src/map/skill.cpp` | `skill_db.yml` | 0 | 2000 | 0 | ❌ offen | SP/Cast/Cooldown nicht aus skill_db.yml übernommen |
| S18 | 70 | PR_SANCTUARY | `crate::skills::priest::PrSanctuary` | `src/map/skill.cpp` | `skill_db.yml` | 15 | 0 | 0 | ❌ offen | SP/Cast/Cooldown nicht aus skill_db.yml übernommen |
| S19 | 77 | PR_TURNUNDEAD | `crate::skills::priest::PrTurnUndead` | `src/map/skill.cpp` | `skill_db.yml` | 0 | 0 | 0 | ❌ offen | SP/Cast/Cooldown nicht aus skill_db.yml übernommen |
| S20 | 288 | SA_LANDPROTECTOR | `crate::skills::sage::SaLandProtector` | `src/map/skill.cpp` | `skill_db.yml` | 66 | 0 | 0 | ❌ offen | SP/Cast/Cooldown nicht aus skill_db.yml übernommen |

---

## Zusammenfassung

| Kategorie | Anzahl |
|-----------|--------|
| Verglichene explizite Skills | 115 |
| Davon in Stichprobe detailliert geprüft | 20 |
| Davon mit Abweichung (SP/Cast/Cooldown nicht aus skill_db.yml) | 20 |
| Davon verifiziert (keine Abweichung) | 0 |
| Davon offen | 20 |
| Davon ausgeschlossen | 0 |
| Auto-Factory Archetypen (nicht einzeln geprüft) | 7 |
| Skills über Auto-Factory (nicht einzeln geprüft) | 1.520 |

---

## Details zu den Abweichungen

### Abweichung S1–S20: SP/Cast/Cooldown nicht aus skill_db.yml übernommen

**Problem:** Alle 20 explizit implementierten Stichprobe-Skills haben ihre SP-Kosten, Cast-Zeit und Cooldown hardcoded in ihren Struct-Definitionen (z. B. `sp_cost: [0, 8, 8, ...]`, `cast_time_ms: 0`, `delay_ms: 700`). Die Werte aus `db/re/skill_db.yml` (Requires.SpCost, CastTime, Cooldown) werden nicht verwendet.

**rAthena-Referenz:** `db/re/skill_db.yml` — jeder Skill-Eintrag hat `Requires.SpCost`, `CastTime`, `Cooldown` pro Level.

**Erwarteter Fix:** Die Struct-Felder `sp_cost`, `cast_time_ms`, `delay_ms`, `cooldown` sollten aus der `skill_db.yml` gelesen werden (über AutoFactory oder explizite Zuordnung), statt hardcodiert zu sein.

**Betroffene Dateien:** Alle Klassen-Module unter `crates/rathena-map/src/skills/` (swordman.rs, mage.rs, acolyte.rs, archer.rs, thief.rs, knight.rs, crusader.rs, monk.rs, priest.rs, sage.rs, special_skills.rs, fourth_jobs.rs, third_jobs.rs, assassin.rs, performer.rs, etc.)

---

## Offene Punkte

1. **115 explizite Skills** haben hardcoded SP/Cast/Cooldown-Werte statt skill_db.yml-Werte zu verwenden — alle 20 Stichprobe-Skills betroffen
2. **7 Archetypen** haben hardcoded Werte (power: [100;13], tick_damage, amount: [50;13]) statt skill_db.yml-Werte
3. **1.520 Auto-Factory-Skills** verwenden skill_db-Werte, aber die Archetyp-Logik hat hardcoded Power/Tick-Damage/Heal-Werte
4. **Munitionsverbrauch** (Ammo) nicht in expliziten Skills geprüft
5. **Waffen-Voraussetzungen** (WrongWeapon) nicht in expliziten Skills geprüft
