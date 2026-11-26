//! Novice-Skills (`NV_`).
#![allow(unused_imports)]

use crate::{
    battle_formula::{BattleFormula, DamageType},
    sc_data::ScType,
    skill_factory::{SkillInf, SkillNk},
    skills::behavior::*,
};
use rathena_common::{EntityId, GridCoord};
use serde::{Deserialize, Serialize};
use std::fmt::Debug;

// ---------------------------------------------------------------------------
// NV_FIRSTAID — First Aid (Heilung)
// ---------------------------------------------------------------------------

const FIRSTAID_SP: [u32; 13] = [0, 10, 15, 20, 25, 30, 35, 40, 45, 50, 55, 60, 65];
const FIRSTAID_HEAL: [u32; 13] = [0, 30, 60, 90, 120, 150, 180, 210, 240, 270, 300, 330, 360];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NvFirstAid;

impl SkillBehavior for NvFirstAid {
    fn skill_id(&self) -> u16 {
        142
    }
    fn max_level(&self) -> u16 {
        10
    }
    fn is_attack_skill(&self) -> bool {
        false
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let idx = level as usize;
        let sp = FIRSTAID_SP.get(idx).copied().unwrap_or(0);
        if ctx.resources.sp < sp {
            return RequirementResult::MissingSp;
        }
        if ctx.resources.hp == 0 {
            return RequirementResult::Dead;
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
        let heal = FIRSTAID_HEAL.get(idx).copied().unwrap_or(0);
        let mut effects = Vec::new();
        for &(target, _, _) in ctx.targets {
            effects.push(SkillEffect::Heal { target, amount: heal });
        }
        ExecuteResult::Success { effects }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod tests {
    use super::*;
    use crate::{BattleConfig, BattleFormula};

    fn make_ctx() -> (NvFirstAid, ExecuteContext<'static>, CasterResources) {
        let skill = NvFirstAid;
        let battle = Box::leak(Box::new(BattleFormula::new(BattleConfig::default())));
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(2)),
            level: 5,
            battle,
            caster_atk: 0,
            caster_matk: 0,
            targets: &[(EntityId(2), 0, 0)],
        };
        let resources = CasterResources {
            hp: 100,
            max_hp: 100,
            sp: 100,
            max_sp: 100,
            ap: 0,
            ammo: 0,
        };
        (skill, ctx, resources)
    }

    #[test]
    fn test_firstaid_skill_id_and_max_level() {
        let skill = NvFirstAid;
        assert_eq!(skill.skill_id(), 142);
        assert_eq!(skill.max_level(), 10);
        assert!(!skill.is_attack_skill());
    }

    #[test]
    fn test_firstaid_check_require_ok() {
        let (skill, _, mut resources) = make_ctx();
        resources.sp = 30;
        let ctx = RequirementContext {
            resources,
            has_items: &|_id, _amt| true,
            active_status: &[],
        };
        assert_eq!(skill.check_require(5, &ctx), RequirementResult::Ok);
    }

    #[test]
    fn test_firstaid_check_require_missing_sp() {
        let (skill, _, mut resources) = make_ctx();
        resources.sp = 5; // Level 5 kostet 30 SP
        let ctx = RequirementContext {
            resources,
            has_items: &|_id, _amt| true,
            active_status: &[],
        };
        assert_eq!(skill.check_require(5, &ctx), RequirementResult::MissingSp);
    }

    #[test]
    fn test_firstaid_check_require_dead() {
        let (skill, _, mut resources) = make_ctx();
        resources.hp = 0;
        resources.sp = 100;
        let ctx = RequirementContext {
            resources,
            has_items: &|_id, _amt| true,
            active_status: &[],
        };
        assert_eq!(skill.check_require(5, &ctx), RequirementResult::Dead);
    }

    #[test]
    fn test_firstaid_cast_delay() {
        let skill = NvFirstAid;
        let delay = skill.calc_cast_delay(5);
        assert_eq!(delay.cast_time_ms, 1000);
        assert_eq!(delay.delay_ms, 0);
    }

    #[test]
    fn test_firstaid_on_execute_heal() {
        let (skill, mut ctx, _) = make_ctx();
        ctx.battle = Box::leak(Box::new(BattleFormula::new(BattleConfig::default())));
        let result = skill.on_execute(5, &ctx);
        match result {
            ExecuteResult::Success { effects } => {
                assert_eq!(effects.len(), 1);
                match &effects[0] {
                    SkillEffect::Heal { target, amount } => {
                        assert_eq!(*target, EntityId(2));
                        assert_eq!(*amount, 150); // Level 5
                    }
                    other => panic!("erwartete Heal, bekam {:?}", other),
                }
            }
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }
}
