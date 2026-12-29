# Combat-System: Out-of-Scope Funde & Entscheidungen

**Datum:** 2026-12-29  
**Phase:** 1 (Reproduzierende Tests)  
**Status:** In Bearbeitung (Phasen 2-6 folgen)

---

## Out-of-Scope Funde

### 1. Yggdrasil-Launcher Profil-Warnung

**Fund:** `crates/yggdrasil-launcher/Cargo.toml` enthält ein `profile`-Feld, das von Cargo ignoriert wird, weil es sich um ein Non-Root-Package handelt.

**Warnung:**
```
warning: profiles for the non root package will be ignored, specify profiles at the workspace root:
package:   C:\Hermes\Yggdrasil\crates\yggdrasil-launcher\Cargo.toml
workspace: C:\Hermes\Yggdrasil\Cargo.toml
```

**Entscheidung:** **Out-of-Scope** für Combat-System.  
**Begründung:** Betrifft nur Build-Konfiguration, nicht Combat-Logik. Kann separat behoben werden.

---

### 2. maps_athena.conf YAML-Parse-Fehler

**Fund:** `conf/maps_athena.conf` wird als YAML geparst, aber die Datei enthält keine validen YAML-Daten (nur Map-Namen als String).

**Warnung:**
```
Config-Datei uebersprungen (kein valides YAML): C:\Hermes\Yggdrasil\conf\maps_athena.conf: 
YAML-Parse-Fehler: invalid type: string "...", expected a map
```

**Entscheidung:** **Out-of-Scope** für Combat-System.  
**Begründung:** Betrifft nur Config-Loading, nicht Combat-Logik. Kann separat behoben werden.

---

### 3. Battle-Formula-Modul in rathena-map

**Fund:** `crates/rathena-map/src/battle_formula.rs` enthält bereits eine vollständige Schadensformel-Implementierung (1670 Zeilen), die **nicht** in `rathena-game` liegt.

**Entscheidung:** **In-Scope für Phase 3** — Schadensformel soll nach `rathena-game` migriert werden.  
**Begründung:** Phase 3 erfordert "Schadensformel als reine Funktion in rathena-game". Die bestehende Implementierung ist ein guter Ausgangspunkt, muss aber nach `rathena-game` verschoben werden.

---

### 4. Mob-Repository existiert nicht

**Fund:** Es gibt kein `MobRepository` in `rathena-db` (geprüft in `crates/rathena-db/src/repositories/`).

**Entscheidung:** **In-Scope für Phase 2** — `MobRepository::get_combat_stats()` muss implementiert werden.  
**Begründung:** Phase 2 erfordert "Mob-Werte aus Datenbank laden".

---

### 5. Combat-Modul in rathena-map existiert nicht

**Fund:** Es gibt kein `rathena_map::combat` Modul (geprüft in `crates/rathena-map/src/`).

**Entscheidung:** **In-Scope für Phase 3-6** — Combat-Logik muss in `rathena-map` oder `rathena-game` implementiert werden.  
**Begründung:** Phasen 3-6 erfordern Schadensformel, Mob-Skills, DoT, Bodenzonen.

---

## Entscheidungen

### Phase 1: Reproduzierende Tests (rot)

**Entscheidung:** Alle Tests als `#[ignore]` markiert, mit `todo!()` Macro-Aufrufen.

**Begründung:**
- TDD-Ansatz: Tests definieren erwartete API für Phase 2-6
- Gates müssen grün sein (Compile-Erfolg), aber Tests sollen "rot" sein (nicht implementiert)
- `#[ignore]` erfüllt beide Anforderungen: Tests compilieren, werden aber nicht ausgeführt

**Alternative (verworfen):**
- Tests commented lassen → nicht ideal, da API nicht dokumentiert ist
- Tests mit `assert!(false)` → würde Tests laufen lassen und fehlschlagen lassen (nicht ideal für CI)

---

### Phase 2-6: Implementierung

**Entscheidung:** Phasen 2-6 werden sequentiell implementiert, jede Phase mit eigenen Gates.

**Begründung:**
- Phasen bauen aufeinander auf (z.B. Phase 3 benötigt Phase 2)
- Jede Phase sollte einzeln testbar und reviewbar sein
- Vermeidet "Big Bang" Integration

---

## Vendor-Referenzen

### Rathanen-Ref (C++ Server)

- **battle.cpp:** `battle_calc_damage()`, `battle_damage()`, `battle_calc_damage_parts()`
- **mob.cpp:** `mob_attack()`, `mob_skill_use()`, `mob_ai()`
- **status.cpp:** `status_calc_damage()`, `status_skill_attack()`, `status_change()`
- **map.cpp:** `map_extra_damage()`, `map_foreachinshootrange()`

### Rathanen-DB (YAML)

- **mob_db.yml:** Mob-Stats (HP, ATK, DEF, Element, Size, Race)
- **mob_skill_db.yml:** Mob-Skills (Skill-ID, Level, Chance)
- **skill_db.yml:** Skill-Details (Schadensformel, Cast-Time, Delay)
- **attr_fix.yml:** Element-Schwächen/Stärken

### Rodexcomp-Ref (Client)

- **PacketRegistrations.inc:** Client-Paket-Definitionen (0x0999 ZC_ACK_WEAR_EQUIP_V5)
- **PacketId.h:** Paket-IDs (ID_ZC_ACK_WEAR_EQUIP_V5 = 2457)

---

## Nächste Schritte

### Phase 2: Mob-Werte aus Datenbank laden

1. `MobRepository` in `rathena-db` erstellen
2. `get_combat_stats(mob_id: u32) -> Option<MobCombatStats>` implementieren
3. Tests in `combat_system_phase1_test.rs` aktivieren (`#[ignore]` entfernen)
4. Gates laufen lassen
5. Commit

### Phase 3: Schadensformel als reine Funktion in rathena-game

1. `rathena-game/src/combat.rs` erstellen
2. `calculate_damage(params: &DamageCalcParams) -> DamageResult` implementieren
3. Bestehende Formel aus `rathena-map/src/battle_formula.rs` migrieren
4. Tests aktivieren
5. Gates laufen lassen
6. Commit

### Phase 4-6: Analog

---

## Blocker

**Keine Blocker in Phase 1.**

Alle Gates bestanden, Tests compilieren, Vendor-Referenzen dokumentiert.
