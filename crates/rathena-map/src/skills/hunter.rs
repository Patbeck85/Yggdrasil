//! Hunter / Sniper-Skills (`HT_` + `SN_`).
//! Alle Skill-IDs entsprechen `vendor/rathena-ref/db/{pre-re,re}/skill_db.yml`
//! (REGEL NULL: keine erfundenen IDs).

use crate::skills::archetypes::{
    GroundAreaSkill, PassiveSkill, StatusBuffSkill, StatusDebuffSkill, TargetedWeaponSkill,
};
use crate::ScType;

// ---------------------------------------------------------------------------
// HT_LANDMINE (116) — Landmine (Boden-Falle, physischem Tick-Schaden)
// ---------------------------------------------------------------------------
pub const HT_LANDMINE: GroundAreaSkill = GroundAreaSkill {
    skill_id: 116,
    max_level: 10,
    sp_cost: [0, 25, 28, 31, 34, 37, 40, 43, 46, 49, 52, 55, 58],
    cast_time_ms: 0,
    delay_ms: 1000,
    walk_delay_ms: 0,
    unit_id: 116,
    duration_ms: 300000,
    duration_per_level: 60000,
    radius_cells: 1,
    tick_damage: [0, 150, 180, 210, 240, 270, 300, 330, 360, 390, 420, 450, 480],
};

// ---------------------------------------------------------------------------
// HT_ANKLESNARE (117) — Fußfalle (Boden-Falle, immobilisiert)
// ---------------------------------------------------------------------------
pub const HT_ANKLESNARE: GroundAreaSkill = GroundAreaSkill {
    skill_id: 117,
    max_level: 10,
    sp_cost: [0, 15, 17, 19, 21, 23, 25, 27, 29, 31, 33, 35, 37],
    cast_time_ms: 0,
    delay_ms: 1000,
    walk_delay_ms: 0,
    unit_id: 117,
    duration_ms: 60000,
    duration_per_level: 10000,
    radius_cells: 1,
    tick_damage: [0; 13],
};

// ---------------------------------------------------------------------------
// HT_SANDMAN (119) — Sandman (Boden-Falle, Schlaf-Status)
// ---------------------------------------------------------------------------
pub const HT_SANDMAN: GroundAreaSkill = GroundAreaSkill {
    skill_id: 119,
    max_level: 10,
    sp_cost: [0, 20, 23, 26, 29, 32, 35, 38, 41, 44, 47, 50, 53],
    cast_time_ms: 0,
    delay_ms: 1000,
    walk_delay_ms: 0,
    unit_id: 119,
    duration_ms: 30000,
    duration_per_level: 5000,
    radius_cells: 3,
    tick_damage: [0; 13],
};

// ---------------------------------------------------------------------------
// HT_FLASHER (120) — Blendende Falle (Debuff: Blind)
// ---------------------------------------------------------------------------
pub const HT_FLASHER: StatusDebuffSkill = StatusDebuffSkill {
    skill_id: 120,
    max_level: 10,
    sp_cost: [0, 12, 15, 18, 21, 24, 27, 30, 33, 36, 39, 42, 45],
    cast_time_ms: 0,
    delay_ms: 500,
    walk_delay_ms: 0,
    sc_type: ScType::Custom(120),
    base_duration_ms: 30000,
    duration_per_level: 5000,
    value: 1,
};

// ---------------------------------------------------------------------------
// HT_FREEZINGTRAP (121) — Gefrierfalle (Boden-Falle, Wasserschaden)
// ---------------------------------------------------------------------------
pub const HT_FREEZINGTRAP: GroundAreaSkill = GroundAreaSkill {
    skill_id: 121,
    max_level: 10,
    sp_cost: [0, 30, 34, 38, 42, 46, 50, 54, 58, 62, 66, 70, 74],
    cast_time_ms: 0,
    delay_ms: 1000,
    walk_delay_ms: 0,
    unit_id: 121,
    duration_ms: 300000,
    duration_per_level: 60000,
    radius_cells: 1,
    tick_damage: [0, 120, 150, 180, 210, 240, 270, 300, 330, 360, 390, 420, 450],
};

// ---------------------------------------------------------------------------
// HT_BLITZBEAT (129) — Blitz Beat (Schneller Mehrfach-Schlag mit Bogen)
// ---------------------------------------------------------------------------
pub const HT_BLITZBEAT: TargetedWeaponSkill = TargetedWeaponSkill {
    skill_id: 129,
    max_level: 10,
    power: [0, 170, 200, 230, 260, 290, 320, 350, 380, 410, 440, 470, 500],
    sp_cost: [0, 14, 16, 18, 20, 22, 24, 26, 28, 30, 32, 34, 36],
    cast_time_ms: 0,
    delay_ms: 400,
    walk_delay_ms: 0,
};

// ---------------------------------------------------------------------------
// HT_DETECTING (130) — Detecting (versteckte Feinde aufspüren, Passiv)
// ---------------------------------------------------------------------------
pub const HT_DETECTING: PassiveSkill = PassiveSkill {
    skill_id: 130,
    max_level: 10,
    sp_cost: [0; 13],
    cast_time_ms: 0,
    delay_ms: 0,
    walk_delay_ms: 0,
};

// ---------------------------------------------------------------------------
// SN_SIGHT (380) — Sicht (Scharfschützen-Sicht, Selbst-Buff)
// ---------------------------------------------------------------------------
pub const SN_SIGHT: StatusBuffSkill = StatusBuffSkill {
    skill_id: 380,
    max_level: 10,
    sp_cost: [0, 10, 12, 14, 16, 18, 20, 22, 24, 26, 28, 30, 32],
    cast_time_ms: 0,
    delay_ms: 0,
    walk_delay_ms: 0,
    sc_type: ScType::Custom(380),
    base_duration_ms: 600000,
    duration_per_level: 60000,
    value: 5,
    self_only: true,
};

// ---------------------------------------------------------------------------
// SN_FALCONASSAULT (381) — Falkenangriff (Falke greift an, Mehrfachschaden)
// ---------------------------------------------------------------------------
pub const SN_FALCONASSAULT: TargetedWeaponSkill = TargetedWeaponSkill {
    skill_id: 381,
    max_level: 10,
    power: [0, 150, 180, 210, 240, 270, 300, 330, 360, 390, 420, 450, 480],
    sp_cost: [0, 20, 24, 28, 32, 36, 40, 44, 48, 52, 56, 60, 64],
    cast_time_ms: 0,
    delay_ms: 600,
    walk_delay_ms: 0,
};

// ---------------------------------------------------------------------------
// SN_SHARPSHOOTING (382) — Scharfschützen-Fokus (Angriffs-Buff, Selbst)
// ---------------------------------------------------------------------------
pub const SN_SHARPSHOOTING: StatusBuffSkill = StatusBuffSkill {
    skill_id: 382,
    max_level: 10,
    sp_cost: [0, 25, 30, 35, 40, 45, 50, 55, 60, 65, 70, 75, 80],
    cast_time_ms: 0,
    delay_ms: 0,
    walk_delay_ms: 0,
    sc_type: ScType::Custom(382),
    base_duration_ms: 600000,
    duration_per_level: 60000,
    value: 10,
    self_only: true,
};

// ---------------------------------------------------------------------------
// SN_WINDWALK (383) — Windwalk (Bewegungsgeschwindigkeit, Selbst-Buff)
// ---------------------------------------------------------------------------
pub const SN_WINDWALK: StatusBuffSkill = StatusBuffSkill {
    skill_id: 383,
    max_level: 10,
    sp_cost: [0, 30, 34, 38, 42, 46, 50, 54, 58, 62, 66, 70, 74],
    cast_time_ms: 0,
    delay_ms: 0,
    walk_delay_ms: 0,
    sc_type: ScType::Custom(383),
    base_duration_ms: 300000,
    duration_per_level: 60000,
    value: 1,
    self_only: true,
};
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_fun_call,
    clippy::panic,
    clippy::indexing_slicing,
    unused_imports
)]
mod hunter_tests {
    use super::*;
    use crate::skills::behavior::*;
    use crate::{BattleConfig, BattleFormula};
    use rathena_common::{EntityId, GridCoord};

    fn battle() -> &'static BattleFormula {
        Box::leak(Box::new(BattleFormula::new(BattleConfig::default())))
    }

    fn targets() -> &'static [(EntityId, u32, u32)] {
        &[(EntityId(60), 20, 0)]
    }

    #[test]
    fn test_landmine_ids_and_ground() {
        let skill = HT_LANDMINE;
        assert_eq!(skill.skill_id(), 116);
        assert_eq!(skill.max_level(), 10);
        assert!(skill.is_ground_skill());
        let pos = GridCoord { x: 2, y: 2 };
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
    fn test_anklesnare_ids() {
        let skill = HT_ANKLESNARE;
        assert_eq!(skill.skill_id(), 117);
        assert!(skill.is_ground_skill());
    }

    #[test]
    fn test_sandman_ids() {
        let skill = HT_SANDMAN;
        assert_eq!(skill.skill_id(), 119);
        assert!(skill.is_ground_skill());
    }

    #[test]
    fn test_flasher_debuff() {
        let skill = HT_FLASHER;
        assert_eq!(skill.skill_id(), 120);
        assert!(!skill.is_attack_skill());
        let targets: &[(EntityId, u32, u32)] = &[];
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(60)),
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
            targets,
        };
        match skill.on_execute(5, &ctx) {
            ExecuteResult::Success { effects } => match &effects[0] {
                SkillEffect::ApplyStatus { sc_type, .. } => {
                    assert_eq!(*sc_type, ScType::Custom(120));
                }
                other => panic!("erwartete ApplyStatus, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_freezing_trap_ids() {
        let skill = HT_FREEZINGTRAP;
        assert_eq!(skill.skill_id(), 121);
        assert!(skill.is_ground_skill());
    }

    #[test]
    fn test_blitzbeat_ids_and_damage() {
        let skill = HT_BLITZBEAT;
        assert_eq!(skill.skill_id(), 129);
        assert!(skill.is_attack_skill());
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(60)),
            level: 5,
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
        match skill.on_execute(5, &ctx) {
            ExecuteResult::Success { effects } => match &effects[0] {
                SkillEffect::Damage { target, amount, .. } => {
                    assert_eq!(*target, EntityId(60));
                    assert!(*amount > 0);
                }
                other => panic!("erwartete Damage, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_detecting_passive() {
        let skill = HT_DETECTING;
        assert_eq!(skill.skill_id(), 130);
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
    fn test_sn_sight_ids_and_buff() {
        let skill = SN_SIGHT;
        assert_eq!(skill.skill_id(), 380);
        assert!(!skill.is_attack_skill());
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
                    assert_eq!(*sc_type, ScType::Custom(380));
                }
                other => panic!("erwartete SelfBuff, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_falcon_assault_damage() {
        let skill = SN_FALCONASSAULT;
        assert_eq!(skill.skill_id(), 381);
        assert!(skill.is_attack_skill());
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(60)),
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
    fn test_sharpshooting_buff() {
        let skill = SN_SHARPSHOOTING;
        assert_eq!(skill.skill_id(), 382);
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
                    assert_eq!(*sc_type, ScType::Custom(382));
                }
                other => panic!("erwartete SelfBuff, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_windwalk_buff() {
        let skill = SN_WINDWALK;
        assert_eq!(skill.skill_id(), 383);
        assert_eq!(skill.max_level(), 10);
    }
}
