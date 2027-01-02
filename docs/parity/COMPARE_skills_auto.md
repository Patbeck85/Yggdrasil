# COMPARE — Rubrik 5: AUTO-FACTORY SKILLS (1.500)

**Referenz:** rAthena Commit `1c3305835acb7387463b9e1395c2b58082bc8a1b` (vendor/rathena-ref)
**Datenbank:** db/re/skill_db.yml (1.635 Einträge) + db/pre-re/skill_db.yml (1.228 Einträge, merged: 1.636 einzigartige IDs)
**Datum:** 2027-01-02
**Status:** ⚠️ teilweise — Weg (b) Restliste wird erweitert durch Archetyp-Analyse

---

## Übersicht

| Metrik | Wert |
|--------|------|
| Einzigartige Skill-IDs (merged pre-re + re) | 1.636 |
| Davon explizit implementiert (EXPLICIT_SKILL_IDS) | 136 |
| **Davon Auto-Factory Kandidaten** | **1.500** |
| Davon in `db/re/skill_db.yml` | 1.499 |
| Davon nur in `db/pre-re/skill_db.yml` | 1 |

---

## Archetyp-Verteilung (alle 1.500 Auto-Factory Skills)

Die Auto-Factory verwendet 7 Archetypen in `crates/rathena-map/src/skills/auto_factory.rs` (Funktion `build_behavior`, Zeile 395-494) und `crates/rathena-map/src/skills/archetypes.rs`. Die Zuordnung erfolgt anhand der `skill_db.yml`-Attribute (Type, TargetType, DamageFlags, SplashArea, Unit, Status, SpCost).

| Archetyp | Datei:Zeile | Anzahl Skills | Abweichung |
|----------|-------------|---------------|------------|
| GroundAreaSkill | auto_factory.rs:414-433 | 387 | tick_damage=10 hardcodiert (alle Areas), keine individuelle Formel |
| TargetedWeaponSkill | auto_factory.rs:451-460 | 260 | power=[100;13] hardcodiert, keine individuelle Formel |
| BoltMagicSkill | auto_factory.rs:437-447 | 103 | power=[100;13] hardcodiert, keine individuelle Formel |
| StatusBuffSkill | auto_factory.rs:476-490 | 99 | duration_per_level=60000, value=1 hardcodiert |
| PassiveSkill | auto_factory.rs:397-411 | 0 | (keine Skills erfüllen alle Kriterien) |
| HealRecoverySkill | auto_factory.rs:464-473 | 0 | (keine Skills erfüllen alle Kriterien) |
| StatusDebuffSkill | auto_factory.rs:— | 0 | (nicht im Code implementiert) |
| **UNCLASSIFIED** | — (Fallback: PassiveSkill) | **651** | **Kein Archetyp, keine Schaden/Effect, PassiveSkill-Fallback** |
| **Gesamt** | | **1.500** | |

### UNCLASSIFIED Skills (651, 43%)

Diese Skills passen zu keinem der 7 Archetypen und werden vom Fallback (Zeile 493-499) als `PassiveSkill` behandelt — **ohne jeglichen Schaden oder Effekt**.

Nach Type/TargetType gruppiert:

| Type | TargetType | Anzahl | Beispiele |
|------|------------|--------|-----------|
| None | Self | 288 | NV_BASIC(1), MG_SRECOVERY(9), AL_TELEPORT(26) |
| None | None | 118 | SM_SWORD(2), SM_TWOHAND(3), MC_INCCARRY(36) |
| Weapon | Self | 93 | SM_ENDURE(8), KN_AUTOCOUNTER(61), BS_ADRENALINE(111) |
| Weapon | None | 45 | KN_SPEARMASTERY(55), BS_IRON(94), HT_BEASTBANE(126) |
| Magic | Self | 89 | MG_ENERGYCOAT(157), NPC_ATTRICHANGE(161) |
| Misc | Self | 9 | — |
| Magic | None | 4 | — |
| Misc | Trap | 3 | HT_REMOVETRAP(124), HT_SPRINGTRAP(131) |
| Misc | None | 2 | — |

**Abweichung:** Diese 651 Skills haben in Yggdrasil keinen Schaden und keinen Effekt (PassiveSkill mit allen Werten auf 0). In rAthena haben viele davon jedoch spezifische Verhaltensweisen (z. B. Waffenmeisterschaften erhöhen ATK, Teleport bewegt den Spieler, etc.).

---

## Archetyp-Parameter vs skill_db.yml

### BoltMagicSkill (magischer Einzelschaden, 103 Skills)

| Parameter | Quelle | Wert | Abweichung |
|-----------|--------|------|------------|
| skill_id | skill_db.yml Id | individuell | ✅ aus DB |
| max_level | skill_db.yml MaxLevel | individuell | ✅ aus DB |
| power | **hardcodiert** | [100; 13] | ⚠️ nicht aus DB, alle Levels = 100 |
| sp_cost | skill_db.yml Requires.SpCost | individuell pro Level | ✅ aus DB |
| cast_time_ms | skill_db.yml CastTime | individuell pro Level | ✅ aus DB |
| delay_ms | skill_db.yml AfterCastActDelay | individuell pro Level | ✅ aus DB |
| element | skill_db.yml Element | individuell | ✅ aus DB |

**rAthena-Referenz:** `vendor/rathena-ref/src/map/battle.cpp:3977-4137` (default case für die meisten BoltMagic-Skills → 100% Waffe/MATK-Schaden, skill ratio 100%). Einige Skills haben spezielle Formeln (z. B. MG_FIREBOLT bei battle.cpp:6219-6222 mit Pyrotechnic-Bonus).

### TargetedWeaponSkill (physischer Einzelschaden, 260 Skills)

| Parameter | Quelle | Wert | Abweichung |
|-----------|--------|------|------------|
| skill_id | skill_db.yml Id | individuell | ✅ aus DB |
| max_level | skill_db.yml MaxLevel | individuell | ✅ aus DB |
| power | **hardcodiert** | [100; 13] | ⚠️ nicht aus DB, alle Levels = 100 |
| sp_cost | skill_db.yml Requires.SpCost | individuell pro Level | ✅ aus DB |
| cast_time_ms | skill_db.yml CastTime | individuell pro Level | ✅ aus DB |
| delay_ms | skill_db.yml AfterCastActDelay | individuell pro Level | ✅ aus DB |

**rAthena-Referenz:** `vendor/rathena-ref/src/map/battle.cpp:3977-4137` (default case). Einige Skills haben spezielle Formeln (z. B. KN_SPEARSTAB bei battle.cpp:— mit spezieller Berechnung).

### GroundAreaSkill (Boden-Skill, 387 Skills)

| Parameter | Quelle | Wert | Abweichung |
|-----------|--------|------|------------|
| skill_id | skill_db.yml Id | individuell | ✅ aus DB |
| max_level | skill_db.yml MaxLevel | individuell | ✅ aus DB |
| sp_cost | skill_db.yml Requires.SpCost | individuell pro Level | ✅ aus DB |
| cast_time_ms | skill_db.yml CastTime | individuell pro Level | ✅ aus DB |
| delay_ms | skill_db.yml AfterCastActDelay | individuell pro Level | ✅ aus DB |
| unit_id | skill_db.yml Unit | individuell | ✅ aus DB |
| radius_cells | skill_db.yml SplashArea | individuell | ✅ aus DB |
| tick_damage | **hardcodiert** | 10 (alle Areas mit Wert > 0) | ⚠️ nicht aus DB, fester Wert |

**rAthena-Referenz:** `vendor/rathena-ref/src/map/battle.cpp` — Bodenskills haben oft spezielle Tick-Schaden-Formeln.

### StatusBuffSkill (Buff, 99 Skills)

| Parameter | Quelle | Wert | Abweichung |
|-----------|--------|------|------------|
| skill_id | skill_db.yml Id | individuell | ✅ aus DB |
| max_level | skill_db.yml MaxLevel | individuell | ✅ aus DB |
| sp_cost | skill_db.yml Requires.SpCost | individuell pro Level | ✅ aus DB |
| cast_time_ms | skill_db.yml CastTime | individuell pro Level | ✅ aus DB |
| delay_ms | skill_db.yml AfterCastActDelay | individuell pro Level | ✅ aus DB |
| sc_type | skill_db.yml Status | individuell | ✅ aus DB |
| base_duration_ms | skill_db.yml CastTime (min 60000) | individuell | ⚠️ Mindestwert 60000 |
| duration_per_level | **hardcodiert** | 60000 | ⚠️ nicht aus DB |
| value | **hardcodiert** | 1 | ⚠️ nicht aus DB |

---

## rAthena-Spezielle Formeln bei Auto-Factory-Skills

Die folgenden rAthena-Skills haben spezielle Formeln in `vendor/rathena-ref/src/map/battle.cpp` (`battle_calc_skill_base_damage`, Zeile 3977+) und sind **keine** explizit implementierten Skills (also Auto-Factory-Kandidaten):

| Skill-ID | Name | rAthena-Referenz | Yggdrasil Archetyp | Abweichung |
|----------|------|------------------|--------------------|------------|
| — | — | — | — | Keine Auto-Factory-Skills mit speziellen Formeln identifiziert (alle speziellen Formeln betreffen explizit implementierte Skills: CR_GRANDCROSS 254, LK_SPIRALPIERCE 397, etc.) |

---

## Offene Punkte

1. **651 UNCLASSIFIED Skills** (43% der Auto-Factory): Kein passender Archetyp, werden als PassiveSkill ohne Effekt behandelt. Erfordern entweder neue Archetypen oder individuelle Implementierung.
2. **Power-Arrays hardcodiert**: BoltMagicSkill und TargetedWeaponSkill verwenden `power=[100;13]` für alle 13 Levels. skill_db.yml enthält für die meisten Skills keine expliziten Power-Werte (die Formeln kommen aus battle.cpp). Jeder Skill mit individuellem Power-Multiplikator benötigt eigenen Fix.
3. **GroundArea tick_damage**: Fester Wert 10 für alle Areas, nicht aus skill_db.yml abgeleitet.
4. **StatusBuff duration_per_level/value**: Hardcodierte Werte 60000/1, nicht aus skill_db.yml.

---

## Belegregel

Ein Archetyp gilt als „belegt" nur mit:
- Vergleichszeile (Yggdrasil Datei:Zeile, rAthena Datei:Zeile)
- Test mit Referenzwert oder Golden-Test
- Grüner Gate-Ausgabe

Commit-Messages sind keine Belege. Wo eine Aussage nicht belegbar ist, bleibt der Status „offen" oder „teilweise".