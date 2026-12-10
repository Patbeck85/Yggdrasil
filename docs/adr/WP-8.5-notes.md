# WP-8.5 — Mob-AI, MVP, Pet, Homunculus, Mercenary, Elemental

**Datum:** 2026-11-21
**Work Package:** WP-8.5 — Mob-AI, MVP, Pet, Homunculus, Mercenary, Elemental
**Status:** in progress
**Referenz-Commits:** rathena-ref: `dd073ca`, rodecomp-ref: `a159180`

---

## 1. Spec-Analyse (C++ Referenz: vendor/rathena-ref/src/map/mob.hpp, mob.cpp, pet.hpp, homunculus.hpp, mercenary.hpp, elemental.hpp)

### Mob-AI & Damage-Log (mob.hpp/mob.cpp)

| Konzept | C++ Quelle | Beschreibung |
|---------|-----------|-------------|
| `MobSkillState` | `mob.hpp:93` | `MSS_ANY, MSS_IDLE, MSS_WALK, MSS_LOOT, MSS_DEAD, MSS_BERSERK, MSS_ANGRY, MSS_RUSH, MSS_FOLLOW, MSS_ANYTARGET` |
| `MobBossType` | `mob.hpp:144` | `BOSSTYPE_NONE, BOSSTYPE_MINIBOSS, BOSSTYPE_MVP` |
| `MonsterClass` | `mob.hpp:185` | `CLASS_NONE, CLASS_NORMAL, CLASS_BOSS, CLASS_GUARDIAN, CLASS_BATTLEFIELD, CLASS_EVENT, CLASS_ALL` |
| `s_dmglog` | `mob.hpp:330` | `id` (char id), `dmg`, `dmg_tanked`, `flag` (MDLF_NORMAL/HOMUN/PET/SELF) |
| `mob_data.dmglog` | `mob.hpp:365` | `std::deque<s_dmglog>` — Damage-Log für MVP-Berechnung |
| `mob_data.target_id` | `mob.hpp:373` | Aktuelles Angriffsziel |
| `mob_data.tomb_nid` | `mob.hpp:398` | MvP Tombstone NPC ID |
| `mob_data.master_id` | `mob.hpp:384` | Master (für Slaves/Summons) |
| `MIN_MOBTHINKTIME` | `mob.cpp:35` | 100ms — Min. Zeit zwischen AI-Executions |
| `MIN_RANDOMWALKTIME` | `mob.cpp:39` | 4000ms — Min. Zeit zwischen Random Walks |
| `MOB_SKILL_INTERVAL` | `mob.cpp:42` | 1000ms — Skill-Check-Intervall |
| `MAX_MOB_DROP` | `mob.hpp:28` | 10 Drops pro Mob |
| `MAX_MVP_DROP` | `mob.hpp:31` | 3 MVP-Drops |
| `mob_log_damage` | `mob.hpp:535` | Damage-Log Eintrag hinzufügen |
| `mob_dead` | `mob.hpp:537` | Mob-Tod verarbeiten (MVP ermitteln, Tombstone) |
| `mvptomb_create` | `mob.hpp:580` | MvP Tombstone erstellen |

**MVP-Berechnung:** Spieler mit höchster `dmg + dmg_tanked` im Damage-Log wird MVP.

**Loot-Ownership (`s_item_drop_list`):** `first_charid`, `second_charid`, `third_charid` — Pickup-Priorität für droppte Items.

### Pet (pet.hpp)

| Konzept | C++ Quelle | Beschreibung |
|---------|-----------|-------------|
| `e_pet_intimate_level` | `pet.hpp:75` | `NONE=0, AWKWARD=1, SHY=100, NEUTRAL=250, CORDIAL=750, LOYAL=910, MAX=1000` |
| `e_pet_hungry` | `pet.hpp:85` | `NONE=0, VERY_HUNGRY=10, HUNGRY=25, NEUTRAL=75, SATISFIED=90, STUFFED=100` |
| `pet_data.master` | `pet.hpp:207` | Map-Session des Masters |
| `MAX_PETLOOT_SIZE` | `pet.hpp:21` | 30 Loot-Slots |
| `pet_data.loot` | `pet.hpp:203` | Pet-Loot |

### Homunculus (homunculus.hpp)

| Konzept | C++ Quelle | Beschreibung |
|---------|-----------|-------------|
| `e_hom_state` | `homunculus.hpp:75` | `HOM_ST_ACTIVE, HOM_ST_REST, HOM_ST_MORPH` |
| `e_homun_grade` | `homunculus.hpp:172` | `HATE_WITH_PASSION=0, HATE, AWKWARD, SHY, NEUTRAL, CORDIAL, LOYAL` |
| `homun_data.master` | `homunculus.hpp:97` | Master-Session |
| `homun_data.exp_next` | `homunculus.hpp:99` | EXP bis zum nächsten Level |

### Mercenary (mercenary.hpp)

| Konzept | C++ Quelle | Beschreibung |
|---------|-----------|-------------|
| `e_MercGuildType` | `mercenary.hpp:15` | `NONE_MERC_GUILD, ARCH_MERC_GUILD, SPEAR_MERC_GUILD, SWORD_MERC_GUILD` |
| `MAX_MER_DISTANCE` | `mercenary.hpp:13` | 15 Zellen — Warp-Distanz zum Master |
| `s_mercenary_data.contract_timer` | `mercenary.hpp:54` | Vertrags-Restzeit |
| `s_mercenary_data.devotion_flag` | `mercenary.hpp:56` | Devotion-Flag |

### Elemental (elemental.hpp)

| Konzept | C++ Quelle | Beschreibung |
|---------|-----------|-------------|
| `MIN_ELETHINKTIME` | `elemental.hpp:14` | 100ms |
| `MIN_ELEDISTANCE / MAX_ELEDISTANCE` | `elemental.hpp:15-16` | 2 / 5 Zellen |
| `EL_MODE_AGGRESSIVE / ASSIST / PASSIVE` | `elemental.hpp:18-20` | Elemental-Modi |
| `e_elemental_skillmode` | `elemental.hpp:23` | `PASSIVE, ASSIST, AGGRESSIVE` |
| `s_elemental_data.master` | `elemental.hpp:87` | Master-Session |
| `s_elemental_data.summon_timer` | `elemental.hpp:88` | Beschwörungs-Timer |

---

## 2. Edge-Cases & Design-Entscheidungen

- **Kein `unsafe`, kein `unwrap()`/`expect()`/`panic!`** (Enterprise-Regel). Alle Arithmetik `saturating_*`, kein Float (`clippy::float_arithmetic` im map crate).
- **Kein Index-Panic**: `vec[i]` durch `vec.get(i)` / `.get_mut(i)` ersetzen (clippy::indexing_slicing).
- **Keine Cast-Warnungen**: `try_from` / `cast_signed` statt `as` für potenziell truncating/wrapping Casts.
- **Alle `pub` Items dokumentiert** (`#[warn(missing_docs)]`).
- **Schaden als `i64`** (rAthena nutzt `int64` für Damage, um Overflow zu vermeiden — B-02).
- **Damage-Log als `VecDeque`** mit festem Max-Size (verhindert unbounded Wachstum).
- **MVP**: `compute_mvp()` iteriert den Damage-Log und summiert `dmg + dmg_tanked` pro char_id.
- **Tombstone**: `create_tombstone()` setzt `tomb_nid` und speichert Killer + Zeit.
- **Loot-Ownership**: `LootOwnership` mit `first`/`second`/`third` Char-ID für Pickup-Priorität.
- **Alle Entitäten (Mob, Pet, Homunculus, Mercenary, Elemental)** haben eine `master_id: Option<EntityId>` und können an einen Master gebunden werden.
- **AI-Timer**: `next_thinktime`, `last_linktime`, `last_canmove` als `u64` (ms).
- **Modul `mob_ai`** in `rathena-map`, hängt nur von `rathena-common` ab (azyklischer DAG).

---

## 3. Abhängigkeiten (Topologie)

- `rathena-map::mob_ai` hängt nur von `rathena-common` (EntityId, GridCoord, MapId) ab. Keine Abhängigkeit zu `rathena-script`, `rathena-db` oder `rathena-protocol`.
- Wird von `rathena-map` (MapServer) verwendet.

---

## 4. Parity-Kriterien (gegen rathena-ref)

- MVP = Spieler mit höchster `dmg + dmg_tanked` im Damage-Log (exakt wie C++ `mob_dead`).
- Damage-Log-Flags: `MDLF_NORMAL=0, MDLF_HOMUN=1, MDLF_PET=2, MDLF_SELF=3`.
- MobBossType: `NONE, MINIBOSS, MVP`.
- MobSkillState: `IDLE, WALK, LOOT, DEAD, BERSERK, ANGRY, RUSH, FOLLOW, ANYTARGET`.
- Pet-Intimacy: `NONE=0, AWKWARD=1, SHY=100, NEUTRAL=250, CORDIAL=750, LOYAL=910, MAX=1000`.
- Pet-Hunger: `NONE=0, VERY_HUNGRY=10, HUNGRY=25, NEUTRAL=75, SATISFIED=90, STUFFED=100`.
- Homunculus-Grade: `HATE_WITH_PASSION=0` … `LOYAL=6`.
- Homunculus-State: `ACTIVE, REST, MORPH`.
- Mercenary-Guild: `NONE, ARCHER, SPEAR, SWORD`; `MAX_MER_DISTANCE=15`.
- Elemental-Mode: `AGGRESSIVE, ASSIST, PASSIVE`; `MIN_ELEDISTANCE=2`, `MAX_ELEDISTANCE=5`.
- Timers: `MIN_MOBTHINKTIME=100`, `MIN_RANDOMWALKTIME=4000`, `MOB_SKILL_INTERVAL=1000`, `MIN_ELETHINKTIME=100`.
