# Combat-System: Out-of-Scope Funde & Entscheidungen

**Datum:** 2026-12-29  
**Status:** Abgeschlossen (Combat-Wiring Nacharbeit Phasen 1–7 done)

---

## Out-of-Scope Funde (unverändert, weiterhin offen)

### 1. maps_athena.conf YAML-Parse-Fehler

**Fund:** `conf/maps_athena.conf` wird als YAML geparst, aber die Datei enthält keine validen YAML-Daten (nur Map-Namen als String).

**Warnung:**
```
Config-Datei uebersprungen (kein valides YAML): C:\Hermes\Yggdrasil\conf\maps_athena.conf: 
YAML-Parse-Fehler: invalid type: string "...", expected a map
```

**Entscheidung:** **Out-of-Scope** für Combat-System.  
**Begründung:** Betrifft nur Config-Loading, nicht Combat-Logik. Kann separat behoben werden.

### 2. Battle-Formula-Modul in rathena-map

**Fund:** `crates/rathena-map/src/battle_formula.rs` enthält bereits eine vollständige Schadensformel-Implementierung (1670 Zeilen), die **nicht** in `rathena-game` liegt.

**Entscheidung:** **In-Scope für spätere Phase** — Schadensformel soll nach `rathena-game` migriert werden.  
**Begründung:** Bestehende Implementierung ist Ausgangspunkt, muss aber nach `rathena-game` verschoben werden.

### 3. Mob-Repository existiert nicht

**Fund:** Es gibt kein `MobRepository` in `rathena-db` (geprüft in `crates/rathena-db/src/repositories/`).

**Entscheidung:** **In-Scope für spätere Phase** — `MobRepository::get_combat_stats()` muss implementiert werden.  
**Begründung:** Kampfwerte werden aktuell direkt aus der statischen mob_db.yml geladen (via `get_mob_combat_stats` in combat_wiring.rs). Ein Repository wäre eine sauberere Schicht.

### 4. Combat-Modul-Struktur

**Fund:** Combat-Logik lebt in `crates/rathena-map/src/combat_wiring.rs`, nicht in einem dedizierten `rathena_map::combat` Modul.

**Entscheidung:** **Beibehalten.** `combat_wiring` erfüllt die Wiring-Funktion; ein separates `combat` Modul ist optional.

---

## Implementiert (Combat-Wiring Nacharbeit, abgeschlossen)

Siehe `docs/adr/combat-wiring-status.md` für den vollständigen Stand mit Commit-Hashes und Vendor-Quellen.

| Bereich | Status | Details |
|---------|--------|---------|
| Mob-Kampfwerte aus DB | ✅ | `get_mob_combat_stats()` liest ATK/DEF/Level/Range/Hit(Dex) aus mob_db.yml |
| Hit aus Dex (statt hartkodiert 10) | ✅ | `MobCombatStats.hit = data.dx` (status.cpp:2634) |
| Mob-Angriffsschaden via BattleFormula | ✅ | `mob_attack_damage()` berechnet Schaden, unbekanntes Mob → Überspringen + Log |
| Todeszustand bei HP 0 | ✅ | `ZC_NOTIFY_VANISH` (0x0080, type=1=CLR_DEAD, 7 Bytes) an Gebiet |
| Mob bricht Angriff bei totem Ziel ab | ✅ | `is_target_attackable()` + `unlock_target()` im Tick-Loop |
| Respawn (CZ_RESTART 0x00B2) | ✅ | HP/SP auf max, Warp zu Savepoint, `ZC_NOTIFY_HP_TO_GROUPM_R2` (0x080E) in Antwort |
| Mob-Skill-Wirkung | ✅ | Bekannte Skills aus `skill_registry` verursachen Schaden via BattleFormula |
| Casts entfernt (as i32/u32) | ✅ | `i32::try_from`/`u16::try_from` mit Fehler-Log, keine falschen Paketwerte |
| Sendefehler geloggt | ✅ | `tx.send()` Fehler wird gewarnt, nicht still verworfen |
| `mob_entity` für Logging | ✅ | Statt `_mob_entity` ungenutzt |
| Mob-Skill: DEF/Flee des Ziels aus Session | ✅ | `target_def`/`target_flee` aus `character.vit`/`character.agi` statt hartkodierter 5/10 |
| Mob-Angriff: DEF/Flee des Ziels aus Session | ✅ | `target_def`/`target_flee` aus `character.vit`/`character.agi` statt hartkodierter 5/10 |
| Mob-Angriff: kein stilles Level-Default | ✅ | `target_level` ohne `unwrap_or(50)`, fehlende Session → Abbruch + Log |
| Mob-Skill: kein stilles Level-Default | ✅ | `target_level` ohne `unwrap_or(50)`, fehlende Session → überspringen + Log |
| Mob-Skill: fehlendes Ziel überspringen | ✅ | Ziel ohne Session → übersprungen + Log, kein Schaden |

**Hinweis zur Testabdeckung:** Die Tests für DEF/Flee-aus-Session (Punkt 1 und 4) decken den Unterschied zwischen hartkodierten Werten (5/10) und Session-Werten nur partiell ab, da der Level-Unterschied zwischen Mob und Ziel in der Trefferformel dominiert. Eine differenziertere Differenzial-Prüfung gegen rathena-ref bleibt offen.

---

## Abweichungen von rAthena

Siehe `docs/adr/combat-wiring-status.md` Abschnitt "Abweichungen von rAthena" mit Quellenangaben.

---

## Nächste Schritte

Alle Work Packages im TRACKER.yaml sind abgeschlossen (`mod_roadmap: ALL_COMPLETE_READY_FOR_GITHUB`). Die Combat-Wiring Nacharbeit ist fertig. Es liegen keine offenen Combat-Punkte mehr vor.
