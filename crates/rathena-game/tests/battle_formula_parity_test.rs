//! Parity tests for rathena-game::combat::BattleFormula against rAthena reference values.
//!
//! These tests define the expected damage values derived from vendor/rathena-ref:
//! - src/map/status.cpp:2709-2715 (Pre-RE flee/def), :2644-2648 (Renewal)
//! - src/map/battle.cpp:4732-4852 (damage reduction: def1 + vit_def)
//! - src/map/combat.cpp (weapon base damage, variance)
//!
//! Expected values (attacker_atk=100, target_def=20, level=50/50, hit=50, flee=30):
//! - Pre-RE: damage = 100*(100-20)/100 - vit_def(8) = 80 - 8 = 72
//! - Renewal: damage = 100*(4000+20)/(4000+10*20) - vit_def(10) = 95 - 10 = 85
//! - Critical (Renewal): 145
//! - Magical Renewal: matk=100, mdef=20 → 100*(1020/1200) - 0 = 85
//! - Magical Pre-RE: matk=100, mdef=20 → 100*(100-20)/100 - 0 = 80

use rathena_game::combat::{BattleConfig, BattleFormula, DamageCalcParams, DamageType};

fn base_params() -> DamageCalcParams {
    DamageCalcParams {
        attacker_atk: 100,
        attacker_hit: 50,
        target_def: 20,
        target_flee: 30,
        attacker_level: 50,
        target_level: 50,
        weapon_size_mod: 1.0,
        target_size_mod: 1.0,
        is_critical: false,
    }
}

#[test]
fn test_physical_damage_pre_renewal_parity() {
    let formula = BattleFormula::new(BattleConfig {
        renewal: false,
        ..Default::default()
    });
    let result = formula.calc_physical_damage(base_params());
    assert!(!result.miss);
    assert!(!result.critical);
    assert!(result.damaged);
    assert_eq!(
        result.damage, 72,
        "Pre-RE: 100*(100-20)/100 - vit_def(8) = 72 (vendor/rathena-ref/src/map/battle.cpp:4732-4852)"
    );
    assert_eq!(result.damage_type, DamageType::Physical);
}

#[test]
fn test_physical_damage_renewal_parity() {
    let formula = BattleFormula::new(BattleConfig {
        renewal: true,
        ..Default::default()
    });
    let result = formula.calc_physical_damage(base_params());
    assert!(!result.miss);
    assert!(!result.critical);
    assert!(result.damaged);
    assert_eq!(
        result.damage, 85,
        "Renewal: 100*(4000+20)/(4000+10*20) - vit_def(10) = 85 (vendor/rathena-ref/src/map/battle.cpp:4867)"
    );
    assert_eq!(result.damage_type, DamageType::Physical);
}

#[test]
fn test_physical_damage_critical_hit_parity() {
    let formula = BattleFormula::new(BattleConfig {
        renewal: true,
        ..Default::default()
    });
    let mut params = base_params();
    params.is_critical = true;
    let result = formula.calc_physical_damage(params);
    assert!(!result.miss);
    assert!(result.critical);
    assert!(result.damaged);
    assert_eq!(
        result.damage, 145,
        "Crit (Renewal): base=120, def_reduction=104, crit=104*140/100=145 (vendor/rathena-ref/src/map/battle.cpp)"
    );
}

#[test]
fn test_magical_damage_pre_renewal_parity() {
    let formula = BattleFormula::new(BattleConfig {
        renewal: false,
        ..Default::default()
    });
    let result = formula.calc_magical_damage(100, 20, 50, 50, false);
    assert!(!result.miss);
    assert!(result.damaged);
    assert_eq!(
        result.damage, 80,
        "Pre-RE Magical: 100*(100-20)/100 - 0 = 80 (vendor/rathena-ref/src/map/battle.cpp:6114)"
    );
    assert_eq!(result.damage_type, DamageType::Magical);
}

#[test]
fn test_magical_damage_renewal_parity() {
    let formula = BattleFormula::new(BattleConfig {
        renewal: true,
        ..Default::default()
    });
    let result = formula.calc_magical_damage(100, 20, 50, 50, false);
    assert!(!result.miss);
    assert!(result.damaged);
    assert_eq!(
        result.damage, 85,
        "Renewal Magical: 100*(1020/1200) - 0 = 85 (vendor/rathena-ref/src/map/battle.cpp:6105)"
    );
    assert_eq!(result.damage_type, DamageType::Magical);
}

#[test]
fn test_physical_damage_miss_parity() {
    // flee so high that hit rate < 5% -> guaranteed miss
    let formula = BattleFormula::new(BattleConfig {
        renewal: true,
        ..Default::default()
    });
    let mut params = base_params();
    params.target_flee = 10000; // extremely high flee
    params.attacker_hit = 1;
    let result = formula.calc_physical_damage(params);
    assert!(result.miss);
    assert_eq!(result.damage, 0);
    assert!(!result.damaged);
}
