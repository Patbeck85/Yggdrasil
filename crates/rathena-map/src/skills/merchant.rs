//! Merchant-Skills (`MC_`).

use crate::skill_factory::{SkillInf, SkillNk};
use crate::skills::archetypes::{StatusDebuffSkill, TargetedWeaponSkill};
use crate::skills::behavior::*;
use crate::ScType;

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

// ---------------------------------------------------------------------------
// MC_MAMMONITE (42) — Mammonsite (physische Einzelschaden, Zeny-Diebstahl)
// ---------------------------------------------------------------------------
pub const MC_MAMMONITE: TargetedWeaponSkill = TargetedWeaponSkill {
    skill_id: 42,
    max_level: 10,
    power: [0, 100, 120, 140, 160, 180, 200, 220, 240, 260, 280, 300, 320],
    sp_cost: [0, 10, 12, 14, 16, 18, 20, 22, 24, 26, 28, 30, 32],
    cast_time_ms: 0,
    delay_ms: 600,
    walk_delay_ms: 0,
};

// ---------------------------------------------------------------------------
// MC_CARTREVOLUTION (153) — Karren-Revolution (physische Flächenschaden)
// ---------------------------------------------------------------------------
pub const MC_CARTREVOLUTION: TargetedWeaponSkill = TargetedWeaponSkill {
    skill_id: 153,
    max_level: 10,
    power: [0, 150, 180, 210, 240, 270, 300, 330, 360, 390, 420, 450, 480],
    sp_cost: [0, 20, 24, 28, 32, 36, 40, 44, 48, 52, 56, 60, 64],
    cast_time_ms: 0,
    delay_ms: 800,
    walk_delay_ms: 0,
};

// ---------------------------------------------------------------------------
// MC_LOUD (155) — Laut (Verwirrung, Debuff)
// ---------------------------------------------------------------------------
pub const MC_LOUD: StatusDebuffSkill = StatusDebuffSkill {
    skill_id: 155,
    max_level: 10,
    sp_cost: [0, 15, 18, 21, 24, 27, 30, 33, 36, 39, 42, 45, 48],
    cast_time_ms: 0,
    delay_ms: 0,
    walk_delay_ms: 0,
    sc_type: ScType::Custom(155),
    base_duration_ms: 60000,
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
mod tests {
    use super::*;
    use rathena_common::{EntityId, GridCoord};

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
                caster_str: 0,
                caster_dex: 0,
                caster_agi: 0,
                caster_int: 0,
                caster_vit: 0,
                caster_luk: 0,
                caster_base_level: 1,
                caster_job_level: 1,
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
                caster_str: 0,
                caster_dex: 0,
                caster_agi: 0,
                caster_int: 0,
                caster_vit: 0,
                caster_luk: 0,
                caster_base_level: 1,
                caster_job_level: 1,
                targets: &[],
            },
        ) {
            ExecuteResult::Success { effects } => assert!(effects.is_empty()),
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
mod mc_extra_tests {
    use super::*;
    use crate::skills::behavior::*;
    use crate::{BattleConfig, BattleFormula};
    use rathena_common::{EntityId, GridCoord};

    fn battle() -> &'static BattleFormula {
        Box::leak(Box::new(BattleFormula::new(BattleConfig::default())))
    }

    #[test]
    fn test_mammonite_ids_and_damage() {
        let skill = MC_MAMMONITE;
        assert_eq!(skill.skill_id(), 42);
        assert!(skill.is_attack_skill());
        let targets = [(EntityId(30), 0, 30)];
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(30)),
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
            targets: &targets,
        };
        match skill.on_execute(5, &ctx) {
            ExecuteResult::Success { effects } => match &effects[0] {
                SkillEffect::Damage { target, amount, .. } => {
                    assert_eq!(*target, EntityId(30));
                    assert!(*amount > 0);
                }
                other => panic!("erwartete Damage, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_cartrevolution_ids() {
        let skill = MC_CARTREVOLUTION;
        assert_eq!(skill.skill_id(), 153);
    }

    #[test]
    fn test_loud_debuff() {
        let skill = MC_LOUD;
        assert_eq!(skill.skill_id(), 155);
        let targets: &[(EntityId, u32, u32)] = &[];
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(30)),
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
                    assert_eq!(*sc_type, ScType::Custom(155));
                }
                other => panic!("erwartete ApplyStatus, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }
}
