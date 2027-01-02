//! Thief-Skills (`TF_`).

use crate::{
    sc_data::ScType,
    skill_factory::{SkillInf, SkillNk},
    skills::archetypes::{StatusBuffSkill, TargetedWeaponSkill},
    skills::behavior::*,
};
use rathena_game::combat::{DamageCalcParams, DamageType};

use serde::{Deserialize, Serialize};
use std::fmt::Debug;

// ---------------------------------------------------------------------------
// TF_STEAL (50) — Stehlen (Utility, Item-Transfer wird server-seitig aufgelöst)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TfSteal;

impl SkillBehavior for TfSteal {
    fn skill_id(&self) -> u16 {
        50
    }
    fn max_level(&self) -> u16 {
        10
    }
    fn is_attack_skill(&self) -> bool {
        false
    }
    fn check_require(&self, _level: u16, _ctx: &RequirementContext<'_>) -> RequirementResult {
        RequirementResult::Ok
    }
    fn nk(&self) -> SkillNk {
        SkillNk::Nodamage
    }
    fn inf(&self) -> SkillInf {
        SkillInf::SUPPORT
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay {
            cast_time_ms: 0,
            delay_ms: 0,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, _level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        // Ohne Ziel kann nichts gestohlen werden.
        match ctx.target {
            crate::unit_controller::CastTarget::Id(_) => ExecuteResult::Success { effects: vec![] },
            crate::unit_controller::CastTarget::Position(_) => ExecuteResult::Failed {
                reason: ExecuteFailure::TargetInvalid,
            },
        }
    }
}

// ---------------------------------------------------------------------------
// TF_HIDING (51) — Verstecken (Selbst-Buff, Hide)
// ---------------------------------------------------------------------------

const HIDING_SP: [u32; 11] = [0, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TfHiding;

impl SkillBehavior for TfHiding {
    fn skill_id(&self) -> u16 {
        51
    }
    fn max_level(&self) -> u16 {
        10
    }
    fn is_attack_skill(&self) -> bool {
        false
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = HIDING_SP.get(level as usize).copied().unwrap_or(0);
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
    fn on_execute(&self, level: u16, _ctx: &ExecuteContext<'_>) -> ExecuteResult {
        let duration = 300000u32.saturating_add(
            ((level.cast_signed() as i32).saturating_mul(60000i32))
                .try_into()
                .unwrap_or(0),
        );
        ExecuteResult::Success {
            effects: vec![SkillEffect::SelfBuff {
                sc_type: ScType::Hide,
                level,
                duration_ms: duration,
                value: 1,
            }],
        }
    }
}

// ---------------------------------------------------------------------------
// TF_DOUBLE (48) — Doppelangriff (physische Einzelschaden)
// ---------------------------------------------------------------------------

const TF_DOUBLE_SP: [u32; 11] = [0, 12, 14, 16, 18, 20, 22, 24, 26, 28, 30];
const TF_DOUBLE_POWER: [u32; 11] = [0, 100, 100, 100, 100, 100, 100, 100, 100, 100, 100];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TfDouble;

impl SkillBehavior for TfDouble {
    fn skill_id(&self) -> u16 {
        48
    }
    fn max_level(&self) -> u16 {
        10
    }
    fn is_attack_skill(&self) -> bool {
        true
    }
    fn nk(&self) -> SkillNk {
        SkillNk::Nodamage
    }
    fn inf(&self) -> SkillInf {
        SkillInf::ATTACK
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = TF_DOUBLE_SP.get(level as usize).copied().unwrap_or(0);
        if ctx.resources.sp < sp {
            return RequirementResult::MissingSp;
        }
        RequirementResult::Ok
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay {
            cast_time_ms: 0,
            delay_ms: 400,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        let idx = level as usize;
        let power = TF_DOUBLE_POWER.get(idx).copied().unwrap_or(130);
        let mut effects = Vec::new();
        for &(target, def, _mdef) in ctx.targets {
            let dmg = ctx
                .battle
                .calc_physical_damage(DamageCalcParams {
                    attacker_atk: ctx.caster_atk,
                    attacker_hit: 95,
                    target_def: def,
                    target_flee: 80,
                    attacker_level: ctx.caster_base_level,
                    target_level: 1,
                    weapon_size_mod: 1.0,
                    target_size_mod: 1.0,
                    is_critical: false,
                    ..Default::default()
                })
                .damage
                .saturating_mul(power)
                .saturating_div(100);
            effects.push(SkillEffect::Damage {
                target,
                amount: dmg,
                critical: false,
                damage_type: DamageType::Physical,
            });
        }
        ExecuteResult::Success { effects }
    }
}

// ---------------------------------------------------------------------------
// TF_POISON (52) — Status: Vergiftung
// ---------------------------------------------------------------------------

const POISON_SP: [u32; 11] = [0, 15, 18, 21, 24, 27, 30, 33, 36, 39, 42];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TfPoison;

impl SkillBehavior for TfPoison {
    fn skill_id(&self) -> u16 {
        52
    }
    fn max_level(&self) -> u16 {
        10
    }
    fn is_attack_skill(&self) -> bool {
        false
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = POISON_SP.get(level as usize).copied().unwrap_or(0);
        if ctx.resources.sp < sp {
            return RequirementResult::MissingSp;
        }
        RequirementResult::Ok
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay {
            cast_time_ms: 1000,
            delay_ms: 400,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        let duration = 20000u32.saturating_add((level.cast_signed().saturating_mul(5000i16)).try_into().unwrap_or(0));
        ExecuteResult::Success {
            effects: vec![SkillEffect::ApplyStatus {
                target: match ctx.target {
                    crate::unit_controller::CastTarget::Id(id) => id,
                    crate::unit_controller::CastTarget::Position(_) => ctx.caster,
                },
                sc_type: ScType::Poison,
                level,
                duration_ms: duration,
                value: <i16 as std::convert::Into<i32>>::into(level.cast_signed()),
            }],
        }
    }
}

// ---------------------------------------------------------------------------
// TF_BACKSLIDING (150) — Rückzugssprung (Ausweichen, Selbst-Buff)
// ---------------------------------------------------------------------------
pub const TF_BACKSLIDING: StatusBuffSkill = StatusBuffSkill {
    skill_id: 150,
    max_level: 10,
    sp_cost: [0, 10, 12, 14, 16, 18, 20, 22, 24, 26, 28, 30, 32],
    cast_time_ms: 0,
    delay_ms: 0,
    walk_delay_ms: 0,
    sc_type: ScType::Custom(150),
    base_duration_ms: 300000,
    duration_per_level: 60000,
    value: 1,
    self_only: true,
};

// ---------------------------------------------------------------------------
// TF_THROWSTONE (152) — Steinwurf (physische Einzelschaden)
// ---------------------------------------------------------------------------
pub const TF_THROWSTONE: TargetedWeaponSkill = TargetedWeaponSkill {
    skill_id: 152,
    max_level: 10,
    power: [0, 80, 100, 120, 140, 160, 180, 200, 220, 240, 260, 280, 300],
    sp_cost: [0, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16],
    cast_time_ms: 0,
    delay_ms: 400,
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
mod tests {
    use super::*;
    use crate::{BattleConfig, BattleFormula};
    use rathena_common::EntityId;

    fn battle() -> &'static BattleFormula {
        Box::leak(Box::new(BattleFormula::new(BattleConfig::default())))
    }

    #[test]
    fn test_steal_requires_entity_target() {
        let skill = TfSteal;
        let ok_ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(2)),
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
        match skill.on_execute(1, &ok_ctx) {
            ExecuteResult::Success { effects } => assert!(effects.is_empty()),
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
        let bad_ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Position(rathena_common::GridCoord { x: 0, y: 0 }),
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
        match skill.on_execute(1, &bad_ctx) {
            ExecuteResult::Failed { reason } => {
                assert_eq!(reason, ExecuteFailure::TargetInvalid);
            }
            ExecuteResult::Success { .. } => panic!("Steal auf Position muss fehlschlagen"),
        }
    }

    #[test]
    fn test_hiding_buff() {
        let skill = TfHiding;
        let exec_ctx = ExecuteContext {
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
            targets: &[],
        };
        match skill.on_execute(5, &exec_ctx) {
            ExecuteResult::Success { effects } => match &effects[0] {
                SkillEffect::SelfBuff {
                    sc_type, duration_ms, ..
                } => {
                    assert_eq!(*sc_type, ScType::Hide);
                    assert!(*duration_ms > 0);
                }
                other => panic!("erwartete SelfBuff, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_tf_double_damage() {
        let skill = TfDouble;
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(40)),
            level: 5,
            battle: battle(),
            caster_atk: 80,
            caster_matk: 0,
            caster_str: 0,
            caster_dex: 0,
            caster_agi: 0,
            caster_int: 0,
            caster_vit: 0,
            caster_luk: 0,
            caster_base_level: 1,
            caster_job_level: 1,
            targets: &[(EntityId(40), 15, 0)],
        };
        match skill.on_execute(5, &ctx) {
            ExecuteResult::Success { effects } => match &effects[0] {
                SkillEffect::Damage { target, amount, .. } => {
                    assert_eq!(*target, EntityId(40));
                    assert!(*amount > 0);
                }
                other => panic!("erwartete Damage, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_poison_status() {
        let skill = TfPoison;
        let exec_ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(6)),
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
                    assert_eq!(*target, EntityId(6));
                    assert_eq!(*sc_type, ScType::Poison);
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
mod tf_extra_tests {
    use super::*;
    use crate::{BattleConfig, BattleFormula};
    use rathena_common::EntityId;

    fn battle() -> &'static BattleFormula {
        Box::leak(Box::new(BattleFormula::new(BattleConfig::default())))
    }

    #[test]
    fn test_backsliding_selfbuff() {
        let skill = TF_BACKSLIDING;
        assert_eq!(skill.skill_id(), 150);
        let targets: &[(EntityId, u32, u32)] = &[];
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
            targets,
        };
        match skill.on_execute(5, &ctx) {
            ExecuteResult::Success { effects } => match &effects[0] {
                SkillEffect::SelfBuff { sc_type, .. } => {
                    assert_eq!(*sc_type, ScType::Custom(150));
                }
                other => panic!("erwartete SelfBuff, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_throwstone_ids_and_damage() {
        let skill = TF_THROWSTONE;
        assert_eq!(skill.skill_id(), 152);
        assert!(skill.is_attack_skill());
        let targets = [(EntityId(40), 0, 30)];
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(40)),
            level: 5,
            battle: battle(),
            caster_atk: 80,
            caster_matk: 0,
            caster_str: 0,
            caster_dex: 0,
            caster_agi: 0,
            caster_int: 0,
            caster_vit: 0,
            caster_luk: 0,
            caster_base_level: 1,
            caster_job_level: 1,
            targets: &targets,
        };
        match skill.on_execute(5, &ctx) {
            ExecuteResult::Success { effects } => match &effects[0] {
                SkillEffect::Damage { amount, .. } => assert!(*amount > 0),
                other => panic!("erwartete Damage, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }
}
