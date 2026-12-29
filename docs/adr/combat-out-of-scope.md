# Combat-System: Out-of-Scope Funde & Entscheidungen

**Datum:** 2026-12-29  
**Status:** Offen (drei Nacharbeit-Punkte aus Commit ffb11d4 / 9e29511 noch nicht in ADR reflektiert)

---

## Offen: Drei Nacharbeit-Punkte (aus aktuellen Commits)

Die folgenden Punkte wurden in den Commits `ffb11d4` (Tests) und `9e29511` (Implementierung) bearbeitet, sind aber **noch nicht in dieser ADR dokumentiert**:

| # | Punkt | Commit | Stand |
|---|-------|--------|-------|
| 1 | `handle_cz_restart`: `as`-Casts und `unwrap_or(0)`-Defaults durch `try_from` ersetzt | `9e29511` | Implementiert, Tests grün |
| 2 | DEF/Flee: Vereinfachung (DEF=vit, Flee=agi aus Session) beibehalten, Abweichung dokumentiert | — | Entscheidung siehe unten, Tests grün |
| 3 | Diese ADR: ehrlicher Stand, Abweichungstabelle | — | **Diese Datei wird aktualisiert** |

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

**Fund:** `crates/rathena-map/src/battle_formula.rs` enthält eine vollständige Schadensformel-Implementierung (1670 Zeilen), die **nicht** in `rathena-game` liegt. Zusätzlich existieren in `crates/rathena-game/src/combat.rs` eigenständige Pre-RE + Renewal Formeln (`calc_vit_def_renewal`, `defense_reduction_renewal`, etc.).

**Entscheidung:** **In-Scope für spätere Phase** — Schadensformel soll nach `rathena-game` migriert werden.  
**Begründung:** Bestehende Implementierung in `rathena-map` ist Ausgangspunkt; `rathena-game` hat bereits eigene Formeln. Die Konsolidierung (wo lebt die kanonische Formel?) steht aus.  
**Widerspruch zu Commit-Historie:** Commit `57487ff` („docs(adr): Phase 7 — Combat-Wiring-Status ADR aktualisiert“) behauptet Abschluss, aber die Migration nach `rathena-game` ist nicht erfolgt; beide Module existieren parallel.

### 3. Mob-Repository existiert nicht

**Fund:** `crates/rathena-db/src/repositories/mob.rs` enthält **doch** ein `MobRepository` mit `get_combat_stats()` (im Commit `37967f2` oder früher hinzugefügt). `combat_wiring.rs` nutzt jedoch noch die Freifunktion `get_mob_combat_stats()` statt des Repositorys.

**Entscheidung:** **In-Scope für spätere Phase** — `MobRepository::get_combat_stats()` muss in `combat_wiring` integriert werden.  
**Begründung:** Das Repository existiert und ist funktional, wird aber vom Combat-Wiring nicht verwendet. Das ist Inkonsistenz, kein fehlender Code.  
**Widerspruch zu Commit-Historie:** ADR-Zeile „Es gibt kein `MobRepository` in `rathena-db`“ ist **falsch** — es existiert seit einem früheren Commit.

### 4. Combat-Modul-Struktur

**Fund:** Combat-Logik lebt in `crates/rathena-map/src/combat_wiring.rs`, nicht in einem dedizierten `rathena_map::combat` Modul.

**Entscheidung:** **Beibehalten.** `combat_wiring` erfüllt die Wiring-Funktion; ein separates `combat` Modul ist optional und nicht verfolgt.

---

## Abweichungen von rAthena (vollständige Tabelle)

Jede Zeile mit Quelle. Abweichungen sind bewusst dokumentiert, nicht als Fehler zu werten, sofern nicht anders angegeben.

| Bereich | Abweichung von rAthena | Quelle |
|---------|------------------------|--------|
| Bodenzonen | Fester Schadenfaktor 10 statt skill_lv-abhängiger Berechnung (vereinfacht, kein echtes Skill-Verhalten) | `crates/rathena-map/src/combat_wiring.rs:355` (harter Faktor 10); exakte rAthena-Zeile für Grundschaden-Faktor in `vendor/rathena-ref/src/map/skill.cpp` nicht exakt lokalisiert — offener Prüfpunkt |
| DEF/Flee | Vereinfachung: DEF = vit, Flee = agi direkt aus Session (keine Basiswerte, kein Equipment, kein Level-Additiv). rAthena rechnet Pre-RE `flee = base_flee + level + agi (+ luk/5)`, `def2 += vit (+ agi/5)`; Renewal ähnlich. | `vendor/rathena-ref/src/map/status.cpp:2709-2715` (Pre-RE), `:2644-2648` (Renewal); Entscheidung: vereinfachte Version beibehalten, da Session keine Equipment/Basis-Werte trägt (YAGNI, siehe Commit 9e29511 Begründung) |
| Mob-Angriff-Tick | Jeder Tick Schaden (vereinfacht, kein Attack-Delay / AttackMotion) | `vendor/rathena-ref/src/map/mob.cpp` |
| Client-Paket | ZC_NOTIFY_HP_TO_GROUPM_R2 (0x080E) statt ZC_MSG_STATE_CHANGE für HP-Updates nach Respawn | `vendor/rodecomp-ref/GameModePackets.cpp:23082` |

---

## Implementiert (Combat-Wiring Nacharbeit)

Siehe `docs/adr/combat-wiring-status.md` für den vollständigen Stand mit Commit-Hashes und Vendor-Quellen.

## Nächste Schritte

- Battle-Formula-Konsolidierung (`rathena-map` vs `rathena-game`)
- `MobRepository` in `combat_wiring` integrieren
- DEF/Flee: Entscheidung dokumentiert (Vereinfachung beibehalten); spätere Phase könnte rAthena-Formel nachholen

---
**Ende der ADR.** Dieser Status ist bewusst nicht als „Abgeschlossen“ markiert, da die drei Nacharbeit-Punkte (siehe Tabelle oben) noch nachgeholt werden müssen.