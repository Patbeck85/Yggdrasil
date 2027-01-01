//! Spezielle Skills: Expanded (Summoner/Doram, Rebellion/Ninja), Guild,
//! Mob/MVP. Keine AP-Mechanik (außer explizit vermerkt), alle IDs exakt aus
//! `vendor/rathena-ref/db/re/skill_db.yml` (REGEL NULL).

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
// EXPANDED — SUMMONER / DORAM (SU_, IDs 5018..5056)
// ============================================================================

// --- SU_PICKYPECK (5033) — Multi-Hit Waffe ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SuPickyPeck;
impl SkillBehavior for SuPickyPeck {
    fn skill_id(&self) -> u16 {
        5033
    }
    fn max_level(&self) -> u16 {
        5
    }
    fn is_attack_skill(&self) -> bool {
        true
    }
    fn inf(&self) -> SkillInf {
        SkillInf::ATTACK
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = level_val!([0u32, 10, 12, 14, 16, 18], level);
        if ctx.resources.sp < sp {
            return RequirementResult::MissingSp;
        }
        RequirementResult::Ok
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay {
            cast_time_ms: 1000,
            delay_ms: 1000,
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
// EXPANDED — REBELLION / NINJA (RL_, NJ_, IDs 2552..2572, 544)
// ============================================================================

// --- RL_FIREDANCE (2561) — Selbst-Splash, Waffe: Revolver ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RlFireDance;
impl SkillBehavior for RlFireDance {
    fn skill_id(&self) -> u16 {
        2561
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
        let sp = level_val!([0u32, 13, 16, 19, 22, 25, 28, 31, 34, 37, 40], level);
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

// --- NJ_ISSEN (544) — Einzelziel, IgnoreFlee ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NjIssen;
impl SkillBehavior for NjIssen {
    fn skill_id(&self) -> u16 {
        544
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
        let sp = level_val!([0u32, 55, 60, 65, 70, 75, 80, 85, 90, 95, 100], level);
        if ctx.resources.sp < sp {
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
// GUILD-SKILLS (GD_, IDs 10010, 10011, 10013) — IsGuild-Flag
// ============================================================================

// --- GD_BATTLEORDER (10010) — Guild-Buff, NoDamage ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GdBattleOrder;
impl SkillBehavior for GdBattleOrder {
    fn skill_id(&self) -> u16 {
        10010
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
            cast_time_ms: 0,
            delay_ms: 180000,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, _level: u16, _ctx: &ExecuteContext<'_>) -> ExecuteResult {
        ExecuteResult::Success {
            effects: vec![SkillEffect::SelfBuff {
                sc_type: ScType::Custom(10010),
                level: 1,
                duration_ms: 180000,
                value: 1,
            }],
        }
    }
}

// --- GD_REGENERATION (10011) — Guild-Buff, NoDamage ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GdRegeneration;
impl SkillBehavior for GdRegeneration {
    fn skill_id(&self) -> u16 {
        10011
    }
    fn max_level(&self) -> u16 {
        3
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
            cast_time_ms: 0,
            delay_ms: 180000,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, _level: u16, _ctx: &ExecuteContext<'_>) -> ExecuteResult {
        ExecuteResult::Success {
            effects: vec![SkillEffect::SelfBuff {
                sc_type: ScType::Custom(10011),
                level: 1,
                duration_ms: 60000,
                value: 1,
            }],
        }
    }
}

// --- GD_EMERGENCYCALL (10013) — Guild-Skill, Cooldown 300s ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GdEmergencyCall;
impl SkillBehavior for GdEmergencyCall {
    fn skill_id(&self) -> u16 {
        10013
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
            delay_ms: 300000,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, _level: u16, _ctx: &ExecuteContext<'_>) -> ExecuteResult {
        ExecuteResult::Success { effects: vec![] }
    }
}

// ============================================================================
// MOB / MVP-SKILLS (NPC_, IDs 653, 196, 202, 664, 662) — IsNpc-Flag
// ============================================================================

// --- NPC_EARTHQUAKE (653) — Boden-Skill-Unit, SplashSplit ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NpcEarthquake;
impl SkillBehavior for NpcEarthquake {
    fn skill_id(&self) -> u16 {
        653
    }
    fn max_level(&self) -> u16 {
        10
    }
    fn is_attack_skill(&self) -> bool {
        true
    }
    fn is_ground_skill(&self) -> bool {
        true
    }
    fn nk(&self) -> SkillNk {
        SkillNk::Splashsplit
    }
    fn inf(&self) -> SkillInf {
        SkillInf::ATTACK | SkillInf::GROUND
    }
    fn check_require(&self, _level: u16, _ctx: &RequirementContext<'_>) -> RequirementResult {
        RequirementResult::Ok
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay {
            cast_time_ms: 0,
            delay_ms: 1000,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, _level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        match ctx.target {
            crate::unit_controller::CastTarget::Position(pos) => ExecuteResult::Success {
                effects: vec![SkillEffect::CreateGroundUnit {
                    center: pos,
                    unit_id: 4,
                    skill_level: 1,
                    duration_ms: 910,
                    radius_cells: 13,
                }],
            },
            crate::unit_controller::CastTarget::Id(_) => ExecuteResult::Failed {
                reason: ExecuteFailure::TargetInvalid,
            },
        }
    }
}

// --- NPC_SUMMONSLAVE (196) — Beschwörung, NoDamage ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NpcSummonslave;
impl SkillBehavior for NpcSummonslave {
    fn skill_id(&self) -> u16 {
        196
    }
    fn max_level(&self) -> u16 {
        10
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

// --- NPC_DARKBREATH (202) — Dunkel-Element Einzelschaden ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NpcDarkBreath;
impl SkillBehavior for NpcDarkBreath {
    fn skill_id(&self) -> u16 {
        202
    }
    fn max_level(&self) -> u16 {
        5
    }
    fn is_attack_skill(&self) -> bool {
        true
    }
    fn inf(&self) -> SkillInf {
        SkillInf::ATTACK
    }
    fn check_require(&self, _level: u16, _ctx: &RequirementContext<'_>) -> RequirementResult {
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

// --- NPC_WIDEFREEZE (664) — Splash, Status: Freeze ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NpcWideFreeze;
impl SkillBehavior for NpcWideFreeze {
    fn skill_id(&self) -> u16 {
        664
    }
    fn max_level(&self) -> u16 {
        5
    }
    fn is_attack_skill(&self) -> bool {
        false
    }
    fn nk(&self) -> SkillNk {
        SkillNk::Splash
    }
    fn inf(&self) -> SkillInf {
        SkillInf::ATTACK
    }
    fn check_require(&self, _level: u16, _ctx: &RequirementContext<'_>) -> RequirementResult {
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
        for &(target, _, _) in ctx.targets {
            effects.push(SkillEffect::ApplyStatus {
                target,
                sc_type: ScType::Freeze,
                level: 1,
                duration_ms: 27000,
                value: 0,
            });
        }
        ExecuteResult::Success { effects }
    }
}

// --- NPC_HELLJUDGEMENT (662) — Splash, Status: Curse ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NpcHellJudgement;
impl SkillBehavior for NpcHellJudgement {
    fn skill_id(&self) -> u16 {
        662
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
    fn check_require(&self, _level: u16, _ctx: &RequirementContext<'_>) -> RequirementResult {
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
        for &(target, _, _) in ctx.targets {
            effects.push(SkillEffect::ApplyStatus {
                target,
                sc_type: ScType::Curse,
                level: 1,
                duration_ms: 18000,
                value: 0,
            });
        }
        ExecuteResult::Success { effects }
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

    // --- IDs ---
    #[test]
    fn test_su_picky_peck_id() {
        assert_eq!(SuPickyPeck.skill_id(), 5033);
        assert_eq!(SuPickyPeck.max_level(), 5);
    }
    #[test]
    fn test_rl_fire_dance_id() {
        assert_eq!(RlFireDance.skill_id(), 2561);
        assert_eq!(RlFireDance.max_level(), 10);
    }
    #[test]
    fn test_nj_issen_id() {
        assert_eq!(NjIssen.skill_id(), 544);
        assert_eq!(NjIssen.max_level(), 10);
    }
    #[test]
    fn test_gd_battle_order_id() {
        assert_eq!(GdBattleOrder.skill_id(), 10010);
        assert_eq!(GdBattleOrder.max_level(), 1);
    }
    #[test]
    fn test_gd_regeneration_id() {
        assert_eq!(GdRegeneration.skill_id(), 10011);
        assert_eq!(GdRegeneration.max_level(), 3);
    }
    #[test]
    fn test_gd_emergency_call_id() {
        assert_eq!(GdEmergencyCall.skill_id(), 10013);
        assert_eq!(GdEmergencyCall.max_level(), 1);
    }
    #[test]
    fn test_npc_earthquake_id() {
        assert_eq!(NpcEarthquake.skill_id(), 653);
        assert_eq!(NpcEarthquake.max_level(), 10);
        assert!(NpcEarthquake.is_ground_skill());
    }
    #[test]
    fn test_npc_summonslave_id() {
        assert_eq!(NpcSummonslave.skill_id(), 196);
        assert_eq!(NpcSummonslave.max_level(), 10);
    }
    #[test]
    fn test_npc_dark_breath_id() {
        assert_eq!(NpcDarkBreath.skill_id(), 202);
        assert_eq!(NpcDarkBreath.max_level(), 5);
    }
    #[test]
    fn test_npc_wide_freeze_id() {
        assert_eq!(NpcWideFreeze.skill_id(), 664);
        assert_eq!(NpcWideFreeze.max_level(), 5);
    }
    #[test]
    fn test_npc_hell_judgement_id() {
        assert_eq!(NpcHellJudgement.skill_id(), 662);
        assert_eq!(NpcHellJudgement.max_level(), 10);
    }

    // --- Guild-Skills sind keine Angriffe ---
    #[test]
    fn test_guild_skills_not_attack() {
        assert!(!GdBattleOrder.is_attack_skill());
        assert!(!GdRegeneration.is_attack_skill());
        assert!(!GdEmergencyCall.is_attack_skill());
    }

    // --- Mob-Skills: IsNpc (über DB-Flag, hier als Custom-ScType markiert) ---
    #[test]
    fn test_npc_earthquake_ground_unit() {
        let skill = NpcEarthquake;

        let pos = GridCoord { x: 100, y: 50 };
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
                SkillEffect::CreateGroundUnit {
                    center, duration_ms, ..
                } => {
                    assert_eq!(*center, pos);
                    assert!(*duration_ms > 0);
                }
                other => panic!("erwartete CreateGroundUnit, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    // --- NPC_WideFreeze wendet Freeze-Status an ---
    #[test]
    fn test_npc_wide_freeze_applies_freeze() {
        let skill = NpcWideFreeze;
        let ctx = exec_ctx(EntityId(10), 1, 0, 0);
        match skill.on_execute(1, &ctx) {
            ExecuteResult::Success { effects } => match &effects[0] {
                SkillEffect::ApplyStatus {
                    sc_type, duration_ms, ..
                } => {
                    assert_eq!(*sc_type, ScType::Freeze);
                    assert!(*duration_ms > 0);
                }
                other => panic!("erwartete ApplyStatus, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    // --- NPC_HellJudgement wendet Curse-Status an ---
    #[test]
    fn test_npc_hell_judgement_applies_curse() {
        let skill = NpcHellJudgement;
        let ctx = exec_ctx(EntityId(10), 1, 0, 0);
        match skill.on_execute(1, &ctx) {
            ExecuteResult::Success { effects } => match &effects[0] {
                SkillEffect::ApplyStatus {
                    sc_type, duration_ms, ..
                } => {
                    assert_eq!(*sc_type, ScType::Curse);
                    assert!(*duration_ms > 0);
                }
                other => panic!("erwartete ApplyStatus, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    // --- NJ_Issen liefert Kritisch ---
    #[test]
    fn test_nj_issen_critical() {
        let skill = NjIssen;
        let ctx = exec_ctx(EntityId(10), 5, 120, 0);
        match skill.on_execute(5, &ctx) {
            ExecuteResult::Success { effects } => match &effects[0] {
                SkillEffect::Damage { critical, .. } => assert!(*critical),
                other => panic!("erwartete Damage, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    // --- RL_FireDance liefert Schaden ---
    #[test]
    fn test_rl_fire_dance_damage_positive() {
        let skill = RlFireDance;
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
}

// ============================================================================
// NPC-PULSESTRIKE (661) — Pulsender Nahkampf-Splash-Schaden
// ============================================================================
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NpcPulseStrike;

impl SkillBehavior for NpcPulseStrike {
    fn skill_id(&self) -> u16 {
        661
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
    fn check_require(&self, _level: u16, _ctx: &RequirementContext<'_>) -> RequirementResult {
        RequirementResult::Ok
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay::default()
    }
    fn on_execute(&self, _level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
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
// NPC-PULSESTRIKE2 (712) — Pulsender Schlag 2 (Kein Schaden)
// ============================================================================
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NpcPulseStrike2;

impl SkillBehavior for NpcPulseStrike2 {
    fn skill_id(&self) -> u16 {
        712
    }
    fn max_level(&self) -> u16 {
        1
    }
    fn is_attack_skill(&self) -> bool {
        false
    }
    fn nk(&self) -> SkillNk {
        SkillNk::Nodamage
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

// ============================================================================
// NPC-STONESKIN (675) — Stein-Haut (physische Schadensreduktion, Selbst-Buff)
// ============================================================================
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NpcStoneskin;

impl SkillBehavior for NpcStoneskin {
    fn skill_id(&self) -> u16 {
        675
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
    fn check_require(&self, _level: u16, _ctx: &RequirementContext<'_>) -> RequirementResult {
        RequirementResult::Ok
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay::default()
    }
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        ExecuteResult::Success {
            effects: vec![SkillEffect::ApplyStatus {
                target: ctx.caster,
                sc_type: ScType::Stoneskin,
                level,
                duration_ms: 30000,
                value: 0,
            }],
        }
    }
}

// ============================================================================
// NPC-ANTIMAGIC (676) — Anti-Magie (magische Schadensreduktion, Selbst-Buff)
// ============================================================================
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NpcAntimagic;

impl SkillBehavior for NpcAntimagic {
    fn skill_id(&self) -> u16 {
        676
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
    fn check_require(&self, _level: u16, _ctx: &RequirementContext<'_>) -> RequirementResult {
        RequirementResult::Ok
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay::default()
    }
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        ExecuteResult::Success {
            effects: vec![SkillEffect::ApplyStatus {
                target: ctx.caster,
                sc_type: ScType::Antimagic,
                level,
                duration_ms: 30000,
                value: 0,
            }],
        }
    }
}

// ============================================================================
// NPC-INVINCIBLE (685) — Unverwundbarkeit (vollständiger Schadensschutz)
// ============================================================================
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NpcInvincible;

impl SkillBehavior for NpcInvincible {
    fn skill_id(&self) -> u16 {
        685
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
    fn on_execute(&self, _level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        ExecuteResult::Success {
            effects: vec![SkillEffect::ApplyStatus {
                target: ctx.caster,
                sc_type: ScType::Invincible,
                level: 1,
                duration_ms: 300000,
                value: 1,
            }],
        }
    }
}

// ============================================================================
// NPC-MAXPAIN (716) — Max Pain (magischer Schaden wird reflektiert)
// ============================================================================
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NpcMaxPain;

impl SkillBehavior for NpcMaxPain {
    fn skill_id(&self) -> u16 {
        716
    }
    fn max_level(&self) -> u16 {
        10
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
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        ExecuteResult::Success {
            effects: vec![SkillEffect::ApplyStatus {
                target: ctx.caster,
                sc_type: ScType::MaxPain,
                level,
                duration_ms: 10000,
                value: level as i32,
            }],
        }
    }
}

// ============================================================================
// NPC-MAXPAIN_ATK (717) — Max Pain Attack (Reflektions-Schaden)
// ============================================================================
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NpcMaxPainAtk;

impl SkillBehavior for NpcMaxPainAtk {
    fn skill_id(&self) -> u16 {
        717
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
    fn check_require(&self, _level: u16, _ctx: &RequirementContext<'_>) -> RequirementResult {
        RequirementResult::Ok
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay::default()
    }
    fn on_execute(&self, _level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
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
// SURA-COMBOS (3. / 4. Job)
// ============================================================================

// --- CH_CHAINCRUSH (372) — Chain Crush Combo (verbraucht 1 Geisterkugel) ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChChainCrush;

impl SkillBehavior for ChChainCrush {
    fn skill_id(&self) -> u16 {
        372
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
        let sp = [0u32, 20, 22, 24, 26, 28, 30, 32, 34, 36, 38, 40]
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
            delay_ms: 600,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        let power = [0u32, 130, 150, 170, 190, 210, 230, 250, 270, 290, 310, 330]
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

// --- SR_DRAGONCOMBO (2326) — Dragon Combo (Multi-Hit) ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SrDragonCombo;

impl SkillBehavior for SrDragonCombo {
    fn skill_id(&self) -> u16 {
        2326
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
        let sp = [0u32, 15, 17, 19, 21, 23, 25, 27, 29, 31, 33]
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
            delay_ms: 800,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        let power = [0u32, 140, 160, 180, 200, 220, 240, 260, 280, 300, 320]
            .get(level as usize)
            .copied()
            .unwrap_or(140);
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

// --- SR_FLASHCOMBO (5009) — Flash Combo (kein direkter Schaden, Combo-Enabler) ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SrFlashCombo;

impl SkillBehavior for SrFlashCombo {
    fn skill_id(&self) -> u16 {
        5009
    }
    fn max_level(&self) -> u16 {
        5
    }
    fn is_attack_skill(&self) -> bool {
        false
    }
    fn nk(&self) -> SkillNk {
        SkillNk::Nodamage
    }
    fn inf(&self) -> SkillInf {
        SkillInf::SUPPORT
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = [0u32, 120, 120, 120, 120, 120]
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
    fn on_execute(&self, _level: u16, _ctx: &ExecuteContext<'_>) -> ExecuteResult {
        ExecuteResult::Success { effects: vec![] }
    }
}
