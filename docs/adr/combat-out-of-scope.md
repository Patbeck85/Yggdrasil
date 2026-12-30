# Combat-System: Out-of-Scope Funde & Entscheidungen

**Datum:** 2026-12-30  
**Status:** Abgeschlossen (alle vier Nacharbeit-Punkte erledigt, ADR konsistent mit Code)

---

## Nacharbeit-Punkte (aus Commits ffb11d4 / 9e29511) — abgeschlossen

Alle vier Punkte sind implementiert, getestet und committed:

| # | Punkt | Commit | Stand |
|---|-------|--------|-------|
| 1 | `handle_cz_restart`: `as`-Casts und `unwrap_or(0)`-Defaults durch `try_from` ersetzt | `9e29511` | Erledigt, Tests grün |
| 2 | DEF/Flee: Vereinfachung durch rAthena Renewal-Formel ersetzt (vit/agi direkt → `calc_def_flee_renewal`) | Phase 4 | Erledigt, Tests grün |
| 3 | Paket-Parser ohne stille Nullen (`PacketBodyReader` in `rathena-protocol`, `unwrap_or(0)`/`unwrap_or(1)` entfernt) | Phase 2 | Erledigt, Tests grün |
| 4 | Stille Konvertierungs-Defaults entfernt (`skill_id`, `monster_id`, `add_ground_zone`) | Phase 3 | Erledigt, Tests grün |

Diese ADR ist nun konsistent mit dem implementierten Code.

---

## Out-of-Scope Funde (unverändert)

### 1. maps_athena.conf YAML-Parse-Fehler

**Fund:** `conf/maps_athena.conf` wird als YAML geparst, aber die Datei enthält keine validen YAML-Daten (nur Map-Namen als String).

**Entscheidung:** **Out-of-Scope** für Combat-System.  
**Begründung:** Betrifft nur Config-Loading, nicht Combat-Logik. Kann separat behoben werden.

### 2. Mob-Repository Integration

**Fund:** `crates/rathena-db/src/repositories/mob.rs` enthält ein `MobRepository` mit `get_combat_stats()`. `combat_wiring.rs` nutzt dieses Repository bereits (seit Commit `37967f2`).

**Entscheidung:** Erledigt — `MobRepository::get_combat_stats()` wird in `combat_wiring` verwendet.

### 3. Combat-Modul-Struktur

**Fund:** Combat-Logik lebt in `crates/rathena-map/src/combat_wiring.rs`, nicht in einem dedizierten `rathena_map::combat` Modul.

**Entscheidung:** **Beibehalten.** `combat_wiring` erfüllt die Wiring-Funktion; ein separates `combat` Modul ist optional und nicht verfolgt.

---

## Abweichungen von rAthena (vollständige Tabelle)

Jede Zeile mit Quelle. Abweichungen sind bewusst dokumentiert, nicht als Fehler zu werten, sofern nicht anders angegeben.

| Bereich | Abweichung von rAthena | Quelle |
|---------|------------------------|--------|
| Bodenzonen | Fester Schadenfaktor 10 statt skill_lv-abhängiger Berechnung (vereinfacht, kein echtes Skill-Verhalten) | `crates/rathena-map/src/combat_wiring.rs` (harter Faktor 10); exakte rAthena-Zeile für Grundschaden-Faktor in `vendor/rathena-ref/src/map/skill.cpp` nicht exakt lokalisiert — offener Prüfpunkt |
| DEF/Flee | **Erledigt:** Berechnung nun gemäß rAthena Renewal-Formel (`calc_def_flee_renewal` in `rathena-game::combat`). VIT/AGI direkt aus Session ersetzt durch Formel mit base_level, vit, agi, luk, con + optionale Equipment-Anteile (aktuell 0, dokumentiert). | `vendor/rathena-ref/src/map/status.cpp:2644-2648` (Renewal); Implementierung in `crates/rathena-game/src/combat.rs` |
| Mob-Angriff-Tick | Jeder Tick Schaden (vereinfacht, kein Attack-Delay / AttackMotion) | `vendor/rathena-ref/src/map/mob.cpp` |
| Client-Paket | ZC_NOTIFY_HP_TO_GROUPM_R2 (0x080E) statt ZC_MSG_STATE_CHANGE für HP-Updates nach Respawn | `vendor/rodecomp-ref/GameModePackets.cpp:23082` |
| Paket-Parsing | Keine stillen `unwrap_or(0)`/`unwrap_or(1)` bei Paketfeldern; `PacketBodyReader` mit Längenprüfung gegen `PacketLengthRegistry` (rodecomp-ref) | `crates/rathena-protocol/src/packet_reader.rs`; `crates/rathena-map/src/handlers/combat.rs` |
| Konvertierungs-Defaults | Kein `unwrap_or(0)` bei `skill_id`→`SkillId`, `monster_id`→`i16`, `skill_id`/`skill_lv`→`u16` in `add_ground_zone`; bei Fehler Vorgang abgebrochen und geloggt | `crates/rathena-map/src/handlers/combat.rs`; `crates/rathena-map/src/combat_wiring.rs` |

---

## Implementiert (Combat-Wiring)

Siehe `docs/adr/combat-wiring-status.md` für den vollständigen Stand mit Commit-Hashes und Vendor-Quellen.

## Nächste Schritte

Keine offenen Combat-Punkte mehr. Alle vier Punkte (1–4) sind erledigt und grün.

---

**Ende der ADR.** Dieser Status ist als „Abgeschlossen“ markiert, da alle vier Nacharbeit-Punkte erledigt und grün sind.

---

**Widerspruch zu Commit d64ab13:** Commit `d64ab13` („refactor(map): consolidate battle formulas into rathena-game“) behauptet die Konsolidierung der Battle-Formeln in `rathena-game`. Die DEF/Flee-Berechnung lebte jedoch weiterhin direkt in `crates/rathena-map/src/combat_wiring.rs` (VIT/AGI direkt aus Session). Mit Phase 4 dieser ADR wurde die Formel nun als reine Funktion `calc_def_flee_renewal` in `crates/rathena-game/src/combat.rs` implementiert und `combat_wiring.rs` ruft diese Funktion auf. Die Konsolidierung ist damit abgeschlossen.

---

**Historie nicht umgeschrieben:** Widersprüche in alten Commits (z. B. `d64ab13` behauptet abgeschlossene Konsolidierung, Code war aber noch dupliziert) werden hier als Hinweis benannt, nicht gelöscht.
