//! Bard / Dancer / Clown / Gypsy-Skills (`BA_` + `DC_` + `CG_`).
//! Alle Skill-IDs entsprechen `vendor/rathena-ref/db/{pre-re,re}/skill_db.yml`
//! (REGEL NULL: keine erfundenen IDs).

use crate::skills::archetypes::{GroundAreaSkill, StatusBuffSkill, StatusDebuffSkill, TargetedWeaponSkill};
use crate::ScType;

// ---------------------------------------------------------------------------
// BA_POEMBRAGI (321) — Poem of Bragi (Lied, Angriffs-/Cast-Buff, Ensemble)
// ---------------------------------------------------------------------------
pub const BA_POEMBRAGI: StatusBuffSkill = StatusBuffSkill {
    skill_id: 321,
    max_level: 10,
    sp_cost: [0, 25, 30, 35, 40, 45, 50, 55, 60, 65, 70, 75, 80],
    cast_time_ms: 1000,
    delay_ms: 0,
    walk_delay_ms: 0,
    sc_type: ScType::Custom(321),
    base_duration_ms: 300000,
    duration_per_level: 60000,
    value: 5,
    self_only: false,
};

// ---------------------------------------------------------------------------
// BA_APPLEIDUN (322) — Apple of Idun (Lied, Heilung über Zeit)
// ---------------------------------------------------------------------------
pub const BA_APPLEIDUN: StatusBuffSkill = StatusBuffSkill {
    skill_id: 322,
    max_level: 10,
    sp_cost: [0, 20, 24, 28, 32, 36, 40, 44, 48, 52, 56, 60, 64],
    cast_time_ms: 1000,
    delay_ms: 0,
    walk_delay_ms: 0,
    sc_type: ScType::Custom(322),
    base_duration_ms: 300000,
    duration_per_level: 60000,
    value: 10,
    self_only: false,
};

// ---------------------------------------------------------------------------
// BA_ASSASSINCROSS (320) — Lied: Assassine (Debuff auf Ziel)
// ---------------------------------------------------------------------------
pub const BA_ASSASSINCROSS: StatusDebuffSkill = StatusDebuffSkill {
    skill_id: 320,
    max_level: 10,
    sp_cost: [0, 30, 34, 38, 42, 46, 50, 54, 58, 62, 66, 70, 74],
    cast_time_ms: 1000,
    delay_ms: 0,
    walk_delay_ms: 0,
    sc_type: ScType::Custom(320),
    base_duration_ms: 120000,
    duration_per_level: 30000,
    value: 5,
};

// ---------------------------------------------------------------------------
// BA_FROSTJOKER (318) — Frost Joker (Witz, Kälte-Debuff, Boden)
//   Hinweis: skill_db.yml führt den Namen als `BA_FROSTJOKER`.
// ---------------------------------------------------------------------------
pub const BA_FROSTJOKER: GroundAreaSkill = GroundAreaSkill {
    skill_id: 318,
    max_level: 10,
    sp_cost: [0, 25, 29, 33, 37, 41, 45, 49, 53, 57, 61, 65, 69],
    cast_time_ms: 1000,
    delay_ms: 500,
    walk_delay_ms: 0,
    unit_id: 318,
    duration_ms: 60000,
    duration_per_level: 10000,
    radius_cells: 3,
    tick_damage: [0, 40, 50, 60, 70, 80, 90, 100, 110, 120, 130, 140, 150],
};

// ---------------------------------------------------------------------------
// DC_SCREAM (326) — Scream (Tanz, Debuff: ATK-Senkung)
// ---------------------------------------------------------------------------
pub const DC_SCREAM: StatusDebuffSkill = StatusDebuffSkill {
    skill_id: 326,
    max_level: 10,
    sp_cost: [0, 20, 24, 28, 32, 36, 40, 44, 48, 52, 56, 60, 64],
    cast_time_ms: 1000,
    delay_ms: 0,
    walk_delay_ms: 0,
    sc_type: ScType::Custom(326),
    base_duration_ms: 120000,
    duration_per_level: 30000,
    value: 5,
};

// ---------------------------------------------------------------------------
// DC_FORTUNEKISS (329) — Fortune Kiss (Tanz, Buff: Glück)
// ---------------------------------------------------------------------------
pub const DC_FORTUNEKISS: StatusBuffSkill = StatusBuffSkill {
    skill_id: 329,
    max_level: 10,
    sp_cost: [0, 20, 24, 28, 32, 36, 40, 44, 48, 52, 56, 60, 64],
    cast_time_ms: 1000,
    delay_ms: 0,
    walk_delay_ms: 0,
    sc_type: ScType::Custom(329),
    base_duration_ms: 300000,
    duration_per_level: 60000,
    value: 3,
    self_only: false,
};

// ---------------------------------------------------------------------------
// DC_SERVICEFORYOU (330) — Service for You (Tanz, Heilung/Unterstützung)
// ---------------------------------------------------------------------------
pub const DC_SERVICEFORYOU: StatusBuffSkill = StatusBuffSkill {
    skill_id: 330,
    max_level: 10,
    sp_cost: [0, 25, 30, 35, 40, 45, 50, 55, 60, 65, 70, 75, 80],
    cast_time_ms: 1000,
    delay_ms: 0,
    walk_delay_ms: 0,
    sc_type: ScType::Custom(330),
    base_duration_ms: 300000,
    duration_per_level: 60000,
    value: 5,
    self_only: false,
};

// ---------------------------------------------------------------------------
// CG_ARROWVULCAN (394) — Arrow Vulcan (Clown, schneller Pfeilhagel)
// ---------------------------------------------------------------------------
pub const CG_ARROWVULCAN: TargetedWeaponSkill = TargetedWeaponSkill {
    skill_id: 394,
    max_level: 10,
    power: [0, 140, 170, 200, 230, 260, 290, 320, 350, 380, 410, 440, 470],
    sp_cost: [0, 18, 21, 24, 27, 30, 33, 36, 39, 42, 45, 48, 51],
    cast_time_ms: 0,
    delay_ms: 300,
    walk_delay_ms: 0,
};

// ---------------------------------------------------------------------------
// CG_MARIONETTE (396) — Marionette (Boden, Kontrolle)
// ---------------------------------------------------------------------------
pub const CG_MARIONETTE: GroundAreaSkill = GroundAreaSkill {
    skill_id: 396,
    max_level: 10,
    sp_cost: [0, 30, 35, 40, 45, 50, 55, 60, 65, 70, 75, 80, 85],
    cast_time_ms: 1000,
    delay_ms: 1000,
    walk_delay_ms: 0,
    unit_id: 396,
    duration_ms: 120000,
    duration_per_level: 30000,
    radius_cells: 1,
    tick_damage: [0; 13],
};

// ---------------------------------------------------------------------------
// CG_TAROTCARD (489) — Tarotkarte (zufälliger Buff, Selbst)
// ---------------------------------------------------------------------------
pub const CG_TAROTCARD: StatusBuffSkill = StatusBuffSkill {
    skill_id: 489,
    max_level: 1,
    sp_cost: [0, 40, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    cast_time_ms: 1000,
    delay_ms: 1000,
    walk_delay_ms: 0,
    sc_type: ScType::Custom(489),
    base_duration_ms: 60000,
    duration_per_level: 0,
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
mod performer_tests {
    use super::*;
    use crate::skills::behavior::*;
    use crate::{BattleConfig, BattleFormula};
    use rathena_common::{EntityId, GridCoord};

    fn battle() -> &'static BattleFormula {
        Box::leak(Box::new(BattleFormula::new(BattleConfig::default())))
    }

    fn targets() -> &'static [(EntityId, u32, u32)] {
        &[(EntityId(80), 15, 0)]
    }

    #[test]
    fn test_poembragi_buff() {
        let skill = BA_POEMBRAGI;
        assert_eq!(skill.skill_id(), 321);
        let targets: &[(EntityId, u32, u32)] = &[];
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(80)),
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
                    assert_eq!(*sc_type, ScType::Custom(321));
                }
                other => panic!("erwartete ApplyStatus, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_appleidun_buff() {
        let skill = BA_APPLEIDUN;
        assert_eq!(skill.skill_id(), 322);
        assert_eq!(skill.max_level(), 10);
    }

    #[test]
    fn test_assassincross_debuff() {
        let skill = BA_ASSASSINCROSS;
        assert_eq!(skill.skill_id(), 320);
        assert!(!skill.is_attack_skill());
        let targets: &[(EntityId, u32, u32)] = &[];
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(80)),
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
                    assert_eq!(*sc_type, ScType::Custom(320));
                }
                other => panic!("erwartete ApplyStatus, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_frostjoker_ground() {
        let skill = BA_FROSTJOKER;
        assert_eq!(skill.skill_id(), 318);
        assert!(skill.is_ground_skill());
    }

    #[test]
    fn test_dc_scream_debuff() {
        let skill = DC_SCREAM;
        assert_eq!(skill.skill_id(), 326);
        let targets: &[(EntityId, u32, u32)] = &[];
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(80)),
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
                    assert_eq!(*sc_type, ScType::Custom(326));
                }
                other => panic!("erwartete ApplyStatus, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_fortunekiss_buff() {
        let skill = DC_FORTUNEKISS;
        assert_eq!(skill.skill_id(), 329);
    }

    #[test]
    fn test_serviceforyou_buff() {
        let skill = DC_SERVICEFORYOU;
        assert_eq!(skill.skill_id(), 330);
    }

    #[test]
    fn test_arrowvulcan_damage() {
        let skill = CG_ARROWVULCAN;
        assert_eq!(skill.skill_id(), 394);
        assert!(skill.is_attack_skill());
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(80)),
            level: 5,
            battle: battle(),
            caster_atk: 95,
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
    fn test_marionette_ground() {
        let skill = CG_MARIONETTE;
        assert_eq!(skill.skill_id(), 396);
        assert!(skill.is_ground_skill());
    }

    #[test]
    fn test_tarotcard_selfbuff() {
        let skill = CG_TAROTCARD;
        assert_eq!(skill.skill_id(), 489);
        assert_eq!(skill.max_level(), 1);
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(1)),
            level: 1,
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
        match skill.on_execute(1, &ctx) {
            ExecuteResult::Success { effects } => match &effects[0] {
                SkillEffect::SelfBuff { sc_type, .. } => {
                    assert_eq!(*sc_type, ScType::Custom(489));
                }
                other => panic!("erwartete SelfBuff, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }
}
