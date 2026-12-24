---
name: rathena-dual-source-gameplay
description: "Dual-source gameplay verification: vendor/rodecomp-ref + vendor/rathena-ref, SlotMap+WorldDirectory, battle_oracle, ItemBonusEngine, SC_*, NPC/mob loaders"
version: "1.0.0"
author: Hermes Agent
license: MIT
trigger: "Gameplay mechanics (mobs, spawns, drops, AI, battle, item bonuses, status effects, NPC scripts) must be verified against vendor/rathena-ref/ AND vendor/rodecomp-ref/"
metadata:
  hermes:
    tags: [rathena, gameplay, dual-source, mobs, spawns, battle, status-effects, npcs, slotmap]
    related_skills: [rodecomp-protocol-parity, mariadb-sqlx-resilience]
platforms:
  - windows
always_on_rules:
  - "Verify against BOTH vendor/rodecomp-ref/ (client) AND vendor/rathena-ref/ (server) — never guess game formulas or DB contents"
  - "Pre-Renewal vs Renewal layer separation must be proven: skill_db.yml 1,228 PRE / 1,636 RE, mob_db.yml 1,004 PRE / 2,676 RE"
  - "Battle differential oracle uses battle_oracle_vectors.json with tolerance 0 — no approximate matching"
  - "SC_* status effects (SC_FREEZE, SC_STUN, SC_POISON, SC_LEXAETERNA, SC_KYRIE) must block/tick/double/absorb exactly as in status.cpp/pc.cpp"
  - "ItemBonusEngine (equip/item bonuses) must provably increase damage/MaxHP in live tests"
  - "MobSpawnLoader spawns real mobs from vendor/rathena-ref/npc/mobs/; kills produce real mob_db.yml drops into inventory + picklog"
---
# Rathena Dual-Source Gameplay

**Trigger:** Gameplay mechanics (mobs, spawns, drops, AI, battle, item bonuses, status effects, NPC scripts) must be verified against `vendor/rathena-ref/` (server logic) AND `vendor/rodecomp-ref/` (client). Use when modifying combat, status effects, item bonuses, mob AI, spawns, drops, or NPC scripts.

## Core Principle

Yggdrasil is rathena-compatible. Every gameplay feature must trace back to both reference sources:
- `vendor/rathena-ref/` — server YAML DBs, C++ logic, SQL schema, NPC corpus
- `vendor/rodecomp-ref/` — client packet structure, opcode expectations

## The 6 Verification Domains

### 1. Databases & Boot

Verify all DBs load from `vendor/rathena-ref/db/`:
- **SkillDb:** 1,636 entries (RE layer active)
- **MobDb:** 2,676 entries (RE layer active)
- **ItemDb:** >1,000 entries
- **CombosDb, Refine, EnchantGrade, RandomOpt, Laphine*, MobSkillDb** — all load
- **Pre-Renewal vs Renewal layer separation** — proven via separate YAML files

### 2. Mobs, Spawns, Drops & AI

- **MobSpawnLoader** spawns real mobs from `vendor/rathena-ref/npc/mobs/`
- **Combat kill → real mob_db.yml drops** → pickup → inventory + picklog
- **Mob AI ticks** from `mob_skill_db.yml` (100ms tick verified)
- **MobSkillDb** loads and executes

### 3. Battle, Item Bonuses & SC_* (battle.cpp, status.cpp, pc.cpp)

Use **battle_oracle_vectors.json** differential test with tolerance 0:

| SC Effect | Must Block/Tick/Double/Absorb |
|-----------|-------------------------------|
| SC_FREEZE | Blocks Move + Attack |
| SC_STUN | Blocks Move + Attack |
| SC_POISON | Ticks HP periodically |
| SC_LEXAETERNA | Doubles Hit rate |
| SC_KYRIE | Absorbs damage |

**ItemBonusEngine** (equip/item bonuses) must provably increase damage/MaxHP in live tests — no approximate matching.

### 4. NPCs & Scripts (1138/1138)

- **Corpus test:** 0 parse errors, 0 unknown commands across all 1,138 NPC files
- **Live dialog:** mes/next/menu/close2/sleep2 work end-to-end
- **instance_create/enter/destroy**, clone/summon, donpcevent/initnpctimer
- **$mapreg, query_sql** — real database operations verified

### 5. Gameplay, Economy, Social & Logs

All verified via real TCP + MariaDB, no mocks:

| Domain | Verified via |
|--------|-------------|
| @atcommands (@item, @monster, @warp, @go, @jobchange, @allstats, @ban) | atcommandlog |
| Stat/Skill-Up | char + skill tables |
| Equip/Use/Drop/Death-Respawn/Whisper | inventory + logs |
| Cart (cart_inventory) | cart table |
| Kafra/Guild-Storage | storage tables |
| NPC-Shop | shop inventory |
| Atomic Trade (incl. abort) | transaction rollback verified |
| Vending / BuyingStore | vendings / buyingstores tables |
| RODEX (mail + attachments) | mail + mail_attachments tables |
| Stylist (0x0BF7) | packet_registrations_parity |
| Party (Even-Share EXP) | party EXP split verified |
| Guild + WoE (guild_castle) | guild_castle table |
| BG (Battleground) | bg tables |
| Quest/Achievement Kill-Counter | quest/achievement tables |
| picklog/zenylog/charlog/mvplog | log tables verified |

## Pitfalls

- **Never adapt tests to match bugs (SOUL.md):** If a test fails, fix the production code — never weaken the test.
- **Pre-Renewal vs Renewal mixing:** Keep layers strictly separated. Using RE mob data with PRE skill logic causes silent mismatches.
- **SC_* timing:** Poison ticks, Freeze duration, Kyrie absorption must match rathena C++ semantics exactly — differential test with tolerance 0.
- **Drop rollback:** If a mob kill doesn't produce a drop in inventory + picklog, the drop table or spawn logic is broken.

## References

- `vendor/rathena-ref/db/` — skill_db.yml, mob_db.yml, item_db.yml, etc.
- `vendor/rathena-ref/npc/mobs/` — mob spawn definitions
- `vendor/rathena-ref/doc/script_commands.txt` — NPC script command reference
- `crates/rathena-map/tests/verify_full_rathena_parity.rs` — VERIFY-1 (27 tests)
- `docs/adr/WP-0.2-rodecomp-protocol-audit.md` — protocol audit basis