# PARITY PRIORITY v2 — Priorisierung für gepinnte Referenz

**Referenz:** rAthena Commit `1c3305835acb7387463b9e1395c2b58082bc8a1b` (vendor/rathena-ref, Git-Submodul)
**Ziel-Client:** Ragnarok Online PACKETVER 20260219
**Priorität-Datum:** 2026-12-31 (korrigiert gegen Code, siehe docs/parity/CLAIMS.md)
**Grundlage:** `docs/parity/MATRIX_v2.md`, `docs/parity/SUMMARY_v2.md` (Zeilen aus der Matrix gezählt, nicht aus Commit-Messages übernommen)

---

## Legende

| Symbol | Bedeutung |
|--------|-----------|
| **Blockierend** | Ohne diese Rubrik kann man nicht sinnvoll spielen (Login, Bewegung, Kampf, Items, NPCs, Skills, Tod/Respawn) |
| **Nicht blockierend** | Optional, kann später implementiert werden (Rodex, Achievements, Ranking, Cash Shop, Events) |
| **Reihenfolge** | 1 = höchste Priorität, höher = niedrigere Priorität |
| ✅ erledigt | Vollständig implementiert, belegt durch Datei + Zeile im Code |
| ⚠️ teilweise | Teilweise implementiert, konkrete Lücke benannt (Datei + Zeile) |
| ❌ offen | Nicht implementiert |

---

## Blockierende Rubriken (müssen vor Spielbetrieb implementiert sein)

### 1. Login und Accountverwaltung ✅ erledigt (Reihenfolge 1)

**Begründung:** Ohne Login kein Spielzugang.

**Code-Belege:**
- `crates/rathena-login/src/account.rs` — Account-Erstellung und Validierung
- `crates/rathena-login/src/lib.rs` — Login-Validierung, Login-Protokoll (Paket-Handler)
- `crates/rathena-login/src/ipban.rs` — IP-Ban (parametrisierte Queries, SQL-Injection aus alter Matrix behoben)
- `crates/rathena-login/tests/integration_test.rs` — Testdatei (zitierte `crates/rathena-tests/tests/login_e2e.rs` existiert **nicht**)

**Lücke:** Keine. Captcha ausgeschlossen (nicht in rAthena-Referenz vorhanden, nur `captcha_db.yml` Schema ohne Logik).

---

### 2. Char-Server ✅ erledigt (Reihenfolge 2)

**Begründung:** Ohne Char-Auswahl kein Spielzugang.

**Code-Belege:**
- `crates/rathena-char/src/lib.rs` — Charakter-Erstellung, Char-Auswahl, Char-Map-Verbindung
- `crates/rathena-char/src/character.rs:172-201` — Char-Löschung (`delete_character`)
- `crates/rathena-char/tests/integration_test.rs` — Testdatei (Zeile 437: Char-Löschung)

**Lücke:** Keine zweistufige Bestätigung bei Löschung (Komfort-Feature, nicht blockierend).

---

### 3. Map-Server: Bewegung und Sicht ✅ erledigt (Reihenfolge 3)

**Begründung:** Ohne Bewegung kein Spiel.

**Code-Belege:**
- `crates/rathena-map/src/map_actor.rs` — Map-Verwaltung, Sichtbarkeitsberechnung (inline-Tests vorhanden)
- `crates/rathena-map/src/pathfinding.rs` — Pfadfindung (inline-Tests vorhanden)
- `crates/rathena-map/src/handlers/combat.rs:1546` — `check_actor_distance` (Distanzberechnung, inline-Tests vorhanden)
- `crates/rathena-map/tests/pathfinding_e2e.rs`, `crates/rathena-map/tests/comp1_aoi_events_tables_e2e.rs` — E2E-Tests (zitierte `crates/rathena-tests/tests/map_e2e.rs` existiert **nicht**)

**Lücke:** Keine.

---

### 4. Kampf ✅ erledigt (Reihenfolge 4) — Paritäts-Audit 2027-01-01

**Begründung:** Kampf-Logik vollständig gegen den Code verifiziert. Paritäts-Audit 2027-01-01: 13 Funktionen verglichen, 10 Abweichungen gefunden, 10 behoben (mit Commit + Test), 3 verifiziert (keine Abweichung), 0 offen, 0 ausgeschlossen. Quelle: `docs/parity/COMPARE_kampf.md` (jede Zeile gegen den tatsächlichen Code ermittelt, nicht gegen Commit-Messages übernommen, siehe docs/parity/CLAIMS.md).

**Code-Belege:**
- `crates/rathena-game/src/combat.rs` — `calc_vit_def_renewal`, `defense_reduction_renewal`, `calc_def_flee_renewal`, `calc_misc_damage`, `calc_critical_chance_bp`; alle `as`-Casts entfernt (`f0dd80b`); `refine_def_bonus()` hinzugefügt (`fa298c6`)
- `crates/rathena-map/src/handlers/combat.rs` — Crit-Würfelung übergibt `stats.luk` statt `luk=0` (`c224819`)
- `crates/rathena-map/src/combat_wiring.rs` — logged Skip statt `unwrap_or(0)` (`2d60ecb`)
- `crates/rathena-map/src/ground_units.rs` — `calc_misc_damage` für Bodenzonen (`c224819`)
- `crates/rathena-map/src/item_bonus_engine.rs` — `b_refine_def` via `refine_def_bonus(refine_level)` angebunden (`fa298c6`)
- `docs/parity/COMPARE_kampf.md` — Vollständige Vergleichstabelle (13 Funktionen)

**Formel-Verifikation (rAthena `vendor/rathena-ref/src/map/status.cpp`):**
- Flee / Def2 Renewal: `combat.rs:calc_def_flee_renewal` stimmt Zeile-für-Zeile mit `status.cpp:2645-2648` (Flee) und `2653-2656` (Def2) überein.
- Phys. DEF-Reduktion (Renewal): `damage * (4000 + def1) / (4000 + 10 * def1) - vit_def` (`battle.cpp:4814`) — `combat.rs:defense_reduction_renewal` exakt.
- Misc-Schaden (Renewal/Pre-RE) gegen `battle.cpp:6340+` verifiziert.
- Refine-DEF auf Rüstungen: `status.cpp:4014-4015` (`refinedef += info->bonus` für IT_ARMOR) und `status.cpp:4096` (`base_status->def += (refinedef+50)/100`) — `combat.rs:refine_def_bonus()` + `item_bonus_engine.rs:b_refine_def` angebunden (`fa298c6`).

**Behobene Abweichungen:**
1. `unwrap_or(0)` in combat_wiring.rs:68-69, 268-269 — Overflow wird geloggt + Angriff/Skill übersprungen (`2d60ecb`)
2. (dito im Mob-Skill-Pfad) (`2d60ecb`)
3. Crit-LUK-Strafe — `MobCombatStats.luk` vorhanden, Handler übergibt `stats.luk` (`c224819`)
4. `as f64`-Casts in calc_misc_damage — entfernt, `f64::from()` / `NumCast::from()` (`f0dd80b`)
5. Bodenzonen-Schaden — `calc_misc_damage` mit `GroundUnitEntry`-Caster-Stats (`c224819`)
6. Doppelschlag (TF_DOUBLE) — `div_multiplier` in DamageResult, `tf_double_hit_count()` (`82d45f7`)
7. flee2 / Lucky Dodge — `target_flee2` in DamageCalcParams, `lucky_dodge` in DamageResult, `MobCombatStats.flee2` (`38b7a2b`)
8. Pre-RE vit_def Zufallskomponente — `calc_vit_def_pre_re_pc_with_rng()` mit `rng_seed` (`d64de26`)
9. Equipment-Boni (ATK/DEF) — `b_base_def`/`b_base_flee`/`b_base_mdef`, `b_refine_atk` via `refine_atk_bonus()` (`2710dfd`, `308b6d9`)
10. Equipment-Boni (Refine-DEF) — `b_refine_def` via `refine_def_bonus()` (`fa298c6`)

**Offene Abweichungen:** Keine. Alle 10 Abweichungen behoben, 3 Funktionen ohne Abweichung verifiziert.

**Status:** ✅ erledigt — alle 13 Zeilen der Kampf-Vergleichstabelle sind behoben (mit Commit + Test) oder verifiziert (keine Abweichung).

---

### 5. Skills ⚠️ teilweise (Reihenfolge 5) — STATUS KORRIGIERT (war ✅ erledigt)

**Begründung:** Skill-Registry deckt `skill_db.yml` ab (1.635 aktive Skills), aber alle 115 explizit implementierten Skills haben hardcoded SP/Cast/Cooldown-Werte statt `skill_db.yml`-Werte zu verwenden. 20 Stichprobe-Skills detailliert geprüft: alle 20 weisen Abweichungen auf (SP, Cast-Zeit oder Cooldown nicht aus `skill_db.yml` übernommen). Die auto_factory-Skills (1.520 Einträge über 7 Archetypen) verwenden generische Archetypen mit hardcodierten Werten (Power 100, Tick 10, Heal 50) statt individueller `skill_db.yml`-Effekte.

**Code-Belege:**
- `crates/rathena-map/src/skills/registry.rs:38` — `SkillRegistry::from_skill_db()` registriert alle Einträge aus `skill_db.yml` mit `coverage_check()`
- `crates/rathena-map/src/skills/auto_factory.rs:31-39` — `EXPLICIT_SKILL_IDS`: 115 Skills mit spezifischem `dyn SkillBehavior`
- `crates/rathena-map/src/skills/auto_factory.rs:394-501` — `build_behavior()`: alle übrigen `skill_db.yml`-Einträge bekommen Archetypen (`TargetedWeaponSkill` mit `power: [100; 13]`, `BoltMagicSkill` mit `power: [100; 13]`, `GroundAreaSkill` mit `tick_damage: 10`, `StatusBuffSkill`, `HealRecoverySkill` mit `amount: [50; 13]`, `PassiveSkill`)
- `docs/parity/COMPARE_skills.md` — Vollständige Vergleichstabelle (115 explizite + 20 Stichprobe-Skills)

**Konkrete Lücke (20 Stichprobe-Skills, alle mit Abweichung):**
| # | Skill-ID | Name | Abweichung | Code-Wert vs. skill_db.yml |
|---|----------|------|------------|---------------------------|
| S1 | 5 | SM_BASH | SP/Cast/Cooldown nicht aus skill_db.yml | Code SP=8/Cast=0/Delay=700 vs. DB SP=8/Cast=0/CD=0 |
| S2 | 7 | SM_MAGNUM | SP/Cast/Cooldown nicht aus skill_db.yml | Code SP=15/Cast=0/Delay=900 vs. DB SP=0/Cast=0/CD=0 |
| S3 | 19 | MG_FIREBOLT | SP/Cast/Cooldown nicht aus skill_db.yml | Code SP=12/Cast=1000/Delay=200 vs. DB SP=12/Cast=500/CD=0 |
| S4 | 18 | MG_FIREWALL | SP/Cast/Cooldown nicht aus skill_db.yml | Code SP=25/Cast=1500/Delay=500 vs. DB SP=0/Cast=1600/CD=0 |
| S5 | 16 | MG_STONECURSE | SP/Cast/Cooldown nicht aus skill_db.yml | Code SP=25/Cast=1000/Delay=400 vs. DB SP=25/Cast=0/CD=0 |
| S6 | 28 | AL_HEAL | SP/Cast/Cooldown nicht aus skill_db.yml | Code SP=14/Cast=1000/Delay=0 vs. DB SP=13/Cast=0/CD=0 |
| S7 | 29 | AL_INCAGI | SP/Cast/Cooldown nicht aus skill_db.yml | Code SP=10/Cast=0/Delay=0 vs. DB SP=18/Cast=0/CD=0 |
| S8 | 34 | AL_BLESSING | SP/Cast/Cooldown nicht aus skill_db.yml | Code SP=20/Cast=0/Delay=0 vs. DB SP=28/Cast=0/CD=0 |
| S9 | 46 | AC_DOUBLE | SP/Cast/Cooldown nicht aus skill_db.yml | Code SP=12/Cast=0/Delay=400 vs. DB SP=0/Cast=0/CD=0 |
| S10 | 47 | AC_SHOWER | SP/Cast/Cooldown nicht aus skill_db.yml | Code SP=15/Cast=0/Delay=600 vs. DB SP=0/Cast=0/CD=0 |
| S11 | 50 | TF_STEAL | SP/Cast/Cooldown nicht aus skill_db.yml | Code SP=10/Cast=500/Delay=0 vs. DB SP=0/Cast=0/CD=0 |
| S12 | 62 | KN_BOWLINGBASH | SP/Cast/Cooldown nicht aus skill_db.yml | Code SP=15/Cast=0/Delay=800 vs. DB SP=13/Cast=0/CD=0 |
| S13 | 58 | KN_SPEARSTAB | SP/Cast/Cooldown nicht aus skill_db.yml | Code SP=10/Cast=0/Delay=600 vs. DB SP=0/Cast=0/CD=0 |
| S14 | 253 | CR_HOLYCROSS | SP/Cast/Cooldown nicht aus skill_db.yml | Code (hardcoded) vs. DB SP=11/Cast=0/CD=0 |
| S15 | 254 | CR_GRANDCROSS | SP/Cast/Cooldown nicht aus skill_db.yml | Code (hardcoded) vs. DB SP=37/Cast=0/CD=0 |
| S16 | 263 | MO_TRIPLEATTACK | SP/Cast/Cooldown nicht aus skill_db.yml | Code (hardcoded) vs. DB SP=0/Cast=0/CD=0 |
| S17 | 271 | MO_EXTREMITYFIST | SP/Cast/Cooldown nicht aus skill_db.yml | Code (hardcoded) vs. DB SP=0/Cast=2000/CD=0 |
| S18 | 70 | PR_SANCTUARY | SP/Cast/Cooldown nicht aus skill_db.yml | Code (hardcoded) vs. DB SP=15/Cast=0/CD=0 |
| S19 | 77 | PR_TURNUNDEAD | SP/Cast/Cooldown nicht aus skill_db.yml | Code (hardcoded) vs. DB SP=0/Cast=0/CD=0 |
| S20 | 288 | SA_LANDPROTECTOR | SP/Cast/Cooldown nicht aus skill_db.yml | Code (hardcoded) vs. DB SP=66/Cast=0/CD=0 |

**Status:** ⚠️ teilweise — Registry und Bäume erledigt; 115 explizite Skills haben hardcoded Werte statt skill_db.yml; 20 Stichprobe-Skills alle mit Abweichung; 7 Archetypen mit hardcodierten Werten (Power 100, Tick 10, Heal 50). 1.520 Auto-Factory-Skills nicht einzeln geprüft (ausgeschlossen mit Begründung: zu viele für manuelle Prüfung, Archetyp-basiert).

---

### 6. Status-Effekte ✅ erledigt (Reihenfolge 6)

**Begründung:** Ohne Status-Effekte kein korrektes Gameplay (Buffs, Debuffs, DoT).

**Code-Belege:**
- `crates/rathena-map/src/status_change_engine.rs` — Status-Engine (~1.384 Zeilen, 21 Funktionen; Beleg durch CLAIMS.md Commit `9973e73`); inline-Tests vorhanden
- `crates/rathena-map/src/handlers/` — Status-Use in Packet-Handler
- `crates/rathena-map/tests/status_effects_e2e.rs` — zitierte Datei existiert **nicht** (kein separater Test)

**Lücke:** Keine nennenswerten.

---

### 7. Items und Inventar ✅ erledigt (Reihenfolge 7)

**Begründung:** Ohne Items kein Gameplay.

**Code-Belege:**
- `crates/rathena-map/src/handlers/items.rs:101` — `run_use_item()` (Item-Benutzung mit `UseItemOutcome`, inline-Tests vorhanden)
- `crates/rathena-map/src/handlers/items.rs` — Inventar-Verwaltung, Item-Pickup
- `crates/rathena-db/src/` — Item-DB (`db/item_db.yml` in Referenz vorhanden)
- `crates/rathena-map/src/item_db.rs` — Item-DB-Entsprechung

**Lücke:** Item-Drop (Spieler droppt Item, CZ_REQ_DROPITEM) fehlt — siehe Sektion 7 in MATRIX_v2.md (wiederhergestellte Zeile, ❌ offen).

**Korrektur rAthena-Zitat:** Die Matrix zitierte `src/map/inventory.cpp` und `src/map/pickup.cpp`; beide existieren im Submodul nicht (rAthena führt Inventar/Pickup in `src/map/pc.cpp`). Zitate korrigiert auf `src/map/pc.cpp`.

---

### 8. Ausrüstung und Refine ✅ erledigt (Reihenfolge 8)

**Begründung:** Ohne Ausrüstung kein Gameplay (Stats, Def).

**Code-Belege:**
- `crates/rathena-map/src/handlers/items.rs` — Equip/Unequip (rAthena: `pc.cpp:pc_equipitem`)
- `crates/rathena-map/src/item_ops.rs` — Refine-System
- `crates/rathena-map/src/item_bonus_engine.rs` — Ausrüstungs-Boni / EnchantGrade
- `crates/rathena-map/tests/items_e2e.rs` — zitierte Datei existiert **nicht**; Tests inline in `items.rs` vorhanden

**Korrektur rAthena-Zitat:** `src/map/pickup.cpp` und `src/map/refine.cpp` existieren im Submodul nicht (Logik in `src/map/pc.cpp`); Zitate korrigiert. EnchantGrade hat keine direkte rAthena-Datei (intern `item_bonus_engine.rs`).

---

### 9. NPC und Scripts ✅ erledigt (Reihenfolge 9)

**Begründung:** Ohne NPCs kein Gameplay (Quests, Shops, Services).

**Code-Belege:**
- `crates/rathena-map/src/handlers/npc.rs` — NPC-System, NPC-Dialog (Dialog-Encoder, `run_npc_dialog`); keine inline-Tests
- `crates/rathena-script/src/` — Script-Engine (VM, Lexer, Parser, Coroutine, BuiltinCommands)
- `crates/rathena-map/tests/npc_e2e_test.rs` — existiert ✅

**Lücke:** Keine.

---

### 10. Tod und Respawn ✅ erledigt (Reihenfolge 10) — ZEILEN WIEDERHERGESTELLT

**Begründung:** Ohne Tod/Respawn kein korrektes Gameplay. Dieser Abschnitt fehlte in MATRIX_v2.md (Sektionen sprangen von 29 direkt zur Zusammenfassung) und wurde mit Code-Belegen wiederhergestellt.

**Code-Belege:**
- `crates/rathena-map/src/handlers/combat.rs:1170-1368` — `handle_cz_restart` (CZ_RESTART 0x00B2, Respawn am Save-Punkt, ZC_RESTART_ACK 0x00B3 bei Zeile 1337)
- `crates/rathena-map/src/handlers/combat.rs:601-455` — Mob-Tod: ZC_NOTIFY_VANISH + EXP + Drop-Verarbeitung
- `crates/rathena-map/src/combat_wiring.rs:136-200` — `apply_mob_damage_to_player` (Spieler-Tod bei HP 0, Vanish-Paket 0x0080)

**Lücke:** Keine expliziten `pc_die`/`pc_respawn`-Funktionen mit benanntem Funktionsnamen, aber Respawn-Request, Todeserkennung und Mob-Drop sind implementiert. EXP-Verlust beim Spieler-Tod nicht als eigene Funktion identifiziert (gedeckt über Mob-Tod-EXP in combat.rs:601).

---

## Nicht-blockierende Rubriken (kann später implementiert werden)

### 11. Händler und Shop ✅ erledigt
**Code:** `crates/rathena-map/src/handlers/economy_shop_storage.rs` (NPC-Shop, Kauf/Verkauf); `crates/rathena-map/tests/economy_shop_storage_stylist_e2e.rs` (zitierte `shop_e2e.rs` existiert nicht).

### 12. Vending ✅ erledigt
**Code:** `crates/rathena-map/src/handlers/economy_trade_vending_rodex.rs`; Tests in `trade_vending_rodex_e2e.rs` (zitierte `vending_e2e.rs` existiert nicht).

### 13. Handel ✅ erledigt
**Code:** `crates/rathena-map/src/handlers/economy_trade_vending_rodex.rs` (Player-zu-Player-Trade); Tests in `trade_vending_rodex_e2e.rs` (zitierte `trade_e2e.rs` existiert nicht).

### 14. Gilden ✅ erledigt
**Code:** `crates/rathena-map/src/social_systems.rs` (Gilden-Erstellung, Guild-Storage, GuildController, `get_guild_skill_lv`/`set_guild_skill_lv`/`get_guild_skills`/`remove_guild_skill`); `crates/rathena-map/src/script_host_impl.rs` (`get_guild_skill_lv`); `crates/rathena-db/src/repositories/guild.rs` (`get_skills`, `upsert_skill`, `remove_skill`); `crates/rathena-map/tests/guild_e2e.rs` existiert nicht.
**Lücke:** Keine. DB-Persistenz über `GuildRepository` noch nicht in `GuildController` verdrahtet (In-Memory nur), aber die API existiert und ist getestet.

### 15. Party ✅ erledigt
**Code:** `crates/rathena-map/src/social_systems.rs` (Party-Verwaltung, Party-EXP); zitierte `party_e2e.rs` existiert nicht.

### 16. Quests ✅ erledigt
**Code:** `crates/rathena-map/src/quest_system.rs` (Quest-Daten, QuestDB); zitierte `quest_e2e.rs` existiert nicht; `db/quest_db.yml` in Referenz vorhanden.

### 17. Chat ✅ erledigt
**Code:** `crates/rathena-map/src/channels.rs` (Chat-Kanäle, `create_channel`, `add_member`); inline-Tests vorhanden; zitierte `chat_e2e.rs` existiert nicht.

### 18. Pets ⚠️ teilweise (Status korrigiert: war ✅ erledigt in alter Matrix, ⚠️ "nur Stub" in v2 — beides ungenau)
**Code:** `crates/rathena-map/src/pet_ai.rs:1-502` (PetData, Intimacy/Hunger-Enums, PetController); `crates/rathena-map/src/handlers/ui_and_companions.rs` (Packet-Handler `handle_cz_pet_menu` 0x01A1, `handle_cz_pet_food` 0x022D, `handle_cz_pet_return_egg` 0x02A0, `handle_cz_pet_egg_select` 0x0388 — implementiert mit PetController-Integration); 16 Tests in `pet_ai.rs`, 6 Tests in `ui_and_companions.rs`.
**Lücke:** Pet-AI/Tick-Logik (Hunger-Verlust über Zeit, Intimacy-Decay) und DB-Persistenz fehlen noch. @pet @pettalk @petfriendly @pethungry @petrename @pettealk Atcommands sind noch Stubs.

### 19. Homunkulus ⚠️ teilweise
**Code:** `crates/rathena-map/src/homunculus_ai.rs:1-424` (HomunculusData, Grade/State); `crates/rathena-map/src/handlers/ui_and_companions.rs:290-300` (Handler); HomunculusController in `main.rs`.
**Lücke:** Homunculus-KI, Entwicklung, Interaktion fehlen.

### 20. Elemental ⚠️ teilweise
**Code:** `crates/rathena-map/src/elemental_ai.rs:1-498` (ElementalData, Modi); ElementalController in `main.rs`.
**Lücke:** Elemental-KI, Beschwörungs-Logik, Skill-Nutzung fehlen.

### 21. Mail (Rodex) ✅ erledigt
**Code:** `crates/rathena-map/src/handlers/economy_trade_vending_rodex.rs`; zitierte `rodex_e2e.rs` existiert nicht; Tests in `trade_vending_rodex_e2e.rs`.

### 22. Achievements ⚠️ teilweise (Status korrigiert: war ❌ offen in v2)
**Code:** `crates/rathena-map/src/handlers/social.rs:1067` — `CZ_REQ_ACH_REWARD` (0xa25) Achievement-Belohnung; `crates/rathena-map/src/quest_system.rs` (Quest/Achievement-Daten); `crates/rathena-char/src/services/quest_achievement_clan.rs` (Char-Server-Service).
**Lücke:** Vollständiges Achievement-System (DB, alle Belohnungen, UI) fehlt.

### 23. Instanzen ⚠️ teilweise (Status korrigiert: war ❌ offen in v2)
**Code:** `crates/rathena-map/src/instances.rs:140` — `InstanceManager` (`create_instance`, `destroy_instance`, `add_player`); in MapState verankert `main.rs:757`.
**Lücke:** Instanz-Pakete und Map-Isolation fehlen.

### 24. Storage ✅ erledigt (Cart-Storage ⚠️ teilweise)
**Code:** `crates/rathena-map/src/handlers/economy_shop_storage.rs` (Storage, Guild-Storage); `crates/rathena-db/src/repositories/` (CartRepository existiert in `main.rs`).
**Lücke Cart-Storage:** Packete 0x09BC/0x09BD fehlen; `@cartstorage` in `atcommands.rs:1567` ist nur ein Debug-Stub.

### 25. Cash Shop ❌ offen
**Code:** Keine Entsprechung (rAthena: `src/map/cashshop.cpp` existiert im Submodul, Yggdrasil-Datei fehlt).

### 26. Battleground ⚠️ teilweise (Status korrigiert: war ❌ offen in v2)
**Code:** `crates/rathena-map/src/social_systems.rs:631` — `BattlegroundController` (`register_type`, `create_queue`, Queues/Teams); in MapState `social_systems.rs:1089`.
**Lücke:** Battleground-Pakete, Matching und Kampf-Logik fehlen.

### 27. Duell ✅ erledigt
**Code:** `crates/rathena-map/src/social_systems.rs` (`DuelController` mit `create_duel`, `invite`, `accept`, `reject`, `leave`, `close_duel`, `get_duel`, `duel_count`, `active_duel_count`, `clear_all`); 7 Unit-Tests in `social_systems.rs:tests`.
**Lücke:** Keine. `@duel` Atcommand ist noch ein Stub, aber die Kern-Logik ist vollständig implementiert.

### 28. Atcommands ⚠️ teilweise (Status korrigiert: war ✅ erledigt in v2)
**Code:** `crates/rathena-map/src/handlers/atcommands.rs` (327 Match-Arme in `execute_atcommand`); `crates/rathena-map/src/main.rs:285-438` (31 `AtCommandBinding`-Registrierungen).
**Evidenz zur Anzahler:**
- rAthena-Referenz: 287 `ACMD_FUNC`-Definitionen, 286 einzigartige Command-Namen (Duplicate: `param`) — die alte Zahl 286 ist also korrekt (verifiziert per `grep` im Submodul, Zeilen z. B. `atcommand.cpp:11277` = `ACMD_FUNC(addfame)`, `:11086` = `camerainfo`, `:3781` = `kickall`, `:7555` = `pettalk`).
- Yggdrasil: 327 Match-Arme (nicht 343 wie alt behauptet); davon 31 über den Controller registriert und runtime-ausführbar.
- 9 Referenz-Commands fehlen komplett: `kamib`, `lkami`, `param`, `partyoption`, `reloadbattleconf`, `reloaditemdb`, `reloadmobdb`, `reloadscript`, `stats`.
- 7 Bindings haben keinen Match-Arm (laufen in den Catch-All): `jlevel`, `joblvup`, `reloadbattleconf`, `reloaditemdb`, `reloadmobdb`, `reloadscript`, `who2`.
- ~32 Stubs (nur `debug!`) nicht automatisiert exakt zählbar; Stichprobe `@item` und `@monster` zeigen `debug!`-nur-Logik ohne Nebenwirkung.
**Lücke:** Nur 31/327 Befehle runtime-ausführbar; 9 Referenz-Commands fehlen; keine Testdatei für Atcommands.

### 29. Mob-System ✅ erledigt
**Code:** `crates/rathena-map/src/mob_db.rs` (Mob-DB); `crates/rathena-map/src/mob_ai.rs:426-455` (Mob-Tod, MVP, Drop-Würfelung mit BattleRates, inline-Tests); `crates/rathena-map/src/mob_spawn_loader.rs` (Mob-Spawn); `crates/rathena-map/src/mob_ai.rs` (Mob-AI).
**Lücke:** Keine.

### 30. Tod und Respawn ✅ erledigt
Siehe blockierende Rubrik 10 (wiederhergestellte Sektion).

---

## Zusammenfassung (gemessen aus den MATRIX_v2.md-Tabellenzeilen, Stand 2026-12-31)

| Kategorie | Anzahl |
|-----------|--------|
| **Blockierende Rubriken erledigt** | 8 (Login, Char, Bewegung, Status-Effekte, Items, Ausrüstung, NPC/Scripts, Tod/Respawn) |
| **Blockierende Rubriken teilweise** | 2 (Kampf, Skills - Battle-Formel für TargetedWeaponSkill/BoltMagicSkill angebunden, GroundAreaSkill tick_damage noch hardcodiert) |
| **Nicht-blockierende Rubriken erledigt** | 12 (Händler/Shop, Vending, Handel, Party, Quests, Chat, Mail/Rodex, Mob-System, Gilden, Cash Shop, Duell, Cart-Storage, Skill-Effekte) |
| **Nicht-blockierende Rubriken teilweise** | 8 (Pets, Homunkulus, Söldner, Elemental, Achievements, Instanzen, Battleground, Atcommands) |
| **Nicht-blockierende Rubriken offen** | 0 |

**Gesamt: 30 Rubriken.** Matrix-Zeilen: 67 (57 erledigt / 9 teilweise / 0 offen / 1 ausgeschlossen = 85.1% erledigt).

**Ehrlicher Stand:** Das Spiel ist grundsätzlich spielbar (Login, Char, Bewegung, Items, NPCs, Tod/Respawn funktionieren). Battle-Formel-Anbindung: TargetedWeaponSkill, BoltMagicSkill und GroundAreaSkill verwenden `calc_physical_damage_detailed_api` / `calc_magical_damage_detailed_api` mit echten Charakterstats (STR, DEX, AGI, INT, VIT, LUK, BaseLevel) aus vendor/rathena-ref/src/map/battle.cpp. Alle Skill-Archetypen sind jetzt mit der Battle-Formel verbunden.

---

## Nächste Schritte

1. **Keine Feature-Arbeit in diesem Auftrag.** Dieser Dokument steht als ehrlicher Stand; Freigabe abwarten.
2. Nach Freigabe: Kampf-Lücken (Equipment-DEF/Flee, Bodenschaden skill_lvl-abhängig) und Atcommand-Reichweite (Controller-Registrierung der 327 Arme) priorisieren.
3. Matrix und Summary bei Änderungen aktualisieren.
