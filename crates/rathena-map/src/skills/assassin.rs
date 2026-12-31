//! Assassin / Assassin-Cross-Skills (`AS_` + `ASC_`).
//! Alle Skill-IDs entsprechen `vendor/rathena-ref/db/{pre-re,re}/skill_db.yml`
//! (REGEL NULL: keine erfundenen IDs).

use crate::skills::archetypes::{GroundAreaSkill, StatusBuffSkill, TargetedWeaponSkill};
use crate::ScType;

// ---------------------------------------------------------------------------
// AS_CLOAKING (135) — Cloaking (Unsichtbarkeit, Selbst-Buff)
// ---------------------------------------------------------------------------
pub const AS_CLOAKING: StatusBuffSkill = StatusBuffSkill {
    skill_id: 135,
    max_level: 10,
    sp_cost: [0, 20, 25, 30, 35, 40, 45, 50, 55, 60, 65, 70, 75],
    cast_time_ms: 0,
    delay_ms: 0,
    walk_delay_ms: 0,
    sc_type: ScType::Custom(135),
    base_duration_ms: 300000,
    duration_per_level: 60000,
    value: 1,
    self_only: true,
};

// ---------------------------------------------------------------------------
// AS_SONICBLOW (136) — Sonic Blow (schnelle Mehrfachstiche)
// ---------------------------------------------------------------------------
pub const AS_SONICBLOW: TargetedWeaponSkill = TargetedWeaponSkill {
    skill_id: 136,
    max_level: 10,
    power: [0, 100, 115, 130, 145, 160, 175, 190, 205, 220, 235, 250, 265],
    sp_cost: [0, 10, 12, 14, 16, 18, 20, 22, 24, 26, 28, 30, 32],
    cast_time_ms: 0,
    delay_ms: 500,
    walk_delay_ms: 0,
};

// ---------------------------------------------------------------------------
// AS_GRIMTOOTH (137) — Grimtooth (Wurfstern, physischem Schaden)
// ---------------------------------------------------------------------------
pub const AS_GRIMTOOTH: TargetedWeaponSkill = TargetedWeaponSkill {
    skill_id: 137,
    max_level: 10,
    power: [0, 150, 180, 210, 240, 270, 300, 330, 360, 390, 420, 450, 480],
    sp_cost: [0, 15, 18, 21, 24, 27, 30, 33, 36, 39, 42, 45, 48],
    cast_time_ms: 0,
    delay_ms: 600,
    walk_delay_ms: 0,
};

// ---------------------------------------------------------------------------
// AS_VENOMDUST (140) — Venom Dust (Giftwolke, Boden-Fläche)
// ---------------------------------------------------------------------------
pub const AS_VENOMDUST: GroundAreaSkill = GroundAreaSkill {
    skill_id: 140,
    max_level: 10,
    sp_cost: [0, 25, 29, 33, 37, 41, 45, 49, 53, 57, 61, 65, 69],
    cast_time_ms: 1000,
    delay_ms: 800,
    walk_delay_ms: 0,
    unit_id: 140,
    duration_ms: 60000,
    duration_per_level: 10000,
    radius_cells: 3,
    tick_damage: [0, 30, 40, 50, 60, 70, 80, 90, 100, 110, 120, 130, 140],
};

// ---------------------------------------------------------------------------
// ASC_EDP (378) — Enchant Deadly Poison (Waffe vergiften, Selbst-Buff)
// ---------------------------------------------------------------------------
pub const ASC_EDP: StatusBuffSkill = StatusBuffSkill {
    skill_id: 378,
    max_level: 1,
    sp_cost: [0, 40, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    cast_time_ms: 0,
    delay_ms: 0,
    walk_delay_ms: 0,
    sc_type: ScType::Custom(378),
    base_duration_ms: 300000,
    duration_per_level: 0,
    value: 1,
    self_only: true,
};

// ---------------------------------------------------------------------------
// ASC_BREAKER (379) — Breaker (Rüstung/Waffe zerstören, Angriff)
// ---------------------------------------------------------------------------
pub const ASC_BREAKER: TargetedWeaponSkill = TargetedWeaponSkill {
    skill_id: 379,
    max_level: 10,
    power: [0, 200, 240, 280, 320, 360, 400, 440, 480, 520, 560, 600, 640],
    sp_cost: [0, 30, 34, 38, 42, 46, 50, 54, 58, 62, 66, 70, 74],
    cast_time_ms: 0,
    delay_ms: 800,
    walk_delay_ms: 0,
};

// ---------------------------------------------------------------------------
// ASC_METEORASSAULT (406) — Meteor Assault (Fallender Meteorschlag)
// ---------------------------------------------------------------------------
pub const ASC_METEORASSAULT: TargetedWeaponSkill = TargetedWeaponSkill {
    skill_id: 406,
    max_level: 5,
    power: [0, 350, 450, 550, 650, 750, 0, 0, 0, 0, 0, 0, 0],
    sp_cost: [0, 50, 58, 66, 74, 82, 0, 0, 0, 0, 0, 0, 0],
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
mod assassin_tests {
    use super::*;
    use crate::skills::behavior::*;
    use crate::{BattleConfig, BattleFormula};
    use rathena_common::{EntityId, GridCoord};

    fn battle() -> &'static BattleFormula {
        Box::leak(Box::new(BattleFormula::new(BattleConfig::default())))
    }

    fn targets() -> &'static [(EntityId, u32, u32)] {
        &[(EntityId(110), 8, 0)]
    }

    #[test]
    fn test_cloaking_selfbuff() {
        let skill = AS_CLOAKING;
        assert_eq!(skill.skill_id(), 135);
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
                    assert_eq!(*sc_type, ScType::Custom(135));
                }
                other => panic!("erwartete SelfBuff, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_sonicblow_damage() {
        let skill = AS_SONICBLOW;
        assert_eq!(skill.skill_id(), 136);
        assert!(skill.is_attack_skill());
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(110)),
            level: 5,
            battle: battle(),
            caster_atk: 90,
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
    fn test_grimtooth_damage() {
        let skill = AS_GRIMTOOTH;
        assert_eq!(skill.skill_id(), 137);
        assert!(skill.is_attack_skill());
    }

    #[test]
    fn test_venomdust_ground() {
        let skill = AS_VENOMDUST;
        assert_eq!(skill.skill_id(), 140);
        assert!(skill.is_ground_skill());
        let pos = GridCoord { x: 6, y: 6 };
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Position(pos),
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
            targets: &[],
        };
        match skill.on_execute(5, &ctx) {
            ExecuteResult::Success { effects } => match &effects[0] {
                SkillEffect::CreateGroundUnit { center, .. } => assert_eq!(*center, pos),
                other => panic!("erwartete CreateGroundUnit, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_edp_selfbuff() {
        let skill = ASC_EDP;
        assert_eq!(skill.skill_id(), 378);
        assert_eq!(skill.max_level(), 1);
    }

    #[test]
    fn test_breaker_damage() {
        let skill = ASC_BREAKER;
        assert_eq!(skill.skill_id(), 379);
        assert!(skill.is_attack_skill());
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(110)),
            level: 5,
            battle: battle(),
            caster_atk: 110,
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
    fn test_meteoraassault_damage() {
        let skill = ASC_METEORASSAULT;
        assert_eq!(skill.skill_id(), 406);
        assert_eq!(skill.max_level(), 5);
        assert!(skill.is_attack_skill());
    }
}
