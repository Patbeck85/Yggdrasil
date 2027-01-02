//! Monk / Champion-Skills (`MO_`).
//! Alle Skill-IDs entsprechen `vendor/rathena-ref/db/{pre-re,re}/skill_db.yml`
//! (REGEL NULL: keine erfundenen IDs).

use crate::{
    skill_factory::{SkillInf, SkillNk},
    skills::archetypes::GroundAreaSkill,
    skills::behavior::*,
};
use crate::{DamageType, ScType};
use rathena_game::combat::DamageCalcParams;

use serde::{Deserialize, Serialize};
use std::fmt::Debug;

// ---------------------------------------------------------------------------
// MO_TRIPLEATTACK (263) — Dreifachschlag (mehrere physische Treffer)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoTripleAttack;

impl SkillBehavior for MoTripleAttack {
    fn skill_id(&self) -> u16 {
        263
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
        let sp = [0u32, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
            .get(level as usize)
            .copied()
            .unwrap_or(0);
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
        let power = [0u32, 100, 100, 100, 100, 100, 100, 100, 100, 100, 100, 100, 100]
            .get(level as usize)
            .copied()
            .unwrap_or(100);
        let mut effects = Vec::new();
        // Dreifachschlag trifft bis zu drei Mal (hier: einmal pro übergebenem Ziel).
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
// MO_EXTREMITYFIST (271) — Extremity-Fist (ein massiver Schlag)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoExtremityFist;

impl SkillBehavior for MoExtremityFist {
    fn skill_id(&self) -> u16 {
        271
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
        let sp = [0u32, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
            .get(level as usize)
            .copied()
            .unwrap_or(0);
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
            cast_time_ms: 2000,
            delay_ms: 0,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        let power = [0u32, 250, 300, 350, 400, 450, 500, 550, 600, 650, 700, 750, 800]
            .get(level as usize)
            .copied()
            .unwrap_or(250);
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
// MO_COMBOFINISH (273) — Kombinations-Finisher (physische Einzelschaden)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoComboFinish;

impl SkillBehavior for MoComboFinish {
    fn skill_id(&self) -> u16 {
        273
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
        let sp = [0u32, 15, 18, 21, 24, 27, 30, 33, 36, 39, 42, 45, 48]
            .get(level as usize)
            .copied()
            .unwrap_or(0);
        if ctx.resources.sp < sp {
            return RequirementResult::MissingSp;
        }
        RequirementResult::Ok
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay {
            cast_time_ms: 0,
            delay_ms: 500,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        let power = [0u32, 130, 160, 190, 220, 250, 280, 310, 340, 370, 400, 430, 460]
            .get(level as usize)
            .copied()
            .unwrap_or(130);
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
// MO_STEELBODY (268) — Stahlkörper (Buff, reduziert Schaden)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoSteelBody;

impl SkillBehavior for MoSteelBody {
    fn skill_id(&self) -> u16 {
        268
    }
    fn max_level(&self) -> u16 {
        10
    }
    fn is_attack_skill(&self) -> bool {
        false
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = [0u32, 30, 35, 40, 45, 50, 55, 60, 65, 70, 75, 80, 85]
            .get(level as usize)
            .copied()
            .unwrap_or(0);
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
        let duration = 600000u32.saturating_add(
            ((level.cast_signed() as i32).saturating_mul(60000i32))
                .try_into()
                .unwrap_or(0),
        );
        ExecuteResult::Success {
            effects: vec![SkillEffect::SelfBuff {
                sc_type: ScType::Custom(268), // Steel Body
                level,
                duration_ms: duration,
                value: <i16 as std::convert::Into<i32>>::into(level.cast_signed()),
            }],
        }
    }
}

// ---------------------------------------------------------------------------
// MO_CALLSPIRITS (261) — Geister beschwören (Buff)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoCallSpirits;

impl SkillBehavior for MoCallSpirits {
    fn skill_id(&self) -> u16 {
        261
    }
    fn max_level(&self) -> u16 {
        10
    }
    fn is_attack_skill(&self) -> bool {
        false
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = [0u32, 25, 30, 35, 40, 45, 50, 55, 60, 65, 70, 75, 80]
            .get(level as usize)
            .copied()
            .unwrap_or(0);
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
                sc_type: ScType::Custom(261), // Call Spirits
                level,
                duration_ms: duration,
                value: <i16 as std::convert::Into<i32>>::into(level.cast_signed()),
            }],
        }
    }
}

// ---------------------------------------------------------------------------
// MO_BLADESTOP (269) — Klingenstopp (Buff, blockiert Angriffe)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoBladeStop;

impl SkillBehavior for MoBladeStop {
    fn skill_id(&self) -> u16 {
        269
    }
    fn max_level(&self) -> u16 {
        10
    }
    fn is_attack_skill(&self) -> bool {
        false
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = [0u32, 30, 35, 40, 45, 50, 55, 60, 65, 70, 75, 80, 85]
            .get(level as usize)
            .copied()
            .unwrap_or(0);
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
                sc_type: ScType::Custom(269), // Blade Stop
                level,
                duration_ms: duration,
                value: <i16 as std::convert::Into<i32>>::into(level.cast_signed()),
            }],
        }
    }
}

// ---------------------------------------------------------------------------
// MO_INVESTIGATE (266) — Erforschen (Passiv)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoInvestigate;

impl SkillBehavior for MoInvestigate {
    fn skill_id(&self) -> u16 {
        266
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
// MO_ABSORBSPIRITS (262) — Geister absorbieren (SP-Wiederherstellung)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoAbsorbSpirits;

impl SkillBehavior for MoAbsorbSpirits {
    fn skill_id(&self) -> u16 {
        262
    }
    fn max_level(&self) -> u16 {
        10
    }
    fn is_attack_skill(&self) -> bool {
        false
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = [0u32, 10, 12, 14, 16, 18, 20, 22, 24, 26, 28, 30, 32]
            .get(level as usize)
            .copied()
            .unwrap_or(0);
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
        let restore = [0u32, 20, 25, 30, 35, 40, 45, 50, 55, 60, 65, 70, 75]
            .get(level as usize)
            .copied()
            .unwrap_or(20);
        ExecuteResult::Success {
            effects: vec![SkillEffect::SelfBuff {
                sc_type: ScType::Custom(262), // Absorb Spirits (SP-Wiederherstellung)
                level,
                duration_ms: 30000,
                value: restore.cast_signed(),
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
        &[(EntityId(80), 18, 0)]
    }

    fn exec_ctx(target: EntityId, level: u16, caster_atk: u32) -> ExecuteContext<'static> {
        ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(target),
            level,
            battle: battle(),
            caster_atk,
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
        }
    }

    #[test]
    fn test_triple_attack_ids_and_damage() {
        let skill = MoTripleAttack;
        assert_eq!(skill.skill_id(), 263);
        assert!(skill.is_attack_skill());
        let ctx = exec_ctx(EntityId(80), 5, 100);
        match skill.on_execute(5, &ctx) {
            ExecuteResult::Success { effects } => {
                assert!(!effects.is_empty());
                match &effects[0] {
                    SkillEffect::Damage { amount, .. } => assert!(*amount > 0),
                    other => panic!("erwartete Damage, bekam {:?}", other),
                }
            }
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_extremity_fist_ids() {
        let skill = MoExtremityFist;
        assert_eq!(skill.skill_id(), 271);
        assert_eq!(skill.max_level(), 10);
    }

    #[test]
    fn test_combo_finish_damage() {
        let skill = MoComboFinish;
        let ctx = exec_ctx(EntityId(80), 5, 110);
        match skill.on_execute(5, &ctx) {
            ExecuteResult::Success { effects } => match &effects[0] {
                SkillEffect::Damage { amount, .. } => assert!(*amount > 0),
                other => panic!("erwartete Damage, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_steel_body_selfbuff() {
        let skill = MoSteelBody;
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
                    assert_eq!(*sc_type, ScType::Custom(268));
                }
                other => panic!("erwartete SelfBuff, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_call_spirits_selfbuff() {
        let skill = MoCallSpirits;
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
                    assert_eq!(*sc_type, ScType::Custom(261));
                }
                other => panic!("erwartete SelfBuff, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_investigate_passive() {
        let skill = MoInvestigate;
        assert!(!skill.is_attack_skill());
        assert_eq!(skill.inf(), SkillInf::empty());
        let ctx = RequirementContext {
            resources: CasterResources::default(),
            has_items: &|_id, _amt| true,
            active_status: &[],
        };
        assert_eq!(skill.check_require(5, &ctx), RequirementResult::Ok);
    }

    #[test]
    fn test_absorb_spirits_restore() {
        let skill = MoAbsorbSpirits;
        assert_eq!(skill.skill_id(), 262);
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
                SkillEffect::SelfBuff { value, .. } => assert_eq!(*value, 40), // Level 5,
                other => panic!("erwartete SelfBuff, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }
}

// ---------------------------------------------------------------------------
// MO_BODYRELOCATION (264) — Snap (Boden-Teleport, Monk/Champion)
// ---------------------------------------------------------------------------
pub const MO_BODYRELOCATION: GroundAreaSkill = GroundAreaSkill {
    skill_id: 264,
    max_level: 1,
    sp_cost: [0, 14, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    cast_time_ms: 0,
    delay_ms: 0,
    walk_delay_ms: 0,
    unit_id: 264,
    duration_ms: 5000,
    duration_per_level: 0,
    radius_cells: 1,
    tick_damage: [0; 13],
};
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_fun_call,
    clippy::panic,
    clippy::indexing_slicing,
    unused_imports
)]
mod mo_bodyrelocation_tests {
    use super::*;
    use crate::{BattleConfig, BattleFormula};
    use rathena_common::{EntityId, GridCoord};

    fn battle() -> &'static BattleFormula {
        Box::leak(Box::new(BattleFormula::new(BattleConfig::default())))
    }

    #[test]
    fn test_bodyrelocation_ids_and_ground() {
        let skill = MO_BODYRELOCATION;
        assert_eq!(skill.skill_id(), 264);
        assert_eq!(skill.max_level(), 1);
        assert!(skill.is_ground_skill());
        let pos = GridCoord { x: 10, y: 10 };
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Position(pos),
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
        match skill.on_execute(1, &ctx) {
            ExecuteResult::Success { effects } => match &effects[0] {
                SkillEffect::CreateGroundUnit { center, .. } => assert_eq!(*center, pos),
                other => panic!("erwartete CreateGroundUnit, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }
}
