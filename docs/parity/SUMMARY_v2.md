# PARITY SUMMARY v2 — Gemessene Zahlen aus MATRIX_v2.md

**Referenz:** rAthena Commit `1c3305835acb7387463b9e1395c2b58082bc8a1b` (vendor/rathena-ref, Git-Submodul)
**Ziel-Client:** Ragnarok Online PACKETVER 20260219
**Summary-Datum:** 2026-12-31 (korrigiert gegen Code, siehe docs/parity/CLAIMS.md)
**Grundlage:** docs/parity/MATRIX_v2.md (Zeilen aus den tatsächlichen Tabellenzeilen gezählt)

---

## Gesamtstatus

| Status | Anzahl | Prozent |
|--------|--------|---------|
| ✅ erledigt | 48 | 71.6% |
| ⚠️ teilweise | 14 | 20.9% |
| ❌ offen | 4 | 6.0% |
| 🚫 ausgeschlossen | 1 | 1.5% |
| **Gesamt** | **67** | **100%** |

**Kontrolle:** 48 + 14 + 4 + 1 = 67 = Anzahl der Feature-Zeilen in MATRIX_v2.md. Die Summe stimmt mit der Matrix überein.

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
- ✅ erledigt: 1 (Basis-Schaden)
- ⚠️ teilweise: 3 (DEF/Flee: Equipment-Anteile über ItemBonusEngine; Crit-System: nur Schaden-Multiplikator, keine Würfelung; Attacke: Mob-Verteidigung nicht berücksichtigt)

### 5. Skills (4 Zeilen)
- ✅ erledigt: 3
- ⚠️ teilweise: 1 (Skill-Effekte laufen größtenteils über auto_factory Archetypen)

### 6. Status-Effekte (2 Zeilen)
- ✅ erledigt: 2

### 7. Items und Inventar (5 Zeilen)
- ✅ erledigt: 4
- ❌ offen: 1 (Item-Drop)

### 8. Ausrüstung und Refine (3 Zeilen)
- ✅ erledigt: 3

### 9. Händler und Shop (2 Zeilen)
- ✅ erledigt: 2

### 10. Vending (1 Zeile)
- ✅ erledigt: 1

### 11. Handel (1 Zeile)
- ✅ erledigt: 1

### 12. Gilden (2 Zeilen)
- ✅ erledigt: 1
- ❌ offen: 1 (Gilden-Skills)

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
- ❌ offen: 1

### 26. Battleground (1 Zeile)
- ⚠️ teilweise: 1 (Controller vorhanden, Pakete/Matching fehlen)

### 27. Duell (1 Zeile)
- ❌ offen: 1

### 28. Atcommands (5 Zeilen)
- ✅ erledigt: 4 (@addfame, @camerainfo, @kickall, @pettalk)
- ⚠️ teilweise: 1 (Admin-Kommandos: nur 31 von 327 Match-Armen runtime-ausführbar)

### 29. Mob-System (4 Zeilen)
- ✅ erledigt: 4

### 30. Tod und Respawn (3 Zeilen)
- ✅ erledigt: 2 (Tod, Respawn)
- ⚠️ teilweise: 1 (EXP-Verlust beim Tod)

---

## Offene Features (4)

1. **Item-Drop** — `src/map/pc.cpp:pc_dropitem` (kein CZ_REQ_DROPITEM-Handler)
2. **Gilden-Skills** — `src/map/guild.cpp:guild_skill`
3. **Cash Shop** — `src/map/cashshop.cpp`
4. **Duell-System** — `src/map/duel.cpp`

---

## Teilweise implementierte Features (14)

1. **DEF/Flee** — `crates/rathena-game/src/combat.rs:1287`: Equipment-Anteile werden aus ItemBonusEngine gelesen (`combat_wiring.rs:64-73`, `266-275`), Formel verifiziert
2. **Skill-Effekte** — `crates/rathena-map/src/skills/auto_factory.rs:394-501`: Archetypen mit hardcodierten Werten statt individueller skill_db-Effekte
3. **Pets** — `crates/rathena-map/src/pet_ai.rs`: Datenmodell + Handler, KI/Interaktion fehlen
4. **Homunkulus** — `crates/rathena-map/src/homunculus_ai.rs`: Datenmodell + Handler, KI fehlen
5. **Söldner** — `crates/rathena-map/src/mercenary_ai.rs`: Datenmodell + Handler, KI fehlen
6. **Elemental** — `crates/rathena-map/src/elemental_ai.rs`: Datenmodell + Controller, KI fehlen
7. **Achievements** — `crates/rathena-map/src/handlers/social.rs:1067`: Paket-Handler vorhanden, System unvollständig
8. **Instanzen** — `crates/rathena-map/src/instances.rs:140`: Manager vorhanden, Pakete fehlen
9. **Cart-Storage** — `crates/rathena-map/src/handlers/atcommands.rs:1567`: Stub + Repository, Packete 0x09BC/0x09BD fehlen
10. **Battleground** — `crates/rathena-map/src/social_systems.rs:631`: Controller vorhanden, Pakete fehlen
11. **Atcommands (Admin-Kommandos)** — `crates/rathena-map/src/main.rs:285-438`: nur 31 von 327 Match-Armen registriert
12. **Crit-System** — `crates/rathena-game/src/combat.rs:901-906`: nur Schaden-Multiplikator (140%), Crit-Würfelung fehlt
13. **Attacke** — `crates/rathena-map/src/handlers/combat.rs:547-548`: Mob-Verteidigung bei Spieler-Angriff nicht berücksichtigt (hardcodierte target_def/target_flee)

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

Die Summary wurde aus `docs/parity/MATRIX_v2.md` gemessen und gegen die Tabellenzeilen geprüft. Die Summe (48+14+4+1 = 67) stimmt mit der Anzahl der Feature-Zeilen in der Matrix überein. Alle rAthena-Datei-Zitate existieren im gepinnten Submodul; die drei ungültigen Zitate der alten Matrix (`src/map/inventory.cpp`, `src/map/pickup.cpp`, `src/map/refine.cpp`) wurden auf `src/map/pc.cpp` korrigiert.
