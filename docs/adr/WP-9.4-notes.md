# WP-9.4 — Quest, Achievement, Reputation, Attendance, RODEX & @atcommands

**Datum:** 2026-11-21
**Work Package:** WP-9.4 — Quest, Achievement, Reputation, Attendance, RODEX & @atcommands
**Status:** in progress
**Referenz-Commits:** rathena-ref: `dd073ca`, rodecomp-ref: `a159180`

---

## 1. Spec-Analyse (C++ Referenz: vendor/rathena-ref/src/map/*, db/*)

### Bestehende DB-Typen (rathena-db::static_db::*)
Bereits vorhanden: `ItemId`, `SkillId`, etc.

### Neue DB-Typen & Logik (basierend auf vendor/rathena-ref/src/map/*)

#### Quest (quest.hpp / quest.cpp + quest_db.yml)
| Feld | Typ | Beschreibung |
|------|-----|-------------|
| `s_quest_db.id` | i32 | Quest ID |
| `s_quest_db.time` | time_t | Time limit before quest expires |
| `s_quest_db.time_at` | bool | Time-based expiry |
| `s_quest_db.time_week` | i32 | Weekly time setting |
| `s_quest_objective.index` | u16 | Unique target index |
| `s_quest_objective.mob_id` | u16 | Monster ID to kill |
| `s_quest_objective.count` | u16 | Amount of monsters to kill |
| `s_quest_objective.min_level, max_level` | u16 | Monster level range |
| `s_quest_objective.race` | e_race | Monster race |
| `s_quest_objective.size` | e_size | Monster size |
| `s_quest_objective.element` | e_element | Monster element |
| `s_quest_objective.mapid` | i16 | Map where kills are counted |
| `s_quest_dropitem.nameid` | t_itemid | Item to drop |
| `s_quest_dropitem.count` | u16 | Amount of items |
| `s_quest_dropitem.rate` | u16 | Drop rate (10000 = 100%) |
| `s_quest_dropitem.mob_id` | u16 | Monster to kill (0 = all) |

**Quest-Check-Typen (e_quest_check_type):** HAVEQUEST, PLAYTIME, HUNTING

**Quest-Status (e_quest_state):** IN_PROGRESS, COMPLETED, FAILED, etc.

#### Achievement (achievement.hpp / achievement.cpp + achievement_db.yml, achievement_level_db.yml)
| Feld | Typ | Beschreibung |
|------|-----|-------------|
| `s_achievement_db.achievement_id` | u32 | Achievement ID |
| `s_achievement_db.name` | String | Achievement name |
| `s_achievement_db.group` | e_achievement_group | Achievement group (AG_NONE..AG_MAX) |
| `s_achievement_db.targets` | Map<u16, achievement_target> | Targets (mob, count) |
| `s_achievement_db.dependent_ids` | Vec<u32> | Dependent achievement IDs |
| `s_achievement_db.score` | i32 | Achievement points |
| `s_achievement_db.rewards` | ach_reward | Reward (item, amount, title_id) |

**Achievement-Gruppen (e_achievement_group):** AG_NONE, AG_ADD_FRIEND, AG_ADVENTURE, AG_BABY, AG_BATTLE, AG_CHATTING, AG_CHATTING_COUNT, AG_CHATTING_CREATE, AG_CHATTING_DYING, AG_EAT, AG_GET_ITEM, AG_GET_ZENY, AG_GOAL_ACHIEVE, AG_GOAL_LEVEL, AG_GOAL_STATUS, AG_JOB_CHANGE, AG_MARRY, AG_PARTY, AG_ENCHANT_FAIL, AG_ENCHANT_SUCCESS, AG_SPEND_ZENY, AG_TAMING, AG_MAX

**Achievement-Info (e_achievement_info):** ACHIEVEINFO_COUNT1..10, ACHIEVEINFO_COMPLETE, ACHIEVEINFO_COMPLETEDATE, ACHIEVEINFO_GOTREWARD, ACHIEVEINFO_LEVEL, ACHIEVEINFO_SCORE

**Achievement-Level:** Level, Points (required total scoring points)

#### Attendance (attendance.yml)
| Feld | Typ | Beschreibung |
|------|-----|-------------|
| `Start` | date | Start date |
| `End` | date | End date |
| `Rewards[].Day` | u32 | Reward day |
| `Rewards[].ItemId` | u32 | Item ID for the day |

#### Reputation (reputation.yml, reputation_group.yml)
| Feld | Typ | Beschreibung |
|------|-----|-------------|
| `reputation.Id` | i32 | Client-side index |
| `reputation.Name` | String | Name of reputation type |
| `reputation.Variable` | String | Variable name (RepPoints<id>) |
| `reputation.Minimum` | i64 | Minimum points |
| `reputation.Maximum` | i64 | Maximum points |

**Reputation-Group:** Id, ScriptName, Name, ReputeList

#### RODEX (rod-ex / rod_ex)
Nicht in den C++-Referenzen für dieses Packetver vorhanden. Platzhalter-Struktur für zukünftige Erweiterung.

#### @atcommands (atcommand.hpp / atcommand.cpp)
| Feld | Typ | Beschreibung |
|------|-----|-------------|
| `AtCommandType` | u8 | COMMAND_ATCOMMAND=1, COMMAND_CHARCOMMAND=2 |
| `atcmd_binding_data.command` | char[50] | Command name |
| `atcmd_binding_data.npc_event` | char[EVENT_NAME_LENGTH] | NPC event |
| `atcmd_binding_data.level` | i32 | Required level |
| `atcmd_binding_data.level2` | i32 | Required level 2 |

---

## 2. Edge-Cases & Design-Entscheidungen

- **Kein `unsafe`, kein `unwrap()`/`expect()`/`panic!`** (Enterprise-Regel). Alle Arithmetik `saturating_*`, kein Float (`clippy::float_arithmetic`).
- **Kein Index-Panic**: `vec[i]` durch `vec.get(i).copied()` ersetzen (clippy::indexing_slicing).
- **Keine Cast-Warnungen**: `try_from` / `cast_signed` statt `as` für potenziell truncating/wrapping Casts.
- **Alle `pub` Items dokumentiert** (`#[warn(missing_docs)]`).
- **Quest-Ergebnis**: `QuestResult { success: bool, response: QuestResponse, quest_id: u32 }`.
- **Achievement-Ergebnis**: `AchievementResult { success: bool, response: AchievementResponse, achievement_id: u32 }`.
- **Attendance-Ergebnis**: `AttendanceResult { success: bool, day: u32, item_id: Option<ItemId> }`.
- **Reputation-Ergebnis**: `ReputationResult { success: bool, reputation_id: i32, points: i64 }`.
- **RODEX-Ergebnis**: `RodexResult { success: bool, response: RodexResponse }` (Placeholder).
- **@atcommand-Ergebnis**: `AtCommandResult { success: bool, response: AtCommandResponse }`.
- **Alle DB-Typen hängen nur von `rathena-common` und `rathena-db` ab** (azyklischer DAG gewahrt).
- **`rathena-map::quest_system`** hängt von `rathena-common` und `rathena-db` ab (für ItemId im Test).

---

## 3. Abhängigkeiten (Topologie)

- `rathena-map::quest_system` -> `rathena-common` (EntityId), `rathena-db` (ItemId, StaticDb für Tests)
- Wird von `rathena-map` (MapServer) verwendet.

---

## 4. Parity-Kriterien (gegen rathena-ref)

- Quest: Quest-ID, TimeLimit, Objectives (Mob, Count, Race, Size, Element, MinLevel, MaxLevel, Location), DropItem (Item, Count, Rate, Mob).
- Achievement: Achievement-ID, Group (AG_*), Name, Targets (Mob, Count), Dependents, Rewards (Item, Amount, TitleId, Script), Score.
- Achievement Level: Level, Points (required total scoring points).
- Attendance: Start date, End date, Rewards per day (Day, ItemId).
- Reputation: Id, Name, Variable, Minimum, Maximum.
- Reputation Group: Id, ScriptName, Name, ReputeList.
- @atcommand: Command name, NPC event, Level, Level2, Type (ATCOMMAND/CHARCOMMAND).
- RODEX: Platzhalter für zukünftige Erweiterung.
