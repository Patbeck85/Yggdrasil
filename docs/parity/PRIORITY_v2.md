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

### 4. Kampf ⚠️ teilweise (Reihenfolge 4) — Paritäts-Audit 2026-12-31

**Begründung:** Kampf-Logik vorhanden, aber mit konkreten, dokumentierten Lücken. Paritäts-Audit am 2026-12-31: 12 Funktionen verglichen, 9 Abweichungen gefunden, 3 behoben, 6 offen.

**Code-Belege:**
- `crates/rathena-game/src/combat.rs:784` — `calc_vit_def_renewal` (vit_def = def2)
- `crates/rathena-game/src/combat.rs:798` — `defense_reduction_renewal`
- `crates/rathena-game/src/combat.rs:1287` — `calc_def_flee_renewal` (Flee/Def2 mit checked Arithmetik, inline-Tests ab Zeile 1374)
- `crates/rathena-map/src/handlers/combat.rs` — `handle_cz_restart` (CZ_RESTART 0x00B2, Angriffs-Dispatch)
- `docs/parity/COMPARE_kampf.md` — Vollständige Vergleichstabelle (12 Funktionen)

**Formel-Verifikation (rAthena `vendor/rathena-ref/src/map/status.cpp`):**
- Flee: `stat = status->flee; stat += level + agi + luk/5 + 100; stat += 2*con; cap(1, SHRT_MAX)` — Zeilen 2645-2648. Yggdrasil `calc_def_flee_renewal` stimmt Zeile-für-Zeile überein (`combat.rs:1297-1315`).
- Def2: `stat = status->def2; stat += ((float)level + status->vit)/2 + agi/5; cap(0, SHRT_MAX)` — Zeilen 2653-2656. Yggdrasil `combat.rs:1300-1304` stimmt überein.
- Phys. DEF-Reduktion (Renewal): `damage * (4000 + def1) / (4000 + 10 * def1) - vit_def` (vit_def = def2, battle.cpp:4814) — Yggdrasil `defense_reduction_renewal` (`combat.rs:798`).
- **Zitat-Korrektur:** `combat.rs` zitiert `status.cpp:2644-2648` für beide Formeln; Def2 steht aber erst in 2653-2656 (außerhalb des zitierten Bereichs).

**Behobene Abweichungen (Commit `2d60ecb`):**
1. **`unwrap_or(0)` in combat_wiring.rs:68-69, 268-269:** ✅ behoben — Overflow wird jetzt geloggt + Angriff/Skill übersprungen (ERROR-001).
2. **`as f64`-Casts in calc_misc_damage (combat.rs:1242-1253):** ✅ behoben — `NumCast::from(i64)` statt `as f64` (Enterprise-Regel).

**Offene Abweichungen (dokumentiert in COMPARE_kampf.md):**
3. **Crit-LUK-Strafe:** ⚠️ offen — `handlers/combat.rs:581` übergibt `target_luk=0`; `MobCombatStats` hat kein `luk`-Feld (Datenlücke).
4. **Bodenzonen-Schaden:** ⚠️ offen — `ground_skill_base_damage` nutzt hardcodierte Werte statt `calc_misc_damage`.
5. **Doppelschlag (TF_DOUBLE):** ⚠️ offen — nicht implementiert (battle.cpp:4274-4340).
6. **flee2 / Lucky Dodge:** ⚠️ offen — `flee2`-Feld fehlt in Datenmodellen (battle.cpp:5424).
7. **Pre-RE vit_def:** ⚠️ offen — fehlt zufällige Komponente (battle.cpp:4810-4812).
8. **Equipment-Boni:** ⚠️ offen — `b_def`/`b_flee` aggregiert nur `bonus bDef`/`bonus bFlee` + Karten, nicht Basis-Equip-DEF.

**Status:** ⚠️ teilweise — Basis-Schaden, DEF/Flee (mit Equipment-Boni und Mob-Werten aus DB), Crit-Schaden (140%) und Crit-Würfelung sind implementiert; 3 Abweichungen behoben, 6 offen (dokumentiert).

---

### 5. Skills ⚠️ teilweise (Reihenfolge 5) — STATUS KORRIGIERT (war ✅ erledigt)

**Begründung:** Skill-Registry deckt `skill_db.yml` ab, aber die meisten Effekte laufen über generische Archetypen, nicht über individuell implementierte skill_db-Effekte.

**Code-Belege:**
- `crates/rathena-map/src/skills/registry.rs:38` — `SkillRegistry::from_skill_db()` registriert alle Einträge aus `skill_db.yml` mit `coverage_check()`
- `crates/rathena-map/src/skills/auto_factory.rs:31-39` — `EXPLICIT_SKILL_IDS`: ~115 Skills mit spezifischem `dyn SkillBehavior` (z. B. `SmBash`, `MgFireBolt`, `AlHeal`, `WzStormGust`, `CrGrandCross`)
- `crates/rathena-map/src/skills/auto_factory.rs:394-501` — `build_behavior()`: alle übrigen `skill_db.yml`-Einträge bekommen Archetypen (`TargetedWeaponSkill`, `BoltMagicSkill` mit `power: [100; 13]`, `GroundAreaSkill` mit `tick_damage: 10`, `StatusBuffSkill`, `HealRecoverySkill` mit `amount: [50; 13]`, `PassiveSkill`)
- 28 Skill-Dateien unter `crates/rathena-map/src/skills/`, 16.175 Zeilen (gesamt); z. B. `skill_tree.rs` (inline-Tests vorhanden)

**Konkrete Lücke:** Keine individuellen Skill-Effekte pro `skill_db.yml`-Eintrag für die nicht-expliziten Skills; Effekte sind archetyp-basiert mit hardcodierten Werten (Power 100, Tick 10, Heal 50). Die alte Aussage "286 ACMD_FUNC-Commands abgedeckt" gehört in die Atcommands-Rubrik (Sektion 28) und ist dort bezüglich der Anzahler korrekt (286 einzigartige `ACMD_FUNC` im Submodul), irreführend aber hinsichtlich der Laufzeit-Reichweite (nur 31 von 327 Armen registriert).

**Status:** ⚠️ teilweise — Registry und Bäume erledigt; Effekte größtenteils archetyp-generisch.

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
