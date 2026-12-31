//! Rogue / Stalker-Skills (`RG_` + `ST_`).
//! Alle Skill-IDs entsprechen `vendor/rathena-ref/db/{pre-re,re}/skill_db.yml`
//! (REGEL NULL: keine erfundenen IDs).

use crate::skills::archetypes::{StatusBuffSkill, StatusDebuffSkill};
use crate::ScType;

// ---------------------------------------------------------------------------
// RG_STRIPWEAPON (215) — Waffe entwenden (Entwaffnen, Debuff)
// ---------------------------------------------------------------------------
pub const RG_STRIPWEAPON: StatusDebuffSkill = StatusDebuffSkill {
    skill_id: 215,
    max_level: 10,
    sp_cost: [0, 10, 12, 14, 16, 18, 20, 22, 24, 26, 28, 30, 32],
    cast_time_ms: 0,
    delay_ms: 400,
    walk_delay_ms: 0,
    sc_type: ScType::Custom(215),
    base_duration_ms: 120000,
    duration_per_level: 30000,
    value: 1,
};

// ---------------------------------------------------------------------------
// RG_STRIPSHIELD (216) — Schild entwenden (Debuff)
// ---------------------------------------------------------------------------
pub const RG_STRIPSHIELD: StatusDebuffSkill = StatusDebuffSkill {
    skill_id: 216,
    max_level: 10,
    sp_cost: [0, 10, 12, 14, 16, 18, 20, 22, 24, 26, 28, 30, 32],
    cast_time_ms: 0,
    delay_ms: 400,
    walk_delay_ms: 0,
    sc_type: ScType::Custom(216),
    base_duration_ms: 120000,
    duration_per_level: 30000,
    value: 1,
};

// ---------------------------------------------------------------------------
// RG_STRIPARMOR (217) — Rüstung entwenden (Debuff)
// ---------------------------------------------------------------------------
pub const RG_STRIPARMOR: StatusDebuffSkill = StatusDebuffSkill {
    skill_id: 217,
    max_level: 10,
    sp_cost: [0, 10, 12, 14, 16, 18, 20, 22, 24, 26, 28, 30, 32],
    cast_time_ms: 0,
    delay_ms: 400,
    walk_delay_ms: 0,
    sc_type: ScType::Custom(217),
    base_duration_ms: 120000,
    duration_per_level: 30000,
    value: 1,
};

// ---------------------------------------------------------------------------
// RG_STRIPHELM (218) — Helm entwenden (Debuff)
// ---------------------------------------------------------------------------
pub const RG_STRIPHELM: StatusDebuffSkill = StatusDebuffSkill {
    skill_id: 218,
    max_level: 10,
    sp_cost: [0, 10, 12, 14, 16, 18, 20, 22, 24, 26, 28, 30, 32],
    cast_time_ms: 0,
    delay_ms: 400,
    walk_delay_ms: 0,
    sc_type: ScType::Custom(218),
    base_duration_ms: 120000,
    duration_per_level: 30000,
    value: 1,
};

// ---------------------------------------------------------------------------
// RG_INTIMIDATE (219) — Einschüchtern (Debuff: Flucht/Treffer-Senkung)
// ---------------------------------------------------------------------------
pub const RG_INTIMIDATE: StatusDebuffSkill = StatusDebuffSkill {
    skill_id: 219,
    max_level: 10,
    sp_cost: [0, 15, 18, 21, 24, 27, 30, 33, 36, 39, 42, 45, 48],
    cast_time_ms: 0,
    delay_ms: 400,
    walk_delay_ms: 0,
    sc_type: ScType::Custom(219),
    base_duration_ms: 120000,
    duration_per_level: 30000,
    value: 5,
};

// ---------------------------------------------------------------------------
// RG_STEALCOIN (211) — Münze stehlen (Zeny-Diebstahl, Debuff-Marker)
// ---------------------------------------------------------------------------
pub const RG_STEALCOIN: StatusDebuffSkill = StatusDebuffSkill {
    skill_id: 211,
    max_level: 10,
    sp_cost: [0, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16],
    cast_time_ms: 0,
    delay_ms: 600,
    walk_delay_ms: 0,
    sc_type: ScType::Custom(211),
    base_duration_ms: 60000,
    duration_per_level: 0,
    value: 1,
};

// ---------------------------------------------------------------------------
// ST_FULLSTRIP (476) — Komplett-Entwaffnen (Stalker, alle Ausrüstungsstücke)
// ---------------------------------------------------------------------------
pub const ST_FULLSTRIP: StatusDebuffSkill = StatusDebuffSkill {
    skill_id: 476,
    max_level: 5,
    sp_cost: [0, 30, 34, 38, 42, 46, 0, 0, 0, 0, 0, 0, 0],
    cast_time_ms: 0,
    delay_ms: 800,
    walk_delay_ms: 0,
    sc_type: ScType::Custom(476),
    base_duration_ms: 120000,
    duration_per_level: 30000,
    value: 1,
};

// ---------------------------------------------------------------------------
// ST_CHASEWALK (389) — Chase Walk (Unsichtbarkeit beim Gehen, Selbst-Buff)
// ---------------------------------------------------------------------------
pub const ST_CHASEWALK: StatusBuffSkill = StatusBuffSkill {
    skill_id: 389,
    max_level: 10,
    sp_cost: [0, 20, 24, 28, 32, 36, 40, 44, 48, 52, 56, 60, 64],
    cast_time_ms: 0,
    delay_ms: 0,
    walk_delay_ms: 0,
    sc_type: ScType::Custom(389),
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
mod rogue_tests {
    use super::*;
    use crate::skills::behavior::*;
    use crate::{BattleConfig, BattleFormula};
    use rathena_common::{EntityId, GridCoord};

    fn battle() -> &'static BattleFormula {
        Box::leak(Box::new(BattleFormula::new(BattleConfig::default())))
    }

    fn targets() -> &'static [(EntityId, u32, u32)] {
        &[(EntityId(120), 5, 0)]
    }

    #[test]
    fn test_stripweapon_debuff() {
        let skill = RG_STRIPWEAPON;
        assert_eq!(skill.skill_id(), 215);
        assert!(!skill.is_attack_skill());
        let targets: &[(EntityId, u32, u32)] = &[];
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(120)),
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
                    assert_eq!(*sc_type, ScType::Custom(215));
                }
                other => panic!("erwartete ApplyStatus, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_stripshield_debuff() {
        let skill = RG_STRIPSHIELD;
        assert_eq!(skill.skill_id(), 216);
    }

    #[test]
    fn test_striparmor_debuff() {
        let skill = RG_STRIPARMOR;
        assert_eq!(skill.skill_id(), 217);
    }

    #[test]
    fn test_striphelm_debuff() {
        let skill = RG_STRIPHELM;
        assert_eq!(skill.skill_id(), 218);
    }

    #[test]
    fn test_intimidate_debuff() {
        let skill = RG_INTIMIDATE;
        assert_eq!(skill.skill_id(), 219);
        assert_eq!(skill.max_level(), 10);
    }

    #[test]
    fn test_stealcoin_ids() {
        let skill = RG_STEALCOIN;
        assert_eq!(skill.skill_id(), 211);
    }

    #[test]
    fn test_fullstrip_debuff() {
        let skill = ST_FULLSTRIP;
        assert_eq!(skill.skill_id(), 476);
        assert_eq!(skill.max_level(), 5);
    }

    #[test]
    fn test_chasewalk_selfbuff() {
        let skill = ST_CHASEWALK;
        assert_eq!(skill.skill_id(), 389);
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
                    assert_eq!(*sc_type, ScType::Custom(389));
                }
                other => panic!("erwartete SelfBuff, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }
}
