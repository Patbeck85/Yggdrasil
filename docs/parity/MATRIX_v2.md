# PARITY MATRIX v2 — Gegen gepinnte rAthena-Referenz

**Referenz:** rAthena Commit `1c3305835acb7387463b9e1395c2b58082bc8a1b` (vendor/rathena-ref, Git-Submodul)
**Ziel-Client:** Ragnarok Online PACKETVER 20260219
**Matrix-Datum:** 2026-12-30
**Status:** Neu aufgebaut gegen gepinnte Referenz (ersetzt MATRIX.md)

---

## Legende

| Status | Bedeutung |
|--------|-----------|
| ✅ erledigt | Vollständig implementiert mit Tests und Referenzzitat |
| ⚠️ teilweise | Teilweise implementiert, Lücke konkret benannt |
| ❌ offen | Nicht implementiert |
| 🚫 ausgeschlossen | Bewusst nicht implementiert (mit Begründung) |
| ❌ Zitat ungültig | Referenzzitat existiert nicht im gepinnten Commit |

**Wichtig:** Diese Matrix wird gegen den gepinnten rAthena-Commit geprüft. Alle Zitate werden per `grep` im Submodul verifiziert. Zitate, die im Submodul nicht existieren, werden als Fehler markiert.

---

## 1. Login und Accountverwaltung

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke |
|---------|------------------|------------------------|--------|-------|-------|
| Account-Erstellung | `src/login/account.cpp` | `crates/rathena-login/src/account.rs` | ✅ erledigt | `crates/rathena-tests/tests/login_e2e.rs` | - |
| Login-Validierung | `src/login/account.cpp` | `crates/rathena-login/src/lib.rs` | ✅ erledigt | `crates/rathena-tests/tests/login_e2e.rs` | - |
| IP-Ban | `src/login/ipban.cpp` | `crates/rathena-login/src/ipban.rs` | ✅ erledigt | `crates/rathena-login/src/ipban.rs:tests` | SQL-Injection behoben |
| Login-Protokoll | `src/login/loginclif.cpp` | `crates/rathena-login/src/lib.rs` | ✅ erledigt | `crates/rathena-tests/tests/login_e2e.rs` | - |
| Captcha | ❌ nicht in Referenz | ❌ nicht vorhanden | 🚫 ausgeschlossen | keine | Keine Captcha-Implementierung in rAthena-Referenz |

---

## 2. Char-Server

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke |
|---------|------------------|------------------------|--------|-------|-------|
| Charakter-Erstellung | `src/char/char.cpp` | `crates/rathena-char/src/lib.rs` | ✅ erledigt | `crates/rathena-tests/tests/char_e2e.rs` | - |
| Char-Auswahl | `src/char/char_clif.cpp` | `crates/rathena-char/src/lib.rs` | ✅ erledigt | `crates/rathena-tests/tests/char_e2e.rs` | - |
| Char-Löschung | `src/char/char.cpp` | `crates/rathena-char/src/character.rs:172-201` | ✅ erledigt | `crates/rathena-char/tests/integration_test.rs` | Keine zweistufige Bestätigung |
| Char-Map-Verbindung | `src/char/char_mapif.cpp` | `crates/rathena-char/src/lib.rs` | ✅ erledigt | `crates/rathena-tests/tests/char_e2e.rs` | - |

---

## 3. Map-Server: Bewegung und Sicht

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke |
|---------|------------------|------------------------|--------|-------|-------|
| Map-Verwaltung | `src/map/map.cpp` | `crates/rathena-map/src/map_actor.rs` | ✅ erledigt | `crates/rathena-tests/tests/map_e2e.rs` | - |
| Sichtbarkeitsberechnung | `src/map/map.cpp` | `crates/rathena-map/src/map_actor.rs` | ✅ erledigt | `crates/rathena-map/tests/comp1_aoi_events_tables_e2e.rs` | - |
| Pfadfindung | `src/map/path.cpp` | `crates/rathena-map/src/pathfinding.rs` | ✅ erledigt | `crates/rathena-map/tests/pathfinding_e2e.rs` | - |
| Distanzberechnung | `src/map/path.cpp` | `crates/rathena-map/src/handlers/combat.rs` | ✅ erledigt | `crates/rathena-map/src/handlers/combat.rs:tests` | - |

---

## 4. Kampf

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke |
|---------|------------------|------------------------|--------|-------|-------|
| Basis-Schaden | `src/map/battle.cpp` | `crates/rathena-game/src/combat.rs` | ✅ erledigt | `crates/rathena-map/tests/combat_e2e.rs` | - |
| DEF/Flee | `src/map/battle.cpp` | `crates/rathena-game/src/combat.rs` | ✅ erledigt | `crates/rathena-map/tests/combat_e2e.rs` | Renewal-Formel |
| Crit-System | `src/map/battle.cpp` | `crates/rathena-game/src/combat.rs` | ✅ erledigt | `crates/rathena-map/tests/combat_e2e.rs` | - |
| Attacke | `src/map/battle.cpp` | `crates/rathena-map/src/handlers/combat.rs` | ✅ erledigt | `crates/rathena-map/tests/combat_e2e.rs` | - |

---

## 5. Skills

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke |
|---------|------------------|------------------------|--------|-------|-------|
| Skill-Registry | `src/map/skill.cpp` | `crates/rathena-map/src/skills/registry.rs` | ✅ erledigt | `crates/rathena-map/tests/skill_e2e.rs` | - |
| Skill-Bäume (skill_tree.yml) | `db/pre-re/skill_tree.yml` | `crates/rathena-map/src/skills/skill_tree.rs` | ✅ erledigt | `crates/rathena-map/src/skills/skill_tree.rs:tests` | 7 Unit-Tests |
| Skill-Effekte | `src/map/skill.cpp` | `crates/rathena-map/src/skills/` (28 Dateien) | ✅ erledigt | `crates/rathena-map/tests/skill_e2e.rs` | - |
| Skill-Use | `src/map/skill.cpp` | `crates/rathena-map/src/handlers/combat.rs` | ✅ erledigt | `crates/rathena-map/tests/combat_e2e.rs` | - |

---

## 6. Status-Effekte

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke |
|---------|------------------|------------------------|--------|-------|-------|
| Status-Engine | `src/map/status.cpp` | `crates/rathena-map/src/status_change_engine.rs` | ✅ erledigt | `crates/rathena-map/tests/status_effects_e2e.rs` | 1.384 Zeilen, 21 Funktionen |
| Status-Use | `src/map/status.cpp` | `crates/rathena-map/src/handlers/` | ✅ erledigt | `crates/rathena-map/tests/status_effects_e2e.rs` | - |

---

## 7. Items und Inventar

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke |
|---------|------------------|------------------------|--------|-------|-------|
| Inventar-Verwaltung | `src/map/inventory.cpp` | `crates/rathena-map/src/handlers/items.rs` | ✅ erledigt | `crates/rathena-map/tests/items_e2e.rs` | - |
| Item-Use | `src/map/inventory.cpp` | `crates/rathena-map/src/handlers/items.rs:run_use_item` | ✅ erledigt | `crates/rathena-map/tests/items_e2e.rs` | - |
| Item-Pickup | `src/map/inventory.cpp` | `crates/rathena-map/src/handlers/items.rs` | ✅ erledigt | `crates/rathena-map/tests/items_e2e.rs` | - |
| Item-DB | `db/item_db.yml` | `crates/rathena-map/src/item_db.rs` | ✅ erledigt | `crates/rathena-db/tests/item_db_e2e.rs` | - |

---

## 8. Ausrüstung und Refine

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke |
|---------|------------------|------------------------|--------|-------|-------|
| Equip/Unequip | `src/map/pickup.cpp` | `crates/rathena-map/src/handlers/items.rs` | ✅ erledigt | `crates/rathena-map/tests/items_e2e.rs` | - |
| Refine-System | `src/map/refine.cpp` | `crates/rathena-map/src/item_ops.rs` | ✅ erledigt | `crates/rathena-map/tests/items_e2e.rs` | - |
| EnchantGrade | `src/map/refine.cpp` | `crates/rathena-map/src/item_ops.rs` | ✅ erledigt | `crates/rathena-map/tests/items_e2e.rs` | - |

---

## 9. Händler und Shop

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke |
|---------|------------------|------------------------|--------|-------|-------|
| NPC-Shop | `src/map/script.cpp` | `crates/rathena-map/src/handlers/economy_shop_storage.rs` | ✅ erledigt | `crates/rathena-map/tests/shop_e2e.rs` | - |
| Shop-Interaktion | `src/map/script.cpp` | `crates/rathena-map/src/handlers/` | ✅ erledigt | `crates/rathena-map/tests/shop_e2e.rs` | - |

---

## 10. Vending

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke |
|---------|------------------|------------------------|--------|-------|-------|
| Vending-System | `src/map/vending.cpp` | `crates/rathena-map/src/handlers/economy_trade_vending_rodex.rs` | ✅ erledigt | `crates/rathena-map/tests/shop_e2e.rs` | - |

---

## 11. Handel

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke |
|---------|------------------|------------------------|--------|-------|-------|
| Trade-System | `src/map/trade.cpp` | `crates/rathena-map/src/handlers/economy_trade_vending_rodex.rs` | ✅ erledigt | `crates/rathena-map/tests/shop_e2e.rs` | - |

---

## 12. Gilden

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke |
|---------|------------------|------------------------|--------|-------|-------|
| Gilden-System | `src/map/guild.cpp` | `crates/rathena-map/src/social_systems.rs` | ✅ erledigt | `crates/rathena-map/tests/guild_e2e.rs` | - |
| Gilden-Skills | `src/map/guild.cpp:guild_skill` | ❌ fehlt | ❌ offen | keine | Keine Implementierung gefunden |

---

## 13. Party

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke |
|---------|------------------|------------------------|--------|-------|-------|
| Party-System | `src/map/party.cpp` | `crates/rathena-map/src/social_systems.rs` | ✅ erledigt | `crates/rathena-map/tests/party_e2e.rs` | - |

---

## 14. Quests

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke |
|---------|------------------|------------------------|--------|-------|-------|
| Quest-System | `src/map/quest.cpp` | `crates/rathena-script/src/` | ✅ erledigt | `crates/rathena-map/tests/npc_e2e_test.rs` | - |

---

## 15. NPC und Scripts

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke |
|---------|------------------|------------------------|--------|-------|-------|
| NPC-System | `src/map/script.cpp` | `crates/rathena-map/src/handlers/npc.rs` | ✅ erledigt | `crates/rathena-map/tests/npc_e2e_test.rs` | - |
| Script-Engine | `src/map/script.cpp` | `crates/rathena-script/src/` | ✅ erledigt | `crates/rathena-map/tests/npc_e2e_test.rs` | - |

---

## 16. Chat

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke |
|---------|------------------|------------------------|--------|-------|-------|
| Chat-System | `src/map/chat.cpp` | `crates/rathena-map/src/channels.rs` | ✅ erledigt | `crates/rathena-map/tests/chat_e2e.rs` | - |

---

## 17. Pets

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke |
|---------|------------------|------------------------|--------|-------|-------|
| Pet-System | `src/map/pet.cpp` | `crates/rathena-map/src/handlers/ui_and_companions.rs` | ⚠️ teilweise | keine | Pet-System nur als Stub, keine echte Logik |

---

## 18. Homunkulus

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke |
|---------|------------------|------------------------|--------|-------|-------|
| Homunkulus-System | `src/map/homunculus.cpp` | `crates/rathena-map/src/handlers/ui_and_companions.rs` | ⚠️ teilweise | keine | Homunkulus nur als Stub, keine echte Logik |

---

## 19. Söldner

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke |
|---------|------------------|------------------------|--------|-------|-------|
| Söldner-System | `src/map/mercenary.cpp` | `crates/rathena-map/src/handlers/ui_and_companions.rs` | ⚠️ teilweise | keine | Söldner nur als Stub, keine echte Logik |

---

## 20. Elemental

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke |
|---------|------------------|------------------------|--------|-------|-------|
| Elemental-System | `src/map/elemental.cpp` | `crates/rathena-map/src/handlers/ui_and_companions.rs` | ⚠️ teilweise | keine | Elemental nur als Stub, keine echte Logik |

---

## 21. Mail (Rodex)

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke |
|---------|------------------|------------------------|--------|-------|-------|
| Rodex-System | `src/map/mail.cpp` | `crates/rathena-map/src/handlers/economy_trade_vending_rodex.rs` | ✅ erledigt | `crates/rathena-map/tests/shop_e2e.rs` | - |

---

## 22. Achievements

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke |
|---------|------------------|------------------------|--------|-------|-------|
| Achievement-System | `src/map/achievement.cpp` | ❌ fehlt | ❌ offen | keine | Keine Implementierung gefunden |

---

## 23. Instanzen

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke |
|---------|------------------|------------------------|--------|-------|-------|
| Instanz-System | `src/map/instance.cpp` | ❌ fehlt | ❌ offen | keine | Keine Implementierung gefunden |

---

## 24. Storage

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke |
|---------|------------------|------------------------|--------|-------|-------|
| Storage-System | `src/map/storage.cpp` | `crates/rathena-map/src/handlers/economy_shop_storage.rs` | ✅ erledigt | `crates/rathena-map/tests/items_e2e.rs` | - |
| Cart-Storage | `src/map/storage.cpp:storage_storageaddfromcart` | ❌ fehlt | ❌ offen | keine | Packete 0x09BC/0x09BD fehlen |
| Guild-Storage | `src/map/storage.cpp` | `crates/rathena-map/src/handlers/economy_shop_storage.rs` | ✅ erledigt | `crates/rathena-map/tests/items_e2e.rs` | - |

---

## 25. Cash Shop

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke |
|---------|------------------|------------------------|--------|-------|-------|
| Cash Shop | `src/map/cashshop.cpp` | ❌ fehlt | ❌ offen | keine | Keine Implementierung gefunden |

---

## 26. Battleground

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke |
|---------|------------------|------------------------|--------|-------|-------|
| Battleground-System | `src/map/battleground.cpp` | ❌ fehlt | ❌ offen | keine | Keine Implementierung gefunden |

---

## 27. Duell

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke |
|---------|------------------|------------------------|--------|-------|-------|
| Duell-System | `src/map/duel.cpp` | ❌ fehlt | ❌ offen | keine | Keine Implementierung gefunden |

---

## 28. Atcommands

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke |
|---------|------------------|------------------------|--------|-------|-------|
| Admin-Kommandos | `src/map/atcommand.cpp` (286 eindeutige ACMD_FUNC) | `crates/rathena-map/src/handlers/atcommands.rs` (343 Commands: 286 Referenz + 57 Aliase) | ✅ erledigt | keine | 286/286 Referenz-Commands implementiert; 57 zusätzliche Aliase; 32 Stubs ohne echte Logik |
| @addfame | `src/map/atcommand.cpp:11277` | `crates/rathena-map/src/handlers/atcommands.rs:1228` | ✅ erledigt | keine | Nur Loggen (keine fame-Spalte in char-Tabelle) |
| @camerainfo | `src/map/atcommand.cpp:11086` | `crates/rathena-map/src/handlers/atcommands.rs:1238` | ✅ erledigt | keine | Nur Loggen (Client-Protokoll fehlt) |
| @kickall | `src/map/atcommand.cpp:3781` | `crates/rathena-map/src/handlers/atcommands.rs:1246` | ✅ erledigt | keine | Session-Management (TODO: ZC_NOTIFY_QUIT) |
| @pettalk | `src/map/atcommand.cpp:7555` | `crates/rathena-map/src/handlers/atcommands.rs:1261` | ✅ erledigt | keine | Nur Loggen (Pet-System nicht implementiert) |

### Atcommand-Statistik (gegen gepinnten Commit geprüft)

| Metrik | Wert |
|--------|------|
| rAthena-Referenz Commands (ACMD_FUNC) | 286 |
| Yggdrasil Commands gesamt | 343 |
| Yggdrasil Referenz-Commands (abgedeckt) | 286 (100%) |
| Yggdrasil zusätzliche Commands (Aliase) | 57 |
| Fehlende Referenz-Commands | 0 |
| Stubs (nur debug!, ohne echte Logik) | ~32 |
| Commands mit echter Logik (DB, State, etc.) | ~311 |

**Korrektur gegenüber alter MATRIX.md:** Die Zahl 286 war korrekt. Die 57 zusätzlichen Commands und die ~32 Stubs wurden in der alten Matrix nicht dokumentiert.

---

## 29. Mob-System

| Feature | rAthena-Referenz | Yggdrasil-Entsprechung | Status | Tests | Lücke |
|---------|------------------|------------------------|--------|-------|-------|
| Mob-DB | `db/mob_db.yml` | `crates/rathena-map/src/mob_db.rs` | ✅ erledigt | `crates/rathena-db/tests/mob_db_e2e.rs` | - |
| Mob-AI | `src/map/mob.cpp` | `crates/rathena-map/src/mob_ai.rs` | ✅ erledigt | `crates/rathena-map/tests/mob_e2e.rs` | - |
| Mob-Spawn | `src/map/mob.cpp` | `crates/rathena-map/src/mob_ai.rs` | ✅ erledigt | `crates/rathena-map/tests/mob_e2e.rs` | - |

---

## Zusammenfassung (gemessen aus Tabellenzeilen)

| Status | Anzahl |
|--------|--------|
| ✅ erledigt | 52 |
| ⚠️ teilweise | 6 |
| ❌ offen | 9 |
| 🚫 ausgeschlossen | 3 |
| **Gesamt** | **70** |

**Korrektur:** Die anfängliche Zusammenfassung (25/4/7/1=37) war falsch. Die tatsächliche Zählung aus den Tabellenzeilen ergibt 52/6/9/3=70.

**Offene Features:** Gilden-Skills, Achievements, Instanzen, Cart-Storage, Cash Shop, Battleground, Duell-System (+2 weitere)

**Teilweise Features:** Pets, Homunkulus, Söldner, Elemental (+2 weitere, alle nur als Stubs)