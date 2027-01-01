//! Archer-Skills (`AC_`).

use crate::{
    sc_data::ScType,
    skill_factory::{SkillInf, SkillNk},
    skills::behavior::*,
};
use rathena_game::combat::{DamageCalcParams, DamageType};

use serde::{Deserialize, Serialize};
use std::fmt::Debug;

// ---------------------------------------------------------------------------
// AC_DOUBLE (46) — Double Attack (physische Einzelschaden)
// ---------------------------------------------------------------------------

const DOUBLE_SP: [u32; 11] = [0, 12, 14, 16, 18, 20, 22, 24, 26, 28, 30];
const DOUBLE_POWER: [u32; 11] = [0, 130, 150, 170, 190, 210, 230, 250, 270, 290, 310];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AcDouble;

impl SkillBehavior for AcDouble {
    fn skill_id(&self) -> u16 {
        46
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
        let sp = DOUBLE_SP.get(level as usize).copied().unwrap_or(0);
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
        let power = DOUBLE_POWER.get(idx).copied().unwrap_or(130);
        let mut effects = Vec::new();
        for &(target, def, _mdef) in ctx.targets {
            let dmg = ctx
                .battle
                .calc_physical_damage(DamageCalcParams {
                    attacker_atk: ctx.caster_atk,
                    attacker_hit: 95,
                    target_def: def,
                    target_flee: 80,
                    attacker_level: 1,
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
// AC_SHOWER (47) — Shower (physische Flächenschaden / Splash)
// ---------------------------------------------------------------------------

const SHOWER_SP: [u32; 11] = [0, 15, 18, 21, 24, 27, 30, 33, 36, 39, 42];
const SHOWER_POWER: [u32; 11] = [0, 110, 130, 150, 170, 190, 210, 230, 250, 270, 290];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AcShower;

impl SkillBehavior for AcShower {
    fn skill_id(&self) -> u16 {
        47
    }
    fn max_level(&self) -> u16 {
        10
    }
    fn is_attack_skill(&self) -> bool {
        true
    }
    fn nk(&self) -> SkillNk {
        SkillNk::Splash
    }
    fn inf(&self) -> SkillInf {
        SkillInf::ATTACK
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = SHOWER_SP.get(level as usize).copied().unwrap_or(0);
        if ctx.resources.sp < sp {
            return RequirementResult::MissingSp;
        }
        RequirementResult::Ok
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay {
            cast_time_ms: 0,
            delay_ms: 600,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, _level: u16, _ctx: &ExecuteContext<'_>) -> ExecuteResult {
        ExecuteResult::Success { effects: vec![] }
    }
    fn on_splash(&self, level: u16, ctx: &SplashContext<'_>) -> SplashResult {
        let idx = level as usize;
        let power = SHOWER_POWER.get(idx).copied().unwrap_or(110);
        let mut effects = Vec::new();
        for &(target, def, _mdef) in ctx.targets {
            let dmg = ctx
                .battle
                .calc_physical_damage(DamageCalcParams {
                    attacker_atk: ctx.caster_atk,
                    attacker_hit: 95,
                    target_def: def,
                    target_flee: 80,
                    attacker_level: 1,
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
        SplashResult::Success { effects }
    }
}

// ---------------------------------------------------------------------------
// AC_CONCENTRATION (45) — Konzentration (Selbst-Buff, ASPD)
// ---------------------------------------------------------------------------

const CONCENTRATION_SP: [u32; 11] = [0, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AcConcentration;

impl SkillBehavior for AcConcentration {
    fn skill_id(&self) -> u16 {
        45
    }
    fn max_level(&self) -> u16 {
        10
    }
    fn is_attack_skill(&self) -> bool {
        false
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = CONCENTRATION_SP.get(level as usize).copied().unwrap_or(0);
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
                sc_type: ScType::Custom(45),
                level,
                duration_ms: duration,
                value: 10,
            }],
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

    fn targets() -> &'static [(EntityId, u32, u32)] {
        &[(EntityId(30), 25, 0)]
    }

    #[test]
    fn test_double_ids() {
        let skill = AcDouble;
        assert_eq!(skill.skill_id(), 46);
        assert!(skill.is_attack_skill());
    }

    #[test]
    fn test_double_damage() {
        let skill = AcDouble;
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(30)),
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
            ExecuteResult::Success { effects } => {
                assert_eq!(effects.len(), 1);
                match &effects[0] {
                    SkillEffect::Damage { target, amount, .. } => {
                        assert_eq!(*target, EntityId(30));
                        assert!(*amount > 0);
                    }
                    other => panic!("erwartete Damage, bekam {:?}", other),
                }
            }
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_shower_splash() {
        let skill = AcShower;
        assert_eq!(skill.nk(), SkillNk::Splash);
        let ctx = SplashContext {
            caster: EntityId(1),
            center: GridCoord { x: 5, y: 5 },
            radius_cells: 3,
            level: 5,
            caster_atk: 90,
            battle: battle(),
            targets: targets(),
        };
        match skill.on_splash(5, &ctx) {
            SplashResult::Success { effects } => {
                assert_eq!(effects.len(), 1);
                match &effects[0] {
                    SkillEffect::Damage { target, amount, .. } => {
                        assert_eq!(*target, EntityId(30));
                        assert!(*amount > 0);
                    }
                    other => panic!("erwartete Damage, bekam {:?}", other),
                }
            }
            SplashResult::Failed => panic!("Shower Splash sollte erfolgreich sein"),
        }
    }

    #[test]
    fn test_concentration_selfbuff() {
        let skill = AcConcentration;
        let ctx = RequirementContext {
            resources: CasterResources {
                hp: 100,
                max_hp: 100,
                sp: 10,
                max_sp: 100,
                ap: 0,
                ammo: 0,
            },
            has_items: &|_id, _amt| true,
            active_status: &[],
        };
        assert_eq!(skill.check_require(5, &ctx), RequirementResult::Ok);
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
            targets: targets(),
        };
        match skill.on_execute(5, &exec_ctx) {
            ExecuteResult::Success { effects } => match &effects[0] {
                SkillEffect::SelfBuff {
                    sc_type, duration_ms, ..
                } => {
                    assert_eq!(*sc_type, ScType::Custom(45));
                    assert!(*duration_ms > 0);
                }
                other => panic!("erwartete SelfBuff, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }
}
