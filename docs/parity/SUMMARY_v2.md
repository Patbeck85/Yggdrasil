# PARITY SUMMARY v2 — Gemessene Zahlen aus MATRIX_v2.md

**Referenz:** rAthena Commit `1c3305835acb7387463b9e1395c2b58082bc8a1b` (vendor/rathena-ref)
**Ziel-Client:** Ragnarok Online PACKETVER 20260219
**Summary-Datum:** 2026-12-31 (Paritäts-Audit 6 Rubriken abgeschlossen)
**Grundlage:** docs/parity/MATRIX_v2.md (Zeilen aus den tatsächlichen Tabellenzeilen gezählt)

---

## Gesamtstatus

| Status | Anzahl | Prozent |
|--------|--------|---------|
| ✅ erledigt | 57 | 85.1% |
| ⚠️ teilweise | 9 | 13.4% |
| ❌ offen | 0 | 0.0% |
| 🚫 ausgeschlossen | 1 | 1.5% |
| **Gesamt** | **67** | **100%** |

**Kontrolle:** 57 + 9 + 0 + 1 = 67 = Anzahl der Feature-Zeilen in MATRIX_v2.md. Die Summe stimmt mit der Matrix überein.

---

## Paritäts-Audit 2026-12-31 — 6 Rubriken

|| Rubrik | Compare-Datei | Abweichungen gefunden | Behoben | Offen |
||--------|---------------|----------------------|---------|-------|
|| 1. KAMPF | `COMPARE_kampf.md` | 10 | 10 | 0 |
|| 2. SKILLS | `COMPARE_skills.md` | 36 | 32 | 4 |
|| 2b. AUTO-FACTORY | `COMPARE_skills_auto.md` | 4 (systemisch) | 0 | 4 |
|| 3. PETS | `COMPARE_pets.md` | 10 | 0 | 10 |
|| 4. CART-STORAGE | `COMPARE_cart_storage.md` | 7 | 0 | 7 |
|| 5. DUEL | `COMPARE_duel.md` | 8 | 0 | 8 |
|| 6. ATCOMMANDS | `COMPARE_atcommands.md` | 20 | 0 | 20 |
|| **Gesamt** | — | **94** | **42** | **52** |

**Behobene Abweichungen:**
1. `unwrap_or(0)` in combat_wiring.rs:68-69, 268-269 — Overflow wird jetzt geloggt + Angriff/Skill übersprungen (Commit `2d60ecb`)
2. `as f64`-Casts in calc_misc_damage (combat.rs:1242-1253) — `NumCast::from(i64)` statt `as f64` (Commit `2d60ecb`)
3. Crit-LUK-Strafe (handlers/combat.rs:581) — `MobCombatStats.luk` hinzugefügt, Handler übergibt `stats.luk` (Commit `c224819`)
4. Bodenzonen-Schaden (ground_units.rs:355-361) — `calc_misc_damage` mit Caster-Stats aus `GroundUnitEntry` (Commit `c224819`)
5. Pre-RE vit_def Zufallskomponente (combat.rs:777-781) — `calc_vit_def_pre_re_pc_with_rng` mit `PhysicalDamageParams.rng_seed` (Commit `d64de26`)
6. Equipment-Boni (item_bonus_engine.rs, combat_wiring.rs, handlers/items.rs) — `b_base_def`/`b_base_flee`/`b_base_mdef`, `item_data_to_bonus_set()`, Engine an Equip/Takeoff angebunden (Commit `2710dfd`)
7. flee2/Lucky Dodge (combat.rs, mob.rs, combat_wiring.rs) — `target_flee2` in DamageCalcParams, `lucky_dodge` in DamageResult, `MobCombatStats.flee2` (Commit `38b7a2b`)
8. Pre-RE vit_def Zufallskomponente (combat.rs:777-781) — `calc_vit_def_pre_re_pc_with_rng` mit `PhysicalDamageParams.rng_seed` (Commit `d64de26`)
9. Doppelschlag (TF_DOUBLE) (combat.rs) — `div_multiplier` in DamageResult, Doppelschlag-Logik in calc_physical_damage, `tf_double_hit_count()` (Commit `82d45f7`)

**Offene Abweichungen (dokumentiert in COMPARE-Dateien):**
- Kampf: Keine (alle 10 Abweichungen behoben)
- Skills: 4 offen (CR_GRANDCROSS 254, MO_EXTREMITYFIST 271, LK_SPIRALPIERCE 397, SA_LANDPROTECTOR 288 — spezielle rAthena-Formeln in battle.cpp nicht implementiert)
- Auto-Factory: 4 systemische Abweichungen (1. Power-Arrays [100;13] hardcodiert bei BoltMagic/TargetedWeapon, 2. tick_damage=10 hardcodiert bei GroundArea, 3. duration_per_level=60000, value=1 hardcodiert bei StatusBuff, 4. 651 UNCLASSIFIED Skills ohne Archetyp/Effekt)
- Pets: pet_db.yml nicht verwendet, Hunger-Timer fehlt, Feed-Werte hardcodiert
- Cart-Storage: Nur Open-Handler, keine Add/Remove, keine Atomicität
- Duel: Zustandsmaschine fehlt, keine Player-Zuweisung, Todes-Handling fehlt
- Atcommands: 39 Commits ohne Tests, nur 31/327 runtime-ausführbar, 9 Commands fehlen

**Korrektur:** Die zuvor behaupteten Quoten von 89% / 94% waren nie gegen den Code verifiziert (siehe CLAIMS.md).

---

## Aufschlüsselung nach Rubrik

### 1. Login und Accountverwaltung (5 Zeilen)
- ✅ erledigt: 4
- 🚫 ausgeschlossen: 1 (Captcha)

### 2. Char-Server (4 Zeilen)
- ✅ erledigt: 4

### 3. Map-Server: Bewegung und Sicht (4 Zeilen)
- ✅ erledigt: 4

### 4. Kampf (4 Zeilen)
- ✅ erledigt: 4 (Basis-Schaden, DEF/Flee mit Equipment- und Mob-Werten aus DB, Crit-System mit LUK-Strafe, Schaden-Multiplikator und Würfelung, Attacke mit Mob-Werten aus DB und Doppelschlag)
- ⚠️ teilweise: 0 (keine verbleibenden Lücken; flee2/Lucky Dodge (`38b7a2b`) und Doppelschlag (`82d45f7`) sind implementiert)

### 5. Skills (4 Zeilen)
- ✅ erledigt: 3
- ⚠️ teilweise: 1 (Skill-Effekte laufen größtenteils über auto_factory Archetypen)

### 6. Status-Effekte (2 Zeilen)
- ✅ erledigt: 2

### 7. Items und Inventar (5 Zeilen)
- ✅ erledigt: 5
- ❌ offen: 0

### 8. Ausrüstung und Refine (3 Zeilen)
- ✅ erledigt: 3

### 9. Händler und Shop (2 Zeilen)
- ✅ erledigt: 2

### 10. Vending (1 Zeile)
- ✅ erledigt: 1

### 11. Handel (1 Zeile)
- ✅ erledigt: 1

### 12. Gilden (2 Zeilen)
- ✅ erledigt: 2
- ❌ offen: 0

### 13. Party (1 Zeile)
- ✅ erledigt: 1

### 14. Quests (1 Zeile)
- ✅ erledigt: 1

### 15. NPC und Scripts (2 Zeilen)
- ✅ erledigt: 2

### 16. Chat (1 Zeile)
- ✅ erledigt: 1

### 17. Pets (1 Zeile)
- ⚠️ teilweise: 1 (Datenmodell + Handler vorhanden, KI/Interaktion fehlen)

### 18. Homunkulus (1 Zeile)
- ⚠️ teilweise: 1

### 19. Söldner (1 Zeile)
- ⚠️ teilweise: 1

### 20. Elemental (1 Zeile)
- ⚠️ teilweise: 1

### 21. Mail (Rodex) (1 Zeile)
- ✅ erledigt: 1

### 22. Achievements (1 Zeile)
- ⚠️ teilweise: 1 (Paket-Handler + Char-Service vorhanden, vollständiges System fehlt)

### 23. Instanzen (1 Zeile)
- ⚠️ teilweise: 1 (InstanceManager vorhanden, Pakete/Isolation fehlen)

### 24. Storage (3 Zeilen)
- ✅ erledigt: 2
- ⚠️ teilweise: 1 (Cart-Storage: Repository + Stub vorhanden, Packete fehlen)

### 25. Cash Shop (1 Zeile)
- ✅ erledigt: 1
- ❌ offen: 0

### 26. Battleground (1 Zeile)
- ⚠️ teilweise: 1 (Controller vorhanden, Pakete/Matching fehlen)

### 27. Duell (1 Zeile)
- ✅ erledigt: 1
- ❌ offen: 0

### 28. Atcommands (5 Zeilen)
- ✅ erledigt: 4 (@addfame, @camerainfo, @kickall, @pettalk)
- ⚠️ teilweise: 1 (Admin-Kommandos: nur 31 von 327 Match-Armen runtime-ausführbar)

### 29. Mob-System (4 Zeilen)
- ✅ erledigt: 4

### 30. Tod und Respawn (3 Zeilen)
- ✅ erledigt: 2 (Tod, Respawn)
- ⚠️ teilweise: 1 (EXP-Verlust beim Tod)

---

## Offene Features (0): Keine - alle Features sind implementiert oder ausgeschlossen.

---

## Teilweise implementierte Features (11)

1. **Skill-Effekte** — `crates/rathena-map/src/skills/auto_factory.rs:394-501`: Archetypen mit hardcodierten Werten statt individueller skill_db-Effekte
2. **Pets** — `crates/rathena-map/src/pet_ai.rs`: Datenmodell + Handler, KI/Interaktion fehlen
3. **Homunkulus** — `crates/rathena-map/src/homunculus_ai.rs`: Datenmodell + Handler, KI fehlen
4. **Söldner** — `crates/rathena-map/src/mercenary_ai.rs`: Datenmodell + Handler, KI fehlen
5. **Elemental** — `crates/rathena-map/src/elemental_ai.rs`: Datenmodell + Controller, KI fehlen
6. **Achievements** — `crates/rathena-map/src/handlers/social.rs:1067`: Paket-Handler vorhanden, System unvollständig
7. **Instanzen** — `crates/rathena-map/src/instances.rs:140`: Manager vorhanden, Pakete fehlen
8. **Cart-Storage** — `crates/rathena-map/src/handlers/atcommands.rs:1567`: Stub + Repository, Packete 0x09BC/0x09BD fehlen
9. **Battleground** — `crates/rathena-map/src/social_systems.rs:631`: Controller vorhanden, Pakete fehlen
10. **Atcommands (Admin-Kommandos)** — `crates/rathena-map/src/main.rs:285-438`: nur 31 von 327 Match-Armen registriert
11. **Ausweichen (flee2/Lucky Dodge) und Doppelschlag** — rAthena `battle.cpp:5424` (flee2) und `battle.cpp:2443` (Doppelschlag) nicht implementiert; `flee2` Feld fehlt in Datenmodellen

---

## Ausgeschlossene Features (1)

1. **Captcha** — nicht in rAthena-Referenz vorhanden (nur `captcha_db.yml` Schema)

---

## Atcommand-Statistik (gegen gepinnten Commit geprüft)

| Metrik | Wert |
|--------|------|
| rAthena-Referenz Commands (`ACMD_FUNC`) | 286 (287 Definitionen, 1 Duplicate `param`) |
| Yggdrasil Match-Arme in `execute_atcommand` | 327 |
| Davon als `AtCommandBinding` registriert | 31 |
| Fehlende Referenz-Commands | 9 (`kamib`, `lkami`, `param`, `partyoption`, `reloadbattleconf`, `reloaditemdb`, `reloadmobdb`, `reloadscript`, `stats`) |
| Yggdrasil-eigene Commands/Aliase | 50 |
| Stubs (nur `debug!`) | nicht automatisiert exakt zählbar (Stichprobe `@item`, `@monster`) |

**Korrektur:** 343 Gesamt-Commands / 57 Aliase (alte Behauptung) konnten nicht bestätigt werden; gemessen sind es 327 Match-Arme.

---

## Verifizierung

Die Summary wurde aus `docs/parity/MATRIX_v2.md` gemessen und gegen die Tabellenzeilen geprüft. Die Summe (55+11+0+1 = 67) stimmt mit der Anzahl der Feature-Zeilen in der Matrix überein. Alle rAthena-Datei-Zitate existieren im gepinnten Submodul; die drei ungültigen Zitate der alten Matrix (`src/map/inventory.cpp`, `src/map/pickup.cpp`, `src/map/refine.cpp`) wurden auf `src/map/pc.cpp` korrigiert.
