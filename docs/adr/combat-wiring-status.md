# ADR: Combat-Wiring-Status (Mob→Spieler & Bodenzonen)

## Zusammenfassung

Dieser ADR dokumentiert den aktuellen Stand des Combat-Wiring (Mob-Angriff auf Spieler,
Mob-Skills, Tod, Respawn, Bodenzonen-Schaden) im Map-Server (crates/rathena-map). Er
dient dazu, Abweichungen zwischen den Conventional-Commit-Botschaften und dem tatsächlich
implementierten Code festzuhalten, ohne die Git-Historie umzuschreiben.

**Status:** Abgeschlossen (alle Combat-Punkte 1–4 erledigt und grün)

---

## Implementiert (Code)

### Phase 1: Paket-Parser ohne stille Nullen (Punkt 1)
- `crates/rathena-protocol/src/packet_reader.rs` (neu): `PacketBodyReader` mit bounds-checked
  Lese-Methoden (`read_u8`, `read_u16_le`, `read_u32_le`, `peek_*`). Bei zu kurzem Paket
  wird `PacketReadError::TooShort` zurückgegeben — niemals mit Nullen aufgefüllt.
- `crates/rathena-map/src/handlers/combat.rs`:
  - `handle_cz_use_skill2` (0x0438): Körper-Länge gegen `PacketLengthRegistry` (Fixed(10) → Body 8 Byte) geprüft; Felder via `PacketBodyReader` gelesen.
  - `handle_cz_use_skill` (0x0113): Körper-Länge gegen Registry (Fixed(25) → Body 23 Byte) geprüft; Felder via `PacketBodyReader` gelesen.
  - `handle_cz_request_act` (0x0089): Körper-Länge gegen Registry (Fixed(11) → Body 9 Byte) geprüft; Felder via `PacketBodyReader` gelesen.
  - `handle_cz_use_skill_to_ground` (0x0116): Körper-Länge gegen Registry (Fixed(17) → Body 15 Byte) geprüft; Felder via `PacketBodyReader` gelesen.
  - Keine `body.first().copied().unwrap_or(0)` / `body.get(n).copied().unwrap_or(0)` mehr im Combat-Pfad.

### Phase 2: Konvertierungs-Defaults entfernt (Punkt 2)
- `crates/rathena-map/src/handlers/combat.rs`:
  - `skill_id.cast_signed().try_into().unwrap_or(0)` (3×: use_skill2, use_skill, use_skill_to_ground) → `u32::from(skill_id)` (infallibel, kein Default).
  - `i16::try_from(mob_id_for_exp).unwrap_or(0)` (2×: MVP-Log in use_skill2 und request_act) → `match`/`if let` mit Warn-Log und Überspringen des MVP-Logs bei Fehler.
  - Alle weiteren `unwrap_or` mit Zahlen im Combat-Pfad entweder begründet (Kommentar) oder entfernt:
    - Zeitstempel in `build_zc_notify_skill_body` / `build_zc_notify_act_body` (Systemzeit, praktisch infallibel, begründet).
    - `inventory_slots` in `handle_cz_restart` (begründet, Persistierung übersprungen bei Fehler).
    - `view_area_size` in `spawn_item_drop` (BattleConfig, begründet).
- `crates/rathena-map/src/combat_wiring.rs`:
  - `add_ground_zone`: `skill_id: u16::try_from(...).unwrap_or(0)` und `skill_lv: ...unwrap_or(1)` → `match` mit Warn-Log und frühem Return bei Fehler.

### Phase 3: DEF/Flee aus rAthena-Formel (Punkt 3)
- `crates/rathena-game/src/combat.rs` (neu):
  - `DefFleeInput` (base_level, vit, agi, luk, con, base_def, base_flee)
  - `CalcDefFleeResult` (def, flee)
  - `calc_def_flee_renewal()` — reine Funktion gemäß `vendor/rathena-ref/src/map/status.cpp:2644-2648` (Renewal, PC). Checked Arithmetik, kein Overflow, Cap auf i16-Bereich.
- `crates/rathena-map/src/combat_wiring.rs`:
  - `mob_attack_damage()`: DEF/Flee nicht mehr direkt aus `session.character.vit`/`agi`, sondern via `calc_def_flee_renewal()`.
  - `apply_mob_skill_results()`: Gleiches für Mob-Skill-Ziele.
  - Equipment-Anteile (base_def, base_flee) dokumentiert als 0 (Session trägt keine Equipment-Werte).

### Phase 4: ADR-Konsistenz (Punkt 4)
- `docs/adr/combat-out-of-scope.md`: Aktualisiert, alle 4 Punkte als erledigt markiert, ADR konsistent mit Code.
- `docs/adr/combat-wiring-status.md`: Diese Datei.

---

## Nicht implementiert (Out-of-Scope)

Siehe `docs/adr/combat-out-of-scope.md`.

---

## Abweichungen von rAthena

| Bereich | Abweichung | Quelle |
|---------|-----------|--------|
| Bodenzonen | Fester Schadenfaktor 10 statt skill_lv-abhängiger Berechnung | `crates/rathena-map/src/combat_wiring.rs` |
| DEF/Flee | **Erledigt:** Erneuerung per `calc_def_flee_renewal` in `rathena-game`. Equipment-Anteile (base_def, base_flee) aktuell 0, dokumentiert. | `vendor/rathena-ref/src/map/status.cpp:2644-2648` |
| Mob-Angriff-Tick | Jeder Tick Schaden (vereinfacht, kein Attack-Delay / AttackMotion) | `vendor/rathena-ref/src/map/mob.cpp` |
| Client-Paket | ZC_NOTIFY_HP_TO_GROUPM_R2 (0x080E) statt ZC_MSG_STATE_CHANGE für HP-Updates | `vendor/rodecomp-ref/GameModePackets.cpp:23082` |

---

## Commit-Hashes

| Phase | Commit | Beschreibung |
|-------|--------|--------------|
| 1 | — | test(map): Combat-Paket-Validierung Tests (rot) |
| 2 | — | feat(map,protocol): Paket-Parser ohne stille Nullen (PacketBodyReader) |
| 3 | — | feat(map): Stille Konvertierungs-Defaults entfernt |
| 4 | — | feat(game,map): DEF/Flee-Formel Renewal in rathena-game + Wiring |
| 5 | — | docs(adr): ADR-Konsistenz Combat |

*(Commit-Hashes werden bei den Conventional Commits eingetragen)*

---

## Qualitäts-Gates (alle grün)

- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`
- `cargo test --workspace --all-features`
- `SQLX_OFFLINE=true cargo check --workspace --all-targets`
- `cargo deny check`
- `scripts/check_layering.sh`

---

**Widerspruch zu Commit d64ab13:** Commit `d64ab13` („refactor(map): consolidate battle formulas into rathena-game“) behauptet die Konsolidierung der Battle-Formeln in `rathena-game`. Die DEF/Flee-Berechnung lebte jedoch weiterhin direkt in `crates/rathena-map/src/combat_wiring.rs` (VIT/AGI direkt aus Session). Mit Phase 4 dieser ADR wurde die Formel nun als reine Funktion `calc_def_flee_renewal` in `crates/rathena-game/src/combat.rs` implementiert und `combat_wiring.rs` ruft diese Funktion auf. Die Konsolidierung ist damit abgeschlossen.

**Historie nicht umgeschrieben:** Widersprüche in alten Commits (z. B. `d64ab13` behauptet abgeschlossene Konsolidierung, Code war aber noch dupliziert) werden hier als Hinweis benannt, nicht gelöscht.
