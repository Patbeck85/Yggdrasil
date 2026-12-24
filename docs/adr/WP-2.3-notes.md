# ADR-WP-2.3: Static Game Databases (Item, Mob, Skill, Quest, etc.)

## Status
Accepted

## Context
Work Package 2.3 implements typed wrappers for all static rAthena game databases using the generic `YamlDb<T>` loader from WP-2.2. rAthena stores game data (items, mobs, skills, jobs, pets, quests, etc.) in YAML files organized in three precedence layers (pre-re, re, import).

## Decision
Created `static_db` module in `rathena-db` crate with the following databases:

### Core Game Databases
- **ItemDb** — `item_db.yml` (items, equipment, consumables)
- **MobDb** — `mob_db.yml` (monsters, NPCs)
- **SkillDb** — `skill_db.yml` (player/mob skills)
- **JobDb** — `job_db.yml` (job classes)
- **StatusDb** — `status_db.yml` (status effects)

### Companion Databases
- **PetDb** — `pet_db.yml` (pets)
- **HomunculusDb** — `homunculus_db.yml` (homunculi)
- **MercenaryDb** — `mercenary_db.yml` (mercenaries)
- **ElementalDb** — `elemental_db.yml` (elementals)

### Instance & World Databases
- **InstanceDb** — `instance_db.yml` (instances/dungeons)
- **CastleDb** — `castle_db.yml` (WoE castles)
- **ZoneDb** — `zone_db.yml` (zones/maps)

### Item Extension Databases
- **CombosDb** — `combos_db.yml` (skill combos)
- **RandomOptDb** — `randomopt_db.yml` (random options)
- **EnchantGradeDb** — `enchantgrade_db.yml` (enchant grades)
- **ReformDb** — `reform_db.yml` (item reforms)
- **StylistDb** — `stylist_db.yml` (stylist items)
- **BarterDb** — `barter_db.yml` (barter/npc shops)

### Quest & Achievement Databases
- **QuestDb** — `quest_db.yml` (quests)
- **AchievementDb** — `achievement_db.yml` (achievements)

### Rune Database
- **RuneTabletDb** — `rune_tablet_db.yml` (rune tablets)

### Architecture
- **`StaticDb<T, D>`** — Generic wrapper around `YamlDb<T>` providing typed access
- **`StaticDatabase` trait** — Common interface for all databases
- **`FromYamlValue` trait** — Converts raw YAML values to typed data
- All databases use `YamlDbConfig` for configurable layer precedence
- Zero `unsafe_code`, all errors via `DbError`, full documentation

## Consequences
- Type-safe access to all static game data
- Consistent loading pipeline with layer precedence (pre-re → re → import)
- Copy/Clear support inherited from `YamlDb<T>`
- Ready for use by game server components (map, char, login)
- 134 total workspace tests pass
- Clippy clean, cargo deny clean, SQLx offline check passes