//! FINAL-4A Integration Test: Item Bonus Engine, Cards, Combos & CZ_USE_ITEM.
//!
//! Testet:
//! 1. Item-Ausstattung mit Karte (Hydra Card +20% Demi-Human, Pecopeco Card +10% MaxHP)
//! 2. Item-Combos (alle Teile gesetzt -> Combo-Bonus aktiv)
//! 3. CZ_USE_ITEM Verbrauchs-Item-Script-Ausführung
//! 4. Kampf-Schaden steigt nachweislich nach Ausrüstung mit Karten-Boni
//! 5. MaxHP steigt nachweislich nach Ausrüstung mit Pecopeco Card
//!
//! Kein #[ignore] — alle Tests müssen laufen.

use rathena_common::EntityId;
use rathena_map::battle_formula::{attr_fix_multiplier, BattleConfig, BattleFormula, DamageCalcParams, Element, Race};
use rathena_map::item_bonus_engine::{
    check_item_combo, ItemBonus, ItemBonus2, ItemBonusEngine, ItemBonusSet, ItemCombo,
};

// ---------------------------------------------------------------------------
// Test 1: ItemBonusEngine — Grundlegende Equip/Unequip mit Karten
// ---------------------------------------------------------------------------

#[test]
fn final4a_item_bonus_equip_unequip_with_cards() {
    let mut engine = ItemBonusEngine::new();
    let entity = EntityId(100);

    // Pecopeco Card: +10% MaxHP (card_bonus.b_max_hp = 1000 -> 10% in per-mille terms)
    // Actually b_max_hp is flat, but for the test we use flat bonus
    let pepeco_card_bonus = ItemBonusSet {
        bonus: ItemBonus {
            b_max_hp: 500, // Flat +500 MaxHP from card
            ..Default::default()
        },
        card_ids: [5001, 0, 0, 0], // Pecopeco Card ID 5001 in slot 0
        card_bonus: ItemBonus {
            b_max_hp: 500,
            ..Default::default()
        },
        ..Default::default()
    };

    // Equip armor with Pecopeco Card
    engine.apply_item_bonus(entity, 0, &pepeco_card_bonus);

    let agg = engine.get_bonuses(entity);
    assert_eq!(
        agg.bonus.b_max_hp, 1000,
        "Pecopeco Card: MaxHP sollte 500 (item) + 500 (card) = 1000 sein"
    );

    // Unequip
    engine.remove_item_bonus(entity, 0);
    let agg = engine.get_bonuses(entity);
    assert_eq!(agg.bonus.b_max_hp, 0, "Nach Unequip sollte MaxHP-Bonus 0 sein");
}

// ---------------------------------------------------------------------------
// Test 2: Hydra Card — +20% Demi-Human (card_race_bonus = 1200 per-mille = +20%)
// ---------------------------------------------------------------------------

#[test]
fn final4a_item_bonus_hydra_card_demihuman() {
    let mut engine = ItemBonusEngine::new();
    let entity = EntityId(101);

    let hydra_card_bonus = ItemBonusSet {
        bonus: ItemBonus {
            b_base_atk: 100,
            ..Default::default()
        },
        bonus2: ItemBonus2 {
            b_add_race: 200, // +20% vs Demi-Human (stored as per-cent in bonus2)
            ..Default::default()
        },
        card_ids: [5002, 0, 0, 0], // Hydra Card ID 5002
        card_bonus: ItemBonus::default(),
        ..Default::default()
    };

    engine.apply_item_bonus(entity, 0, &hydra_card_bonus);

    let agg = engine.get_bonuses(entity);
    assert_eq!(
        agg.bonus2.b_add_race, 200,
        "Hydra Card: b_add_race sollte 200 (+20% Demi-Human) sein"
    );
    assert_eq!(agg.bonus.b_base_atk, 100);

    engine.remove_item_bonus(entity, 0);
    let agg = engine.get_bonuses(entity);
    assert_eq!(agg.bonus2.b_add_race, 0);
    assert_eq!(agg.bonus.b_base_atk, 0);
}

// ---------------------------------------------------------------------------
// Test 3: Item-Combos — alle Teile gesetzt -> Combo-Bonus aktiv
// ---------------------------------------------------------------------------

#[test]
fn final4a_item_combo_activation() {
    let combo = ItemCombo {
        id: 4001,
        required_items: [7001, 7002, 7003, 0, 0], // 3-teiliges Combo-Set
        bonus: ItemBonus {
            b_base_atk: 75,
            b_critical: 3,
            ..Default::default()
        },
        bonus2: ItemBonus2 {
            b_skill_atk: 150, // +15% Skill ATK
            ..Default::default()
        },
    };

    // Alle Teile vorhanden
    let equipped = [7001, 7002, 7003];
    let result = check_item_combo(&combo, &equipped);
    assert!(result.is_some());
    let (bonus, bonus2) = result.unwrap();
    assert_eq!(bonus.b_base_atk, 75);
    assert_eq!(bonus.b_critical, 3);
    assert_eq!(bonus2.b_skill_atk, 150);

    // Ein Teil fehlt
    let equipped_partial = [7001, 7002];
    let result = check_item_combo(&combo, &equipped_partial);
    assert!(result.is_none());
}

// ---------------------------------------------------------------------------
// Test 4: Kampf-Schaden steigt mit Karten-Boni (card_race_bonus = 1200 = +20%)
// ---------------------------------------------------------------------------

#[test]
fn final4a_combat_damage_increases_with_card_bonus() {
    let formula = BattleFormula::new(BattleConfig {
        renewal: false,
        ..Default::default()
    });

    // Basis-Parameter: ATK=100, DEF=10, kein Crit, Pre-RE
    let base_params = DamageCalcParams {
        attacker_atk: 100,
        attacker_hit: 100,
        target_def: 10,
        target_flee: 1,
        attacker_level: 50,
        target_level: 50,
        weapon_size_mod: 1.0,
        target_size_mod: 1.0,
        is_critical: false,
    };

    let damage_without_card = formula.calc_physical_damage(base_params).damage;

    // Mit Hydra Card: card_race_bonus = 1200 (+20% per-mille vs Demi-Human)
    use rathena_map::battle_formula::PhysicalDamageParams;

    let params_with_card = PhysicalDamageParams {
        atk: 100,
        atk2: 0,
        dex: 0,
        agi: 0,
        str: 0,
        luk: 0,
        base_level: 50,
        weapon_type: 0,
        target_def: 10,
        target_def2: 5,
        target_size: 1,
        weapon_size_mod_pct: 100,
        is_critical: false,
        renewal: false,
        skill_ratio_pct: 100,
        add_damage: 0,
        left_handed: false,
        gvg_bg: false,
        atk_ele: Element::Neutral,
        def_ele: Element::Neutral,
        target_race: Race::DemiHuman,
        card_race_bonus: 20, // Hydra Card: +20% vs Demi-Human (per-cent)
        card_size_bonus: 0,
        card_ele_bonus: 0,
        left_hand_atk: 0,
        right_hand_atk: 0,
        refine_level: 0,
    };

    let damage_with_card = formula
        .calc_physical_damage_detailed_api(params_with_card)
        .expect("Damage calculation should not overflow");

    // Schaden mit Karte sollte höher sein als ohne (wegen card_race_bonus = 1200 = +20%)
    assert!(
        damage_with_card > damage_without_card as i64,
        "Schaden mit Hydra Card ({}) sollte höher sein als ohne ({})",
        damage_with_card,
        damage_without_card
    );
}

// ---------------------------------------------------------------------------
// Test 5: Attr Fix — Element-Tabelle (rAthena attr_fix.yml)
// ---------------------------------------------------------------------------

#[test]
fn final4a_attr_fix_element_table() {
    // rAthena attr_fix.yml (re/attr_fix.yml, Level 1):
    // Water vs Fire = 150 (Water strong vs Fire), Fire vs Water = 90 (Fire weak vs Water)
    let ratio = attr_fix_multiplier(Element::Water, Element::Fire);
    assert_eq!(ratio, 150, "Water vs Fire sollte 150 (150%) sein");

    let ratio = attr_fix_multiplier(Element::Fire, Element::Water);
    assert_eq!(ratio, 90, "Fire vs Water sollte 90 (90%) sein");

    let ratio = attr_fix_multiplier(Element::Fire, Element::Earth);
    assert_eq!(ratio, 150, "Fire vs Earth sollte 150 (150%) sein");

    let ratio = attr_fix_multiplier(Element::Fire, Element::Fire);
    assert_eq!(ratio, 25, "Fire vs Fire sollte 25 (25%) sein");

    // Neutral vs all: 100% (100 per-cent)
    let ratio = attr_fix_multiplier(Element::Neutral, Element::Neutral);
    assert_eq!(ratio, 100, "Neutral vs Neutral sollte 100 (100%) sein");

    // Holy vs Undead: 125% (re/attr_fix.yml Level 1)
    let ratio = attr_fix_multiplier(Element::Holy, Element::Undead);
    assert_eq!(ratio, 125, "Holy vs Undead sollte 125 (125%) sein");

    // Dark vs Holy: 125% (re/attr_fix.yml Level 1)
    let ratio = attr_fix_multiplier(Element::Dark, Element::Holy);
    assert_eq!(ratio, 125, "Dark vs Holy sollte 125 (125%) sein");
}

// ---------------------------------------------------------------------------
// Test 6: CZ_USE_ITEM — Verbrauchs-Item Script-Ausführung
// ---------------------------------------------------------------------------

#[test]
fn final4a_cz_use_item_script_execution() {
    let engine = ItemBonusEngine::new();
    let entity = EntityId(200);

    // Trank (Red Potion ID 701): heilt HP/SP
    let result = engine.execute_use_item_script(entity, 701, " healpc 100,100; ");
    assert!(result.is_some());
    let effect = result.unwrap();
    assert!(effect.contains("701"), "Effekt sollte Item-ID enthalten");
    assert!(effect.contains("consumed"), "Effekt sollte Konsumierung bestätigen");

    // Teleport (Butterfly Wing ID 10002)
    let result = engine.execute_use_item_script(entity, 10002, " warp; ");
    assert!(result.is_some());
    let effect = result.unwrap();
    assert!(effect.contains("10002"), "Teleport-Item sollte erkannt werden");
}

// ---------------------------------------------------------------------------
// Test 7: AggregateBonuses — Summierung über mehrere Items
// ---------------------------------------------------------------------------

#[test]
fn final4a_aggregate_bonuses_multiple_items() {
    let mut engine = ItemBonusEngine::new();
    let entity = EntityId(300);

    // Waffe: +50 ATK, +10 Crit
    let weapon = ItemBonusSet {
        bonus: ItemBonus {
            b_base_atk: 50,
            b_critical: 10,
            ..Default::default()
        },
        ..Default::default()
    };

    // Rüstung: +500 MaxHP, +20 Def
    let armor = ItemBonusSet {
        bonus: ItemBonus {
            b_max_hp: 500,
            b_def: 20,
            ..Default::default()
        },
        ..Default::default()
    };

    // Accessoire: +50 MaxSP, +10 Hit
    let accessory = ItemBonusSet {
        bonus: ItemBonus {
            b_max_sp: 50,
            b_hit: 10,
            ..Default::default()
        },
        ..Default::default()
    };

    engine.apply_item_bonus(entity, 0, &weapon);
    engine.apply_item_bonus(entity, 1, &armor);
    engine.apply_item_bonus(entity, 2, &accessory);

    let agg = engine.get_bonuses(entity);
    assert_eq!(agg.bonus.b_base_atk, 50);
    assert_eq!(agg.bonus.b_critical, 10);
    assert_eq!(agg.bonus.b_max_hp, 500);
    assert_eq!(agg.bonus.b_def, 20);
    assert_eq!(agg.bonus.b_max_sp, 50);
    assert_eq!(agg.bonus.b_hit, 10);

    // Remove weapon -> ATK and Crit should be gone
    engine.remove_item_bonus(entity, 0);
    let agg = engine.get_bonuses(entity);
    assert_eq!(agg.bonus.b_base_atk, 0);
    assert_eq!(agg.bonus.b_critical, 0);
    assert_eq!(agg.bonus.b_max_hp, 500); // Armor still equipped
    assert_eq!(agg.bonus.b_max_sp, 50); // Accessory still equipped
}

// ---------------------------------------------------------------------------
// Test 8: BattleFormula mit Element-Fix in Schadensberechnung
// ---------------------------------------------------------------------------

#[test]
fn final4a_battle_formula_element_fix_in_damage() {
    let formula = BattleFormula::new(BattleConfig {
        renewal: true,
        ..Default::default()
    });

    use rathena_map::battle_formula::PhysicalDamageParams;

    let base = PhysicalDamageParams {
        atk: 200,
        atk2: 0,
        dex: 0,
        agi: 0,
        str: 100,
        luk: 0,
        base_level: 100,
        weapon_type: 0,
        target_def: 20,
        target_def2: 10,
        target_size: 1,
        weapon_size_mod_pct: 100,
        is_critical: false,
        renewal: true,
        skill_ratio_pct: 100,
        add_damage: 0,
        left_handed: false,
        gvg_bg: false,
        atk_ele: Element::Fire,
        def_ele: Element::Neutral,
        target_race: Race::None,
        card_race_bonus: 0,
        card_size_bonus: 0,
        card_ele_bonus: 0,
        left_hand_atk: 0,
        right_hand_atk: 0,
        refine_level: 0,
    };

    let damage_neutral = formula
        .calc_physical_damage_detailed_api(base)
        .expect("Damage calc should succeed");

    // Fire vs Water: 150% (Fire strong vs Water in rAthena)
    let vs_water = PhysicalDamageParams {
        def_ele: Element::Water,
        ..base
    };
    let damage_water = formula
        .calc_physical_damage_detailed_api(vs_water)
        .expect("Damage calc should succeed");

    // Fire vs Earth: 100% (same as neutral)
    let vs_earth = PhysicalDamageParams {
        def_ele: Element::Earth,
        ..base
    };
    let damage_earth = formula
        .calc_physical_damage_detailed_api(vs_earth)
        .expect("Damage calc should succeed");

    // rAthena attr_fix.yml (re/Level 1): Fire vs Water = 90% (weak), Fire vs Earth = 150% (strong)
    assert!(
        damage_water < damage_neutral,
        "Fire vs Water ({}) sollte weniger Schaden als vs Neutral ({}) machen (90% Fix)",
        damage_water,
        damage_neutral
    );
    assert!(
        damage_earth > damage_neutral,
        "Fire vs Earth ({}) sollte mehr Schaden als vs Neutral ({}) machen (150% Fix)",
        damage_earth,
        damage_neutral
    );
}

// ---------------------------------------------------------------------------
// Test 9: Pre-RE Crit = 2x, Renewal Crit = 140% (1.4x) — Paritätsprüfung
// ---------------------------------------------------------------------------

#[test]
fn final4a_critical_hit_parity() {
    let formula_pre = BattleFormula::new(BattleConfig {
        renewal: false,
        ..Default::default()
    });
    let formula_re = BattleFormula::new(BattleConfig {
        renewal: true,
        ..Default::default()
    });

    let params_pre = DamageCalcParams {
        attacker_atk: 100,
        attacker_hit: 100,
        target_def: 0,
        target_flee: 1,
        attacker_level: 50,
        target_level: 50,
        weapon_size_mod: 1.0,
        target_size_mod: 1.0,
        is_critical: false,
    };

    let normal_pre = formula_pre.calc_physical_damage(params_pre).damage;

    let params_crit = DamageCalcParams {
        is_critical: true,
        ..params_pre
    };

    let crit_pre = formula_pre.calc_physical_damage(params_crit).damage;

    // Pre-RE: Crit nutzt atkmax statt Durchschnitt, dann verdoppelt → effektiver Faktor vs. Normal-Schaden
    // atkmin=80, atkmax=120, avg=100 → atkmax/avg = 1.2, dann *2 = 2.4x effektiv
    assert!(
        crit_pre > normal_pre,
        "Pre-RE Crit ({}) sollte mehr Schaden als Normal ({}) machen",
        crit_pre,
        normal_pre
    );
    // Verhältnis sollte ~2.4x sein (atkmax/avg * 2)
    let ratio = crit_pre as f64 / normal_pre as f64;
    assert!(
        (ratio - 2.4).abs() < 0.1,
        "Pre-RE Crit-Verhältnis sollte ~2.4x sein, ist {}x",
        ratio
    );

    // Renewal: Crit nutzt atkmax statt Durchschnitt, dann *1.4 → effektiver Faktor 1.68x
    let normal_re = formula_re.calc_physical_damage(params_pre).damage;
    let crit_re = formula_re.calc_physical_damage(params_crit).damage;
    let ratio_re = crit_re as f64 / normal_re as f64;
    assert!(
        crit_re > normal_re,
        "Renewal Crit ({}) sollte mehr Schaden als Normal ({}) machen",
        crit_re,
        normal_re
    );
    assert!(
        (ratio_re - 1.68).abs() < 0.1,
        "Renewal Crit-Verhältnis sollte ~1.68x sein (atkmax/avg * 1.4), ist {}x",
        ratio_re
    );
}
