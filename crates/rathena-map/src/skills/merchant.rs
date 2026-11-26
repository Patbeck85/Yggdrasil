//! Merchant-Skills (`MC_`).
#![allow(unused_imports)]

use crate::skill_factory::{SkillInf, SkillNk};
use crate::skills::behavior::*;
use rathena_common::EntityId;
use serde::{Deserialize, Serialize};
use std::fmt::Debug;

// ---------------------------------------------------------------------------
// MC_DISCOUNT (37) — Passiv (kein direkter Welt-Effekt)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct McDiscount;

impl SkillBehavior for McDiscount {
    fn skill_id(&self) -> u16 {
        37
    }
    fn max_level(&self) -> u16 {
        10
    }
    fn is_attack_skill(&self) -> bool {
        false
    }
    fn nk(&self) -> SkillNk {
        SkillNk::Nodamage
    }
    fn inf(&self) -> SkillInf {
        SkillInf::empty()
    }
    fn check_require(&self, _level: u16, _ctx: &RequirementContext<'_>) -> RequirementResult {
        RequirementResult::Ok
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay::default()
    }
    fn on_execute(&self, _level: u16, _ctx: &ExecuteContext<'_>) -> ExecuteResult {
        ExecuteResult::Success { effects: vec![] }
    }
}

// ---------------------------------------------------------------------------
// MC_IDENTIFY (40) — Item identifizieren (Utility)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct McIdentify;

impl SkillBehavior for McIdentify {
    fn skill_id(&self) -> u16 {
        40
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
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay::default()
    }
    fn on_execute(&self, _level: u16, _ctx: &ExecuteContext<'_>) -> ExecuteResult {
        ExecuteResult::Success { effects: vec![] }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn test_discount_passive() {
        let skill = McDiscount;
        assert_eq!(skill.skill_id(), 37);
        assert!(!skill.is_attack_skill());
        let ctx = RequirementContext {
            resources: CasterResources::default(),
            has_items: &|_id, _amt| true,
            active_status: &[],
        };
        assert_eq!(skill.check_require(5, &ctx), RequirementResult::Ok);
        match skill.on_execute(
            5,
            &ExecuteContext {
                caster: EntityId(1),
                target: crate::unit_controller::CastTarget::Id(EntityId(2)),
                level: 5,
                battle: &crate::BattleFormula::default(),
                caster_atk: 0,
                caster_matk: 0,
                targets: &[],
            },
        ) {
            ExecuteResult::Success { effects } => assert!(effects.is_empty()),
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_identify_utility() {
        let skill = McIdentify;
        assert_eq!(skill.skill_id(), 40);
        match skill.on_execute(
            1,
            &ExecuteContext {
                caster: EntityId(1),
                target: crate::unit_controller::CastTarget::Id(EntityId(2)),
                level: 1,
                battle: &crate::BattleFormula::default(),
                caster_atk: 0,
                caster_matk: 0,
                targets: &[],
            },
        ) {
            ExecuteResult::Success { effects } => assert!(effects.is_empty()),
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }
}
