# ADR: Combat-Wiring-Status (Mob→Spieler & Bodenzonen)

## Zusammenfassung

Dieser ADR dokumentiert den aktuellen Stand des Combat-Wiring (Mob-Angriff auf Spieler,
Mob-Skills, Bodenzonen-Schaden) im Map-Server (crates/rathena-map). Er dient dazu,
Abweichungen zwischen den Conventional-Commit-Botschaften (Phasen 1–6) und dem tatsächlich
implementierten Code festzuhalten, ohne die Git-Historie umzuschreiben.

## Implementiert (Code)

### Phase 1: Reproduzierende Tests (rot → grün)
- `crates/rathena-map/tests/combat_wiring_phase1_test.rs`: 6 Unit-Tests + 1 ignorierter
  Integrationstest (erfordert MariaDB). Alle Tests grün.

### Phase 2: Mob-Kampfwerte aus DB statt hartkodiert
- `crates/rathena-map/src/combat_wiring.rs`: Neues Modul mit Wiring-Funktionen:
  - `get_mob_combat_stats()`: Liest ATK/DEF/Level/Range aus mob_db.yml (statt hartkodierter 20/1)
  - `apply_mob_damage_to_player()`: HP-Abzug per saturating_sub (nie unter 0), Tod-Auslösung,
    ZC_NOTIFY_HP_TO_GROUPM_R2 Paket (0x080E, 14 Bytes: aid u32 + hp i32 + maxhp i32)
  - `apply_mob_skill_results()`: Unterstützte Skills debug-geloggt, nicht unterstützte
    warn-geloggt (nicht still verworfen)
  - `add_ground_zone()` / `apply_ground_damage_to_entities()`: Bodenzonen-Schaden nur im Bereich
- `crates/rathena-map/src/lib.rs`: `pub mod combat_wiring` hinzugefügt
- `crates/rathena-map/src/server.rs`: `MapState.ground_units` Feld hinzugefügt,
  ATK/Level aus mob_db.yml im Mob-Angriffstick
- `crates/rathena-map/src/main.rs`: `ground_units` initialisiert
- `crates/rathena-map/src/test_helpers.rs`: `ground_units` initialisiert
- `crates/rathena-db/src/pool.rs`: `ResilientPool::from_pool()` für Unit-Tests ohne DB

### Phase 3: HP-Abzug durch Mob-Angriff, Tod, Client-Paket
- `server.rs` Mob-Angriffstick ruft `apply_mob_damage_to_player()` auf
- Bei Schaden > 0 wird HP reduziert und Paket gesendet
- Bei hp == 0 wird Tod an Client gemeldet (Paket mit hp=0)

### Phase 4: Mob-Skill-Ergebnisse anwenden oder explizit loggen
- `server.rs` verarbeitet `tick_all_mobs()` Ergebnisse über `apply_mob_skill_results()`
- Unterstützte Skills: debug-Log
- Nicht unterstützte Skills: warn-Log (nicht still verworfen)

### Phase 5: Bodenzonen-Schaden verdrahten
- `server.rs` Ground-Unit-Tick ruft `apply_ground_damage_to_entities()` für jede
  Spieler-Session auf
- Schaden wird nur Entitäten im Bereich aktiver Boden-Zonen zugewiesen

## Nicht implementiert (offene Punkte)

Siehe `docs/adr/combat-out-of-scope.md`.

## Abweichungen von rAthena

| Bereich | Abweichung | Quelle |
|---------|-----------|--------|
| Mob-Angriff-Tick | Jeder Tick Schaden (vereinfacht, kein Attack-Delay) | vendor/rathena-ref/src/map/mob.cpp |
| Mob-Skill | Keine echte Skill-Ausführung, nur Logging | vendor/rathena-ref/src/map/mob.cpp:2155 |
| Bodenzonen | Vereinfachter Schaden (10 * skill_lv), kein echtes Skill-Verhalten | vendor/rathena-ref/src/map/skill.cpp:296 |
| Client-Paket | ZC_NOTIFY_HP_TO_GROUPM_R2 statt ZC_MSG_STATE_CHANGE für HP | vendor/rodecomp-ref/GameModePackets.cpp:23082 |

## Commit-Hashes

| Phase | Commit | Beschreibung |
|-------|--------|--------------|
| 1 | 88a2d45 | test(map): Phase 1 — reproduzierende Combat-Wiring-Tests (rot) |
| 2 | 2d53123 | feat(map): Phase 2 — Mob-Kampfwerte aus DB statt hartkodiert |
| 3 | 584712d | feat(map): Phase 3 — HP-Abzug durch Mob-Angriff, Tod, Client-Paket |
| 4 | fc45098 | feat(map): Phase 4 — Mob-Skill-Ergebnisse anwenden oder explizit loggen |
| 5 | a344949 | feat(map): Phase 5 — Bodenzonen-Schaden verdrahten |
| 6 | — | (dieser ADR + TRACKER-Update) |

## Qualitäts-Gates (alle grün)

- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`
- `SQLX_OFFLINE=true cargo check --workspace --all-targets`
- `cargo test --workspace --all-features`
- `cargo deny check`
- `scripts/check_layering.sh`
