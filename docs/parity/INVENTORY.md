# RATHENA-REF INVENTORY

**Referenz:** `vendor/rathena-ref/` (rAthena OpenSource MMORPG Server)  
**Ziel-Client:** RODecomp PACKETVER 20260219  
**Inventurdatum:** 2026-12-30

---

## Legende

- **Zeilen:** Anzahl Zeilen in der Datei
- **Funktionen:** Grobe Funktionsübersicht (nur die Hauptfunktionen, nicht alle Details)

---

## 1. Login und Accountverwaltung

**Verzeichnis:** `src/login/`

| Datei | Zeilen | Hauptfunktionen |
|-------|--------|-----------------|
| `account.cpp` | 1043 | Account-Erstellung, Login-Validierung, Account-Verwaltung |
| `login.cpp` | 915 | Login-Server Hauptlogik, Account-Verbindung |
| `loginclif.cpp` | 572 | Login-Client Protokoll (Packet-Handling) |
| `loginchrif.cpp` | 916 | Login-Char-Server Kommunikation |
| `logincnslif.cpp` | 117 | Login-Console Interface |
| `loginlog.cpp` | 153 | Login-Logging |
| `ipban.cpp` | 230 | IP-Ban Verwaltung |

**DB-Tabellen:** `db/captcha_db.yml`

---

## 2. Char-Server

**Verzeichnis:** `src/char/`

| Datei | Zeilen | Hauptfunktionen |
|-------|--------|-----------------|
| `char.cpp` | 3295 | Char-Server Hauptlogik, Charakter-Verwaltung |
| `char_clif.cpp` | 1718 | Char-Client Protokoll |
| `char_mapif.cpp` | 1551 | Char-Map-Server Kommunikation |
| `char_logif.cpp` | 891 | Char-Login-Server Kommunikation |
| `char_cnslif.cpp` | 105 | Char-Console Interface |
| `inter.cpp` | 1455 | Inter-Server Kommunikation (Char) |
| `int_achievement.cpp` | 344 | Achievement-Verwaltung (Char) |
| `int_auction.cpp` | 514 | Auktionshaus (Char) |
| `int_clan.cpp` | 231 | Clan-Verwaltung (Char) |
| `int_elemental.cpp` | 163 | Elemental-Verwaltung (Char) |
| `int_guild.cpp` | 1962 | Gilden-Verwaltung (Char) |
| `int_homun.cpp` | 365 | Homunkulus-Verwaltung (Char) |
| `int_mail.cpp` | 754 | Mail/Rodex (Char) |
| `int_mercenary.cpp` | 275 | Söldner-Verwaltung (Char) |
| `int_party.cpp` | 957 | Party-Verwaltung (Char) |
| `int_pet.cpp` | 311 | Pet-Verwaltung (Char) |
| `int_quest.cpp` | 221 | Quest-Verwaltung (Char) |
| `int_storage.cpp` | 539 | Storage-Verwaltung (Char) |

**DB-Tabellen:** Keine spezifischen (Char-Daten in SQL-Datenbank)

---

## 3. Map-Server: Netzwerk und Protokoll

**Verzeichnis:** `src/map/`

| Datei | Zeilen | Hauptfunktionen |
|-------|--------|-----------------|
| `clif.cpp` | 25900 | Client-Protokoll (S2C/C2S Pakete) |
| `chrif.cpp` | 1972 | Char-Server Protokoll |
| `intif.cpp` | 3900 | Inter-Server Protokoll |
| `clif.hpp` | 1513 | Client-Protokoll Header |
| `packets.hpp` | 2275 | Paket-Definitionen |
| `packets_struct.hpp` | 5906 | Paket-Strukturen |
| `clif_packetdb.hpp` | 2049 | Paket-Datenbank |
| `clif_shuffle.hpp` | 4763 | Paket-Shuffle (Obfuskation) |
| `clif_obfuscation.hpp` | 430 | Paket-Obfuskation |

**DB-Tabellen:** Keine

---

## 4. Map-Server: Bewegung und Sicht

**Verzeichnis:** `src/map/`

| Datei | Zeilen | Hauptfunktionen |
|-------|--------|-----------------|
| `map.cpp` | 5480 | Map-Verwaltung, Sichtbarkeitsberechnung |
| `path.cpp` | 533 | Pfadfindung, Distanzberechnung |
| `unit.cpp` | 4301 | Unit-Verwaltung (Spieler, Mobs, NPCs) |
| `map.hpp` | 1344 | Map-Header |
| `path.hpp` | 83 | Pfadfindung-Header |
| `unit.hpp` | 205 | Unit-Header |

**DB-Tabellen:** `db/map_index.txt`

---

## 5. Kampf

**Verzeichnis:** `src/map/`

| Datei | Zeilen | Hauptfunktionen |
|-------|--------|-----------------|
| `battle.cpp` | 9229 | Schadensformeln, Kampflogik |
| `battle.hpp` | 804 | Kampf-Header |

**DB-Tabellen:** `db/attr_fix.yml`, `db/size_fix.yml`, `db/level_penalty.yml`

---

## 6. Skills

**Verzeichnis:** `src/map/`

| Datei | Zeilen | Hauptfunktionen |
|-------|--------|-----------------|
| `skill.cpp` | 16344 | Skill-Logik, Skill-Ausführung |
| `skill.hpp` | 2925 | Skill-Header |
| `script_constants.hpp` | 11092 | Skill-Konstanten |

**Skill-Verzeichnisse:** `src/map/skills/`

| Job | Dateien | Zeilen |
|-----|---------|--------|
| novice | 28 | 204 |
| acolyte | 204 | 1430 |
| archer | 254 | 1739 |
| mage | 290 | 2194 |
| merchant | 212 | 1533 |
| swordman | 164 | 1180 |
| thief | 182 | 1265 |
| taekwon | 190 | 1322 |
| gunslinger | 94 | 687 |
| ninja | 132 | 915 |
| elemental | 104 | 758 |
| homunculus | 92 | 625 |
| mercenary | 72 | 483 |
| summoner | 72 | 523 |
| npc | 310 | 2102 |
| other | 82 | 531 |
| custom | 2 | 11 |

**DB-Tabellen:** `db/skill_db.yml`, `db/skill_tree.yml`, `db/skill_damage_db.txt`, `db/skill_changematerial_db.txt`

---

## 7. Status-Effekte

**Verzeichnis:** `src/map/`

| Datei | Zeilen | Hauptfunktionen |
|-------|--------|-----------------|
| `status.cpp` | 16511 | Status-Effekte, Buff/Debuff-Logik |
| `status.hpp` | 3746 | Status-Header |

**DB-Tabellen:** `db/status.yml`, `db/status_disabled.txt`

---

## 8. Items und Inventar

**Verzeichnis:** `src/map/`

| Datei | Zeilen | Hauptfunktionen |
|-------|--------|-----------------|
| `itemdb.cpp` | 5026 | Item-Datenbank, Item-Verwaltung |
| `itemdb.hpp` | 3870 | Item-Header |
| `pc.cpp` | 16169 | Player-Charakter, Items, Inventar |
| `pc.hpp` | 1798 | Player-Header |

**DB-Tabellen:** `db/item_db.yml`, `db/item_combos.yml`, `db/item_group_db.yml`, `db/item_packages.yml`, `db/item_randomopt_db.yml`, `db/item_randomopt_group.yml`, `db/item_reform.yml`, `db/item_enchant.yml`, `db/item_cash.yml`

---

## 9. Ausrüstung und Refine

**Verzeichnis:** `src/map/` (in `pc.cpp`)

| Datei | Zeilen | Hauptfunktionen |
|-------|--------|-----------------|
| `pc.cpp` | 16169 | Equipment, Refine, Ausrüstung |

**DB-Tabellen:** `db/refine.yml`, `db/enchantgrade.yml`

---

## 10. Händler und Shop

**Verzeichnis:** `src/map/`

| Datei | Zeilen | Hauptfunktionen |
|-------|--------|-----------------|
| `searchstore.cpp` | 361 | Shop-Suche |
| `buyingstore.cpp` | 831 | BuyingStore (Käufer-Shops) |
| `searchstore.hpp` | 104 | Shop-Suche Header |
| `buyingstore.hpp` | 73 | BuyingStore Header |

**DB-Tabellen:** Keine

---

## 11. Vending

**Verzeichnis:** `src/map/`

| Datei | Zeilen | Hauptfunktionen |
|-------|--------|-----------------|
| `vending.cpp` | 767 | Vending-Verkauf |
| `vending.hpp` | 35 | Vending Header |

**DB-Tabellen:** Keine

---

## 12. Handel

**Verzeichnis:** `src/map/`

| Datei | Zeilen | Hauptfunktionen |
|-------|--------|-----------------|
| `trade.cpp` | 686 | Player-zu-Player Handel |
| `trade.hpp` | 28 | Handel Header |

**DB-Tabellen:** Keine

---

## 13. Gilden

**Verzeichnis:** `src/map/`

| Datei | Zeilen | Hauptfunktionen |
|-------|--------|-----------------|
| `guild.cpp` | 2763 | Gilden-Verwaltung |
| `guild.hpp` | 145 | Gilde Header |

**DB-Tabellen:** `db/guild_skill_tree.yml`, `db/exp_guild.yml`

---

## 14. Party

**Verzeichnis:** `src/map/`

| Datei | Zeilen | Hauptfunktionen |
|-------|--------|-----------------|
| `party.cpp` | 1573 | Party-Verwaltung |
| `party.hpp` | 110 | Party Header |

**DB-Tabellen:** Keine

---

## 15. Quests

**Verzeichnis:** `src/map/`

| Datei | Zeilen | Hauptfunktionen |
|-------|--------|-----------------|
| `quest.cpp` | 995 | Quest-System |
| `quest.hpp` | 88 | Quest Header |

**DB-Tabellen:** `db/quest_db.yml`

---

## 16. NPC und Scripts

**Verzeichnis:** `src/map/`

| Datei | Zeilen | Hauptfunktionen |
|-------|--------|-----------------|
| `npc.cpp` | 6384 | NPC-Verwaltung |
| `npc_chat.cpp` | 443 | NPC-Chat |
| `script.cpp` | 28660 | Script-Engine |
| `npc.hpp` | 1708 | NPC Header |
| `script.hpp` | 2379 | Script Header |

**DB-Tabellen:** `db/mob_chat_db.yml`

---

## 17. Chat

**Verzeichnis:** `src/map/`

| Datei | Zeilen | Hauptfunktionen |
|-------|--------|-----------------|
| `chat.cpp` | 507 | Chat-System |
| `channel.cpp` | 1526 | Chat-Kanäle |
| `chat.hpp` | 44 | Chat Header |
| `channel.hpp` | 131 | Channel Header |

**DB-Tabellen:** Keine

---

## 18. Pets

**Verzeichnis:** `src/map/`

| Datei | Zeilen | Hauptfunktionen |
|-------|--------|-----------------|
| `pet.cpp` | 2504 | Pet-Verwaltung |
| `pet.hpp` | 264 | Pet Header |

**DB-Tabellen:** `db/pet_db.yml`

---

## 19. Homunkulus

**Verzeichnis:** `src/map/`

| Datei | Zeilen | Hauptfunktionen |
|-------|--------|-----------------|
| `homunculus.cpp` | 2063 | Homunkulus-Verwaltung |
| `homunculus.hpp` | 250 | Homunkulus Header |

**DB-Tabellen:** `db/homunculus_db.yml`, `db/exp_homun.yml`

---

## 20. Söldner

**Verzeichnis:** `src/map/`

| Datei | Zeilen | Hauptfunktionen |
|-------|--------|-----------------|
| `mercenary.cpp` | 955 | Söldner-Verwaltung |
| `mercenary.hpp` | 96 | Söldner Header |

**DB-Tabellen:** `db/mercenary_db.yml`

---

## 21. Elemental

**Verzeichnis:** `src/map/`

| Datei | Zeilen | Hauptfunktionen |
|-------|--------|-----------------|
| `elemental.cpp` | 1161 | Elemental-Verwaltung |
| `elemental.hpp` | 135 | Elemental Header |

**DB-Tabellen:** `db/elemental_db.yml`

---

## 22. Mail (Rodex)

**Verzeichnis:** `src/map/`

| Datei | Zeilen | Hauptfunktionen |
|-------|--------|-----------------|
| `mail.cpp` | 535 | Mail/Rodex-System |
| `mail.hpp` | 39 | Mail Header |

**DB-Tabellen:** Keine

---

## 23. Achievements

**Verzeichnis:** `src/map/`

| Datei | Zeilen | Hauptfunktionen |
|-------|--------|-----------------|
| `achievement.cpp` | 1219 | Achievement-System |
| `achievement.hpp` | 155 | Achievement Header |

**DB-Tabellen:** `db/achievement_db.yml`, `db/achievement_level_db.yml`

---

## 24. Instanzen

**Verzeichnis:** `src/map/`

| Datei | Zeilen | Hauptfunktionen |
|-------|--------|-----------------|
| `instance.cpp` | 1321 | Instanz-System |
| `instance.hpp` | 139 | Instanz Header |

**DB-Tabellen:** `db/instance_db.yml`

---

## 25. Storage

**Verzeichnis:** `src/map/`

| Datei | Zeilen | Hauptfunktionen |
|-------|--------|-----------------|
| `storage.cpp` | 1206 | Storage-System |
| `storage.hpp` | 95 | Storage Header |

**DB-Tabellen:** Keine

---

## 26. Cash Shop

**Verzeichnis:** `src/map/`

| Datei | Zeilen | Hauptfunktionen |
|-------|--------|-----------------|
| `cashshop.cpp` | 672 | Cash Shop |
| `cashshop.hpp` | 115 | Cash Shop Header |

**DB-Tabellen:** `db/item_cash.yml`

---

## 27. Battleground

**Verzeichnis:** `src/map/`

| Datei | Zeilen | Hauptfunktionen |
|-------|--------|-----------------|
| `battleground.cpp` | 1623 | Battleground (PvP) |
| `battleground.hpp` | 164 | Battleground Header |

**DB-Tabellen:** `db/battleground_db.yml`

---

## 28. Duell

**Verzeichnis:** `src/map/`

| Datei | Zeilen | Hauptfunktionen |
|-------|--------|-----------------|
| `duel.cpp` | 311 | Duell-System |
| `duel.hpp` | 34 | Duell Header |

**DB-Tabellen:** Keine

---

## 29. Clan

**Verzeichnis:** `src/map/`

| Datei | Zeilen | Hauptfunktionen |
|-------|--------|-----------------|
| `clan.cpp` | 235 | Clan-System |
| `clan.hpp` | 26 | Clan Header |

**DB-Tabellen:** Keine

---

## 30. Map-Registrierung

**Verzeichnis:** `src/map/`

| Datei | Zeilen | Hauptfunktionen |
|-------|--------|-----------------|
| `mapreg.cpp` | 355 | Map-Registrierung (MapRegister) |
| `mapreg.hpp` | 34 | MapReg Header |

**DB-Tabellen:** Keine

---

## 31. Logging

**Verzeichnis:** `src/map/`

| Datei | Zeilen | Hauptfunktionen |
|-------|--------|-----------------|
| `log.cpp` | 716 | Logging-System |
| `log.hpp` | 110 | Log Header |

**DB-Tabellen:** Keine

---

## 32. Navigation

**Verzeichnis:** `src/map/`

| Datei | Zeilen | Hauptfunktionen |
|-------|--------|-----------------|
| `navi.cpp` | 655 | Navigation (NPC-Suche) |
| `navi.hpp` | 46 | Navi Header |

**DB-Tabellen:** Keine

---

## 33. PC Groups

**Verzeichnis:** `src/map/`

| Datei | Zeilen | Hauptfunktionen |
|-------|--------|-----------------|
| `pc_groups.cpp` | 406 | PC-Gruppen (Bann,限制) |
| `pc_groups.hpp` | 128 | PC Groups Header |

**DB-Tabellen:** Keine

---

## 34. Atcommands

**Verzeichnis:** `src/map/`

| Datei | Zeilen | Hauptfunktionen |
|-------|--------|-----------------|
| `atcommand.cpp` | 12182 | Admin-Kommandos (@ commands) |
| `atcommand.hpp` | 45 | Atcommand Header |

**DB-Tabellen:** Keine

---

## 35. Datum und Zeit

**Verzeichnis:** `src/map/`

| Datei | Zeilen | Hauptfunktionen |
|-------|--------|-----------------|
| `date.cpp` | 155 | Datums- und Zeit-Funktionen |
| `date.hpp` | 64 | Date Header |

**DB-Tabellen:** Keine

---

## 36. Common Infrastruktur

**Verzeichnis:** `src/common/`

| Datei | Zeilen | Hauptfunktionen |
|-------|--------|-----------------|
| `db.cpp` | 3031 | Datenbanken (load/parse) |
| `db.hpp` | 1687 | DB Header |
| `mmo.hpp` | 1219 | MMORPG gemeinsame Typen |
| `core.cpp` | 484 | Core-System |
| `database.cpp` | 392 | Datenbank-Verbindung |
| `socket.cpp` | 1762 | Socket-Kommunikation |
| `sql.cpp` | 1023 | SQL-Queries |
| `strlib.cpp` | 1112 | String-Bibliothek |
| `timer.cpp` | 540 | Timer-System |
| `grfio.cpp` | 854 | GRF-Datei I/O |
| `showmsg.cpp` | 878 | Message-System |
| `malloc.cpp` | 723 | Memory-Verwaltung |
| `utils.cpp` | 402 | Utility-Funktionen |
| `md5calc.cpp` | 237 | MD5-Hashing |
| `des.cpp` | 217 | DES-Verschlüsselung |
| `mapindex.cpp` | 198 | Map-Index |
| `cli.cpp` | 228 | Command-Line Interface |
| `conf.cpp` | 108 | Konfiguration |
| `msg_conf.cpp` | 141 | Message-Konfiguration |
| `random.cpp` | 11 | Random-Zahlen |
| `nullpo.cpp` | 91 | Null-Pointer Safety |
| `utilities.cpp` | 163 | Utilities |
| `winapi.cpp` | 166 | Windows API |

**DB-Tabellen:** Keine

---

## 37. Inter-Server Kommunikation

**Verzeichnis:** `src/char/` (Char) + `src/map/` (Map)

| Datei | Zeilen | Hauptfunktionen |
|-------|--------|-----------------|
| `char/inter.cpp` | 1455 | Inter-Server (Char) |
| `map/intif.cpp` | 3900 | Inter-Server (Map) |

**DB-Tabellen:** Keine

---

## 38. Sonstige DB-Tabellen

**Verzeichnis:** `db/`

| Datei | Zeilen | Beschreibung |
|-------|--------|--------------|
| `abra_db.yml` | 326 | Abra (Karten-Skills) |
| `attendance.yml` | 42 | Attendance (Anwesenheit) |
| `castle_db.yml` | 48 | Castle (Burgen) |
| `const.yml` | 53 | Konstanten |
| `create_arrow_db.yml` | 749 | Pfeil-Erstellung |
| `job_stats.yml` | 119 | Job-Statistiken |
| `laphine_synthesis.yml` | 43 | Laphine Synthese |
| `laphine_upgrade.yml` | 46 | Laphine Upgrade |
| `magicmushroom_db.yml` | 36 | Magic Mushroom |
| `map_drops.yml` | 50 | Map Drops |
| `mob_db.yml` | 91 | Mob-Datenbank |
| `mob_item_ratio.yml` | 37 | Mob Item Drop Ratio |
| `mob_summon.yml` | 42 | Mob Summon |
| `reputation.yml` | 40 | Reputation |
| `reputation_group.yml` | 39 | Reputation Group |
| `spellbook_db.yml` | 38 | Spellbook |
| `statpoint.yml` | 40 | Stat Points |
| `stylist.yml` | 47 | Stylist (Frisör) |

---

## Zusammenfassung

| Kategorie | Dateien | Zeilen (ca.) |
|-----------|---------|--------------|
| Login | 7 | ~4000 |
| Char | 18 | ~15000 |
| Map (Top-Level) | 42 | ~180000 |
| Map (Skills) | 2518 | ~18000 |
| Common | 23 | ~15000 |
| DB | 50 | ~5000 |
| **Gesamt** | **~2658** | **~237000** |

---

**Hinweis:** Diese Inventur ist die Grundlage für die Parity-Matrix. Jede Zeile muss gegen die Yggdrasil-Implementierung geprüft werden.