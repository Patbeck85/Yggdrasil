# ADR: Combat-Wiring-Status (Mob→Spieler & Bodenzonen)

## Zusammenfassung

Dieser ADR dokumentiert den aktuellen Stand des Combat-Wiring (Mob-Angriff auf Spieler,
Mob-Skills, Tod, Respawn, Bodenzonen-Schaden) im Map-Server (crates/rathena-map). Er
dient dazu, Abweichungen zwischen den Conventional-Commit-Botschaften und dem tatsächlich
implementierten Code festzuhalten, ohne die Git-Historie umzuschreiben.

## Implementiert (Code)

### Phase 1: Reproduzierende Tests (rot → grün)
- `crates/rathena-map/tests/combat_wiring_phase1_test.rs`: 16 Unit-Tests + 1 ignorierter
  Integrationstest (erfordert MariaDB). Alle Tests grün.
- Deckt ab: DB-Kampfwerte statt Defaults, Hit aus Dex, totes Ziel nicht attackierbar,
  Schaden aus DB-Stats, Todes-Paket (ZC_NOTIFY_VANISH 0x0080 type=1), Respawn (CZ_RESTART
  0x00B2 + ZC_NOTIFY_HP_TO_GROUPM_R2 0x080E), Mob-Skill-Wirkung, Sendefehler-Logging,
  keine stillen Defaults, keine `as`-Casts auf HP/Schaden/IDs.

### Phase 2: Mob-Kampfwerte aus DB statt hartkodiert
- `crates/rathena-map/src/combat_wiring.rs`:
  - `get_mob_combat_stats()`: Liest ATK/DEF/Level/Range/Hit(Dex) aus mob_db.yml
  - `MobCombatStats` mit neuem Feld `hit` (aus Dex, vendor/rathena-ref/src/map/status.cpp:2634)
  - `is_target_attackable()`: Prüft Session-Existenz und hp > 0
  - `mob_attack_damage()`: Berechnet Schaden via BattleFormula aus DB-Kampfwerten;
    unbekannte Mob-ID → None + Warn-Log (kein Default-Mob)
- `crates/rathena-map/src/server.rs`:
  - Mob-Angriffstick prüft `is_target_attackable()`; totes Ziel → `unlock_target()`
  - `unwrap_or(20)` (ATK), `unwrap_or(1)` (Level), `attacker_hit: 10` entfernt
  - Schaden via `mob_attack_damage()` statt hartkodierter Defaults

### Phase 3: Tod & Respawn
- `crates/rathena-map/src/combat_wiring.rs`:
  - `notify_vanish_area()`: Sendet `ZC_NOTIFY_VANISH` (0x0080, 7 Bytes: id+aid+type,
    type=1=CLR_DEAD/died) an alle Sitzungen im Gebiet (vendor/rathena-ref/src/map/clif.cpp:945-977)
  - `apply_mob_damage_to_player()`: Bei hp == 0 wird `notify_vanish_area()` aufgerufen
- `crates/rathena-map/src/handlers/combat.rs`:
  - `handle_cz_restart()` (CZ_RESTART 0x00B2): DB-Persistierung nicht-fatal (Warn statt Abbruch),
    HP/SP auf max_hp/max_sp, Warp zum Savepoint, `ZC_NOTIFY_HP_TO_GROUPM_R2` (0x080E) in Antwort
- `crates/rathena-map/src/handlers/movement.rs`:
  - `do_warp_player()`: Positionspersistierung nicht-fatal (Warn statt Abbruch)

### Phase 4: Mob-Skill-Ergebnisse anwenden oder explizit loggen
- `crates/rathena-map/src/combat_wiring.rs`:
  - `apply_mob_skill_results()`: Unterstützte Skills (in `skill_registry`) verursachen
    echten Schaden via `BattleFormula::calc_physical_damage` + `apply_mob_damage_to_player()`
  - Nicht unterstützte Skills: warn-Log (nicht still verworfen)
  - `skill_id` via `u16::try_from()` statt `as u32`; nicht-darstellbare IDs → Warn + übersprungen

### Phase 5: Casts entfernt, Sendefehler geloggt
- `crates/rathena-map/src/combat_wiring.rs`:
  - `new_hp`/`max_hp` via `i32::try_from()` statt `as i32`; bei Fehler Warn + kein Paket
  - `tx.send()`-Fehler wird geloggt statt still mit `let _ =` verworfen
  - Keine `as i32/u32`-Casts mehr auf HP, Schaden, IDs (per grep bestätigt)
- `crates/rathena-map/src/combat_wiring.rs`:
  - `mob_entity` statt `_mob_entity` in `apply_mob_damage_to_player()` für Logging genutzt

### Phase 6: Aggro & Parameter
- `is_target_attackable()` stellt sicher, dass tote Ziele nicht weiter angegriffen werden
  (Mob bricht Angriff ab, `unlock_target()` im server.rs Tick-Loop)
- `mob_entity` in `apply_mob_damage_to_player()` wird für Logging verwendet

### Infrastruktur
- `crates/rathena-map/src/lib.rs`: `pub mod combat_wiring`
- `crates/rathena-db/src/pool.rs`: `ResilientPool::from_pool()` für Unit-Tests ohne DB

## Nicht implementiert (Out-of-Scope)

Siehe `docs/adr/combat-out-of-scope.md`.

## Abweichungen von rAthena

| Bereich | Abweichung | Quelle |
|---------|-----------|--------|
| Mob-Angriff-Tick | Jeder Tick Schaden (vereinfacht, kein Attack-Delay / AttackMotion) | vendor/rathena-ref/src/map/mob.cpp |
| Mob-Skill | Schaden via vereinfachter BattleFormula; keine Status-Veränderungen, keine Cast-Time/Delay | vendor/rathena-ref/src/map/mob.cpp:2155 |
| Bodenzonen | Vereinfachter Schaden (10 * skill_lv), kein echtes Skill-Verhalten | vendor/rathena-ref/src/map/skill.cpp:296 |
| Hit-Basis | Abgeleitet aus Dex (mob_db.yml), nicht explizites `Hit`-Feld (nicht in mob_db.yml vorhanden) | vendor/rathena-ref/src/map/status.cpp:2634 |
| Client-Paket | ZC_NOTIFY_HP_TO_GROUPM_R2 (0x080E) statt ZC_MSG_STATE_CHANGE für HP-Updates | vendor/rodecomp-ref/GameModePackets.cpp:23082 |
| Todes-Paket | ZC_NOTIFY_VANISH (0x0080, type=1=CLR_DEAD) an Gebiet | vendor/rathena-ref/src/map/clif.cpp:945-977 |
| DEF/Flee | Vereinfachung: DEF = vit, Flee = agi aus Session (keine Basiswerte, kein Equipment, kein Level-Additiv). rAthena rechnet Pre-RE `flee = base_flee + level + agi (+ luk/5)`, `def2 += vit (+ agi/5)`; Renewal ähnlich. | vendor/rathena-ref/src/map/status.cpp:2709-2715 (Pre-RE), :2644-2648 (Renewal); Entscheidung: vereinfachte Version beibehalten, da Session keine Equipment/Basis-Werte trägt (YAGNI) |

**Hinweis zur Testabdeckung:** Die DEF/Flee-Tests (`test_mob_skill_def_flee_equal_level_different_stats`,
`test_mob_attack_damage_def_flee_equal_level_different_stats`) verwenden **gleiches Level (50)** für
niedrige (vit=1, agi=1) und hohe (vit=255, agi=255) Stats, sodass der Level-Effekt nicht dominiert
und der DEF/Flee-Unterschied sichtbar wird. Dies deckt die Vereinfachung (Punkt 2) ab; eine volle
rAthena-Formel-Parität (mit Equipment/Basis-Werten) bleibt für eine spätere Phase offen.

## Commit-Hashes

| Phase | Commit | Beschreibung |
|-------|--------|--------------|
| 1 | 75ae112 | test(map): Phase 1 Nacharbeit — reproduzierende Combat-Wiring-Tests (rot) |
| 2 | 559174c | feat(map): Phase 2 Nacharbeit — stille Defaults und hartkodierte Werte entfernt |
| 3 | 8571aa5 | feat(map): Phase 3 Nacharbeit — Casts entfernt, Sendefehler geloggt |
| 4 | — | feat(map): Phase 4 Nacharbeit — Tod und Respawn (ZC_NOTIFY_VANISH, CZ_RESTART) |
| 5 | — | feat(map): Phase 5 Nacharbeit — Mob-Skill-Wirkung (BattleFormula) |
| 6 | — | feat(map): Phase 6 Nacharbeit — Aggro und Parameter (_mob_entity Logging) |
| 7 | — | docs(adr): Phase 7 — Combat-Wiring-Status ADR aktualisiert |

## Qualitäts-Gates (alle grün)

- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`
- `SQLX_OFFLINE=true cargo check --workspace --all-targets`
- `cargo test --workspace --all-features`
- `cargo deny check`
- `scripts/check_layering.sh`
