//! Golden-Vector-Generator für den Differential-Test (DEPTH-1).
//! Berechnet 500+ Test-Vektoren mit den Rust-Battle-Formeln und schreibt sie
//! als JSON-Fixture nach tests/fixtures/battle_oracle_vectors.json.

use rathena_game::combat::*;
use rathena_map::sc_data::ScType;
use rathena_map::status_change_engine::{status_get_sc_def, StatusDefInputs};
use serde::Serialize;
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufWriter, Write};

#[derive(Serialize)]
struct GoldenVector {
    category: String,
    renewal: bool,
    input: BTreeMap<String, serde_json::Value>,
    expected_damage: Option<u32>,
    expected_aspd: Option<u32>,
    expected_cast: Option<u32>,
    expected_delay: Option<u32>,
    expected_misc: Option<u32>,
    expected_type: String,
    expected_cc_rate: Option<u32>,
    expected_cc_tick: Option<u32>,
    expected_cc_immune: Option<bool>,
}

fn u32v(v: u32) -> serde_json::Value {
    serde_json::Value::Number(v.into())
}

fn bv(v: bool) -> serde_json::Value {
    serde_json::Value::Bool(v)
}

fn iv(v: i32) -> serde_json::Value {
    serde_json::Value::Number(v.into())
}

fn strv(s: &str) -> serde_json::Value {
    serde_json::Value::String(s.to_string())
}

fn main() {
    let mut vectors: Vec<GoldenVector> = Vec::new();
    let formula = BattleFormula::default();
    let formula_pre = BattleFormula::new(BattleConfig {
        renewal: false,
        ..Default::default()
    });

    let mut counter: u64 = 0;
    let mut push = |cat: &str,
                    renewal: bool,
                    input: BTreeMap<String, serde_json::Value>,
                    expected_damage: Option<u32>,
                    expected_aspd: Option<i32>,
                    expected_cast: Option<i32>,
                    expected_delay: Option<i32>,
                    expected_misc: Option<u32>,
                    expected_type: &str,
                    expected_cc_rate: Option<u32>,
                    expected_cc_tick: Option<u32>,
                    expected_cc_immune: Option<bool>| {
        vectors.push(GoldenVector {
            category: cat.to_string(),
            renewal,
            input,
            expected_damage,
            expected_aspd: expected_aspd.map(|v| v as u32),
            expected_cast: expected_cast.map(|v| v as u32),
            expected_delay: expected_delay.map(|v| v as u32),
            expected_misc,
            expected_type: expected_type.to_string(),
            expected_cc_rate,
            expected_cc_tick,
            expected_cc_immune,
        });
        counter += 1;
    };

    // ========================================================================
    // 1. Pre-RE Physical Damage (~504 vectors: 7 atks x 6 defs x 2 crits x 3 ratios x 2 gvgs)
    // ========================================================================
    let atks = [50u32, 100, 200, 300, 500, 750, 1000];
    let defs = [10u32, 20, 50, 100, 150, 200];
    let crits = [false, true];
    let ratios = [100i32, 150, 200];
    let gvgs = [false, true];
    for &atk in &atks {
        for &def in &defs {
            for &crit in &crits {
                for &ratio in &ratios {
                    for &gvg in &gvgs {
                        let mut input = BTreeMap::new();
                        input.insert("atk".to_string(), u32v(atk));
                        input.insert("atk2".to_string(), u32v(0));
                        input.insert("dex".to_string(), u32v(50));
                        input.insert("agi".to_string(), u32v(50));
                        input.insert("str".to_string(), u32v(50));
                        input.insert("luk".to_string(), u32v(50));
                        input.insert("base_level".to_string(), u32v(50));
                        input.insert("target_def".to_string(), u32v(def));
                        input.insert("target_def2".to_string(), u32v(def / 2));
                        input.insert("target_size".to_string(), u32v(1));
                        input.insert("weapon_size_mod_pct".to_string(), iv(100));
                        input.insert("is_critical".to_string(), bv(crit));
                        input.insert("renewal".to_string(), bv(false));
                        input.insert("skill_ratio_pct".to_string(), iv(ratio));
                        input.insert("add_damage".to_string(), iv(0));
                        input.insert("left_handed".to_string(), bv(false));
                        input.insert("gvg_bg".to_string(), bv(gvg));
                        input.insert("weapon_type".to_string(), u32v(1));
                        input.insert("target_race".to_string(), strv("None"));
                        input.insert("card_race_bonus".to_string(), iv(1000));
                        input.insert("card_size_bonus".to_string(), iv(1000));
                        input.insert("card_ele_bonus".to_string(), iv(1000));
                        input.insert("refine_level".to_string(), u32v(0));

                        let params = PhysicalDamageParams {
                            atk,
                            atk2: 0,
                            dex: 50,
                            agi: 50,
                            str: 50,
                            luk: 50,
                            base_level: 50,
                            weapon_type: 1,
                            target_def: def,
                            target_def2: def / 2,
                            target_size: 1,
                            weapon_size_mod_pct: 100,
                            is_critical: crit,
                            renewal: false,
                            skill_ratio_pct: ratio,
                            add_damage: 0,
                            left_handed: false,
                            gvg_bg: gvg,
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
                        let dmg = formula_pre.calc_physical_damage_detailed_api(params).unwrap_or(0) as u32;
                        push(
                            "pre_re_physical_normal",
                            false,
                            input,
                            Some(dmg),
                            None,
                            None,
                            None,
                            None,
                            "damage",
                            None,
                            None,
                            None,
                        );
                    }
                }
            }
        }
    }

    // ========================================================================
    // 2. Renewal Physical Damage (~504 vectors)
    // ========================================================================
    for &atk in &atks {
        for &def in &defs {
            for &crit in &crits {
                for &ratio in &ratios {
                    for &gvg in &gvgs {
                        let mut input = BTreeMap::new();
                        input.insert("atk".to_string(), u32v(atk));
                        input.insert("atk2".to_string(), u32v(0));
                        input.insert("dex".to_string(), u32v(50));
                        input.insert("agi".to_string(), u32v(50));
                        input.insert("str".to_string(), u32v(50));
                        input.insert("luk".to_string(), u32v(50));
                        input.insert("base_level".to_string(), u32v(50));
                        input.insert("target_def".to_string(), u32v(def));
                        input.insert("target_def2".to_string(), u32v(def / 2));
                        input.insert("target_size".to_string(), u32v(1));
                        input.insert("weapon_size_mod_pct".to_string(), iv(100));
                        input.insert("is_critical".to_string(), bv(crit));
                        input.insert("renewal".to_string(), bv(true));
                        input.insert("skill_ratio_pct".to_string(), iv(ratio));
                        input.insert("add_damage".to_string(), iv(0));
                        input.insert("left_handed".to_string(), bv(false));
                        input.insert("gvg_bg".to_string(), bv(gvg));
                        input.insert("weapon_type".to_string(), u32v(1));
                        input.insert("target_race".to_string(), strv("None"));
                        input.insert("card_race_bonus".to_string(), iv(1000));
                        input.insert("card_size_bonus".to_string(), iv(1000));
                        input.insert("card_ele_bonus".to_string(), iv(1000));
                        input.insert("refine_level".to_string(), u32v(0));

                        let params = PhysicalDamageParams {
                            atk,
                            atk2: 0,
                            dex: 50,
                            agi: 50,
                            str: 50,
                            luk: 50,
                            base_level: 50,
                            weapon_type: 1,
                            target_def: def,
                            target_def2: def / 2,
                            target_size: 1,
                            weapon_size_mod_pct: 100,
                            is_critical: crit,
                            renewal: true,
                            skill_ratio_pct: ratio,
                            add_damage: 0,
                            left_handed: false,
                            gvg_bg: gvg,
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
                        let dmg = formula.calc_physical_damage_detailed_api(params).unwrap_or(0) as u32;
                        push(
                            "renewal_physical_normal",
                            true,
                            input,
                            Some(dmg),
                            None,
                            None,
                            None,
                            None,
                            "damage",
                            None,
                            None,
                            None,
                        );
                    }
                }
            }
        }
    }

    // ========================================================================
    // 3. Magical Damage (~300 vectors: 5 matks x 5 mdefs x 2 crits x 3 ratios x 2 renewal)
    // ========================================================================
    let matks = [50u32, 100, 200, 300, 500];
    let mdefs = [10u32, 20, 50, 100, 150];
    for &matk in &matks {
        for &mdef in &mdefs {
            for &crit in &crits {
                for &ratio in &ratios {
                    for &renewal in &[false, true] {
                        let mut input = BTreeMap::new();
                        input.insert("matk_min".to_string(), u32v(matk));
                        input.insert("matk_max".to_string(), u32v(matk));
                        input.insert("int".to_string(), u32v(50));
                        input.insert("dex".to_string(), u32v(50));
                        input.insert("base_level".to_string(), u32v(50));
                        input.insert("target_mdef".to_string(), u32v(mdef));
                        input.insert("target_mdef2".to_string(), u32v(mdef / 2));
                        input.insert("target_size".to_string(), u32v(1));
                        input.insert("is_critical".to_string(), bv(crit));
                        input.insert("renewal".to_string(), bv(renewal));
                        input.insert("skill_ratio_pct".to_string(), iv(ratio));
                        input.insert("add_damage".to_string(), iv(0));
                        input.insert("gvg_bg".to_string(), bv(false));

                        let params = MagicalDamageParams {
                            matk_min: matk,
                            matk_max: matk,
                            int: 50,
                            dex: 50,
                            base_level: 50,
                            target_mdef: mdef,
                            target_mdef2: mdef / 2,
                            target_size: 1,
                            is_critical: crit,
                            renewal,
                            skill_ratio_pct: ratio,
                            add_damage: 0,
                            gvg_bg: false,
                        };
                        let dmg = formula.calc_magical_damage_detailed_api(params).unwrap_or(0) as u32;
                        push(
                            if renewal {
                                "renewal_magic_normal"
                            } else {
                                "pre_re_magic_normal"
                            },
                            renewal,
                            input,
                            Some(dmg),
                            None,
                            None,
                            None,
                            None,
                            "damage",
                            None,
                            None,
                            None,
                        );
                    }
                }
            }
        }
    }

    // ========================================================================
    // 4. ASPD (~128 vectors: 4 delays x 4 dexs x 4 agis x 2 shields x 2 renewal)
    // ========================================================================
    let delays = [150u32, 200, 250, 300];
    let dexs = [1u32, 50, 90, 120];
    let agis = [1u32, 50, 90, 120];
    for &bd in &delays {
        for &dex in &dexs {
            for &agi in &agis {
                for &shield in &[false, true] {
                    for &renewal in &[false, true] {
                        let mut input = BTreeMap::new();
                        input.insert("base_delay".to_string(), u32v(bd));
                        input.insert("has_shield".to_string(), bv(shield));
                        input.insert("dual_wield".to_string(), bv(false));
                        input.insert("second_weapon_delay".to_string(), u32v(200));
                        input.insert("dex".to_string(), u32v(dex));
                        input.insert("agi".to_string(), u32v(agi));
                        input.insert("weapon_type".to_string(), u32v(1));
                        input.insert("aspd_bonus_pct".to_string(), iv(0));
                        input.insert("val".to_string(), iv(0));
                        input.insert("renewal".to_string(), bv(renewal));
                        input.insert("aspd_add".to_string(), iv(0));

                        let params = AspdParams {
                            base_delay: bd,
                            has_shield: shield,
                            dual_wield: false,
                            second_weapon_delay: 200,
                            dex,
                            agi,
                            weapon_type: 1,
                            aspd_bonus_pct: 0,
                            val: 0,
                            renewal,
                            aspd_add: 0,
                        };
                        let aspd = formula.calc_aspd_api(params).unwrap_or(0);
                        push(
                            "aspd",
                            renewal,
                            input,
                            None,
                            Some(aspd),
                            None,
                            None,
                            None,
                            "aspd",
                            None,
                            None,
                            None,
                        );
                    }
                }
            }
        }
    }

    // ========================================================================
    // 5. Cast Time (~128 vectors: 4 casts x 4 dexs x 4 ints x 2 renewal)
    // ========================================================================
    let casts = [500i32, 1000, 1500, 2000];
    for &bc in &casts {
        for &dex in &dexs {
            for &int_v in &dexs {
                for &renewal in &[false, true] {
                    let mut input = BTreeMap::new();
                    input.insert("base_cast".to_string(), iv(bc));
                    input.insert("dex".to_string(), u32v(dex));
                    input.insert("int".to_string(), u32v(int_v));
                    input.insert("cast_nodex".to_string(), u32v(0));
                    input.insert("castrate".to_string(), iv(100));
                    input.insert("add_varcast".to_string(), iv(0));
                    input.insert("reduce_cast_rate".to_string(), iv(0));
                    input.insert("renewal".to_string(), bv(renewal));
                    input.insert("fixed_cast".to_string(), iv(0));
                    input.insert("cast_rate".to_string(), iv(100));

                    let params = CastTimeParams {
                        base_cast: bc,
                        dex,
                        int: int_v,
                        cast_nodex: 0,
                        castrate: 100,
                        add_varcast: 0,
                        reduce_cast_rate: 0,
                        renewal,
                        fixed_cast: 0,
                        cast_rate: 100,
                    };
                    let cast = formula.calc_cast_time_api(params).unwrap_or(0);
                    push(
                        "cast",
                        renewal,
                        input,
                        None,
                        None,
                        Some(cast),
                        None,
                        None,
                        "cast",
                        None,
                        None,
                        None,
                    );
                }
            }
        }
    }

    // ========================================================================
    // 6. Skill Delay (~96 vectors: 3 delays x 4 dexs x 4 agis x 2 renewal)
    // ========================================================================
    let sdelays = [500i32, 1000, 1500];
    for &sd in &sdelays {
        for &dex in &dexs {
            for &agi in &agis {
                for &renewal in &[false, true] {
                    let mut input = BTreeMap::new();
                    input.insert("base_delay".to_string(), iv(sd));
                    input.insert("delay_nodex".to_string(), u32v(0));
                    input.insert("dex".to_string(), u32v(dex));
                    input.insert("agi".to_string(), u32v(agi));
                    input.insert("delay_dependon_dex".to_string(), bv(true));
                    input.insert("delay_dependon_agi".to_string(), bv(true));
                    input.insert("castrate_dex_scale".to_string(), iv(150));
                    input.insert("delay_rate".to_string(), iv(100));
                    input.insert("delay_pct".to_string(), iv(0));
                    input.insert("renewal".to_string(), bv(renewal));

                    let params = SkillDelayParams {
                        base_delay: sd,
                        delay_nodex: 0,
                        dex,
                        agi,
                        delay_dependon_dex: true,
                        delay_dependon_agi: true,
                        castrate_dex_scale: 150,
                        delay_rate: 100,
                        delay_pct: 0,
                        renewal,
                    };
                    let delay = formula.calc_skill_delay_api(params).unwrap_or(0);
                    push(
                        "skill_delay",
                        renewal,
                        input,
                        None,
                        None,
                        None,
                        Some(delay),
                        None,
                        "delay",
                        None,
                        None,
                        None,
                    );
                }
            }
        }
    }

    // ========================================================================
    // 7. Misc Damage (~162 vectors: 3 lvls x 3 dexs x 3 ints x 3 bls x 2 renewal)
    // ========================================================================
    let lvls = [1i64, 5, 10];
    let dexs_i = [50i64, 90, 120];
    let ints_i = [50i64, 90, 120];
    let bls = [50i64, 99, 150];
    for &sl in &lvls {
        for &dx in &dexs_i {
            for &in_val in &ints_i {
                for &bl in &bls {
                    for &renewal in &[false, true] {
                        let mut input = BTreeMap::new();
                        input.insert("skill_lv".to_string(), iv(sl as i32));
                        input.insert("dex".to_string(), iv(dx as i32));
                        input.insert("int".to_string(), iv(in_val as i32));
                        input.insert("base_level".to_string(), iv(bl as i32));
                        input.insert("renewal".to_string(), bv(renewal));

                        let misc_formula = if renewal { &formula } else { &formula_pre };
                        let misc = misc_formula.calc_misc_damage_api(sl, dx, in_val, bl).unwrap_or(0) as u32;
                        push(
                            "misc",
                            renewal,
                            input,
                            None,
                            None,
                            None,
                            None,
                            Some(misc),
                            "misc",
                            None,
                            None,
                            None,
                        );
                    }
                }
            }
        }
    }

    // ========================================================================
    // 8. CC Resistances (~576 vectors: 8 sc_types x 4 vit_luk x 3 int_mdef x 3 agis x 2 levels x 2 renewal)
    // ========================================================================
    let sc_types = [
        ("Poison", ScType::Poison),
        ("Stun", ScType::Stun),
        ("Silence", ScType::Silence),
        ("Sleep", ScType::Sleep),
        ("Freeze", ScType::Freeze),
        ("Stone", ScType::Stone),
        ("Curse", ScType::Curse),
        ("Bleeding", ScType::Bleeding),
    ];
    let vit_luk_combos = [(50u32, 50u32), (90, 90), (10, 10), (120, 120)];
    let int_mdef_combos = [(50u32, 50u32), (90, 90), (10, 10)];
    let agi_combos = [50u32, 90, 10];
    let level_combos = [(50u32, 50u32), (99, 99)];
    let rate = 10000u32;
    let tick = 60000u32;
    for &(sc_name, sc_type) in &sc_types {
        for &(vit, luk) in &vit_luk_combos {
            for &(int_val, mdef) in &int_mdef_combos {
                for &agi in &agi_combos {
                    for &(src_lv, bl_lv) in &level_combos {
                        for &renewal in &[false, true] {
                            let inputs = StatusDefInputs {
                                src_level: src_lv,
                                bl_level: bl_lv,
                                bl_vit: vit,
                                bl_luk: luk,
                                bl_int: int_val,
                                bl_mdef: mdef,
                                bl_agi: agi,
                                is_boss: false,
                                is_immune: false,
                                renewal,
                            };
                            let result = status_get_sc_def(&inputs, sc_type, rate, tick);

                            let mut input = BTreeMap::new();
                            input.insert("src_level".to_string(), u32v(src_lv));
                            input.insert("bl_level".to_string(), u32v(bl_lv));
                            input.insert("bl_vit".to_string(), u32v(vit));
                            input.insert("bl_luk".to_string(), u32v(luk));
                            input.insert("bl_int".to_string(), u32v(int_val));
                            input.insert("bl_mdef".to_string(), u32v(mdef));
                            input.insert("bl_agi".to_string(), u32v(agi));
                            input.insert("is_boss".to_string(), bv(false));
                            input.insert("renewal".to_string(), bv(renewal));
                            input.insert("sc_type".to_string(), strv(sc_name));
                            input.insert("rate".to_string(), u32v(rate));
                            input.insert("tick".to_string(), u32v(tick));

                            push(
                                "cc_resist",
                                renewal,
                                input,
                                None,
                                None,
                                None,
                                None,
                                None,
                                "cc_resist",
                                Some(result.adjusted_rate_permille),
                                Some(result.adjusted_tick_ms),
                                Some(result.immune),
                            );
                        }
                    }
                }
            }
        }
    }

    // ========================================================================
    // 9. Ground Unit Interactions (~9 vectors)
    // ========================================================================
    for sw_lv in [1u16, 3, 5, 7, 10] {
        let mut input = BTreeMap::new();
        input.insert("safety_wall_lv".to_string(), u32v(sw_lv as u32));
        input.insert("expected_hits".to_string(), u32v(sw_lv as u32 + 1));
        push(
            "ground_safety_wall_hits",
            false,
            input,
            None,
            None,
            None,
            None,
            None,
            "ground",
            None,
            None,
            None,
        );
    }
    for sg_hit in [1u32, 2, 3, 4] {
        let mut input = BTreeMap::new();
        input.insert("sg_hit".to_string(), u32v(sg_hit));
        input.insert("expected_frozen".to_string(), bv(sg_hit >= 3));
        push(
            "ground_storm_gust_freeze",
            false,
            input,
            None,
            None,
            None,
            None,
            None,
            "ground",
            None,
            None,
            None,
        );
    }

    // ========================================================================
    // Fixture schreiben
    // ========================================================================
    let fixture_path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/battle_oracle_vectors.json");
    std::fs::create_dir_all(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures")).unwrap();
    let file = File::create(fixture_path).unwrap();
    let mut writer = BufWriter::new(file);
    write!(writer, "{{\n  \"vectors\": [\n").unwrap();
    for (i, v) in vectors.iter().enumerate() {
        let json = serde_json::to_string(v).unwrap();
        if i > 0 {
            writeln!(writer, ",").unwrap();
        }
        write!(writer, "    {}", json).unwrap();
    }
    write!(writer, "\n  ],\n  \"count\": {}\n}}\n", vectors.len()).unwrap();
    writer.flush().unwrap();

    println!("Generated {} golden vectors in {}", vectors.len(), fixture_path);
}

#[test]
fn generate_golden_vectors_test() {
    main();
}
