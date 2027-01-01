//! 4th-Job-Skill-Implementierungen (davon 9 mit AP-Kosten / AP-Gain aus `skill_db.yml`).
//! Alle Skill-IDs entsprechen exakt `vendor/rathena-ref/db/re/skill_db.yml` (REGEL NULL).

// level_val! ersetzt direktes Array-Indexing (vermeidet clippy::indexing_slicing)
macro_rules! level_val {
    ($arr:expr, $level:expr) => {
        $arr.get($level as usize).copied().unwrap_or(0)
    };
}

use crate::{
    sc_data::ScType,
    skill_factory::{SkillInf, SkillNk},
    skills::behavior::*,
};
use rathena_game::combat::{DamageCalcParams, DamageType};
use serde::{Deserialize, Serialize};
use std::fmt::Debug;

// ============================================================================
// DRAGON KNIGHT (DK_, IDs 5201..5213, 6001, 6502)
// ============================================================================

// --- DK_DRAGONIC_AURA (5210) — AP-Kosten 120 ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DkDragonicAura;
impl SkillBehavior for DkDragonicAura {
    fn skill_id(&self) -> u16 {
        5210
    }
    fn max_level(&self) -> u16 {
        10
    }
    fn is_attack_skill(&self) -> bool {
        true
    }
    fn ap_cost(&self, _level: u16) -> u32 {
        120
    }
    fn check_require(&self, _level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        if ctx.resources.sp < 100 {
            return RequirementResult::MissingSp;
        }
        ap_require_ok(120, ctx)
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay {
            cast_time_ms: 1000,
            delay_ms: 60000,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, _level: u16, _ctx: &ExecuteContext<'_>) -> ExecuteResult {
        ExecuteResult::Success { effects: vec![] }
    }
}

// --- DK_DRAGONIC_BREATH (6001) — GiveAp 2 ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DkDragonicBreath;
impl SkillBehavior for DkDragonicBreath {
    fn skill_id(&self) -> u16 {
        6001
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
        SkillInf::ATTACK | SkillInf::GROUND
    }
    fn give_ap(&self, _level: u16) -> u32 {
        2
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = level_val!([0u32, 61, 64, 67, 70, 73, 76, 79, 82, 85, 88], level);
        if ctx.resources.sp < sp {
            return RequirementResult::MissingSp;
        }
        RequirementResult::Ok
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay {
            cast_time_ms: 2000,
            delay_ms: 500,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, _level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        let mut effects = Vec::new();
        for &(target, def, _mdef) in ctx.targets {
            let dmg = ctx
                .battle
                .calc_physical_damage_with_traits(
                    DamageCalcParams {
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
                    },
                    &Default::default(),
                )
                .damage;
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

// --- DK_DRAGONIC_PIERCE (6502) — GiveAp 2, Kritisch ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DkDragonicPierce;
impl SkillBehavior for DkDragonicPierce {
    fn skill_id(&self) -> u16 {
        6502
    }
    fn max_level(&self) -> u16 {
        5
    }
    fn is_attack_skill(&self) -> bool {
        true
    }
    fn nk(&self) -> SkillNk {
        SkillNk::Critical
    }
    fn inf(&self) -> SkillInf {
        SkillInf::ATTACK
    }
    fn give_ap(&self, _level: u16) -> u32 {
        2
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = level_val!([0u32, 45, 50, 55, 60, 65], level);
        if ctx.resources.sp < sp {
            return RequirementResult::MissingSp;
        }
        RequirementResult::Ok
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay {
            cast_time_ms: 500,
            delay_ms: 500,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, _level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        let mut effects = Vec::new();
        for &(target, def, _mdef) in ctx.targets {
            let dmg = ctx
                .battle
                .calc_physical_damage_with_traits(
                    DamageCalcParams {
                        attacker_atk: ctx.caster_atk,
                        attacker_hit: 95,
                        target_def: def,
                        target_flee: 80,
                        attacker_level: ctx.caster_base_level,
                        target_level: 1,
                        weapon_size_mod: 1.0,
                        target_size_mod: 1.0,
                        is_critical: true,
                        ..Default::default()
                    },
                    &Default::default(),
                )
                .damage;
            effects.push(SkillEffect::Damage {
                target,
                amount: dmg,
                critical: true,
                damage_type: DamageType::Physical,
            });
        }
        ExecuteResult::Success { effects }
    }
}

// ============================================================================
// ARCH MAGE (AG_, IDs 5214..5237)
// ============================================================================

// --- AG_CLIMAX (5232) — AP-Kosten 125 ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgClimax;
impl SkillBehavior for AgClimax {
    fn skill_id(&self) -> u16 {
        5232
    }
    fn max_level(&self) -> u16 {
        5
    }
    fn is_attack_skill(&self) -> bool {
        false
    }
    fn ap_cost(&self, _level: u16) -> u32 {
        125
    }
    fn check_require(&self, _level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        if ctx.resources.sp < 60 {
            return RequirementResult::MissingSp;
        }
        ap_require_ok(125, ctx)
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay {
            cast_time_ms: 4000,
            delay_ms: 60000,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, _level: u16, _ctx: &ExecuteContext<'_>) -> ExecuteResult {
        ExecuteResult::Success {
            effects: vec![SkillEffect::SelfBuff {
                sc_type: ScType::Custom(5232),
                level: 1,
                duration_ms: 300000,
                value: 1,
            }],
        }
    }
}

// --- AG_CRIMSON_ARROW (5235) — GiveAp 2 ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgCrimsonArrow;
impl SkillBehavior for AgCrimsonArrow {
    fn skill_id(&self) -> u16 {
        5235
    }
    fn max_level(&self) -> u16 {
        5
    }
    fn is_attack_skill(&self) -> bool {
        true
    }
    fn give_ap(&self, _level: u16) -> u32 {
        2
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = level_val!([0u32, 74, 78, 82, 86, 90], level);
        if ctx.resources.sp < sp {
            return RequirementResult::MissingSp;
        }
        RequirementResult::Ok
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay {
            cast_time_ms: 4000,
            delay_ms: 300,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, _level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        let mut effects = Vec::new();
        for &(target, _def, mdef) in ctx.targets {
            let dmg = ctx
                .battle
                .calc_magical_damage_with_traits(ctx.caster_matk, mdef, 1, 1, false, &Default::default())
                .damage;
            effects.push(SkillEffect::Damage {
                target,
                amount: dmg,
                critical: false,
                damage_type: DamageType::Magical,
            });
        }
        ExecuteResult::Success { effects }
    }
}

// ============================================================================
// INQUISITOR (IQ_, IDs 5238..5255)
// ============================================================================

// --- IQ_JUDGE (5247) — AP-Kosten pro Level 80..40 ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct IqJudge;
impl SkillBehavior for IqJudge {
    fn skill_id(&self) -> u16 {
        5247
    }
    fn max_level(&self) -> u16 {
        5
    }
    fn is_attack_skill(&self) -> bool {
        false
    }
    fn ap_cost(&self, level: u16) -> u32 {
        level_val!([0u32, 80, 70, 60, 50, 40], level)
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        if ctx.resources.sp < 60 {
            return RequirementResult::MissingSp;
        }
        ap_require_ok(self.ap_cost(level), ctx)
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay {
            cast_time_ms: 2000,
            delay_ms: 60000,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, _level: u16, _ctx: &ExecuteContext<'_>) -> ExecuteResult {
        ExecuteResult::Success {
            effects: vec![SkillEffect::SelfBuff {
                sc_type: ScType::Custom(5247),
                level: 1,
                duration_ms: 300000,
                value: 1,
            }],
        }
    }
}

// ============================================================================
// CARDINAL (CD_, IDs 5268..5285)
// ============================================================================

// --- CD_DILECTIO_HEAL (5280) — GiveAp 1, Heilung ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CdDilectioHeal;
impl SkillBehavior for CdDilectioHeal {
    fn skill_id(&self) -> u16 {
        5280
    }
    fn max_level(&self) -> u16 {
        5
    }
    fn is_attack_skill(&self) -> bool {
        false
    }
    fn give_ap(&self, _level: u16) -> u32 {
        1
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = level_val!([0u32, 50, 55, 60, 65, 70], level);
        if ctx.resources.sp < sp {
            return RequirementResult::MissingSp;
        }
        RequirementResult::Ok
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay {
            cast_time_ms: 1500,
            delay_ms: 300,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        let amount = level_val!([0u32, 100, 150, 200, 250, 300], level);
        let mut effects = Vec::new();
        for &(target, _, _) in ctx.targets {
            effects.push(SkillEffect::Heal { target, amount });
        }
        ExecuteResult::Success { effects }
    }
}

// --- CD_BENEDICTUM (5282) — GiveAp 2, Buff ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CdBenedictum;
impl SkillBehavior for CdBenedictum {
    fn skill_id(&self) -> u16 {
        5282
    }
    fn max_level(&self) -> u16 {
        5
    }
    fn is_attack_skill(&self) -> bool {
        false
    }
    fn give_ap(&self, _level: u16) -> u32 {
        2
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = level_val!([0u32, 70, 75, 80, 85, 90], level);
        if ctx.resources.sp < sp {
            return RequirementResult::MissingSp;
        }
        RequirementResult::Ok
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay {
            cast_time_ms: 1000,
            delay_ms: 250,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, level: u16, _ctx: &ExecuteContext<'_>) -> ExecuteResult {
        let duration = level_val!([0u32, 120000, 150000, 180000, 210000, 240000], level);
        ExecuteResult::Success {
            effects: vec![SkillEffect::SelfBuff {
                sc_type: ScType::Custom(5282),
                level,
                duration_ms: duration,
                value: 1,
            }],
        }
    }
}

// ============================================================================
// SHADOW CROSS (SHC_, IDs 5285..5294)
// ============================================================================

// --- SHC_SHADOW_EXCEED (5285) — AP-Kosten pro Level 156..120 ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShcShadowExceed;
impl SkillBehavior for ShcShadowExceed {
    fn skill_id(&self) -> u16 {
        5285
    }
    fn max_level(&self) -> u16 {
        10
    }
    fn is_attack_skill(&self) -> bool {
        false
    }
    fn ap_cost(&self, level: u16) -> u32 {
        level_val!([0u32, 156, 152, 148, 144, 140, 136, 132, 128, 124, 120], level)
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        if ctx.resources.sp < 100 {
            return RequirementResult::MissingSp;
        }
        ap_require_ok(self.ap_cost(level), ctx)
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay {
            cast_time_ms: 1000,
            delay_ms: 60000,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, _level: u16, _ctx: &ExecuteContext<'_>) -> ExecuteResult {
        ExecuteResult::Success {
            effects: vec![SkillEffect::SelfBuff {
                sc_type: ScType::Custom(5285),
                level: 1,
                duration_ms: 300000,
                value: 1,
            }],
        }
    }
}

// --- SHC_IMPACT_CRATER (5292) — GiveAp 3 ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShcImpactCrater;
impl SkillBehavior for ShcImpactCrater {
    fn skill_id(&self) -> u16 {
        5292
    }
    fn max_level(&self) -> u16 {
        5
    }
    fn is_attack_skill(&self) -> bool {
        true
    }
    fn nk(&self) -> SkillNk {
        SkillNk::Critical
    }
    fn inf(&self) -> SkillInf {
        SkillInf::ATTACK | SkillInf::SELF
    }
    fn give_ap(&self, _level: u16) -> u32 {
        3
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = level_val!([0u32, 53, 56, 59, 62, 65], level);
        if ctx.resources.sp < sp {
            return RequirementResult::MissingSp;
        }
        RequirementResult::Ok
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay {
            cast_time_ms: 0,
            delay_ms: 2375,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, _level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        let mut effects = Vec::new();
        for &(target, def, _mdef) in ctx.targets {
            let dmg = ctx
                .battle
                .calc_physical_damage_with_traits(
                    DamageCalcParams {
                        attacker_atk: ctx.caster_atk,
                        attacker_hit: 95,
                        target_def: def,
                        target_flee: 80,
                        attacker_level: ctx.caster_base_level,
                        target_level: 1,
                        weapon_size_mod: 1.0,
                        target_size_mod: 1.0,
                        is_critical: true,
                        ..Default::default()
                    },
                    &Default::default(),
                )
                .damage;
            effects.push(SkillEffect::Damage {
                target,
                amount: dmg,
                critical: true,
                damage_type: DamageType::Physical,
            });
        }
        ExecuteResult::Success { effects }
    }
}

// ============================================================================
// MEISTER (MT_, IDs 5295..5306, 6506..6508)
// ============================================================================

// --- MT_AXE_STOMP (5295) — GiveAp 3 ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MtAxeStomp;
impl SkillBehavior for MtAxeStomp {
    fn skill_id(&self) -> u16 {
        5295
    }
    fn max_level(&self) -> u16 {
        5
    }
    fn is_attack_skill(&self) -> bool {
        true
    }
    fn nk(&self) -> SkillNk {
        SkillNk::Splash
    }
    fn inf(&self) -> SkillInf {
        SkillInf::ATTACK | SkillInf::SELF
    }
    fn give_ap(&self, _level: u16) -> u32 {
        3
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = level_val!([0u32, 45, 55, 65, 75, 85], level);
        if ctx.resources.sp < sp {
            return RequirementResult::MissingSp;
        }
        RequirementResult::Ok
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay {
            cast_time_ms: 0,
            delay_ms: 700,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, _level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        let mut effects = Vec::new();
        for &(target, def, _mdef) in ctx.targets {
            let dmg = ctx
                .battle
                .calc_physical_damage_with_traits(
                    DamageCalcParams {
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
                    },
                    &Default::default(),
                )
                .damage;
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

// --- MT_ENERGY_CANNONADE (6508) — GiveAp 3 ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MtEnergyCannonade;
impl SkillBehavior for MtEnergyCannonade {
    fn skill_id(&self) -> u16 {
        6508
    }
    fn max_level(&self) -> u16 {
        5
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
    fn give_ap(&self, _level: u16) -> u32 {
        3
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = level_val!([0u32, 58, 64, 70, 76, 82], level);
        if ctx.resources.sp < sp {
            return RequirementResult::MissingSp;
        }
        RequirementResult::Ok
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay {
            cast_time_ms: 1500,
            delay_ms: 1250,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, _level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        let mut effects = Vec::new();
        for &(target, def, _mdef) in ctx.targets {
            let dmg = ctx
                .battle
                .calc_physical_damage_with_traits(
                    DamageCalcParams {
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
                    },
                    &Default::default(),
                )
                .damage;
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

// ============================================================================
// WINDHAWK (WH_, IDs 5323..5336)
// ============================================================================

// --- WH_CALAMITYGALE (5328) — AP-Kosten 120 ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WhCalamityGale;
impl SkillBehavior for WhCalamityGale {
    fn skill_id(&self) -> u16 {
        5328
    }
    fn max_level(&self) -> u16 {
        1
    }
    fn is_attack_skill(&self) -> bool {
        false
    }
    fn ap_cost(&self, _level: u16) -> u32 {
        120
    }
    fn check_require(&self, _level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        if ctx.resources.sp < 300 {
            return RequirementResult::MissingSp;
        }
        ap_require_ok(120, ctx)
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay {
            cast_time_ms: 2000,
            delay_ms: 60000,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, _level: u16, _ctx: &ExecuteContext<'_>) -> ExecuteResult {
        ExecuteResult::Success {
            effects: vec![SkillEffect::SelfBuff {
                sc_type: ScType::Custom(5328),
                level: 1,
                duration_ms: 180000,
                value: 1,
            }],
        }
    }
}

// ============================================================================
// Tests
// ============================================================================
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
        &[(EntityId(10), 20, 0)]
    }

    fn exec_ctx(target: EntityId, level: u16, caster_atk: u32, caster_matk: u32) -> ExecuteContext<'static> {
        ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(target),
            level,
            battle: battle(),
            caster_atk,
            caster_matk,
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

    fn resources(ap: u32, sp: u32, hp: u32) -> CasterResources {
        CasterResources {
            hp,
            max_hp: hp,
            sp,
            max_sp: sp,
            ap,
            ammo: 0,
        }
    }

    fn req_ctx(resources: CasterResources) -> RequirementContext<'static> {
        RequirementContext {
            resources,
            has_items: &|_id, _amt| true,
            active_status: &[],
        }
    }

    // --- IDs ---
    #[test]
    fn test_dk_dragonic_aura_id() {
        assert_eq!(DkDragonicAura.skill_id(), 5210);
        assert_eq!(DkDragonicAura.max_level(), 10);
    }
    #[test]
    fn test_dk_dragonic_breath_id() {
        assert_eq!(DkDragonicBreath.skill_id(), 6001);
        assert_eq!(DkDragonicBreath.max_level(), 10);
    }
    #[test]
    fn test_dk_dragonic_pierce_id() {
        assert_eq!(DkDragonicPierce.skill_id(), 6502);
        assert_eq!(DkDragonicPierce.max_level(), 5);
    }
    #[test]
    fn test_ag_climax_id() {
        assert_eq!(AgClimax.skill_id(), 5232);
        assert_eq!(AgClimax.max_level(), 5);
    }
    #[test]
    fn test_ag_crimson_arrow_id() {
        assert_eq!(AgCrimsonArrow.skill_id(), 5235);
        assert_eq!(AgCrimsonArrow.max_level(), 5);
    }
    #[test]
    fn test_iq_judge_id() {
        assert_eq!(IqJudge.skill_id(), 5247);
        assert_eq!(IqJudge.max_level(), 5);
    }
    #[test]
    fn test_cd_dilectio_heal_id() {
        assert_eq!(CdDilectioHeal.skill_id(), 5280);
        assert_eq!(CdDilectioHeal.max_level(), 5);
    }
    #[test]
    fn test_cd_benedictum_id() {
        assert_eq!(CdBenedictum.skill_id(), 5282);
        assert_eq!(CdBenedictum.max_level(), 5);
    }
    #[test]
    fn test_shc_shadow_exceed_id() {
        assert_eq!(ShcShadowExceed.skill_id(), 5285);
        assert_eq!(ShcShadowExceed.max_level(), 10);
    }
    #[test]
    fn test_shc_impact_crater_id() {
        assert_eq!(ShcImpactCrater.skill_id(), 5292);
        assert_eq!(ShcImpactCrater.max_level(), 5);
    }
    #[test]
    fn test_mt_axe_stomp_id() {
        assert_eq!(MtAxeStomp.skill_id(), 5295);
        assert_eq!(MtAxeStomp.max_level(), 5);
    }
    #[test]
    fn test_mt_energy_cannonade_id() {
        assert_eq!(MtEnergyCannonade.skill_id(), 6508);
        assert_eq!(MtEnergyCannonade.max_level(), 5);
    }
    #[test]
    fn test_wh_calamity_gale_id() {
        assert_eq!(WhCalamityGale.skill_id(), 5328);
        assert_eq!(WhCalamityGale.max_level(), 1);
    }

    // --- AP-Cost ---
    #[test]
    fn test_dk_dragonic_aura_ap_cost_120() {
        assert_eq!(DkDragonicAura.ap_cost(1), 120);
    }
    #[test]
    fn test_dk_dragonic_breath_give_ap_2() {
        assert_eq!(DkDragonicBreath.give_ap(1), 2);
    }
    #[test]
    fn test_dk_dragonic_pierce_give_ap_2() {
        assert_eq!(DkDragonicPierce.give_ap(1), 2);
    }
    #[test]
    fn test_ag_climax_ap_cost_125() {
        assert_eq!(AgClimax.ap_cost(1), 125);
    }
    #[test]
    fn test_ag_crimson_arrow_give_ap_2() {
        assert_eq!(AgCrimsonArrow.give_ap(1), 2);
    }
    #[test]
    fn test_iq_judge_ap_cost_levels() {
        assert_eq!(IqJudge.ap_cost(1), 80);
        assert_eq!(IqJudge.ap_cost(5), 40);
    }
    #[test]
    fn test_cd_dilectio_heal_give_ap_1() {
        assert_eq!(CdDilectioHeal.give_ap(1), 1);
    }
    #[test]
    fn test_cd_benedictum_give_ap_2() {
        assert_eq!(CdBenedictum.give_ap(1), 2);
    }
    #[test]
    fn test_shc_shadow_exceed_ap_cost_levels() {
        assert_eq!(ShcShadowExceed.ap_cost(1), 156);
        assert_eq!(ShcShadowExceed.ap_cost(10), 120);
    }
    #[test]
    fn test_shc_impact_crater_give_ap_3() {
        assert_eq!(ShcImpactCrater.give_ap(1), 3);
    }
    #[test]
    fn test_mt_axe_stomp_give_ap_3() {
        assert_eq!(MtAxeStomp.give_ap(1), 3);
    }
    #[test]
    fn test_mt_energy_cannonade_give_ap_3() {
        assert_eq!(MtEnergyCannonade.give_ap(1), 3);
    }
    #[test]
    fn test_wh_calamity_gale_ap_cost_120() {
        assert_eq!(WhCalamityGale.ap_cost(1), 120);
    }

    // --- AP-Check: ausreichend AP & SP -> Ok ---
    #[test]
    fn test_ap_check_sufficient() {
        let skill = DkDragonicAura;
        let ctx = req_ctx(resources(200, 200, 100));
        assert_eq!(skill.check_require(1, &ctx), RequirementResult::Ok);
    }

    // --- AP-Check: zu wenig AP -> MissingAp ---
    #[test]
    fn test_ap_check_missing_ap() {
        let skill = DkDragonicAura;
        let ctx = req_ctx(resources(10, 200, 100));
        assert_eq!(skill.check_require(1, &ctx), RequirementResult::MissingAp);
    }

    // --- AP-Check: zu wenig SP -> MissingSp (auch wenn AP reicht) ---
    #[test]
    fn test_ap_check_missing_sp_despite_ap() {
        let skill = DkDragonicAura;
        let ctx = req_ctx(resources(200, 10, 100));
        assert_eq!(skill.check_require(1, &ctx), RequirementResult::MissingSp);
    }

    // --- IQ_Judge level-abhängige AP-Kosten ---
    #[test]
    fn test_iq_judge_ap_require_scales() {
        let skill = IqJudge;
        let ctx_lvl1 = req_ctx(resources(80, 100, 100));
        assert_eq!(skill.check_require(1, &ctx_lvl1), RequirementResult::Ok);
        let ctx_lvl1_low = req_ctx(resources(79, 100, 100));
        assert_eq!(skill.check_require(1, &ctx_lvl1_low), RequirementResult::MissingAp);
        let ctx_lvl5 = req_ctx(resources(40, 100, 100));
        assert_eq!(skill.check_require(5, &ctx_lvl5), RequirementResult::Ok);
    }

    // --- Damage-Ausführung liefert positiven Schaden ---
    #[test]
    fn test_dk_dragonic_breath_damage_positive() {
        let skill = DkDragonicBreath;
        let ctx = exec_ctx(EntityId(10), 5, 120, 0);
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

    // --- CD_DilectioHeal heilt ---
    #[test]
    fn test_cd_dilectio_heal_heals() {
        let skill = CdDilectioHeal;
        let ctx = exec_ctx(EntityId(10), 1, 0, 100);
        match skill.on_execute(1, &ctx) {
            ExecuteResult::Success { effects } => match &effects[0] {
                SkillEffect::Heal { amount, .. } => assert!(*amount > 0),
                other => panic!("erwartete Heal, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }
}
