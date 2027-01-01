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
        ..Default::default()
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

// -----------------------------------------------------------------------------
// DEF/Flee Berechnung (Renewal) — vendor/rathena-ref/src/map/status.cpp:2644-2648
//
// Flee:  stat = base_flee; stat += level + agi + luk/5 + 100; stat += 2*con; cap(1, SHRT_MAX)
// Def2:  stat = base_def;  stat += (level + vit)/2 + agi/5;               cap(0, SHRT_MAX)
//
// Beispielwerte (Level=50, vit=10, agi=10, luk=10, con=10, base_def=0, base_flee=0):
//   Def2 = 0 + (50+10)/2 + 10/5 = 30 + 2 = 32
//   Flee = 0 + 50 + 10 + 10/5 + 100 + 2*10 = 50 + 10 + 2 + 100 + 20 = 182
//
// Grenzwerte (Level=1, vit=0, agi=0, luk=0, con=0, base_def=0, base_flee=0):
//   Def2 = 0 + (1+0)/2 + 0/5 = 0
//   Flee = 0 + 1 + 0 + 0/5 + 100 + 0 = 101
//
// Hohe Stats (Level=99, vit=255, agi=255, luk=255, con=255, base_def=0, base_flee=0):
//   Def2 = 0 + (99+255)/2 + 255/5 = 177 + 51 = 228
//   Flee = 0 + 99 + 255 + 255/5 + 100 + 2*255 = 1015
// -----------------------------------------------------------------------------

use rathena_game::combat::{calc_def_flee_renewal, DefFleeInput};

#[test]
fn test_def_flee_renewal_equal_level_different_stats() {
    // Gleiches Level (50), unterschiedliche AGI/VIT — der DEF/Flee-Unterschied muss sichtbar sein.
    let low_stats = DefFleeInput {
        base_level: 50,
        vit: 1,
        agi: 1,
        luk: 1,
        con: 1,
        base_def: 0,
        base_flee: 0,
    };
    let high_stats = DefFleeInput {
        base_level: 50,
        vit: 255,
        agi: 255,
        luk: 255,
        con: 255,
        base_def: 0,
        base_flee: 0,
    };

    let low = calc_def_flee_renewal(&low_stats).expect("Berechnung darf nicht fehlschlagen");
    let high = calc_def_flee_renewal(&high_stats).expect("Berechnung darf nicht fehlschlagen");

    // Def2: low = 0+(50+1)/2+1/5 = 25+0 = 25; high = 0+(50+255)/2+255/5 = 152+51 = 203
    assert_eq!(low.def, 25, "Niedrige VIT/AGI -> niedriger DEF");
    assert_eq!(high.def, 203, "Hohe VIT/AGI -> hoher DEF");
    assert!(high.def > low.def, "Hohe Stats müssen höheren DEF liefern");

    // Flee: low = 0+50+1+1/5+100+2*1 = 153; high = 0+50+255+255/5+100+2*255 = 966
    assert_eq!(low.flee, 153, "Niedrige AGI/LUK/CON -> niedriges Flee");
    assert_eq!(high.flee, 966, "Hohe AGI/LUK/CON -> hoches Flee");
    assert!(high.flee > low.flee, "Hohe Stats müssen höheres Flee liefern");
}

#[test]
fn test_def_flee_renewal_grenzwerte() {
    // Level=1, vit=0, agi=0, luk=0, con=0, base_def=0, base_flee=0
    let min = DefFleeInput {
        base_level: 1,
        vit: 0,
        agi: 0,
        luk: 0,
        con: 0,
        base_def: 0,
        base_flee: 0,
    };
    let result = calc_def_flee_renewal(&min).expect("Berechnung darf nicht fehlschlagen");
    // Def2 = 0+(1+0)/2+0/5 = 0; Flee = 0+1+0+0/5+100+0 = 101
    assert_eq!(result.def, 0, "Def2 Minimum bei Level 1, VIT 0");
    assert_eq!(result.flee, 101, "Flee Minimum bei Level 1");
}

#[test]
fn test_def_flee_renewal_mit_equipment_basis() {
    // Equipment-Basiswerte (base_def, base_flee) mussen addiert werden.
    let input = DefFleeInput {
        base_level: 50,
        vit: 10,
        agi: 10,
        luk: 10,
        con: 10,
        base_def: 100,
        base_flee: 200,
    };
    let result = calc_def_flee_renewal(&input).expect("Berechnung darf nicht fehlschlagen");
    // Def2 = 100+(50+10)/2+10/5 = 100+30+2 = 132
    // Flee = 200+50+10+10/5+100+2*10 = 200+50+10+2+100+20 = 382
    assert_eq!(result.def, 132, "Equipment-DEF muss addiert werden");
    assert_eq!(result.flee, 382, "Equipment-Flee muss addiert werden");
}

#[test]
fn test_def_flee_renewal_cap_beachtet() {
    // Hohe Werte sollten nicht ueberlaufen oder still defaulted werden.
    let input = DefFleeInput {
        base_level: 99,
        vit: 255,
        agi: 255,
        luk: 255,
        con: 255,
        base_def: 0,
        base_flee: 0,
    };
    let result = calc_def_flee_renewal(&input).expect("Berechnung darf nicht fehlschlagen");
    // Def2 = 0+(99+255)/2+255/5 = 177+51 = 228 (unter SHRT_MAX)
    // Flee = 0+99+255+255/5+100+2*255 = 99+255+51+100+510 = 1015 (unter SHRT_MAX)
    assert_eq!(result.def, 228, "Def2 bei hohen Stats");
    assert_eq!(result.flee, 1015, "Flee bei hohen Stats");
    assert!(result.def <= i16::MAX as u32, "Def darf i16::MAX nicht ueberschreiten");
    assert!(
        result.flee <= i16::MAX as u32,
        "Flee darf i16::MAX nicht ueberschreiten"
    );
}
