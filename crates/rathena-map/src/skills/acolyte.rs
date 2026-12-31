//! Acolyte-Skills (`AL_`).

use crate::{
    sc_data::ScType,
    skill_factory::MAX_SKILL_LEVEL,
    skills::archetypes::{GroundAreaSkill, StatusBuffSkill, StatusDebuffSkill},
    skills::behavior::*,
};
use serde::{Deserialize, Serialize};
use std::fmt::Debug;

// ---------------------------------------------------------------------------
// AL_HEAL (28) — Heilung
// ---------------------------------------------------------------------------

const HEAL_SP: [u32; 11] = [0, 14, 18, 22, 26, 30, 34, 38, 42, 46, 50];
const HEAL_AMOUNT: [u32; 11] = [0, 80, 160, 240, 320, 400, 480, 560, 640, 720, 800];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlHeal;

impl SkillBehavior for AlHeal {
    fn skill_id(&self) -> u16 {
        28
    }
    fn max_level(&self) -> u16 {
        10
    }
    fn is_attack_skill(&self) -> bool {
        false
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = HEAL_SP.get(level as usize).copied().unwrap_or(0);
        if ctx.resources.sp < sp {
            return RequirementResult::MissingSp;
        }
        RequirementResult::Ok
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay {
            cast_time_ms: 1000,
            delay_ms: 0,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        let idx = level as usize;
        let amount = HEAL_AMOUNT.get(idx).copied().unwrap_or(80);
        let mut effects = Vec::new();
        for &(target, _, _) in ctx.targets {
            effects.push(SkillEffect::Heal { target, amount });
        }
        ExecuteResult::Success { effects }
    }
}

// ---------------------------------------------------------------------------
// AL_BLESSING (34) — Buff (Blessing)
// ---------------------------------------------------------------------------

const BLESSING_SP: [u32; 11] = [0, 20, 24, 28, 32, 36, 40, 44, 48, 52, 56];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlBlessing;

impl SkillBehavior for AlBlessing {
    fn skill_id(&self) -> u16 {
        34
    }
    fn max_level(&self) -> u16 {
        10
    }
    fn is_attack_skill(&self) -> bool {
        false
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = BLESSING_SP.get(level as usize).copied().unwrap_or(0);
        if ctx.resources.sp < sp {
            return RequirementResult::MissingSp;
        }
        RequirementResult::Ok
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay {
            cast_time_ms: 0,
            delay_ms: 0,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        let duration = 600000u32.saturating_add(
            ((level.cast_signed() as i32).saturating_mul(60000i32))
                .try_into()
                .unwrap_or(0),
        );
        ExecuteResult::Success {
            effects: vec![SkillEffect::ApplyStatus {
                target: match ctx.target {
                    crate::unit_controller::CastTarget::Id(id) => id,
                    crate::unit_controller::CastTarget::Position(_) => ctx.caster,
                },
                sc_type: ScType::Blessing,
                level,
                duration_ms: duration,
                value: 5,
            }],
        }
    }
}

// ---------------------------------------------------------------------------
// AL_INCAGI (29) — Buff (Agility Up)
// ---------------------------------------------------------------------------

const INCAGI_SP: [u32; 11] = [0, 10, 12, 14, 16, 18, 20, 22, 24, 26, 28];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlIncAgi;

impl SkillBehavior for AlIncAgi {
    fn skill_id(&self) -> u16 {
        29
    }
    fn max_level(&self) -> u16 {
        10
    }
    fn is_attack_skill(&self) -> bool {
        false
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = INCAGI_SP.get(level as usize).copied().unwrap_or(0);
        if ctx.resources.sp < sp {
            return RequirementResult::MissingSp;
        }
        RequirementResult::Ok
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay {
            cast_time_ms: 0,
            delay_ms: 0,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        let duration = 600000u32.saturating_add(
            ((level.cast_signed() as i32).saturating_mul(60000i32))
                .try_into()
                .unwrap_or(0),
        );
        ExecuteResult::Success {
            effects: vec![SkillEffect::ApplyStatus {
                target: match ctx.target {
                    crate::unit_controller::CastTarget::Id(id) => id,
                    crate::unit_controller::CastTarget::Position(_) => ctx.caster,
                },
                sc_type: ScType::AgiUp,
                level,
                duration_ms: duration,
                value: <i16 as std::convert::Into<i32>>::into(level.cast_signed()),
            }],
        }
    }
}

// ---------------------------------------------------------------------------
// AL_CURE (35) — Status-Entfernung (Cure)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlCure;

impl SkillBehavior for AlCure {
    fn skill_id(&self) -> u16 {
        35
    }
    fn max_level(&self) -> u16 {
        10
    }
    fn is_attack_skill(&self) -> bool {
        false
    }
    fn check_require(&self, _level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        if ctx.resources.sp < 10 {
            return RequirementResult::MissingSp;
        }
        RequirementResult::Ok
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay {
            cast_time_ms: 0,
            delay_ms: 0,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, _level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        ExecuteResult::Success {
            effects: vec![SkillEffect::RemoveStatus {
                target: match ctx.target {
                    crate::unit_controller::CastTarget::Id(id) => id,
                    crate::unit_controller::CastTarget::Position(_) => ctx.caster,
                },
                sc_type: ScType::Poison,
            }],
        }
    }
}

// ---------------------------------------------------------------------------
// AL_PNEUMA (25) — Pneuma (Bodenbereich, blockiert Fernangriffe)
// ---------------------------------------------------------------------------
pub const AL_PNEUMA: GroundAreaSkill = GroundAreaSkill {
    skill_id: 25,
    max_level: 10,
    sp_cost: [0, 20, 24, 28, 32, 36, 40, 44, 48, 52, 56, 60, 64],
    cast_time_ms: 0,
    delay_ms: 0,
    walk_delay_ms: 0,
    unit_id: 25,
    duration_ms: 300000,
    duration_per_level: 60000,
    radius_cells: 7,
    tick_damage: [0; MAX_SKILL_LEVEL as usize],
};

// ---------------------------------------------------------------------------
// AL_RUWACH (24) — Ruwach (Sichtweite/Flucht, Buff)
// ---------------------------------------------------------------------------
pub const AL_RUWACH: StatusBuffSkill = StatusBuffSkill {
    skill_id: 24,
    max_level: 10,
    sp_cost: [0, 10, 12, 14, 16, 18, 20, 22, 24, 26, 28, 30, 32],
    cast_time_ms: 0,
    delay_ms: 0,
    walk_delay_ms: 0,
    sc_type: ScType::Custom(24),
    base_duration_ms: 600000,
    duration_per_level: 60000,
    value: 5,
    self_only: false,
};

// ---------------------------------------------------------------------------
// AL_TELEPORT (26) — Teleport (Versetzen des Casters, Nutzfertigkeit)
// ---------------------------------------------------------------------------
pub const AL_TELEPORT: StatusBuffSkill = StatusBuffSkill {
    skill_id: 26,
    max_level: 10,
    sp_cost: [0, 15, 18, 21, 24, 27, 30, 33, 36, 39, 42, 45, 48],
    cast_time_ms: 0,
    delay_ms: 0,
    walk_delay_ms: 0,
    sc_type: ScType::Custom(26),
    base_duration_ms: 5000,
    duration_per_level: 0,
    value: 0,
    self_only: true,
};

// ---------------------------------------------------------------------------
// AL_WARP (27) — Warp (Gruppenversetzen, Nutzfertigkeit)
// ---------------------------------------------------------------------------
pub const AL_WARP: StatusBuffSkill = StatusBuffSkill {
    skill_id: 27,
    max_level: 10,
    sp_cost: [0, 40, 44, 48, 52, 56, 60, 64, 68, 72, 76, 80, 84],
    cast_time_ms: 0,
    delay_ms: 0,
    walk_delay_ms: 0,
    sc_type: ScType::Custom(27),
    base_duration_ms: 5000,
    duration_per_level: 0,
    value: 0,
    self_only: false,
};

// ---------------------------------------------------------------------------
// AL_ANGELUS (33) — Angelus (Schadensreduktion, Buff)
// ---------------------------------------------------------------------------
pub const AL_ANGELUS: StatusBuffSkill = StatusBuffSkill {
    skill_id: 33,
    max_level: 10,
    sp_cost: [0, 25, 28, 31, 34, 37, 40, 43, 46, 49, 52, 55, 58],
    cast_time_ms: 0,
    delay_ms: 0,
    walk_delay_ms: 0,
    sc_type: ScType::Custom(33),
    base_duration_ms: 600000,
    duration_per_level: 60000,
    value: 1,
    self_only: false,
};

// ---------------------------------------------------------------------------
// AL_DECAGI (30) — Decrease AGI (AGI-Senkung, Debuff, Magic/Attack NoDamage)
// ---------------------------------------------------------------------------
pub const AL_DECAGI: StatusDebuffSkill = StatusDebuffSkill {
    skill_id: 30,
    max_level: 10,
    sp_cost: [0, 15, 18, 21, 24, 27, 30, 33, 36, 39, 42, 45, 48],
    cast_time_ms: 1000,
    delay_ms: 1000,
    walk_delay_ms: 0,
    sc_type: ScType::Custom(30),
    base_duration_ms: 40000,
    duration_per_level: 10000,
    value: 1,
};
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_fun_call,
    clippy::panic,
    clippy::indexing_slicing,
    unused_imports
)]
mod al_decagi_tests {
    use super::*;
    use crate::{BattleConfig, BattleFormula};
    use rathena_common::{EntityId, GridCoord};

    fn battle() -> &'static BattleFormula {
        Box::leak(Box::new(BattleFormula::new(BattleConfig::default())))
    }

    #[test]
    fn test_decagi_ids_and_debuff() {
        let skill = AL_DECAGI;
        assert_eq!(skill.skill_id(), 30);
        assert_eq!(skill.max_level(), 10);
        assert!(!skill.is_attack_skill());
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(5)),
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
                SkillEffect::ApplyStatus { sc_type, .. } => {
                    assert_eq!(*sc_type, ScType::Custom(30));
                }
                other => panic!("erwartete ApplyStatus, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }
}
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_fun_call,
    clippy::panic,
    clippy::indexing_slicing,
    unused_imports
)]
mod tests {
    use super::*;
    use crate::{BattleConfig, BattleFormula};
    use rathena_common::{EntityId, GridCoord};

    fn battle() -> &'static BattleFormula {
        Box::leak(Box::new(BattleFormula::new(BattleConfig::default())))
    }

    #[test]
    fn test_heal_ids_and_amount() {
        let skill = AlHeal;
        assert_eq!(skill.skill_id(), 28);
        assert_eq!(skill.max_level(), 10);

        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(2)),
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
            targets: &[(EntityId(2), 0, 0)],
        };
        match skill.on_execute(5, &ctx) {
            ExecuteResult::Success { effects } => {
                match &effects[0] {
                    SkillEffect::Heal { target, amount } => {
                        assert_eq!(*target, EntityId(2));
                        assert_eq!(*amount, 400); // Level 5
                    }
                    other => panic!("erwartete Heal, bekam {:?}", other),
                }
            }
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_heal_missing_sp() {
        let skill = AlHeal;
        let ctx = RequirementContext {
            resources: CasterResources {
                hp: 100,
                max_hp: 100,
                sp: 5,
                max_sp: 100,
                ap: 0,
                ammo: 0,
            },
            has_items: &|_id, _amt| true,
            active_status: &[],
        };
        assert_eq!(skill.check_require(5, &ctx), RequirementResult::MissingSp);
    }

    #[test]
    fn test_blessing_buff() {
        let skill = AlBlessing;
        let exec_ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(2)),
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
        match skill.on_execute(5, &exec_ctx) {
            ExecuteResult::Success { effects } => match &effects[0] {
                SkillEffect::ApplyStatus { target, sc_type, .. } => {
                    assert_eq!(*target, EntityId(2));
                    assert_eq!(*sc_type, ScType::Blessing);
                }
                other => panic!("erwartete ApplyStatus, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_incagi_buff() {
        let skill = AlIncAgi;
        let exec_ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(2)),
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
        match skill.on_execute(5, &exec_ctx) {
            ExecuteResult::Success { effects } => match &effects[0] {
                SkillEffect::ApplyStatus { sc_type, value, .. } => {
                    assert_eq!(*sc_type, ScType::AgiUp);
                    assert_eq!(*value, 5);
                }
                other => panic!("erwartete ApplyStatus, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_cure_removes_status() {
        let skill = AlCure;
        let exec_ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(3)),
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
            targets: &[],
        };
        match skill.on_execute(1, &exec_ctx) {
            ExecuteResult::Success { effects } => match &effects[0] {
                SkillEffect::RemoveStatus { target, sc_type } => {
                    assert_eq!(*target, EntityId(3));
                    assert_eq!(*sc_type, ScType::Poison);
                }
                other => panic!("erwartete RemoveStatus, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }
}
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_fun_call,
    clippy::panic,
    clippy::indexing_slicing,
    unused_imports
)]
mod al_extra_tests {
    use super::*;
    use crate::{BattleConfig, BattleFormula};
    use rathena_common::{EntityId, GridCoord};

    fn battle() -> &'static BattleFormula {
        Box::leak(Box::new(BattleFormula::new(BattleConfig::default())))
    }

    #[test]
    fn test_pneuma_ground() {
        let skill = AL_PNEUMA;
        assert_eq!(skill.skill_id(), 25);
        assert!(skill.is_ground_skill());
    }

    #[test]
    fn test_ruwach_buff() {
        let skill = AL_RUWACH;
        assert_eq!(skill.skill_id(), 24);
        let targets: &[(EntityId, u32, u32)] = &[];
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(2)),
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
                    assert_eq!(*sc_type, ScType::Custom(24));
                }
                other => panic!("erwartete ApplyStatus, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_teleport_ids() {
        let skill = AL_TELEPORT;
        assert_eq!(skill.skill_id(), 26);
    }

    #[test]
    fn test_warp_ids() {
        let skill = AL_WARP;
        assert_eq!(skill.skill_id(), 27);
    }

    #[test]
    fn test_angelus_buff() {
        let skill = AL_ANGELUS;
        assert_eq!(skill.skill_id(), 33);
        let targets: &[(EntityId, u32, u32)] = &[];
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(2)),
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
                    assert_eq!(*sc_type, ScType::Custom(33));
                }
                other => panic!("erwartete ApplyStatus, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }
}
