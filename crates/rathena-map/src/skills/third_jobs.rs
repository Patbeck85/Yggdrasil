//! 3rd-Job-Skill-Implementierungen (Transcendent / 3rd Class).
//! Alle Skill-IDs entsprechen exakt `vendor/rathena-ref/db/re/skill_db.yml` (REGEL NULL).
//! Keine erfundenen IDs — Skills, die nicht in der DB stehen, bleiben REM-6.2b-Remainder.

//
//  3rd-Job-Skill-Implementierungen (Transcendent / 3rd Class).
//  Alle Skill-IDs entsprechen exakt `vendor/rathena-ref/db/re/skill_db.yml` (REGEL NULL).
//  Keine erfundenen IDs — Skills, die nicht in der DB stehen, bleiben REM-6.2b-Remainder.
//
// level_val! ersetzt direktes Array-Indexing (vermeidet clippy::indexing_slicing)
// und ist konsistent mit dem Muster in knight.rs / mage.rs usw.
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
// RUNE KNIGHT (RK_, IDs 2001..2020)
// ============================================================================

// --- RK_DRAGONBREATH (2008) — Boden-Skill, State: Ridingdragon ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RkDragonBreath;
impl SkillBehavior for RkDragonBreath {
    fn skill_id(&self) -> u16 {
        2008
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
    fn is_ground_skill(&self) -> bool {
        true
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = level_val!([0u32, 30, 35, 40, 45, 50, 55, 60, 65, 70, 75], level);
        if ctx.resources.sp < sp {
            return RequirementResult::MissingSp;
        }
        ap_require_ok(0, ctx)
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        let cast = level_val!([0u32, 0, 0, 0, 1000, 1000, 1000, 1500, 1500, 2000, 2000], _level);
        CastDelay {
            cast_time_ms: cast,
            delay_ms: 2000,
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
                .damage
                .saturating_mul(100)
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

// --- RK_IGNITIONBREAK (2006) — Selbst-Splash, Kritisch ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RkIgnitionBreak;
impl SkillBehavior for RkIgnitionBreak {
    fn skill_id(&self) -> u16 {
        2006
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
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = level_val!([0u32, 35, 40, 45, 50, 55], level);
        if ctx.resources.sp < sp {
            return RequirementResult::MissingSp;
        }
        RequirementResult::Ok
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay {
            cast_time_ms: 1000,
            delay_ms: 2000,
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

// --- RK_HUNDREDSPEAR (2004) — Mehrfachtreffer Speer ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RkHundredSpear;
impl SkillBehavior for RkHundredSpear {
    fn skill_id(&self) -> u16 {
        2004
    }
    fn max_level(&self) -> u16 {
        10
    }
    fn is_attack_skill(&self) -> bool {
        true
    }
    fn inf(&self) -> SkillInf {
        SkillInf::ATTACK
    }
    fn check_require(&self, _level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        if ctx.resources.sp < 60 {
            return RequirementResult::MissingSp;
        }
        RequirementResult::Ok
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay {
            cast_time_ms: 0,
            delay_ms: 3000,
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
                .damage
                .saturating_mul(100)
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

// ============================================================================
// WARLOCK (WL_, IDs 2201..2232)
// ============================================================================

// --- WL_CRIMSONROCK (2211) — Multi-Hit Feuer-Splash ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WlCrimsonRock;
impl SkillBehavior for WlCrimsonRock {
    fn skill_id(&self) -> u16 {
        2211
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
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = level_val!([0u32, 60, 70, 80, 90, 100], level);
        if ctx.resources.sp < sp {
            return RequirementResult::MissingSp;
        }
        RequirementResult::Ok
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay {
            cast_time_ms: 5000,
            delay_ms: 5000,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, _level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        let mut effects = Vec::new();
        for &(target, _def, mdef) in ctx.targets {
            let dmg = ctx
                .battle
                .calc_magical_damage_with_traits(ctx.caster_matk, mdef, 1, 1, false, &Default::default())
                .damage
                .saturating_mul(100)
                .saturating_div(100);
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

// --- WL_TETRAVORTEX (2217) — Einzelziel-Magie ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WlTetraVortex;
impl SkillBehavior for WlTetraVortex {
    fn skill_id(&self) -> u16 {
        2217
    }
    fn max_level(&self) -> u16 {
        10
    }
    fn is_attack_skill(&self) -> bool {
        true
    }
    fn inf(&self) -> SkillInf {
        SkillInf::ATTACK
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = level_val!([0u32, 120, 150, 180, 210, 240, 200, 240, 280, 320, 360], level);
        if ctx.resources.sp < sp {
            return RequirementResult::MissingSp;
        }
        RequirementResult::Ok
    }
    fn calc_cast_delay(&self, level: u16) -> CastDelay {
        let cast = level_val!(
            [0u32, 5000, 6000, 7000, 8000, 9000, 10000, 11000, 12000, 13000, 14000],
            level
        );
        CastDelay {
            cast_time_ms: cast,
            delay_ms: 15000,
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

// --- WL_HELLINFERNO (2212) — Feuer-Splash ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WlHellInferno;
impl SkillBehavior for WlHellInferno {
    fn skill_id(&self) -> u16 {
        2212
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
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = level_val!([0u32, 64, 70, 76, 82, 88], level);
        if ctx.resources.sp < sp {
            return RequirementResult::MissingSp;
        }
        RequirementResult::Ok
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay {
            cast_time_ms: 3000,
            delay_ms: 3000,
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
// RANGER (RA_, IDs 2233..2254)
// ============================================================================

// --- RA_ARROWSTORM (2233) — Multi-Hit, Waffe: Bow, Munition: Arrow ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RaArrowStorm;
impl SkillBehavior for RaArrowStorm {
    fn skill_id(&self) -> u16 {
        2233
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
        let sp = level_val!([0u32, 24, 28, 32, 36, 40, 44, 48, 52, 56, 60], level);
        if ctx.resources.sp < sp {
            return RequirementResult::MissingSp;
        }
        RequirementResult::Ok
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay {
            cast_time_ms: 2000,
            delay_ms: 3200,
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
// ARCH BISHOP (AB_, IDs 2038, 2040, 2051)
// ============================================================================

// --- AB_JUDEX (2038) — Heilig-Splash ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AbJudex;
impl SkillBehavior for AbJudex {
    fn skill_id(&self) -> u16 {
        2038
    }
    fn max_level(&self) -> u16 {
        10
    }
    fn is_attack_skill(&self) -> bool {
        true
    }
    fn inf(&self) -> SkillInf {
        SkillInf::ATTACK
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = level_val!([0u32, 20, 23, 26, 29, 32, 34, 36, 38, 40, 42], level);
        if ctx.resources.sp < sp {
            return RequirementResult::MissingSp;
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

// --- AB_ADORAMUS (2040) — Multi-Hit Heilig, ItemCost: Blue_Gemstone ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AbAdoramus;
impl SkillBehavior for AbAdoramus {
    fn skill_id(&self) -> u16 {
        2040
    }
    fn max_level(&self) -> u16 {
        10
    }
    fn is_attack_skill(&self) -> bool {
        true
    }
    fn inf(&self) -> SkillInf {
        SkillInf::ATTACK
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = level_val!([0u32, 22, 28, 34, 40, 46, 52, 58, 64, 70, 76], level);
        if ctx.resources.sp < sp {
            return RequirementResult::MissingSp;
        }
        if !(ctx.has_items)(603, 1) {
            return RequirementResult::MissingItem(603);
        }
        RequirementResult::Ok
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay {
            cast_time_ms: 2000,
            delay_ms: 2500,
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

// --- AB_HIGHNESSHEAL (2051) — Zielheilung (Support) ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AbHighnessHeal;
impl SkillBehavior for AbHighnessHeal {
    fn skill_id(&self) -> u16 {
        2051
    }
    fn max_level(&self) -> u16 {
        5
    }
    fn is_attack_skill(&self) -> bool {
        false
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = level_val!([0u32, 70, 100, 130, 160, 190], level);
        if ctx.resources.sp < sp {
            return RequirementResult::MissingSp;
        }
        RequirementResult::Ok
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay {
            cast_time_ms: 1000,
            delay_ms: 3000,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        let mut effects = Vec::new();
        for &(target, _, _) in ctx.targets {
            let heal = ctx
                .battle
                .calc_magical_damage_with_traits(ctx.caster_matk, 0, 1, 1, false, &Default::default())
                .damage
                .saturating_add(
                    ((level.cast_signed() as i32).saturating_mul(50i32))
                        .try_into()
                        .unwrap_or(0),
                );
            effects.push(SkillEffect::Heal { target, amount: heal });
        }
        ExecuteResult::Success { effects }
    }
}

// ============================================================================
// MECHANIC / GENETIC (GN_, IDs 2474..2498) — repräsentativ: Cart Cannon
// ============================================================================

// --- GN_CARTCANNON (2477) — Waffe: Cart, Munition: Cannonball ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GnCartCannon;
impl SkillBehavior for GnCartCannon {
    fn skill_id(&self) -> u16 {
        2477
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
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = level_val!([0u32, 40, 42, 46, 48, 50], level);
        if ctx.resources.sp < sp {
            return RequirementResult::MissingSp;
        }
        RequirementResult::Ok
    }
    fn calc_cast_delay(&self, level: u16) -> CastDelay {
        let cast = level_val!([0u32, 1000, 1500, 2000, 2500, 3000], level);
        CastDelay {
            cast_time_ms: cast,
            delay_ms: 0,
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
// GUILLOTINE CROSS (GC_, IDs 2021..2037) — repräsentativ: Cross Impact
// ============================================================================

// --- GC_CROSSIMPACT (2022) — Multi-Hit, Kritisch ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GcCrossImpact;
impl SkillBehavior for GcCrossImpact {
    fn skill_id(&self) -> u16 {
        2022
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
    fn check_require(&self, _level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        if ctx.resources.sp < 40 {
            return RequirementResult::MissingSp;
        }
        RequirementResult::Ok
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay {
            cast_time_ms: 0,
            delay_ms: 350,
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
// ROYAL GUARD (LG_, IDs 2307..2325) — repräsentativ: Banishing Point + Over Brand
// ============================================================================

// --- LG_BANISHINGPOINT (2308) — Einzelschaden, Waffe: Speer ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LgBanishingPoint;
impl SkillBehavior for LgBanishingPoint {
    fn skill_id(&self) -> u16 {
        2308
    }
    fn max_level(&self) -> u16 {
        10
    }
    fn is_attack_skill(&self) -> bool {
        true
    }
    fn inf(&self) -> SkillInf {
        SkillInf::ATTACK
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = level_val!([0u32, 20, 22, 24, 26, 28, 30, 32, 34, 36, 38], level);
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

// --- LG_OVERBRAND (2317) — Selbst-Splash, Multi-Hit ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LgOverBrand;
impl SkillBehavior for LgOverBrand {
    fn skill_id(&self) -> u16 {
        2317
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
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = level_val!([0u32, 20, 30, 40, 50, 60], level);
        if ctx.resources.sp < sp {
            return RequirementResult::MissingSp;
        }
        RequirementResult::Ok
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay {
            cast_time_ms: 500,
            delay_ms: 300,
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
// SORCERER (SO_, IDs 2443..2468) — repräsentativ: Psychic Wave
// ============================================================================

// --- SO_PSYCHIC_WAVE (2449) — Boden-Skill-Unit ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SoPsychicWave;
impl SkillBehavior for SoPsychicWave {
    fn skill_id(&self) -> u16 {
        2449
    }
    fn max_level(&self) -> u16 {
        5
    }
    fn is_attack_skill(&self) -> bool {
        true
    }
    fn is_ground_skill(&self) -> bool {
        true
    }
    fn nk(&self) -> SkillNk {
        SkillNk::Splash
    }
    fn inf(&self) -> SkillInf {
        SkillInf::ATTACK | SkillInf::GROUND
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = level_val!([0u32, 48, 56, 64, 70, 78], level);
        if ctx.resources.sp < sp {
            return RequirementResult::MissingSp;
        }
        RequirementResult::Ok
    }
    fn calc_cast_delay(&self, level: u16) -> CastDelay {
        let cast = level_val!([0u32, 8000, 9000, 10000, 11000, 12000], level);
        CastDelay {
            cast_time_ms: cast,
            delay_ms: 5000,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, _level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        match ctx.target {
            crate::unit_controller::CastTarget::Position(pos) => ExecuteResult::Success {
                effects: vec![SkillEffect::CreateGroundUnit {
                    center: pos,
                    unit_id: 1,
                    skill_level: 1,
                    duration_ms: 3200,
                    radius_cells: 5,
                }],
            },
            crate::unit_controller::CastTarget::Id(_) => ExecuteResult::Failed {
                reason: ExecuteFailure::TargetInvalid,
            },
        }
    }
}

// ============================================================================
// SURA (SR_, IDs 2326..2348) — repräsentativ: Tiger Cannon + Gate of Hell
// ============================================================================

// --- SR_TIGERCANNON (2330) — Selbst-Splash, SpiritSphereCost 2 ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SrTigerCannon;
impl SkillBehavior for SrTigerCannon {
    fn skill_id(&self) -> u16 {
        2330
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
        SkillInf::ATTACK | SkillInf::SELF
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = level_val!([0u32, 30, 35, 40, 45, 50, 55, 60, 65, 70, 75], level);
        if ctx.resources.sp < sp {
            return RequirementResult::MissingSp;
        }
        RequirementResult::Ok
    }
    fn calc_cast_delay(&self, level: u16) -> CastDelay {
        let cast = level_val!(
            [0u32, 1100, 1200, 1300, 1400, 1500, 1600, 1700, 1800, 1900, 2000],
            level
        );
        CastDelay {
            cast_time_ms: cast,
            delay_ms: 3000,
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

// --- SR_GATEOFHELL (2343) — Multi-Hit Angriff ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SrGateOfHell;
impl SkillBehavior for SrGateOfHell {
    fn skill_id(&self) -> u16 {
        2343
    }
    fn max_level(&self) -> u16 {
        10
    }
    fn is_attack_skill(&self) -> bool {
        true
    }
    fn inf(&self) -> SkillInf {
        SkillInf::ATTACK
    }
    fn check_require(&self, _level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        if ctx.resources.sp < 100 {
            return RequirementResult::MissingSp;
        }
        RequirementResult::Ok
    }
    fn calc_cast_delay(&self, level: u16) -> CastDelay {
        let cast = level_val!(
            [0u32, 1000, 1200, 1400, 1600, 1800, 2000, 2200, 2400, 2600, 2800],
            level
        );
        CastDelay {
            cast_time_ms: cast,
            delay_ms: 0,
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
// SHADOW CHASER (SC_, IDs 2284..2304) — repräsentativ: Manhole
// ============================================================================

// --- SC_MANHOLE (2299) — Boden-Falle, ItemCost: Surface_Paint ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScManhole;
impl SkillBehavior for ScManhole {
    fn skill_id(&self) -> u16 {
        2299
    }
    fn max_level(&self) -> u16 {
        3
    }
    fn is_attack_skill(&self) -> bool {
        false
    }
    fn is_ground_skill(&self) -> bool {
        true
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = level_val!([0u32, 20, 25, 30], level);
        if ctx.resources.sp < sp {
            return RequirementResult::MissingSp;
        }
        if !(ctx.has_items)(999, 1) {
            return RequirementResult::MissingItem(999);
        }
        RequirementResult::Ok
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay {
            cast_time_ms: 1000,
            delay_ms: 2000,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, _level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        match ctx.target {
            crate::unit_controller::CastTarget::Position(pos) => ExecuteResult::Success {
                effects: vec![SkillEffect::CreateGroundUnit {
                    center: pos,
                    unit_id: 2,
                    skill_level: 1,
                    duration_ms: 15000,
                    radius_cells: 1,
                }],
            },
            crate::unit_controller::CastTarget::Id(_) => ExecuteResult::Failed {
                reason: ExecuteFailure::TargetInvalid,
            },
        }
    }
}

// ============================================================================
// MINSTREL / WANDERER (WM_, IDs 2412..2434) — repräsentativ: Severe Rainstorm
// ============================================================================

// --- WM_SEVERE_RAINSTORM (2418) — Boden-Skill-Unit ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WmSevereRainstorm;
impl SkillBehavior for WmSevereRainstorm {
    fn skill_id(&self) -> u16 {
        2418
    }
    fn max_level(&self) -> u16 {
        5
    }
    fn is_attack_skill(&self) -> bool {
        true
    }
    fn is_ground_skill(&self) -> bool {
        true
    }
    fn nk(&self) -> SkillNk {
        SkillNk::Splash
    }
    fn inf(&self) -> SkillInf {
        SkillInf::ATTACK | SkillInf::GROUND
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = level_val!([0u32, 80, 90, 100, 110, 120], level);
        if ctx.resources.sp < sp {
            return RequirementResult::MissingSp;
        }
        RequirementResult::Ok
    }
    fn calc_cast_delay(&self, level: u16) -> CastDelay {
        let cast = level_val!([0u32, 1500, 2000, 2500, 3000, 3500], level);
        CastDelay {
            cast_time_ms: cast,
            delay_ms: 7000,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, _level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        match ctx.target {
            crate::unit_controller::CastTarget::Position(pos) => ExecuteResult::Success {
                effects: vec![SkillEffect::CreateGroundUnit {
                    center: pos,
                    unit_id: 3,
                    skill_level: 1,
                    duration_ms: 3400,
                    radius_cells: 5,
                }],
            },
            crate::unit_controller::CastTarget::Id(_) => ExecuteResult::Failed {
                reason: ExecuteFailure::TargetInvalid,
            },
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
    use rathena_common::EntityId;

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

    #[test]
    fn test_rk_dragon_breath_id() {
        let skill = RkDragonBreath;
        assert_eq!(skill.skill_id(), 2008);
        assert_eq!(skill.max_level(), 10);
        assert!(skill.is_ground_skill());
    }

    #[test]
    fn test_rk_ignition_break_critical() {
        let skill = RkIgnitionBreak;
        assert_eq!(skill.skill_id(), 2006);
        assert_eq!(skill.max_level(), 5);
        let ctx = exec_ctx(EntityId(10), 5, 120, 0);
        match skill.on_execute(5, &ctx) {
            ExecuteResult::Success { effects } => match &effects[0] {
                SkillEffect::Damage { critical, .. } => assert!(*critical),
                other => panic!("erwartete Damage, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_wl_crimson_rock_id() {
        let skill = WlCrimsonRock;
        assert_eq!(skill.skill_id(), 2211);
        assert_eq!(skill.max_level(), 5);
    }

    #[test]
    fn test_wl_tetra_vortex_id() {
        let skill = WlTetraVortex;
        assert_eq!(skill.skill_id(), 2217);
        assert_eq!(skill.max_level(), 10);
    }

    #[test]
    fn test_ra_arrow_storm_id() {
        let skill = RaArrowStorm;
        assert_eq!(skill.skill_id(), 2233);
        assert_eq!(skill.max_level(), 10);
    }

    #[test]
    fn test_ab_judex_id() {
        let skill = AbJudex;
        assert_eq!(skill.skill_id(), 2038);
    }

    #[test]
    fn test_ab_adoramus_id() {
        let skill = AbAdoramus;
        assert_eq!(skill.skill_id(), 2040);
    }

    #[test]
    fn test_ab_highness_heal_id() {
        let skill = AbHighnessHeal;
        assert_eq!(skill.skill_id(), 2051);
        assert!(!skill.is_attack_skill());
    }

    #[test]
    fn test_gn_cart_cannon_id() {
        let skill = GnCartCannon;
        assert_eq!(skill.skill_id(), 2477);
    }

    #[test]
    fn test_gc_cross_impact_id() {
        let skill = GcCrossImpact;
        assert_eq!(skill.skill_id(), 2022);
    }

    #[test]
    fn test_lg_banishing_point_id() {
        let skill = LgBanishingPoint;
        assert_eq!(skill.skill_id(), 2308);
        assert_eq!(skill.max_level(), 10);
    }

    #[test]
    fn test_lg_over_brand_id() {
        let skill = LgOverBrand;
        assert_eq!(skill.skill_id(), 2317);
    }

    #[test]
    fn test_so_psychic_wave_id() {
        let skill = SoPsychicWave;
        assert_eq!(skill.skill_id(), 2449);
        assert!(skill.is_ground_skill());
    }

    #[test]
    fn test_sr_tiger_cannon_id() {
        let skill = SrTigerCannon;
        assert_eq!(skill.skill_id(), 2330);
        assert_eq!(skill.max_level(), 10);
    }

    #[test]
    fn test_sr_gate_of_hell_id() {
        let skill = SrGateOfHell;
        assert_eq!(skill.skill_id(), 2343);
    }

    #[test]
    fn test_sc_manhole_id() {
        let skill = ScManhole;
        assert_eq!(skill.skill_id(), 2299);
        assert_eq!(skill.max_level(), 3);
        assert!(skill.is_ground_skill());
    }

    #[test]
    fn test_wm_severe_rainstorm_id() {
        let skill = WmSevereRainstorm;
        assert_eq!(skill.skill_id(), 2418);
        assert_eq!(skill.max_level(), 5);
    }

    // --- AP-Check: Skill ohne AP-Kosten darf auch bei AP=0 gecastet werden ---
    #[test]
    fn test_ap_check_no_cost_ok_at_zero_ap() {
        let skill = RkIgnitionBreak;
        let ctx = RequirementContext {
            resources: resources(0, 100, 100),
            has_items: &|_id, _amt| true,
            active_status: &[],
        };
        assert_eq!(skill.check_require(1, &ctx), RequirementResult::Ok);
    }

    // --- AP-Check: zu wenig SP -> MissingSp ---
    #[test]
    fn test_ap_check_missing_sp() {
        let skill = RkIgnitionBreak;
        let ctx = RequirementContext {
            resources: resources(100, 10, 100),
            has_items: &|_id, _amt| true,
            active_status: &[],
        };
        assert_eq!(skill.check_require(1, &ctx), RequirementResult::MissingSp);
    }

    // --- Damage-Ausführung liefert positiven Schaden ---
    #[test]
    fn test_rk_ignition_break_damage_positive() {
        let skill = RkIgnitionBreak;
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

    // --- SkillEffect-Damage-Felder ---
    #[test]
    fn test_skill_effect_damage_fields() {
        let eff = SkillEffect::Damage {
            target: EntityId(5),
            amount: 42,
            critical: true,
            damage_type: DamageType::Physical,
        };
        match eff {
            SkillEffect::Damage { amount, critical, .. } => {
                assert_eq!(amount, 42);
                assert!(critical);
            }
            _ => panic!(),
        }
    }
}

// ---------------------------------------------------------------------------
// GC_ROLLINGCUTTER (2036) — Treffer-Counter, max. 10 Stapel (Status: Rolling Cutter)
// ---------------------------------------------------------------------------
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GcRollingCutter;

impl SkillBehavior for GcRollingCutter {
    fn skill_id(&self) -> u16 {
        2036
    }
    fn max_level(&self) -> u16 {
        5
    }
    fn is_attack_skill(&self) -> bool {
        false
    }
    fn inf(&self) -> SkillInf {
        SkillInf::SUPPORT
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = [0u32, 100, 100, 100, 100, 100]
            .get(level as usize)
            .copied()
            .unwrap_or(0);
        if ctx.resources.sp < sp {
            return RequirementResult::MissingSp;
        }
        RequirementResult::Ok
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay::default()
    }
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        let target = match ctx.target {
            crate::unit_controller::CastTarget::Id(id) => id,
            crate::unit_controller::CastTarget::Position(_) => {
                return ExecuteResult::Failed {
                    reason: ExecuteFailure::TargetInvalid,
                }
            }
        };
        let counter = level.clamp(1, 10);
        ExecuteResult::Success {
            effects: vec![SkillEffect::ApplyStatus {
                target,
                sc_type: ScType::RollingCutter,
                level,
                duration_ms: 300000,
                value: i32::from(counter),
            }],
        }
    }
}

// ---------------------------------------------------------------------------
// GC_CREATENEWPOISON (2025) — Neues Gift erstellen (Produce-Mix-Liste UI)
// ---------------------------------------------------------------------------
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GcCreateNewPoison;

impl SkillBehavior for GcCreateNewPoison {
    fn skill_id(&self) -> u16 {
        2025
    }
    fn max_level(&self) -> u16 {
        1
    }
    fn is_attack_skill(&self) -> bool {
        false
    }
    fn inf(&self) -> SkillInf {
        SkillInf::SUPPORT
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
// WL_READING_SB (2231) — Spellbook lesen (Buff, 30s)
// ---------------------------------------------------------------------------
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WlReadingSb;

impl SkillBehavior for WlReadingSb {
    fn skill_id(&self) -> u16 {
        2231
    }
    fn max_level(&self) -> u16 {
        1
    }
    fn is_attack_skill(&self) -> bool {
        false
    }
    fn inf(&self) -> SkillInf {
        SkillInf::SUPPORT
    }
    fn check_require(&self, _level: u16, _ctx: &RequirementContext<'_>) -> RequirementResult {
        RequirementResult::Ok
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay {
            cast_time_ms: 5000,
            delay_ms: 500,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, _level: u16, _ctx: &ExecuteContext<'_>) -> ExecuteResult {
        ExecuteResult::Success {
            effects: vec![SkillEffect::SelfBuff {
                sc_type: ScType::Custom(2231),
                level: 1,
                duration_ms: 30000,
                value: 1,
            }],
        }
    }
}

macro_rules! so_insignia {
    ($struct:ident, $id:expr, $name:expr) => {
        // ---------------------------------------------------------------------------
        // $name ($id) — Boden-Skill-Unit (Insignia)
        // ---------------------------------------------------------------------------
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
        pub struct $struct;

        impl SkillBehavior for $struct {
            fn skill_id(&self) -> u16 {
                $id
            }
            fn max_level(&self) -> u16 {
                3
            }
            fn is_attack_skill(&self) -> bool {
                false
            }
            fn is_ground_skill(&self) -> bool {
                true
            }
            fn inf(&self) -> SkillInf {
                SkillInf::SUPPORT | SkillInf::GROUND
            }
            fn check_require(&self, _level: u16, _ctx: &RequirementContext<'_>) -> RequirementResult {
                RequirementResult::Ok
            }
            fn calc_cast_delay(&self, _level: u16) -> CastDelay {
                CastDelay::default()
            }
            fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
                let center = match ctx.target {
                    crate::unit_controller::CastTarget::Position(pos) => pos,
                    crate::unit_controller::CastTarget::Id(_) => {
                        return ExecuteResult::Failed {
                            reason: ExecuteFailure::TargetInvalid,
                        };
                    }
                };
                ExecuteResult::Success {
                    effects: vec![SkillEffect::CreateGroundUnit {
                        center,
                        unit_id: $id,
                        skill_level: level,
                        duration_ms: 60000,
                        radius_cells: 3,
                    }],
                }
            }
        }
    };
}

so_insignia!(SoFireInsignia, 2465, "SO_FIRE_INSIGNIA");
so_insignia!(SoWaterInsignia, 2466, "SO_WATER_INSIGNIA");
so_insignia!(SoWindInsignia, 2467, "SO_WIND_INSIGNIA");
so_insignia!(SoEarthInsignia, 2468, "SO_EARTH_INSIGNIA");
