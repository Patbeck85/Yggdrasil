# DEPTH-1 Implementation Plan — Ground Collisions, CC Resistances, 500+ Battle Oracle

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Implement DEPTH-1 of the depth_roadmap: real ground-unit interactions (Land Protector, Pneuma, Safety Wall, Storm Gust 3-hit-freeze, Bowling Bash knockback) with authentic RODecomp S2C packets, real status-change resistances (`status_get_sc_def` per VIT/LUK/INT/MDEF, level difference, boss immunity), and a >= 500-vector C++ differential oracle with TCP packet checks — all under SOUL.md v2.0 governance (0 unsafe/unwrap/expect/panic/#[allow]/#[expect]/#[ignore], lengths.rs unantastbar).

**Architecture:** New module `crates/rathena-map/src/ground_units.rs` tracks active skill units on a map (SlotMap-backed, position-keyed) and intercepts unit/skill interactions. `status_change_engine.rs` gains `status_get_sc_def()` resistance calculation. Differential test expanded in `crates/rathena-map/tests/final3_battle_differential_test.rs` + new fixture `tests/fixtures/battle_oracle_vectors.json` + completed `tests/differential/battle_oracle.cpp`.

**Tech Stack:** Rust 2021, tokio, slotmap, bytes, serde, sqlx, rathena-common/rathena-protocol/rathena-map crates.

**Spec:** User message (DEPTH-1 requirements) + vendor/rathena-ref (battle.cpp, skill.cpp, status.cpp) + vendor/rodecomp-ref (PacketId.h, PacketRegistrations.inc, GameModePackets.cpp).

## Global Constraints

- 0 `unsafe`, `unwrap()`, `expect()`, `panic!()`, `#[allow(`, `#[expect(`, `#[ignore]` in production code (`crates/*/src/`)
- `crates/rathena-protocol/src/lengths.rs` is UNTOUCHABLE (generated, do not hand-patch)
- i128 intermediates + checked_* arithmetic for all 4th-job buff multiplications
- SlotMap for entity/unit storage (no raw pointers, no UAF)
- Packet body lengths MUST match `lengths.rs` registry exactly (zero tolerance)
- Fixed S2C packets: `[2B ID][Body]`; Variable S2C: `[2B ID][2B TotalLen][Body]`
- All pub items documented (`#![warn(missing_docs)]`)
- Conventional Commits; `bis grün und committen` (build warning-free, all tests pass, commit before stopping)

## Review Focus

| Input class / failure mode | Expected behavior | Owning task |
|---|---|---|
| Land Protector cell + enemy ground skill (Storm Gust/Quagmire/Sanctuary) | Ground skill deleted, ZC_SKILL_DISAPPEAR sent, no damage applied | T3 |
| Pneuma cell + ranged attack | Ranged attack blocked (damage 0, miss) | T3 |
| Safety Wall cell + melee attack | Melee blocked, durability (hits) decremented, wall removed at 0 | T3 |
| Storm Gust 3rd hit on same target | Target frozen (SC_FREEZE), ZC_MSG_STATE_CHANGE3 sent | T3 |
| Bowling Bash knockback into wall/unit | Target displaced, ZC_NOTIFY_MOVE sent, collision damage | T3 |
| CC resistance vs VIT/LUK/INT/MDEF, level diff, boss | Chance & duration reduced per status_get_sc_def formula | T4 |
| 4th-job buff multiplication (i128) | No overflow, checked_* propagates None gracefully | T2/T4 |
| S2C packet body length != registry | encode_s2c returns CodecError::InvalidLength, connection closed | T5 |
| TCP decode of ZC_SKILL_ENTRY/ZC_SKILL_DISAPPEAR/ZC_NOTIFY_MOVE/ZC_MSG_STATE_CHANGE3 | PacketDecoder::decode_next_s2c() returns correct ID + body | T5 |

## Tasks

### Task 1: TRACKER.yaml — depth_roadmap eintragen + current_active_wp = DEPTH-1

**Files:**
- Modify: `docs/ai-roadmap/TRACKER.yaml`

**Interfaces:** None (config only).

- [ ] **Step 1:** Add `depth_roadmap` section to TRACKER.yaml with items DEPTH-1, DEPTH-2, DEPTH-3 (all `status: "todo"`, `blocked_reason: null`), set `current_active_wp: "DEPTH-1"` under depth_roadmap.
- [ ] **Step 2:** Verify YAML parses (no syntax errors).
- [ ] **Step 3:** Commit TRACKER.yaml change separately or with DEPTH-1 commit (per user: final commit includes TRACKER update).

### Task 2: Ground-Unit-Modul erstellen (ground_units.rs)

**Files:**
- Create: `crates/rathena-map/src/ground_units.rs`
- Modify: `crates/rathena-map/src/lib.rs` (add `pub mod ground_units;`)
- Modify: `crates/rathena-map/src/server.rs` (wire ground unit checks into combat/skill handling)

**Interfaces:**
- Consumes: `MapState`, `EntityId`, `GridCoord`, `SkillId`, `SkillLv` from earlier tasks (WP-8.x already implemented)
- Produces: `GroundUnitController`, `GroundUnitEntry`, `GroundUnitEffect` enum, `check_ground_interaction()` -> `GroundInteractionResult`

- [ ] **Step 1:** Define `GroundUnitEntry { entity_id, skill_id, skill_lv, x, y, created_tick, duration_ms, hits_remaining, affected_entities: SlotMap<...> }` and `GroundUnitController { units: SlotMap<EntityKey, GroundUnitEntry>, by_position: HashMap<(u16,u16), Vec<EntityKey>> }`.
- [ ] **Step 2:** Implement `GroundUnitController::add_unit()`, `remove_unit()`, `get_units_at(x, y)`, `tick_expired(now_ms)`.
- [ ] **Step 3:** Implement `check_land_protector(skill_id, x, y)` -> bool (SA_LANDPROTECTOR active at cell?)
- [ ] **Step 4:** Implement `check_pneuma(x, y)` -> bool (AL_PNEUMA active at cell?) — blocks ranged.
- [ ] **Step 5:** Implement `check_safety_wall(target_entity, x, y)` -> `SafetyWallResult { blocked: bool, hits_consumed: u32, wall_removed: bool }` — blocks melee, decrements durability (val2 = skill_lv + 1 per C++).
- [ ] **Step 6:** Implement `check_storm_gust_hit(target_entity, sg_counter)` -> `bool is_frozen` (3rd hit = freeze, Pre-RE only per C++).
- [ ] **Step 7:** Implement `bowling_bash_knockback(src, target, dir, cells)` -> `KnockbackResult { new_pos, collided: bool, collision_damage: u32 }` — clif_fixpos equivalent.
- [ ] **Step 8:** Write unit tests for all ground interaction functions (no #[ignore]).
- [ ] **Step 9:** `cargo fmt --all` + `cargo clippy -p rathena-map --all-features -- -D warnings` + `cargo test -p rathena-map`.

### Task 3: RODecomp S2C-Pakete für Ground-Units (ZC_SKILL_ENTRY/DISAPPEAR/FIXPOS/MSG_STATE_CHANGE3)

**Files:**
- Modify: `crates/rathena-protocol/src/lengths.rs` — NOT ALLOWED (unantastbar). Instead: verify existing entries are correct (0x11f=Fixed(16), 0x120=Fixed(6), 0x0086=Fixed(16), 0x0983=Fixed(29)).
- Create: `crates/rathena-map/src/ground_packets.rs` (packet body builders)
- Modify: `crates/rathena-map/src/server.rs` (wire packet sending into ground interaction results)

**Interfaces:**
- Consumes: `PacketEncoder` from `rathena_protocol::codec`
- Produces: `build_skill_entry_body(aid, creator_id, skill_id, x, y, job, visible, level, range) -> Vec<u8>` (14 bytes), `build_skill_disappear_body(aid) -> Vec<u8>` (4 bytes), `build_notify_move_body(gid, move_data, start_time) -> Vec<u8>` (14 bytes), `build_msg_state_change3_body(type, target_id, state, duration, remaining, v1, v2, v3) -> Vec<u8>` (27 bytes)

- [ ] **Step 1:** Verify lengths.rs entries: ZC_SKILL_ENTRY 0x11f=Fixed(16), ZC_SKILL_DISAPPEAR 0x120=Fixed(6), ZC_NOTIFY_MOVE 0x0086=Fixed(16), ZC_MSG_STATE_CHANGE3 0x0983=Fixed(29). (Read-only verification, no changes to lengths.rs.)
- [ ] **Step 2:** Create `ground_packets.rs` with body builder functions matching the RODecomp struct layouts exactly:
  - ZC_SKILL_ENTRY: aid(4) + creatorId(4) + skillId(4) + x(2) + y(2) + job(4) + visible(1) + level(1) + range(1) = 23... wait, body = 16 - 2 = 14 bytes. Need to match registry. Re-read: Fixed(16) total = 2B ID + 14B body. But PACKET_ZC_SKILL_ENTRY5 is 28 bytes with length field. The base ZC_SKILL_ENTRY (0x11f) is Fixed(16). Body must be exactly 14 bytes.
  - ZC_SKILL_DISAPPEAR: id(2) + aid(4) = 6B total, body = 4B.
  - ZC_NOTIFY_MOVE: gid(4) + moveData[6] + moveStartTime(4) = 14B body.
  - ZC_MSG_STATE_CHANGE3: type(2) + targetId(4) + state(1) + duration(4) + remainingTime(4) + value1(4) + value2(4) + value3(4) = 27B body.
- [ ] **Step 3:** Wire packet sending into `GroundUnitController` results: on unit added -> ZC_SKILL_ENTRY to viewers; on unit removed -> ZC_SKILL_DISAPPEAR; on knockback -> ZC_NOTIFY_MOVE; on freeze/stun -> ZC_MSG_STATE_CHANGE3.
- [ ] **Step 4:** Write tests asserting body lengths == registry lengths (zero tolerance).
- [ ] **Step 5:** `cargo fmt --all` + `cargo clippy -p rathena-map -p rathena-protocol --all-features -- -D warnings` + `cargo test -p rathena-map -p rathena-protocol`.

### Task 4: Status-Resistenzen (status_get_sc_def)

**Files:**
- Modify: `crates/rathena-map/src/status_change_engine.rs`
- Create: `crates/rathena-map/tests/status_resistance_test.rs` (or add to existing)

**Interfaces:**
- Consumes: `ScType`, attacker/target `status_data` (VIT, LUK, INT, MDEF, level, boss flag), `skill_id`, `rate`, `tick`, `flag`
- Produces: `StatusDefResult { adjusted_rate: u32, adjusted_tick: u32, immune: bool }`

- [ ] **Step 1:** Implement `status_get_sc_def(src_status, bl_status, sc_type, rate, tick, flag, is_boss)` porting C++ `status_get_sc_def` (status.cpp line 9620):
  - Pre-RE: POISON/DPOISON/STUN/SILENCE/BLEEDING: sc_def = vit*100; SLEEP: int*100; STONEWAIT/FREEZE: mdef*100; CURSE: luk*100 (immune if luk==0)
  - Renewal: sc_def = stat*100 - levelAdv where levelAdv = (pow(max(0, lv_src - lv_bl), 2) / 5) * 100
  - sc_def2 fixed reductions (tick_def2) per SC type
  - Boss immunity: boss targets ignore certain resistances per C++
  - All arithmetic: i128 intermediates, checked_*, no overflow
- [ ] **Step 2:** Implement resistance application: final_chance = rate * (10000 - sc_def) / 10000; final_tick = tick * (10000 + tick_def2) / 10000 (clamp >= 0).
- [ ] **Step 3:** Wire into SC application path: before applying a CC, call status_get_sc_def; if immune -> skip; else apply adjusted rate/tick.
- [ ] **Step 4:** Write unit tests covering Pre-RE & Renewal, VIT/LUK/INT/MDEF resistance, level difference, boss immunity, edge cases (luk=0 for curse). No #[ignore].
- [ ] **Step 5:** `cargo fmt --all` + `cargo clippy -p rathena-map --all-features -- -D warnings` + `cargo test -p rathena-map`.

### Task 5: 500+ C++ Differential-Orakel & Test

**Files:**
- Modify: `crates/rathena-map/tests/differential/battle_oracle.cpp` (complete the stub main() to actually compute formulas)
- Create: `tests/fixtures/battle_oracle_vectors.json` (>= 500 golden vectors)
- Modify: `crates/rathena-map/tests/final3_battle_differential_test.rs` (add CC resistance + ground unit + TCP packet categories)
- Create: `crates/rathena-map/tests/ground_packet_tcp_test.rs` (TCP-Check via PacketDecoder::decode_next_s2c())

**Interfaces:**
- Consumes: battle_oracle_vectors.json, PacketDecoder, S2CPacketLengthRegistry
- Produces: test assertions assert_eq!(rust_result, cpp_oracle_result, tolerance=0)

- [ ] **Step 1:** Complete `battle_oracle.cpp` main() to read JSON input lines and output computed damage/aspd/cast/delay/misc results matching Rust `calc_physical_damage_detailed_api` etc.
- [ ] **Step 2:** Create `tests/fixtures/battle_oracle_vectors.json` with >= 500 golden vectors covering: Pre-RE & RE physical (normal, high_def, crit, skill_ratio, gvg), magical (normal, high_mdef, skill_ratio, gvg), ASPD (pre_re, high_agi, shield, dual_wield, renewal, high_stats), cast (pre_re, instant, nodex, renewal, reduced), skill_delay (dex, agi, pct), misc (pre_re, renewal, landmine), CC resistances (poison, stun, silence, sleep, freeze, stone, curse, bleeding, pre_re & renewal, boss), ground units (land protector, pneumua, safety wall, storm gust 3-hit, bowling bash).
- [ ] **Step 3:** Extend `final3_battle_differential_test.rs` match arms for new categories: `cc_resist_pre_re`, `cc_resist_renewal`, `ground_unit_*`, and assert tolerance 0.
- [ ] **Step 4:** Create `ground_packet_tcp_test.rs` using `PacketDecoder::decode_next_s2c()` to verify ZC_SKILL_ENTRY (0x11f), ZC_SKILL_DISAPPEAR (0x120), ZC_NOTIFY_MOVE (0x86), ZC_MSG_STATE_CHANGE3 (0x983) wire format against lengths.rs registry.
- [ ] **Step 5:** `cargo fmt --all` + `cargo clippy --workspace --all-targets --all-features -- -D warnings` + `cargo test --workspace --all-features`.

### Task 6: Gates, dist/ & Commit

**Files:**
- Modify: `docs/ai-roadmap/TRACKER.yaml` (DEPTH-1: done, current_active_wp: DEPTH-2)
- Create: `dist/Yggdrasil/server/*.exe` (9 binaries)

**Interfaces:** None.

- [ ] **Step 1:** `cargo build --release --workspace` -> 9 .exe in `dist/Yggdrasil/server/`.
- [ ] **Step 2:** `powershell -ExecutionPolicy Bypass -File C:/Hermes/Yggdrasil/scripts/check_gates.ps1` -> ALL GATES PASSED, Exit 0.
- [ ] **Step 3:** TRACKER.yaml: DEPTH-1 status "done" + commit_sha, current_active_wp: "DEPTH-2".
- [ ] **Step 4:** Commit: `feat(depth-1): add ground collisions, CC resistances, 500+ battle oracle and RODecomp ground packets`.
- [ ] **Step 5:** Verify `git status --short` is clean after commit.

## Execution Handoff

Plan complete and saved. The user has already explicitly supplied the execution method (do DEPTH-1 now, all gates, commit). Recommend **Native** execution — I implement every task myself in this session, then one final gate run + commit. Tasks are highly interdependent (shared types between ground_units.rs, ground_packets.rs, status_change_engine.rs, and the differential test), so native execution avoids context-switch overhead.

Does the plan capture what you want?