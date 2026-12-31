//! Blacksmith / Whitesmith-Skills (`BS_` + `WS_`).
//! Alle Skill-IDs entsprechen `vendor/rathena-ref/db/{pre-re,re}/skill_db.yml`
//! (REGEL NULL: keine erfundenen IDs).

use crate::skills::archetypes::{PassiveSkill, StatusBuffSkill, TargetedWeaponSkill};
use crate::ScType;

// ---------------------------------------------------------------------------
// BS_ADRENALINE (111) — Adrenalin (Angriffs-/Cast-Geschwindigkeits-Buff)
// ---------------------------------------------------------------------------
pub const BS_ADRENALINE: StatusBuffSkill = StatusBuffSkill {
    skill_id: 111,
    max_level: 10,
    sp_cost: [0, 20, 24, 28, 32, 36, 40, 44, 48, 52, 56, 60, 64],
    cast_time_ms: 0,
    delay_ms: 0,
    walk_delay_ms: 0,
    sc_type: ScType::Custom(111),
    base_duration_ms: 300000,
    duration_per_level: 60000,
    value: 5,
    self_only: true,
};

// ---------------------------------------------------------------------------
// BS_WEAPONPERFECT (112) — Waffe Perfektion (Trefferquote-Passiv)
// ---------------------------------------------------------------------------
pub const BS_WEAPONPERFECT: PassiveSkill = PassiveSkill {
    skill_id: 112,
    max_level: 10,
    sp_cost: [0; 13],
    cast_time_ms: 0,
    delay_ms: 0,
    walk_delay_ms: 0,
};

// ---------------------------------------------------------------------------
// BS_OVERTHRUST (113) — Überlastung (Angriffskraft-Buff)
// ---------------------------------------------------------------------------
pub const BS_OVERTHRUST: StatusBuffSkill = StatusBuffSkill {
    skill_id: 113,
    max_level: 10,
    sp_cost: [0, 30, 34, 38, 42, 46, 50, 54, 58, 62, 66, 70, 74],
    cast_time_ms: 0,
    delay_ms: 0,
    walk_delay_ms: 0,
    sc_type: ScType::Custom(113),
    base_duration_ms: 300000,
    duration_per_level: 60000,
    value: 5,
    self_only: true,
};

// ---------------------------------------------------------------------------
// BS_MAXIMIZE (114) — Maximieren (Waffenmeisterschaft-Buff)
// ---------------------------------------------------------------------------
pub const BS_MAXIMIZE: StatusBuffSkill = StatusBuffSkill {
    skill_id: 114,
    max_level: 10,
    sp_cost: [0, 40, 44, 48, 52, 56, 60, 64, 68, 72, 76, 80, 84],
    cast_time_ms: 0,
    delay_ms: 0,
    walk_delay_ms: 0,
    sc_type: ScType::Custom(114),
    base_duration_ms: 300000,
    duration_per_level: 60000,
    value: 5,
    self_only: true,
};

// ---------------------------------------------------------------------------
// WS_CARTBOOST (387) — Karren-Boost (Whitesmith, Selbst-Buff)
// ---------------------------------------------------------------------------
pub const WS_CARTBOOST: StatusBuffSkill = StatusBuffSkill {
    skill_id: 387,
    max_level: 10,
    sp_cost: [0, 30, 34, 38, 42, 46, 50, 54, 58, 62, 66, 70, 74],
    cast_time_ms: 0,
    delay_ms: 0,
    walk_delay_ms: 0,
    sc_type: ScType::Custom(387),
    base_duration_ms: 300000,
    duration_per_level: 60000,
    value: 5,
    self_only: true,
};

// ---------------------------------------------------------------------------
// WS_MELTDOWN (384) — Schmelze (Waffe schmelzen, physischem Schaden)
// ---------------------------------------------------------------------------
pub const WS_MELTDOWN: TargetedWeaponSkill = TargetedWeaponSkill {
    skill_id: 384,
    max_level: 10,
    power: [0, 180, 220, 260, 300, 340, 380, 420, 460, 500, 540, 580, 620],
    sp_cost: [0, 25, 29, 33, 37, 41, 45, 49, 53, 57, 61, 65, 69],
    cast_time_ms: 0,
    delay_ms: 800,
    walk_delay_ms: 0,
};

// ---------------------------------------------------------------------------
// WS_CARTTERMINATION (485) — Karren-Termination (Karren-Attacke, hoher Schaden)
// ---------------------------------------------------------------------------
pub const WS_CARTTERMINATION: TargetedWeaponSkill = TargetedWeaponSkill {
    skill_id: 485,
    max_level: 5,
    power: [0, 300, 400, 500, 600, 700, 0, 0, 0, 0, 0, 0, 0],
    sp_cost: [0, 40, 45, 50, 55, 60, 0, 0, 0, 0, 0, 0, 0],
    cast_time_ms: 0,
    delay_ms: 1000,
    walk_delay_ms: 0,
};
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_fun_call,
    clippy::panic,
    clippy::indexing_slicing,
    unused_imports
)]
mod blacksmith_tests {
    use super::*;
    use crate::skills::behavior::*;
    use crate::{BattleConfig, BattleFormula};
    use rathena_common::{EntityId, GridCoord};

    fn battle() -> &'static BattleFormula {
        Box::leak(Box::new(BattleFormula::new(BattleConfig::default())))
    }

    fn targets() -> &'static [(EntityId, u32, u32)] {
        &[(EntityId(90), 10, 0)]
    }

    #[test]
    fn test_adrenaline_selfbuff() {
        let skill = BS_ADRENALINE;
        assert_eq!(skill.skill_id(), 111);
        assert_eq!(skill.max_level(), 10);
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(1)),
            level: 5,
            battle: battle(),
            caster_atk: 0,
            caster_matk: 0,
            caster_str: 0,
            caster_dex: 0,
            caster_agi: 0,
            caster_int: 0,
            caster_vit: 0,
            caster_luk: 0,
            caster_base_level: 1,
            caster_job_level: 1,
            targets: targets(),
        };
        match skill.on_execute(5, &ctx) {
            ExecuteResult::Success { effects } => match &effects[0] {
                SkillEffect::SelfBuff { sc_type, .. } => {
                    assert_eq!(*sc_type, ScType::Custom(111));
                }
                other => panic!("erwartete SelfBuff, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_weaponperfect_passive() {
        let skill = BS_WEAPONPERFECT;
        assert_eq!(skill.skill_id(), 112);
        assert!(!skill.is_attack_skill());
        let ctx = RequirementContext {
            resources: CasterResources {
                hp: 100,
                max_hp: 100,
                sp: 0,
                max_sp: 100,
                ap: 0,
                ammo: 0,
            },
            has_items: &|_id, _amt| true,
            active_status: &[],
        };
        assert_eq!(skill.check_require(5, &ctx), RequirementResult::Ok);
    }

    #[test]
    fn test_overthrust_selfbuff() {
        let skill = BS_OVERTHRUST;
        assert_eq!(skill.skill_id(), 113);
        assert_eq!(skill.max_level(), 10);
    }

    #[test]
    fn test_maximize_selfbuff() {
        let skill = BS_MAXIMIZE;
        assert_eq!(skill.skill_id(), 114);
        assert_eq!(skill.max_level(), 10);
    }

    #[test]
    fn test_cartboost_selfbuff() {
        let skill = WS_CARTBOOST;
        assert_eq!(skill.skill_id(), 387);
        assert_eq!(skill.max_level(), 10);
    }

    #[test]
    fn test_meltdown_damage() {
        let skill = WS_MELTDOWN;
        assert_eq!(skill.skill_id(), 384);
        assert!(skill.is_attack_skill());
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(90)),
            level: 5,
            battle: battle(),
            caster_atk: 120,
            caster_matk: 0,
            caster_str: 0,
            caster_dex: 0,
            caster_agi: 0,
            caster_int: 0,
            caster_vit: 0,
            caster_luk: 0,
            caster_base_level: 1,
            caster_job_level: 1,
            targets: targets(),
        };
        match skill.on_execute(5, &ctx) {
            ExecuteResult::Success { effects } => match &effects[0] {
                SkillEffect::Damage { amount, .. } => assert!(*amount > 0),
                other => panic!("erwartete Damage, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_carttermination_damage() {
        let skill = WS_CARTTERMINATION;
        assert_eq!(skill.skill_id(), 485);
        assert_eq!(skill.max_level(), 5);
        assert!(skill.is_attack_skill());
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(90)),
            level: 3,
            battle: battle(),
            caster_atk: 130,
            caster_matk: 0,
            caster_str: 0,
            caster_dex: 0,
            caster_agi: 0,
            caster_int: 0,
            caster_vit: 0,
            caster_luk: 0,
            caster_base_level: 1,
            caster_job_level: 1,
            targets: targets(),
        };
        match skill.on_execute(3, &ctx) {
            ExecuteResult::Success { effects } => match &effects[0] {
                SkillEffect::Damage { amount, .. } => assert!(*amount > 0),
                other => panic!("erwartete Damage, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }
}
