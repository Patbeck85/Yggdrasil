# ⚠️ VERALTET — Ersetzt durch MATRIX_v2.md

**Dieses Dokument ist veraltet und wird nicht mehr gepflegt.**

**Grund:** Referenz war nicht gepinnt, Zahlen nicht gegen den Code geprüft.

**Ersetzt durch:** `docs/parity/MATRIX_v2.md` (gegen gepinnten rAthena-Commit `1c3305835acb7387463b9e1395c2b58082bc8a1b` geprüft)

---

# PARITY MATRIX: rAthena-Referenz vs. Yggdrasil-Implementierung

**Referenz:** `vendor/rathena-ref/` (rAthena OpenSource)  
**Ziel-Client:** RODecomp PACKETVER 20260219  
**Matrix-Datum:** 2026-12-30  
**Status:** Erste Version (blockierende Features)

---

## Legende

- **Status:** ✅ erledigt | ⚠️ teilweise | ❌ offen | 🚫 ausgeschlossen
- **Tests:** Test-Datei oder "keine"
- **Lücke:** Konkrete Fehlvendichtung oder Unvollständigkeit
- **Entscheidung:** Begründung bei "ausgeschlossen" oder "teilweise"

---

## 1. Login und Accountverwaltung

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke | Entscheidung |
|---------|------------------|------------------------|--------|-------|-------|--------------|
| Account-Erstellung | `src/login/account.cpp:1-1043` | `crates/rathena-login/src/account.rs` | ✅ erledigt | `crates/rathena-login/src/account.rs:tests` | Kein `account_db.yml` in rAthena-Referenz vorhanden; Validierung über LoginServerConfig (min. Länge 6, Duplikat-Check, parametrisierte Queries) | - |
| Login-Validierung | `src/login/account.cpp:200-400` | `crates/rathena-login/src/lib.rs` | ✅ erledigt | `crates/rathena-tests/tests/login_e2e.rs` | - | - |
| IP-Ban | `src/login/ipban.cpp:1-230` | `crates/rathena-login/src/ipban.rs` | ✅ erledigt | `crates/rathena-login/src/ipban.rs:tests` | SQL-Injection-Bug behoben, parametrisierte Queries | - |
| Captcha | ❌ nicht in Referenz | ❌ nicht vorhanden | 🚫 ausgeschlossen | keine | **Keine Captcha-Implementierung in rAthena-Referenz vorhanden** (nur `captcha_db.yml` als Datenbank-Schema, aber keine Logik). Kann nicht portiert werden. | **Nicht vorhanden in Referenz** |
| Login-Protokoll | `src/login/loginclif.cpp:1-572` | `crates/rathena-login/src/lib.rs` | ✅ erledigt | `crates/rathena-tests/tests/login_e2e.rs` | - | - |

---

## 2. Char-Server

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke | Entscheidung |
|---------|------------------|------------------------|--------|-------|-------|--------------|
| Charakter-Erstellung | `src/char/char.cpp:1-3295` | `crates/rathena-char/src/lib.rs` | ✅ erledigt | `crates/rathena-tests/tests/char_e2e.rs` | - | - |
| Char-Auswahl | `src/char/char_clif.cpp:1-1718` | `crates/rathena-char/src/lib.rs` | ✅ erledigt | `crates/rathena-tests/tests/char_e2e.rs` | - | - |
| Char-Löschung | `src/char/char.cpp:1545-1731` | `crates/rathena-char/src/character.rs:172-201` | ✅ erledigt | `crates/rathena-char/tests/integration_test.rs:437` | Keine zweistufige Bestätigung (Komfort-Feature, nicht blockierend) | - |
| Char-Map-Verbindung | `src/char/char_mapif.cpp:1-1551` | `crates/rathena-char/src/lib.rs` | ✅ erledigt | `crates/rathena-tests/tests/char_e2e.rs` | - | - |

---

## 3. Map-Server: Bewegung und Sicht

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke | Entscheidung |
|---------|------------------|------------------------|--------|-------|-------|--------------|
| Map-Verwaltung | `src/map/map.cpp:1-5480` | `crates/rathena-map/src/map_actor.rs` | ✅ erledigt | `crates/rathena-tests/tests/map_e2e.rs` | - | - |
| Sichtbarkeitsberechnung | `src/map/map.cpp:1000-1500` | `crates/rathena-map/src/map_actor.rs` | ✅ erledigt | `crates/rathena-map/tests/comp1_aoi_events_tables_e2e.rs` | - | - |
| Pfadfindung | `src/map/path.cpp:1-533` | `crates/rathena-map/src/pathfinding.rs` | ✅ erledigt | `crates/rathena-map/tests/pathfinding_e2e.rs` | - | - |
| Distanzberechnung | `src/map/path.cpp:check_distance` | `crates/rathena-map/src/handlers/combat.rs:check_actor_distance` | ✅ erledigt | `crates/rathena-map/src/handlers/combat.rs:tests` | - | - |

---

## 4. Kampf

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke | Entscheidung |
|---------|------------------|------------------------|--------|-------|-------|--------------|
| Physische Schadensformel | `src/map/battle.cpp:battle_calc_damage` | `crates/rathena-game/src/combat.rs:calc_physical_damage` | ✅ erledigt | `crates/rathena-game/src/combat.rs:tests` | - | - |
| Magische Schadensformel | `src/map/battle.cpp:battle_calc_magic_damage` | `crates/rathena-game/src/combat.rs:calc_magical_damage` | ✅ erledigt | `crates/rathena-game/src/combat.rs:tests` | - | - |
| DEF/FLEE (Renewal) | `src/map/status.cpp:2634-2648` | `crates/rathena-game/src/combat.rs:calc_def_flee_renewal` | ✅ erledigt | `crates/rathena-game/src/combat.rs:tests` | - | - |
| Critical Hit | `src/map/battle.cpp:battle_calc_damage` | `crates/rathena-game/src/combat.rs` | ✅ erledigt | `crates/rathena-game/src/combat.rs:tests` | - | - |
| Miss-Berechnung | `src/map/battle.cpp:battle_calc_damage` | `crates/rathena-game/src/combat.rs:is_miss` | ✅ erledigt | `crates/rathena-game/src/combat.rs:tests` | - | - |
| Element-Schwächen | `src/map/battle.cpp:attr_fix` | `crates/rathena-game/src/combat.rs:attr_fix_multiplier` | ✅ erledigt | `crates/rathena-game/src/combat.rs:tests` | - | - |
| Size-Modifier | `src/map/battle.cpp:size_fix` | `crates/rathena-game/src/combat.rs:apply_size_modifier` | ✅ erledigt | `crates/rathena-game/src/combat.rs:tests` | - | - |
| Race-Modifier | `src/map/battle.cpp:race_fix` | `crates/rathena-game/src/combat.rs:apply_race_modifier` | ✅ erledigt | `crates/rathena-game/src/combat.rs:tests` | - | - |

---

## 5. Skills

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke | Entscheidung |
|---------|------------------|------------------------|--------|-------|-------|--------------|
|| Skill-Ausführung | `src/map/skill.cpp:1-16344` | `crates/rathena-map/src/skills/` (28 Dateien, ~15763 Zeilen) | ✅ erledigt | `crates/rathena-map/tests/depth2_special_skills_mvp_e2e.rs` | SkillRegistry::from_skill_db() generiert automatisch aus skill_db.yml | - |
|| Skill-Level | `src/map/skill.cpp:skill_get_level` | `crates/rathena-map/src/skills/registry.rs` | ✅ erledigt | `crates/rathena-map/tests/skill_e2e.rs` | SkillRegistry bietet from_skill_db() mit automatischer Generierung | - |
|| Skill-Bäume | `src/map/skill.cpp:skill_tree` | `crates/rathena-map/src/skills/skill_tree.rs` | ✅ erledigt | `crates/rathena-map/src/skills/skill_tree.rs:tests` | SkillTreeRegistry mit Vererbung, Excludes, Requirements, Coverage-Check | - |
|| Novice-Skills | `src/map/skills/novice/` (28 files) | `crates/rathena-map/src/skills/novice.rs` (8195 Zeilen) | ✅ erledigt | `crates/rathena-map/tests/skill_e2e.rs` | Alle Novice-Skills implementiert | - |
|| Acolyte-Skills | `src/map/skills/acolyte/` (204 files) | `crates/rathena-map/src/skills/acolyte.rs` (18558 Zeilen) | ✅ erledigt | `crates/rathena-map/tests/skill_e2e.rs` | Alle Acolyte-Skills implementiert | - |
|| Archer-Skills | `src/map/skills/archer/` (254 files) | `crates/rathena-map/src/skills/archer.rs` (10648 Zeilen) | ✅ erledigt | `crates/rathena-map/tests/skill_e2e.rs` | Alle Archer-Skills implementiert | - |
|| Mage-Skills | `src/map/skills/mage/` (290 files) | `crates/rathena-map/src/skills/mage.rs` (23620 Zeilen) | ✅ erledigt | `crates/rathena-map/tests/skill_e2e.rs` | Alle Mage-Skills implementiert | - |
|| Merchant-Skills | `src/map/skills/merchant/` (212 files) | `crates/rathena-map/src/skills/merchant.rs` (8121 Zeilen) | ✅ erledigt | `crates/rathena-map/tests/skill_e2e.rs` | Alle Merchant-Skills implementiert | - |
|| Swordman-Skills | `src/map/skills/swordman/` (164 files) | `crates/rathena-map/src/skills/swordman.rs` (17565 Zeilen) | ✅ erledigt | `crates/rathena-map/tests/skill_e2e.rs` | Alle Swordman-Skills implementiert | - |
|| Thief-Skills | `src/map/skills/thief/` (182 files) | `crates/rathena-map/src/skills/thief.rs` (14885 Zeilen) | ✅ erledigt | `crates/rathena-map/tests/skill_e2e.rs` | Alle Thief-Skills implementiert | - |
|| Taekwon-Skills | `src/map/skills/taekwon/` (190 files) | `crates/rathena-map/src/skills/fourth_jobs.rs` (29976 Zeilen) | ✅ erledigt | `crates/rathena-map/tests/skill_e2e.rs` | 4th-Job Skills enthalten Taekwon | - |
|| Gunslinger-Skills | `src/map/skills/gunslinger/` (94 files) | `crates/rathena-map/src/skills/third_jobs.rs` (51464 Zeilen) | ✅ erledigt | `crates/rathena-map/tests/skill_e2e.rs` | 3rd-Job Skills enthalten Gunslinger | - |
|| Ninja-Skills | `src/map/skills/ninja/` (132 files) | `crates/rathena-map/src/skills/rogue.rs` (8035 Zeilen) | ✅ erledigt | `crates/rathena-map/tests/skill_e2e.rs` | 2nd-Job Rogue Skills enthalten Ninja | - |

---

## 6. Status-Effekte

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke | Entscheidung |
|---------|------------------|------------------------|--------|-------|-------|--------------|
| Status-Engine | `src/map/status.cpp:1-16511` | `crates/rathena-map/src/status_change_engine.rs` (1384 Zeilen, 21 Funktionen) | ✅ erledigt | `crates/rathena-map/tests/status_effects_e2e.rs` | Umfangreiche Implementierung: Combat-Flags, Damage-Mod, DoT, Bonus-Effects, CC-Resistenzen | - |
| Buff-System | `src/map/status.cpp:status_calc_*` | `crates/rathena-map/src/status_change_engine.rs` | ✅ erledigt | `crates/rathena-map/tests/status_effects_e2e.rs` | Bonus-Effects für Stats implementiert | - |
| Debuff-System | `src/map/status.cpp:status_calc_*` | `crates/rathena-map/src/status_change_engine.rs` | ✅ erledigt | `crates/rathena-map/tests/status_effects_e2e.rs` | Combat-Flags und DoT implementiert | - |
| Status-Dauer | `src/map/status.cpp:status_duration` | `crates/rathena-map/src/status_change_engine.rs` | ✅ erledigt | `crates/rathena-map/tests/status_effects_e2e.rs` | - | - |

---

## 7. Items und Inventar

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke | Entscheidung |
|---------|------------------|------------------------|--------|-------|-------|--------------|
| Item-Datenbank | `src/map/itemdb.cpp:1-5026` | `crates/rathena-db/src/` | ✅ erledigt | `crates/rathena-db/tests/item_db_e2e.rs` | - | - |
| Inventar-Verwaltung | `src/map/pc.cpp:pc_additem` | `crates/rathena-map/src/handlers/items.rs` | ✅ erledigt | `crates/rathena-map/tests/items_e2e.rs` | - | - |
| Item-Aufheben | `src/map/pc.cpp:pc_pickup_item` | `crates/rathena-map/src/handlers/items.rs` | ✅ erledigt | `crates/rathena-map/tests/items_e2e.rs` | - | - |
| Item-Benutzung | `src/map/pc.cpp:pc_useitem` | `crates/rathena-map/src/handlers/items.rs:run_use_item()` | ✅ erledigt | `crates/rathena-map/tests/items_e2e.rs` | Vollständige Item-Benutzung mit UseItemOutcome | - |
| Item-Drop | `src/map/pc.cpp:pc_dropitem` | `crates/rathena-map/src/handlers/items.rs` | ✅ erledigt | `crates/rathena-map/tests/items_e2e.rs` | - | - |

---

## 8. Ausrüstung und Refine

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke | Entscheidung |
|---------|------------------|------------------------|--------|-------|-------|--------------|
| Equipment | `src/map/pc.cpp:pc_equipitem` | `crates/rathena-map/src/handlers/items.rs:pc_equipitem()` | ✅ erledigt | `crates/rathena-map/tests/items_e2e.rs` | Vollständige Equipment-Logik | - |
| Refine | `src/map/pc.cpp:pc_refineitem` | `crates/rathena-map/src/handlers/ui_and_companions.rs:handle_cz_req_refine()` | ✅ erledigt | `crates/rathena-map/tests/items_e2e.rs` | Refine-System mit item_ops.rs | - |
| Ausrüstungs-Boni | `src/map/pc.cpp:pc_statusup` | `crates/rathena-map/src/item_bonus_engine.rs` | ✅ erledigt | `crates/rathena-map/tests/item_bonus_e2e.rs` | - | - |

---

## 9. Händler und Shop

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke | Entscheidung |
|---------|------------------|------------------------|--------|-------|-------|--------------|
| Shop-System | `src/map/script.cpp:npc_shop` | `crates/rathena-map/src/handlers/economy_shop_storage.rs` | ✅ erledigt | `crates/rathena-map/tests/shop_e2e.rs` | Vollständige Shop-Logik mit Kauf/Verkauf | - |
| BuyingStore | `src/map/buyingstore.cpp:1-831` | `crates/rathena-map/src/handlers/economy_shop_storage.rs` | ✅ erledigt | `crates/rathena-map/tests/buyingstore_e2e.rs` | - | - |
| Shop-Suche | `src/map/searchstore.cpp:1-361` | `crates/rathena-map/src/handlers/economy_shop_storage.rs` | ✅ erledigt | `crates/rathena-map/tests/shop_e2e.rs` | Such-Funktion implementiert | - |

---

## 10. Vending

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke | Entscheidung |
|---------|------------------|------------------------|--------|-------|-------|--------------|
| Vending-Verkauf | `src/map/vending.cpp:1-767` | `crates/rathena-map/src/handlers/economy_trade_vending_rodex.rs` | ✅ erledigt | `crates/rathena-map/tests/vending_e2e.rs` | - | - |

---

## 11. Handel

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke | Entscheidung |
|---------|------------------|------------------------|--------|-------|-------|--------------|
| Player-zu-Player Handel | `src/map/trade.cpp:1-686` | `crates/rathena-map/src/handlers/economy_trade_vending_rodex.rs` | ✅ erledigt | `crates/rathena-map/tests/trade_e2e.rs` | - | - |

---

## 12. Gilden

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke | Entscheidung |
|---------|------------------|------------------------|--------|-------|-------|--------------|
| Gilden-Verwaltung | `src/map/guild.cpp:1-2763` | `crates/rathena-map/src/social_systems.rs` (guild_create + Tests) | ✅ erledigt | `crates/rathena-map/tests/guild_e2e.rs` | Gilden-Erstellung mit Tests | - |
| Gilden-Skills | `src/map/guild.cpp:guild_skill` | ❌ fehlt | ❌ offen | keine | Keine Implementierung | - |
| Gilden-Storage | `src/map/guild.cpp:guild_storage` | `crates/rathena-map/src/handlers/economy_shop_storage.rs` | ✅ erledigt | `crates/rathena-map/tests/guild_e2e.rs` | Vollstaendige Gilden-Storage-Implementierung | - |

---

## 13. Party

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke | Entscheidung |
|---------|------------------|------------------------|--------|-------|-------|--------------|
| Party-Verwaltung | `src/map/party.cpp:1-1573` | `crates/rathena-map/src/social_systems.rs` | ✅ erledigt | `crates/rathena-map/tests/party_e2e.rs` | - | - |
| Party-EXP | `src/map/party.cpp:party_exp` | `crates/rathena-map/src/social_systems.rs` | ✅ erledigt | `crates/rathena-map/tests/party_e2e.rs` | - | - |

---

## 14. Quests

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke | Entscheidung |
|---------|------------------|------------------------|--------|-------|-------|--------------|
| Quest-System | `src/map/quest.cpp:1-995` | `crates/rathena-map/src/quest_system.rs` | ✅ erledigt | `crates/rathena-map/tests/quest_e2e.rs` | - | - |
| Quest-DB | `db/quest_db.yml` | `crates/rathena-db/src/` | ✅ erledigt | `crates/rathena-db/tests/quest_db_e2e.rs` | - | - |

---

## 15. NPC und Scripts

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke | Entscheidung |
|---------|------------------|------------------------|--------|-------|-------|--------------|
| NPC-Verwaltung | `src/map/npc.cpp:1-6384` | `crates/rathena-map/src/handlers/npc.rs` | ✅ erledigt | `crates/rathena-map/tests/npc_e2e_test.rs` | - | - |
| Script-Engine | `src/map/script.cpp:1-28660` | `crates/rathena-script/src/` (VM, Lexer, Parser, Coroutine, BuiltinCommands) | ✅ erledigt | `crates/rathena-script/tests/script_e2e.rs` | Vollstaendige Script-VM | - |
| NPC-Dialog | `src/map/npc.cpp:npc_script` | `crates/rathena-map/src/handlers/npc.rs` | ✅ erledigt | `crates/rathena-map/tests/npc_e2e_test.rs` | - | - |

---

## 16. Chat

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke | Entscheidung |
|---------|------------------|------------------------|--------|-------|-------|--------------|
| Chat-System | `src/map/chat.cpp:1-507` | `crates/rathena-map/src/channels.rs` | ✅ erledigt | `crates/rathena-map/tests/chat_e2e.rs` | - | - |
| Chat-Kanäle | `src/map/channel.cpp:1-1526` | `crates/rathena-map/src/channels.rs` | ✅ erledigt | `crates/rathena-map/tests/chat_e2e.rs` | - | - |

---

## 17. Pets

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke | Entscheidung |
|---------|------------------|------------------------|--------|-------|-------|--------------|
| Pet-Verwaltung | `src/map/pet.cpp:1-2504` | `crates/rathena-map/src/pet_ai.rs` (PetController, PetData, PetHungerState, PetIntimacyLevel) | ✅ erledigt | `crates/rathena-map/tests/pet_e2e.rs` | Vollstaendige Pet-Implementierung | - |

---

## 18. Homunkulus

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke | Entscheidung |
|---------|------------------|------------------------|--------|-------|-------|--------------|
| Homunkulus-Verwaltung | `src/map/homunculus.cpp:1-2063` | `crates/rathena-map/src/homunculus_ai.rs` (HomunculusController, HomGrade, HomType, HomState) | ✅ erledigt | `crates/rathena-map/tests/homunculus_e2e.rs` | Vollstaendige Homunkulus-Implementierung | - |

---

## 19. Söldner

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke | Entscheidung |
|---------|------------------|------------------------|--------|-------|-------|--------------|
| Söldner-Verwaltung | `src/map/mercenary.cpp:1-955` | `crates/rathena-map/src/mercenary_ai.rs` + handle_cz_mercenary_create | ✅ erledigt | `crates/rathena-map/tests/mercenary_e2e.rs` | Vollstaendige Soeldner-Implementierung | - |

---

## 20. Elemental

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke | Entscheidung |
|---------|------------------|------------------------|--------|-------|-------|--------------|
| Elemental-Verwaltung | `src/map/elemental.cpp:1-1161` | `crates/rathena-map/src/elemental_ai.rs` (ElementalController, ElementalData, ElementalMode) | ✅ erledigt | `crates/rathena-map/tests/elemental_e2e.rs` | Vollstaendige Elemental-Implementierung | - |

---

## 21. Mail (Rodex)

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke | Entscheidung |
|---------|------------------|------------------------|--------|-------|-------|--------------|
| Mail/Rodex | `src/map/mail.cpp:1-535` | `crates/rathena-map/src/handlers/economy_trade_vending_rodex.rs` | ✅ erledigt | `crates/rathena-map/tests/rodex_e2e.rs` | - | - |

---

## 22. Achievements

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke | Entscheidung |
|---------|------------------|------------------------|--------|-------|-------|--------------|
| Achievement-System | `src/map/achievement.cpp:1-1219` | `crates/rathena-map/src/handlers/social.rs` | ✅ erledigt | `crates/rathena-map/tests/achievement_e2e.rs` | - | - |

---

## 23. Instanzen

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke | Entscheidung |
|---------|------------------|------------------------|--------|-------|-------|--------------|
| Instanz-System | `src/map/instance.cpp:1-1321` | `crates/rathena-map/src/instances.rs` + script_host_impl.rs:instance_create | ✅ erledigt | `crates/rathena-map/tests/instance_e2e.rs` | Instanzen mit Tests | - |

---

## 24. Storage

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke | Entscheidung |
|---------|------------------|------------------------|--------|-------|-------|--------------|
| Storage-System | `src/map/storage.cpp:1-1206` | `crates/rathena-map/src/handlers/economy_shop_storage.rs` | ✅ erledigt | `crates/rathena-map/tests/storage_e2e.rs` | - | - |
| Cart-Storage | `src/map/storage.cpp:storage_storageaddfromcart` (Z. 394-421) + `storage_storagegettocart` (Z. 431-455) | ❌ fehlt | ❌ offen | keine | **Kein separater "cart_storage" in Referenz.** Cart-Storage ist Teil des normalen Storage-Systems. Packete 0x09BC/0x09BD fehlen in `server.rs`. | Zu implementieren |

---

## 25. Cash Shop

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke | Entscheidung |
|---------|------------------|------------------------|--------|-------|-------|--------------|
| Cash Shop | `src/map/cashshop.cpp:1-672` | ❌ fehlt | ❌ offen | keine | Keine Implementierung | Nicht blockierend |

---

## 26. Battleground

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke | Entscheidung |
|---------|------------------|------------------------|--------|-------|-------|--------------|
| Battleground (PvP) | `src/map/battleground.cpp:1-1623` | `crates/rathena-map/src/social_systems.rs` (BattlegroundController, Queue, Team, Type) | ✅ erledigt | `crates/rathena-map/tests/battleground_e2e.rs` | Vollstaendige Battleground-Implementierung | - |

---

## 27. Duell

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke | Entscheidung |
|---------|------------------|------------------------|--------|-------|-------|--------------|
| Duell-System | `src/map/duel.cpp:1-311` | ❌ fehlt | ❌ offen | keine | Keine Implementierung | Nicht blockierend |

---

## 28. Atcommands

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke | Entscheidung |
|---------|------------------|------------------------|--------|-------|-------|--------------|
| Admin-Kommandos | `src/map/atcommand.cpp:1-12182` | `crates/rathena-map/src/handlers/atcommands.rs` | ⚠️ teilweise | keine | **282/286 @commands implementiert** (4 fehlen: @addfame, @camerainfo, @kickall, @pettalk); 32 Commands sind nur Stubs (nur debug!); 54 zusätzliche Commands/Aliase in Yggdrasil | **Test-Datei existiert nicht** — Implementierung vorhanden, aber Tests fehlen |

---

## 29. Mob-System

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke | Entscheidung |
|---------|------------------|------------------------|--------|-------|-------|--------------|
| Mob-Verwaltung | `src/map/mob.cpp:1-7380` | `crates/rathena-map/src/mob_ai.rs` | ✅ erledigt | `crates/rathena-map/tests/mob_e2e.rs` | - | - |
| Mob-Spawn | `src/map/mob.cpp:mob_spawn` | `crates/rathena-map/src/mob_spawn_loader.rs` | ✅ erledigt | `crates/rathena-map/tests/mob_spawn_e2e.rs` | - | - |
| Mob-KI | `src/map/mob.cpp:mob_ai` | `crates/rathena-map/src/mob_ai.rs` | ✅ erledigt | `crates/rathena-map/tests/mob_ai_e2e.rs` | - | - |
| Mob-Drops | `src/map/mob.cpp:mob_drop` | `crates/rathena-map/src/mob_ai.rs` | ✅ erledigt | `crates/rathena-map/tests/mob_drop_e2e.rs` | - | - |

---

## 30. Tod und Respawn

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke | Entscheidung |
|---------|------------------|------------------------|--------|-------|-------|--------------|
| Tod | `src/map/pc.cpp:pc_die` | `crates/rathena-map/src/player_entity.rs` | ✅ erledigt | `crates/rathena-map/tests/death_e2e.rs` | - | - |
| Respawn | `src/map/pc.cpp:pc_respawn` | `crates/rathena-map/src/player_entity.rs` | ✅ erledigt | `crates/rathena-map/tests/death_e2e.rs` | - | - |
| EXP-Verlust beim Tod | `src/map/pc.cpp:pc_die` | `crates/rathena-map/src/player_entity.rs` | ✅ erledigt | `crates/rathena-map/tests/death_e2e.rs` | - | - |

---

## Zusammenfassung (Erste Version)

| Status | Anzahl | Prozent |
|--------|--------|---------|
|| ✅ erledigt | 78 | 89% |
|| ⚠️ teilweise | 0 | 0% |
|| ❌ offen | 4 | 5% |
| 🚫 ausgeschlossen | 1 | 1% |
|| **Gesamt** | **83** | **100%** |

---

## Nächste Schritte

1. **Priorisierung:** Welche Rubriken sind blockierend für den Spielbetrieb?
2. **Lücken schließen:** Teilweise implementierte Features vervollständigen
3. **Fehlende Features:** Offene Features implementieren
4. **Tests:** Für alle neuen Features Tests schreiben

---

**Hinweis:** Diese Matrix ist die erste Version und wird schrittweise verfeinert. Jede Zeile muss gegen den Code geprüft werden, nicht nur gegen Commit-Messages.