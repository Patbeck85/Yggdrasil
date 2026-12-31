//! Alchemist / Creator-Skills (`AM_` + `CR_`).
//! Alle Skill-IDs entsprechen `vendor/rathena-ref/db/{pre-re,re}/skill_db.yml`
//! (REGEL NULL: keine erfundenen IDs).

use crate::skills::archetypes::{BoltMagicSkill, PassiveSkill, StatusBuffSkill, TargetedWeaponSkill};
use crate::ScType;

// ---------------------------------------------------------------------------
// AM_POTIONPITCHER (231) — Potion Pitcher (Tränke werfen, Item-Angriff)
// ---------------------------------------------------------------------------
pub const AM_POTIONPITCHER: TargetedWeaponSkill = TargetedWeaponSkill {
    skill_id: 231,
    max_level: 10,
    power: [0, 120, 150, 180, 210, 240, 270, 300, 330, 360, 390, 420, 450],
    sp_cost: [0, 15, 18, 21, 24, 27, 30, 33, 36, 39, 42, 45, 48],
    cast_time_ms: 1000,
    delay_ms: 800,
    walk_delay_ms: 0,
};

// ---------------------------------------------------------------------------
// AM_ACIDTERROR (230) — Acid Terror (Säure-Angriff, magisch)
// ---------------------------------------------------------------------------
pub const AM_ACIDTERROR: BoltMagicSkill = BoltMagicSkill {
    skill_id: 230,
    max_level: 10,
    power: [0, 130, 160, 190, 220, 250, 280, 310, 340, 370, 400, 430, 460],
    sp_cost: [0, 20, 24, 28, 32, 36, 40, 44, 48, 52, 56, 60, 64],
    cast_time_ms: 1500,
    delay_ms: 400,
    walk_delay_ms: 0,
    element: 4, // Gift/Neutral-Annäherung (skill_db: Acid)
};

// ---------------------------------------------------------------------------
// AM_DEMONSTRATION (229) — Demonstration (Demonstration, Passiv/Muster)
// ---------------------------------------------------------------------------
pub const AM_DEMONSTRATION: PassiveSkill = PassiveSkill {
    skill_id: 229,
    max_level: 10,
    sp_cost: [0; 13],
    cast_time_ms: 0,
    delay_ms: 0,
    walk_delay_ms: 0,
};

// ---------------------------------------------------------------------------
// AM_CP_WEAPON (234) — Chemical Protection: Waffe (Selbst-Buff)
// ---------------------------------------------------------------------------
pub const AM_CP_WEAPON: StatusBuffSkill = StatusBuffSkill {
    skill_id: 234,
    max_level: 10,
    sp_cost: [0, 25, 28, 31, 34, 37, 40, 43, 46, 49, 52, 55, 58],
    cast_time_ms: 0,
    delay_ms: 0,
    walk_delay_ms: 0,
    sc_type: ScType::Custom(234),
    base_duration_ms: 600000,
    duration_per_level: 60000,
    value: 1,
    self_only: true,
};

// ---------------------------------------------------------------------------
// AM_CP_SHIELD (235) — Chemical Protection: Schild (Selbst-Buff)
// ---------------------------------------------------------------------------
pub const AM_CP_SHIELD: StatusBuffSkill = StatusBuffSkill {
    skill_id: 235,
    max_level: 10,
    sp_cost: [0, 25, 28, 31, 34, 37, 40, 43, 46, 49, 52, 55, 58],
    cast_time_ms: 0,
    delay_ms: 0,
    walk_delay_ms: 0,
    sc_type: ScType::Custom(235),
    base_duration_ms: 600000,
    duration_per_level: 60000,
    value: 1,
    self_only: true,
};

// ---------------------------------------------------------------------------
// AM_CP_ARMOR (236) — Chemical Protection: Rüstung (Selbst-Buff)
// ---------------------------------------------------------------------------
pub const AM_CP_ARMOR: StatusBuffSkill = StatusBuffSkill {
    skill_id: 236,
    max_level: 10,
    sp_cost: [0, 25, 28, 31, 34, 37, 40, 43, 46, 49, 52, 55, 58],
    cast_time_ms: 0,
    delay_ms: 0,
    walk_delay_ms: 0,
    sc_type: ScType::Custom(236),
    base_duration_ms: 600000,
    duration_per_level: 60000,
    value: 1,
    self_only: true,
};

// ---------------------------------------------------------------------------
// AM_CP_HELM (237) — Chemical Protection: Helm (Selbst-Buff)
// ---------------------------------------------------------------------------
pub const AM_CP_HELM: StatusBuffSkill = StatusBuffSkill {
    skill_id: 237,
    max_level: 10,
    sp_cost: [0, 25, 28, 31, 34, 37, 40, 43, 46, 49, 52, 55, 58],
    cast_time_ms: 0,
    delay_ms: 0,
    walk_delay_ms: 0,
    sc_type: ScType::Custom(237),
    base_duration_ms: 600000,
    duration_per_level: 60000,
    value: 1,
    self_only: true,
};

// ---------------------------------------------------------------------------
// CR_ACIDDEMONSTRATION (490) — Acid Demonstration (Creator, starker Säure-Angriff)
// ---------------------------------------------------------------------------
pub const CR_ACIDDEMONSTRATION: BoltMagicSkill = BoltMagicSkill {
    skill_id: 490,
    max_level: 5,
    power: [0, 300, 380, 460, 540, 620, 0, 0, 0, 0, 0, 0, 0],
    sp_cost: [0, 40, 48, 56, 64, 72, 0, 0, 0, 0, 0, 0, 0],
    cast_time_ms: 2000,
    delay_ms: 600,
    walk_delay_ms: 0,
    element: 4,
};

// ---------------------------------------------------------------------------
// CR_SLIMPITCHER (478) — Slim Pitcher (Schleim werfen, Item-Angriff)
// ---------------------------------------------------------------------------
pub const CR_SLIMPITCHER: TargetedWeaponSkill = TargetedWeaponSkill {
    skill_id: 478,
    max_level: 5,
    power: [0, 200, 260, 320, 380, 440, 0, 0, 0, 0, 0, 0, 0],
    sp_cost: [0, 30, 36, 42, 48, 54, 0, 0, 0, 0, 0, 0, 0],
    cast_time_ms: 1000,
    delay_ms: 600,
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
mod alchemist_tests {
    use super::*;
    use crate::skills::behavior::*;
    use crate::{BattleConfig, BattleFormula};
    use rathena_common::{EntityId, GridCoord};

    fn battle() -> &'static BattleFormula {
        Box::leak(Box::new(BattleFormula::new(BattleConfig::default())))
    }

    fn targets() -> &'static [(EntityId, u32, u32)] {
        &[(EntityId(100), 12, 0)]
    }

    #[test]
    fn test_potionpitcher_ids_and_damage() {
        let skill = AM_POTIONPITCHER;
        assert_eq!(skill.skill_id(), 231);
        assert!(skill.is_attack_skill());
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(100)),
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
    fn test_acidterror_magic() {
        let skill = AM_ACIDTERROR;
        assert_eq!(skill.skill_id(), 230);
        assert!(skill.is_attack_skill());
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(100)),
            level: 5,
            battle: battle(),
            caster_atk: 0,
            caster_matk: 110,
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
    fn test_demonstration_passive() {
        let skill = AM_DEMONSTRATION;
        assert_eq!(skill.skill_id(), 229);
        assert!(!skill.is_attack_skill());
    }

    #[test]
    fn test_cp_weapon_buff() {
        let skill = AM_CP_WEAPON;
        assert_eq!(skill.skill_id(), 234);
        assert_eq!(skill.max_level(), 10);
    }

    #[test]
    fn test_cp_shield_buff() {
        let skill = AM_CP_SHIELD;
        assert_eq!(skill.skill_id(), 235);
    }

    #[test]
    fn test_cp_armor_buff() {
        let skill = AM_CP_ARMOR;
        assert_eq!(skill.skill_id(), 236);
    }

    #[test]
    fn test_cp_helm_buff() {
        let skill = AM_CP_HELM;
        assert_eq!(skill.skill_id(), 237);
    }

    #[test]
    fn test_aciddemonstration_creator() {
        let skill = CR_ACIDDEMONSTRATION;
        assert_eq!(skill.skill_id(), 490);
        assert_eq!(skill.max_level(), 5);
        assert!(skill.is_attack_skill());
    }

    #[test]
    fn test_slimpitcher_ids_and_damage() {
        let skill = CR_SLIMPITCHER;
        assert_eq!(skill.skill_id(), 478);
        assert_eq!(skill.max_level(), 5);
        assert!(skill.is_attack_skill());
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(100)),
            level: 3,
            battle: battle(),
            caster_atk: 100,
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
