//! FINAL-3 Differential Test: 1:1 Pre-RE/Renewal battle formulas vs C++ oracle.
//!
//! This test validates the Rust battle formula implementation against golden
//! vectors computed from the rAthena C++ reference (battle.cpp, status.cpp,
//! skill.cpp). The C++ oracle (tests/differential/battle_oracle.cpp) can be
//! compiled with MSVC cl.exe to regenerate these vectors.
//!
//! Tolerance = 0 for all comparisons (exact match required).
//! No #[ignore] — all vectors must pass.

use rathena_game::combat::*;
use rathena_map::ground_units::{GroundUnitController, GroundUnitEffect};
use rathena_map::sc_data::ScType;
use rathena_map::status_change_engine::{status_get_sc_def, StatusDefInputs};
use serde::Deserialize;
use std::fs::File;
use std::io::BufReader;

// ---------------------------------------------------------------------------
// JSON deserialization structures for golden vectors
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct VectorFile {
    vectors: Vec<GoldenVector>,
}

#[derive(Debug, Deserialize)]
struct GoldenVector {
    category: String,
    renewal: bool,
    input: serde_json::Value,
    #[allow(dead_code)]
    expected_damage: Option<u32>,
    #[allow(dead_code)]
    expected_aspd: Option<u32>,
    #[allow(dead_code)]
    expected_cast: Option<u32>,
    #[allow(dead_code)]
    expected_delay: Option<u32>,
    #[allow(dead_code)]
    expected_misc: Option<u32>,
    #[allow(dead_code)]
    expected_cc_rate: Option<u32>,
    #[allow(dead_code)]
    expected_cc_tick: Option<u32>,
    #[allow(dead_code)]
    expected_cc_immune: Option<bool>,
    #[allow(dead_code)]
    expected_type: String,
}

// ---------------------------------------------------------------------------
// Helper: read golden vectors from fixture
// ---------------------------------------------------------------------------

fn load_golden_vectors() -> VectorFile {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/battle_oracle_vectors.json");
    let file = File::open(path).expect("Golden vectors fixture not found");
    let reader = BufReader::new(file);
    serde_json::from_reader(reader).expect("Failed to parse golden vectors")
}

// ---------------------------------------------------------------------------
// Test: every golden vector matches Rust implementation exactly
// ---------------------------------------------------------------------------

#[test]
fn final3_differential_golden_vectors() {
    let file = load_golden_vectors();
    let formula = BattleFormula::default();
    let formula_pre = BattleFormula::new(BattleConfig {
        renewal: false,
        ..Default::default()
    });

    for vec in &file.vectors {
        let category = &vec.category;
        let renewal = vec.renewal;
        let input = &vec.input;

        match category.as_str() {
            // --- Physical damage vectors ---
            "pre_re_physical_normal"
            | "pre_re_physical_high_def"
            | "pre_re_physical_crit"
            | "pre_re_physical_skill_ratio"
            | "pre_re_physical_gvg"
            | "renewal_physical_normal"
            | "renewal_physical_high_def"
            | "renewal_physical_crit"
            | "renewal_physical_skill_ratio"
            | "renewal_physical_gvg"
            | "renewal_physical_size_mod" => {
                let params = PhysicalDamageParams {
                    atk: input["atk"].as_u64().unwrap() as u32,
                    atk2: input["atk2"].as_u64().unwrap() as u32,
                    dex: input["dex"].as_u64().unwrap() as u32,
                    agi: input["agi"].as_u64().unwrap() as u32,
                    str: input["str"].as_u64().unwrap() as u32,
                    luk: input["luk"].as_u64().unwrap() as u32,
                    base_level: input["base_level"].as_u64().unwrap() as u32,
                    target_def: input["target_def"].as_u64().unwrap() as u32,
                    target_def2: input["target_def2"].as_u64().unwrap() as u32,
                    target_size: input["target_size"].as_u64().unwrap() as u8,
                    weapon_size_mod_pct: input["weapon_size_mod_pct"].as_i64().unwrap() as i32,
                    is_critical: input["is_critical"].as_bool().unwrap(),
                    renewal,
                    skill_ratio_pct: input["skill_ratio_pct"].as_i64().unwrap() as i32,
                    add_damage: input["add_damage"].as_i64().unwrap() as i32,
                    left_handed: input["left_handed"].as_bool().unwrap(),
                    gvg_bg: input["gvg_bg"].as_bool().unwrap(),
                    weapon_type: input["weapon_type"].as_u64().unwrap() as u8,
                    atk_ele: Element::Neutral,
                    def_ele: Element::Neutral,
                    target_race: Race::None,
                    card_race_bonus: 1000,
                    card_size_bonus: 1000,
                    card_ele_bonus: 1000,
                    left_hand_atk: 0,
                    right_hand_atk: 0,
                    refine_level: 0,
                    rng_seed: 0,
                };
                let result = formula
                    .calc_physical_damage_detailed_api(params)
                    .expect("physical damage calculation should not overflow");
                let expected = vec.expected_damage.expect("expected_damage missing");
                assert_eq!(
                    result as u32, expected,
                    "category={} renewal={}: physical damage mismatch",
                    category, renewal
                );
            }

            // --- Magical damage vectors ---
            "pre_re_magic_normal"
            | "pre_re_magic_high_mdef"
            | "pre_re_magic_skill_ratio"
            | "renewal_magic_normal"
            | "renewal_magic_high_mdef"
            | "renewal_magic_skill_ratio"
            | "renewal_magic_gvg" => {
                let params = MagicalDamageParams {
                    matk_min: input["matk_min"].as_u64().unwrap() as u32,
                    matk_max: input["matk_max"].as_u64().unwrap() as u32,
                    int: input["int"].as_u64().unwrap() as u32,
                    dex: input["dex"].as_u64().unwrap() as u32,
                    base_level: input["base_level"].as_u64().unwrap() as u32,
                    target_mdef: input["target_mdef"].as_u64().unwrap() as u32,
                    target_mdef2: input["target_mdef2"].as_u64().unwrap() as u32,
                    target_size: input["target_size"].as_u64().unwrap() as u8,
                    is_critical: input["is_critical"].as_bool().unwrap(),
                    renewal,
                    skill_ratio_pct: input["skill_ratio_pct"].as_i64().unwrap() as i32,
                    add_damage: input["add_damage"].as_i64().unwrap() as i32,
                    gvg_bg: input["gvg_bg"].as_bool().unwrap(),
                };
                let result = formula
                    .calc_magical_damage_detailed_api(params)
                    .expect("magical damage calculation should not overflow");
                let expected = vec.expected_damage.expect("expected_damage missing");
                assert_eq!(
                    result as u32, expected,
                    "category={} renewal={}: magical damage mismatch",
                    category, renewal
                );
            }

            // --- ASPD vectors ---
            "aspd_pre_re"
            | "aspd_pre_re_high_agi"
            | "aspd_pre_re_shield"
            | "aspd_renewal"
            | "aspd_renewal_high_stats"
            | "aspd_dual_wield"
            | "aspd" => {
                let renewal = input["renewal"].as_bool().unwrap();
                let params = AspdParams {
                    base_delay: input["base_delay"].as_u64().unwrap() as u32,
                    has_shield: input["has_shield"].as_bool().unwrap(),
                    dual_wield: input["dual_wield"].as_bool().unwrap(),
                    second_weapon_delay: input["second_weapon_delay"].as_u64().unwrap() as u32,
                    dex: input["dex"].as_u64().unwrap() as u32,
                    agi: input["agi"].as_u64().unwrap() as u32,
                    weapon_type: input["weapon_type"].as_u64().unwrap() as u8,
                    aspd_bonus_pct: input["aspd_bonus_pct"].as_i64().unwrap() as i32,
                    val: input["val"].as_i64().unwrap() as i32,
                    renewal,
                    aspd_add: input["aspd_add"].as_i64().unwrap() as i32,
                };
                let result = formula
                    .calc_aspd_api(params)
                    .expect("aspd calculation should not overflow");
                let expected = vec.expected_aspd.expect("expected_aspd missing") as i32;
                assert_eq!(
                    result, expected,
                    "category={} renewal={}: aspd mismatch",
                    category, renewal
                );
            }

            // --- Cast time vectors ---
            "cast_pre_re"
            | "cast_pre_re_instant"
            | "cast_pre_re_nodex"
            | "cast_renewal"
            | "cast_renewal_reduced"
            | "cast" => {
                let renewal = input["renewal"].as_bool().unwrap();
                let params = CastTimeParams {
                    base_cast: input["base_cast"].as_i64().unwrap() as i32,
                    dex: input["dex"].as_u64().unwrap() as u32,
                    int: input["int"].as_u64().unwrap() as u32,
                    cast_nodex: input["cast_nodex"].as_u64().unwrap() as u8,
                    castrate: input["castrate"].as_i64().unwrap() as i32,
                    add_varcast: input["add_varcast"].as_i64().unwrap() as i32,
                    reduce_cast_rate: input["reduce_cast_rate"].as_i64().unwrap() as i32,
                    renewal,
                    fixed_cast: input["fixed_cast"].as_i64().unwrap() as i32,
                    cast_rate: input["cast_rate"].as_i64().unwrap() as i32,
                };
                let result = formula
                    .calc_cast_time_api(params)
                    .expect("cast time calculation should not overflow");
                let expected = vec.expected_cast.expect("expected_cast missing") as i32;
                assert_eq!(
                    result, expected,
                    "category={} renewal={}: cast time mismatch",
                    category, renewal
                );
            }

            // --- Skill delay vectors ---
            "skill_delay_dex" | "skill_delay_agi" | "skill_delay_pct" | "skill_delay" => {
                let renewal = input["renewal"].as_bool().unwrap();
                let params = SkillDelayParams {
                    base_delay: input["base_delay"].as_i64().unwrap() as i32,
                    delay_nodex: input["delay_nodex"].as_u64().unwrap() as u8,
                    dex: input["dex"].as_u64().unwrap() as u32,
                    agi: input["agi"].as_u64().unwrap() as u32,
                    delay_dependon_dex: input["delay_dependon_dex"].as_bool().unwrap(),
                    delay_dependon_agi: input["delay_dependon_agi"].as_bool().unwrap(),
                    castrate_dex_scale: input["castrate_dex_scale"].as_i64().unwrap() as i32,
                    delay_rate: input["delay_rate"].as_i64().unwrap() as i32,
                    delay_pct: input["delay_pct"].as_i64().unwrap() as i32,
                    renewal,
                };
                let result = formula
                    .calc_skill_delay_api(params)
                    .expect("skill delay calculation should not overflow");
                let expected = vec.expected_delay.expect("expected_delay missing") as i32;
                assert_eq!(
                    result, expected,
                    "category={} renewal={}: skill delay mismatch",
                    category, renewal
                );
            }

            // --- Misc damage vectors ---
            "misc_pre_re" | "misc_renewal" | "misc_pre_re_landmine" | "misc" => {
                let skill_lv = input["skill_lv"].as_i64().unwrap();
                let dex = input["dex"].as_i64().unwrap();
                let int_val = input["int"].as_i64().unwrap();
                let base_level = input["base_level"].as_i64().unwrap();
                let misc_formula = if renewal { &formula } else { &formula_pre };
                let result = misc_formula
                    .calc_misc_damage_api(skill_lv, dex, int_val, base_level)
                    .expect("misc damage calculation should not overflow");
                let expected = vec.expected_misc.expect("expected_misc missing");
                assert_eq!(
                    result as u32, expected,
                    "category={} renewal={}: misc damage mismatch",
                    category, renewal
                );
            }

            // --- CC Resistance vectors (status_get_sc_def) ---
            "cc_resist" => {
                let inputs = StatusDefInputs {
                    src_level: input["src_level"].as_u64().unwrap() as u32,
                    bl_level: input["bl_level"].as_u64().unwrap() as u32,
                    bl_vit: input["bl_vit"].as_u64().unwrap() as u32,
                    bl_luk: input["bl_luk"].as_u64().unwrap() as u32,
                    bl_int: input["bl_int"].as_u64().unwrap() as u32,
                    bl_mdef: input["bl_mdef"].as_u64().unwrap() as u32,
                    bl_agi: input["bl_agi"].as_u64().unwrap() as u32,
                    is_boss: input["is_boss"].as_bool().unwrap(),
                    is_immune: input.get("is_immune").and_then(|v| v.as_bool()).unwrap_or(false),
                    renewal,
                };
                let sc_type: ScType = match input["sc_type"].as_str().unwrap() {
                    "Poison" => ScType::Poison,
                    "Stun" => ScType::Stun,
                    "Silence" => ScType::Silence,
                    "Sleep" => ScType::Sleep,
                    "Freeze" => ScType::Freeze,
                    "Stone" => ScType::Stone,
                    "Curse" => ScType::Curse,
                    "Bleeding" => ScType::Bleeding,
                    other => panic!("Unknown sc_type: {}", other),
                };
                let rate = input["rate"].as_u64().unwrap() as u32;
                let tick = input["tick"].as_u64().unwrap() as u32;
                let result = status_get_sc_def(&inputs, sc_type, rate, tick);
                if let Some(expected_rate) = vec.expected_cc_rate {
                    assert_eq!(
                        result.adjusted_rate_permille, expected_rate,
                        "category={} renewal={}: cc rate mismatch",
                        category, renewal
                    );
                }
                if let Some(expected_tick) = vec.expected_cc_tick {
                    assert_eq!(
                        result.adjusted_tick_ms, expected_tick,
                        "category={} renewal={}: cc tick mismatch",
                        category, renewal
                    );
                }
                if let Some(expected_immune) = vec.expected_cc_immune {
                    assert_eq!(
                        result.immune, expected_immune,
                        "category={} renewal={}: cc immune mismatch",
                        category, renewal
                    );
                }
            }

            // --- Ground Unit vectors ---
            "ground_safety_wall_hits" => {
                let sw_lv = input["safety_wall_lv"].as_u64().unwrap() as u16;
                let expected_hits = input["expected_hits"].as_u64().unwrap() as u16;
                let mut controller = GroundUnitController::new();
                let entry = rathena_map::ground_units::GroundUnitEntry {
                    effect: GroundUnitEffect::SafetyWall,
                    caster_id: rathena_common::EntityId(1),
                    skill_id: 12,
                    skill_lv: sw_lv,
                    pos: rathena_common::GridCoord { x: 10, y: 10 },
                    map_id: rathena_common::MapId(1),
                    created_tick: 1000,
                    duration_ms: 0,
                    hits_remaining: sw_lv + 1,
                    affected_entities: std::collections::HashMap::new(),
                    caster_dex: 1,
                    caster_int: 1,
                    caster_base_level: 1,
                };
                let _key = controller.add_unit(entry);
                let result = controller.check_safety_wall(10, 10);
                assert!(result.is_some(), "Safety Wall should block");
                let (blocked, hits, removed) = result.unwrap();
                assert!(blocked, "Safety Wall should block melee");
                assert_eq!(hits, sw_lv + 1, "Safety Wall hits should be skill_lv + 1");
                assert_eq!(removed, expected_hits == 1, "Wall removed when hits exhausted");
                if expected_hits > 1 {
                    // Second hit should reduce hits
                    let result2 = controller.check_safety_wall(10, 10);
                    assert!(result2.is_some());
                    let (_, hits2, _) = result2.unwrap();
                    assert_eq!(hits2, sw_lv, "Second hit consumes one more hit");
                }
            }

            "ground_storm_gust_freeze" => {
                let sg_hit = input["sg_hit"].as_u64().unwrap() as u32;
                let expected_frozen = input["expected_frozen"].as_bool().unwrap();
                let mut controller = GroundUnitController::new();
                let entry = rathena_map::ground_units::GroundUnitEntry {
                    effect: GroundUnitEffect::StormGust,
                    caster_id: rathena_common::EntityId(1),
                    skill_id: 89,
                    skill_lv: 10,
                    pos: rathena_common::GridCoord { x: 10, y: 10 },
                    map_id: rathena_common::MapId(1),
                    created_tick: 1000,
                    duration_ms: 0,
                    hits_remaining: 0,
                    affected_entities: std::collections::HashMap::new(),
                    caster_dex: 1,
                    caster_int: 1,
                    caster_base_level: 1,
                };
                let _key = controller.add_unit(entry);
                let target = rathena_common::EntityId(42);
                let mut frozen = false;
                let mut counter = 0u32;
                for _ in 0..sg_hit {
                    let (f, c) = controller.storm_gust_hit(target);
                    frozen = f;
                    counter = c;
                }
                assert_eq!(frozen, expected_frozen, "Storm Gust freeze on {} hit", sg_hit);
                assert_eq!(counter, sg_hit, "Storm Gust counter should be {}", sg_hit);
            }

            other => panic!("Unknown vector category: {}", other),
        }
    }

    println!(
        "Differential test PASSED: {} golden vectors verified against Rust implementation",
        file.vectors.len()
    );
}

// ---------------------------------------------------------------------------
// Property test: overflow freedom for extreme inputs
// ---------------------------------------------------------------------------

#[test]
fn final3_overflow_freedom_extreme_values() {
    let formula = BattleFormula::default();

    // Extreme physical damage params (renewal + pre-re)
    for renewal in [true, false] {
        let phys = PhysicalDamageParams {
            atk: u32::MAX,
            atk2: u32::MAX,
            dex: u32::MAX,
            agi: u32::MAX,
            str: u32::MAX,
            luk: u32::MAX,
            base_level: u32::MAX,
            target_def: u32::MAX,
            target_def2: u32::MAX,
            target_size: 2,
            weapon_size_mod_pct: i32::MAX,
            is_critical: true,
            renewal,
            skill_ratio_pct: i32::MAX,
            add_damage: i32::MAX,
            left_handed: true,
            gvg_bg: true,
            weapon_type: 12,
            atk_ele: Element::Neutral,
            def_ele: Element::Neutral,
            target_race: Race::None,
            card_race_bonus: 0,
            card_size_bonus: 0,
            card_ele_bonus: 0,
            left_hand_atk: 0,
            right_hand_atk: 0,
            refine_level: 0,
            rng_seed: 0,
        };
        let _ = formula.calc_physical_damage_detailed_api(phys);
    }

    // Extreme magical damage params
    for renewal in [true, false] {
        let mag = MagicalDamageParams {
            matk_min: u32::MAX,
            matk_max: u32::MAX,
            int: u32::MAX,
            dex: u32::MAX,
            base_level: u32::MAX,
            target_mdef: u32::MAX,
            target_mdef2: u32::MAX,
            target_size: 2,
            is_critical: true,
            renewal,
            skill_ratio_pct: i32::MAX,
            add_damage: i32::MAX,
            gvg_bg: true,
        };
        let _ = formula.calc_magical_damage_detailed_api(mag);
    }

    // Extreme ASPD params
    for renewal in [true, false] {
        let aspd = AspdParams {
            base_delay: u32::MAX,
            has_shield: true,
            dual_wield: true,
            second_weapon_delay: u32::MAX,
            dex: u32::MAX,
            agi: u32::MAX,
            weapon_type: 12,
            aspd_bonus_pct: i32::MAX,
            val: i32::MAX,
            renewal,
            aspd_add: i32::MAX,
        };
        let _ = formula.calc_aspd_api(aspd);
    }

    // Extreme cast time params
    for renewal in [true, false] {
        let cast = CastTimeParams {
            base_cast: i32::MAX,
            dex: u32::MAX,
            int: u32::MAX,
            cast_nodex: 255,
            castrate: i32::MAX,
            add_varcast: i32::MAX,
            reduce_cast_rate: i32::MAX,
            renewal,
            fixed_cast: i32::MAX,
            cast_rate: i32::MAX,
        };
        let _ = formula.calc_cast_time_api(cast);
    }

    // Extreme skill delay params
    for renewal in [true, false] {
        let delay = SkillDelayParams {
            base_delay: i32::MAX,
            delay_nodex: 255,
            dex: u32::MAX,
            agi: u32::MAX,
            delay_dependon_dex: true,
            delay_dependon_agi: true,
            castrate_dex_scale: i32::MAX,
            delay_rate: i32::MAX,
            delay_pct: i32::MAX,
            renewal,
        };
        let _ = formula.calc_skill_delay_api(delay);
    }

    // Extreme misc damage params
    let _ = formula.calc_misc_damage_api(i64::MAX, i64::MAX, i64::MAX, i64::MAX);
    let _ = formula.calc_misc_damage_api(i64::MIN, i64::MIN, i64::MIN, i64::MIN);
    let _ = formula.calc_misc_damage_api(0, 0, 0, 0);

    // If we get here, no panics or overflows occurred
}
