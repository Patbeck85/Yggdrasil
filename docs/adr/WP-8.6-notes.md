# WP-8.6 — Skill-System & Skill-Factory (100% Skill-DB Coverage Gate)

**Datum:** 2026-11-21
**Work Package:** WP-8.6 — Skill-System & Skill-Factory (100% Skill-DB Coverage Gate)
**Status:** in progress
**Referenz-Commits:** rathena-ref: `dd073ca`, rodecomp-ref: `a159180`

---

## 1. Spec-Analyse (C++ Referenz: vendor/rathena-ref/src/map/skill.hpp, skill.cpp, db/skill_db.yml)

### Kernkonzepte (skill.hpp)

| Konzept | C++ Quelle | Beschreibung |
|---------|-----------|-------------|
| `e_skill` enum | `skill.hpp:723` | Skill-ID Aufzählung (NV_BASIC=1 bis ~2000+, 4th Job etc.) |
| `s_skill_db` | `skill.hpp:265` | Voller Skill-Datenbankeintrag (nameid, name, desc, range[], inf, element[], nk, splash[], max, num[], castcancel, etc.) |
| `SkillDatabase` | `skill.hpp:325` | YAML-Datenbank (skill_db.yml, Version 4) |
| `e_skill_inf` | `skill.hpp:78` | INF_PASSIVE=0x00, INF_ATTACK=0x01, INF_GROUND=0x02, INF_SELF=0x04, INF_SUPPORT=0x10, INF_TRAP=0x20 |
| `e_skill_inf2` | `skill.hpp:89` | 35+ Flags (ISQUEST, ISNPC, ISONG, ISENSEMBLE, ISTRAP, etc.) |
| `e_skill_nk` | `skill.hpp:62` | NK_NODAMAGE=0, NK_SPLASH, NK_IGNOREDEFENSE, NK_CRITICAL, etc. |
| `e_cast_type` | `skill.hpp:513` | CAST_GROUND, CAST_DAMAGE, CAST_NODAMAGE |
| `e_skill_require` | `skill.hpp:136` | SKILL_REQ_HPCOST, SKILL_REQ_SPCOST, SKILL_REQ_ZENYCOST, etc. |
| `e_require_state` | `skill.hpp:697` | ST_NONE, ST_HIDDEN, ST_RIDING, ST_FALCON, ST_CART, ST_SHIELD, etc. |
| `s_skill_condition` | `skill.hpp:216` | hp, sp, zeny, weapon, ammo, state, spiritball, itemid[], status[] |
| `s_skill_require` | `skill.hpp:237` | Per-Level Arrays (MAX_SKILL_LEVEL=13) für alle Kosten |
| `skill_timerskill` | `skill.hpp:367` | timer, src_id, target_id, map, x, y, skill_id, skill_lv, type, flag |
| `s_skill_unit_group` | `skill.hpp:389` | src_id, party_id, guild_id, skill_id, skill_lv, tick, limit, interval, unit_count |
| `skill_unit` | `skill.hpp:379` | block_list, group, limit, val1, val2, range, alive, hidden |
| `TIMERSKILL_INTERVAL` | `skill.hpp:38` | 150ms |
| `MAX_SKILL_LEVEL` | `skill.hpp:43` | 13 |
| `MAX_SKILLTIMERSKILL` | `skill.hpp:366` | 50 |
| `SECURITY_CASTTIME` | `skill.hpp:201` | 100ms |

### skill_db.yml Format

- Header: Type=SKILL_DB, Version=4
- Body: Numeric Skill-ID -> Entry mit Name, Description, MaxLevel, Type, TargetType, DamageFlags, Flags, Range[], Hit, HitCount[], Element[], SplashArea[], ActiveInstance[], Knockback[], GiveAp[], CopyFlags, NoNearNPC, CastCancel, CastDefenseReduction, CastTime[], AfterCastActDelay[], AfterCastWalkDelay[], Duration1[], Duration2[], Cooldown[], FixedCastTime[], CastTimeFlags, CastDelayFlags, Requires[], Unit[], Status

---

## 2. Edge-Cases & Design-Entscheidungen

- **Kein `unsafe`, kein `unwrap()`/`expect()`/`panic!`** (Enterprise-Regel). Alle Arithmetik `saturating_*`, kein Float (`clippy::float_arithmetic` im map crate).
- **Kein Index-Panic**: `vec[i]` durch `vec.get(i)` ersetzen (clippy::indexing_slicing).
- **Keine Cast-Warnungen**: `try_from` / `cast_signed` statt `as` für potenziell truncating/wrapping Casts.
- **Alle `pub` Items dokumentiert** (`#[warn(missing_docs)]`).
- **`SkillId`** wird von `rathena-db::skill_db::SkillId` wiederverwendet (pub struct SkillId(pub u32)).
- **`SkillFactory`** ist das zentrale Registry-Modul: registriert alle Skills, bietet `get(id)`, `entries()`, `len()`, `register()`, sowie `coverage_check()` für den 100%-Coverage-Gate.
- **Abhängigkeit**: `rathena-map::skill_factory` hängt nur von `rathena-common` und `rathena-db` ab (für SkillId + YamlDb im Test). Keine Abhängigkeit zu `rathena-script` oder `rathena-protocol` (azyklischer DAG gewahrt).
- **Coverage-Gate**: Test lädt `skill_db.yml` über `rathena-db::YamlDb` und verifiziert, dass 100% aller Skill-IDs in der Factory registriert sind.

---

## 3. Abhängigkeiten (Topologie)

- `rathena-map::skill_factory` -> `rathena-common` (EntityId, GridCoord, MapId), `rathena-db` (SkillId, YamlDb im Test)
- Wird von `rathena-map` (MapServer) verwendet.

---

## 4. Parity-Kriterien (gegen rathena-ref)

- 100% aller Skill-IDs aus `skill_db.yml` müssen in der `SkillFactory` registriert sein (Coverage-Gate).
- `SkillInf` Flags exakt übernommen (PASSIVE/ATTACK/GROUND/SELF/SUPPORT/TRAP).
- `SkillInf2` Flags exakt übernommen (35+ Flags).
- `SkillNk` exakt übernommen (11 Values).
- `MAX_SKILL_LEVEL = 13` für per-Level Arrays.
- `TIMERSKILL_INTERVAL = 150ms`, `MAX_SKILLTIMERSKILL = 50`, `SECURITY_CASTTIME = 100ms`.
