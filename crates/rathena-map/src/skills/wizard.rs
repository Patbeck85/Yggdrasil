//! Wizard / High-Wizard-Skills (`WZ_` + `MG_SAFETYWALL`).
//! Alle Skill-IDs entsprechen `vendor/rathena-ref/db/{pre-re,re}/skill_db.yml`
//! (REGEL NULL: keine erfundenen IDs). `MG_SAFETYWALL` (ID 12) ist in der DB
//! unter dem `MG_`-Präfix geführt, gehört konzeptionell aber zum Magier.

use crate::{
    skill_factory::{SkillInf, SkillNk},
    skills::behavior::*,
};
use crate::{DamageType, ScType};
use rathena_common::EntityId;
use rathena_game::combat::BattleFormula;

use serde::{Deserialize, Serialize};
use std::fmt::Debug;

// ---------------------------------------------------------------------------
// WZ_STORMGUST (89) — Sturmgewitter (magischer Boden-Flächenschaden)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WzStormGust;

impl SkillBehavior for WzStormGust {
    fn skill_id(&self) -> u16 {
        89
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
        SkillNk::Splash
    }
    fn inf(&self) -> SkillInf {
        SkillInf::ATTACK | SkillInf::GROUND
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = [0u32, 40, 44, 48, 52, 56, 60, 64, 68, 72, 76, 80, 84]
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
            cast_time_ms: 1400,
            delay_ms: 400,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        match ctx.target {
            crate::unit_controller::CastTarget::Position(pos) => {
                let duration = 20000u32.saturating_add(
                    ((level.cast_signed() as i32).saturating_mul(3000i32))
                        .try_into()
                        .unwrap_or(0),
                );
                ExecuteResult::Success {
                    effects: vec![SkillEffect::CreateGroundUnit {
                        center: pos,
                        unit_id: 89,
                        skill_level: level,
                        duration_ms: duration,
                        radius_cells: 5,
                    }],
                }
            }
            crate::unit_controller::CastTarget::Id(_) => ExecuteResult::Failed {
                reason: ExecuteFailure::TargetInvalid,
            },
        }
    }
    fn on_unit_tick(&self, unit: &SkillUnitInstance, _battle: &BattleFormula, _tick: u64) -> UnitTickResult {
        let dmg = [0u32, 40, 50, 60, 70, 80, 90, 100, 110, 120, 130, 140, 150]
            .get(unit.skill_level as usize)
            .copied()
            .unwrap_or(40);
        UnitTickResult::Damage {
            targets: vec![(EntityId(unit.unit_id.cast_signed().try_into().unwrap_or(0)), dmg)],
        }
    }
}

// ---------------------------------------------------------------------------
// WZ_QUAGMIRE (92) — Sumpf (Boden-Skill, verlangsamt Ziele)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WzQuagmire;

impl SkillBehavior for WzQuagmire {
    fn skill_id(&self) -> u16 {
        92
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
        SkillNk::Nodamage
    }
    fn inf(&self) -> SkillInf {
        SkillInf::SUPPORT | SkillInf::GROUND
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = [0u32, 30, 34, 38, 42, 46, 50, 54, 58, 62, 66, 70, 74]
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
            cast_time_ms: 1000,
            delay_ms: 300,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        match ctx.target {
            crate::unit_controller::CastTarget::Position(pos) => {
                let duration =
                    30000u32.saturating_add((level.cast_signed().saturating_mul(5000i16)).try_into().unwrap_or(0));
                ExecuteResult::Success {
                    effects: vec![
                        SkillEffect::CreateGroundUnit {
                            center: pos,
                            unit_id: 92,
                            skill_level: level,
                            duration_ms: duration,
                            radius_cells: 5,
                        },
                        SkillEffect::ApplyStatus {
                            target: ctx.caster,
                            sc_type: ScType::Custom(92), // Quagmire-Marker
                            level,
                            duration_ms: duration,
                            value: 1,
                        },
                    ],
                }
            }
            crate::unit_controller::CastTarget::Id(_) => ExecuteResult::Failed {
                reason: ExecuteFailure::TargetInvalid,
            },
        }
    }
}

// ---------------------------------------------------------------------------
// WZ_FIREPILLAR (80) — Feuersäule (Boden-Skill)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WzFirePillar;

impl SkillBehavior for WzFirePillar {
    fn skill_id(&self) -> u16 {
        80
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
        SkillNk::Splash
    }
    fn inf(&self) -> SkillInf {
        SkillInf::ATTACK | SkillInf::GROUND
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = [0u32, 25, 28, 31, 34, 37, 40, 43, 46, 49, 52, 55, 58]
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
            cast_time_ms: 1000,
            delay_ms: 400,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        match ctx.target {
            crate::unit_controller::CastTarget::Position(pos) => {
                let duration = 20000u32.saturating_add(
                    ((level.cast_signed() as i32).saturating_mul(3000i32))
                        .try_into()
                        .unwrap_or(0),
                );
                ExecuteResult::Success {
                    effects: vec![SkillEffect::CreateGroundUnit {
                        center: pos,
                        unit_id: 80,
                        skill_level: level,
                        duration_ms: duration,
                        radius_cells: 3,
                    }],
                }
            }
            crate::unit_controller::CastTarget::Id(_) => ExecuteResult::Failed {
                reason: ExecuteFailure::TargetInvalid,
            },
        }
    }
}

// ---------------------------------------------------------------------------
// WZ_FROSTNOVA (88) — Frostnova (magischer Einzelschaden)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WzFrostNova;

impl SkillBehavior for WzFrostNova {
    fn skill_id(&self) -> u16 {
        88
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
        let sp = [0u32, 30, 34, 38, 42, 46, 50, 54, 58, 62, 66, 70, 74]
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
            cast_time_ms: 1200,
            delay_ms: 300,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        let power = [0u32, 100, 100, 100, 100, 100, 100, 100, 100, 100, 100, 100, 100]
            .get(level as usize)
            .copied()
            .unwrap_or(100);
        let mut effects = Vec::new();
        for &(target, _def, mdef) in ctx.targets {
            let dmg = ctx
                .battle
                .calc_magical_damage(ctx.caster_matk, mdef, ctx.caster_base_level, 1, false)
                .damage
                .saturating_mul(power)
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

// ---------------------------------------------------------------------------
// WZ_WATERBALL (86) — Wasserball (magischer Einzelschaden)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WzWaterBall;

impl SkillBehavior for WzWaterBall {
    fn skill_id(&self) -> u16 {
        86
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
        let sp = [0u32, 20, 24, 28, 32, 36, 40, 44, 48, 52, 56, 60, 64]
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
            cast_time_ms: 800,
            delay_ms: 200,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        let power = [0u32, 100, 100, 100, 100, 100, 100, 100, 100, 100, 100, 100, 100]
            .get(level as usize)
            .copied()
            .unwrap_or(100);
        let mut effects = Vec::new();
        for &(target, _def, mdef) in ctx.targets {
            let dmg = ctx
                .battle
                .calc_magical_damage(ctx.caster_matk, mdef, ctx.caster_base_level, 1, false)
                .damage
                .saturating_mul(power)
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

// ---------------------------------------------------------------------------
// WZ_ICEWALL (87) — Eiswand (Boden-Skill, blockiert)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WzIceWall;

impl SkillBehavior for WzIceWall {
    fn skill_id(&self) -> u16 {
        87
    }
    fn max_level(&self) -> u16 {
        10
    }
    fn is_attack_skill(&self) -> bool {
        false
    }
    fn is_ground_skill(&self) -> bool {
        true
    }
    fn nk(&self) -> SkillNk {
        SkillNk::Nodamage
    }
    fn inf(&self) -> SkillInf {
        SkillInf::SUPPORT | SkillInf::GROUND
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = [0u32, 30, 34, 38, 42, 46, 50, 54, 58, 62, 66, 70, 74]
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
            cast_time_ms: 1000,
            delay_ms: 300,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        match ctx.target {
            crate::unit_controller::CastTarget::Position(pos) => {
                let duration =
                    30000u32.saturating_add((level.cast_signed().saturating_mul(5000i16)).try_into().unwrap_or(0));
                ExecuteResult::Success {
                    effects: vec![SkillEffect::CreateGroundUnit {
                        center: pos,
                        unit_id: 87,
                        skill_level: level,
                        duration_ms: duration,
                        radius_cells: 1,
                    }],
                }
            }
            crate::unit_controller::CastTarget::Id(_) => ExecuteResult::Failed {
                reason: ExecuteFailure::TargetInvalid,
            },
        }
    }
}

// ---------------------------------------------------------------------------
// WZ_METEOR (83) — Meteorschlag (magischer Einzelschaden)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WzMeteor;

impl SkillBehavior for WzMeteor {
    fn skill_id(&self) -> u16 {
        83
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
        let sp = [0u32, 40, 46, 52, 58, 64, 70, 76, 82, 88, 94, 100, 106]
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
            cast_time_ms: 1500,
            delay_ms: 500,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        let power = [0u32, 100, 100, 100, 100, 100, 100, 100, 100, 100, 100, 100, 100]
            .get(level as usize)
            .copied()
            .unwrap_or(100);
        let mut effects = Vec::new();
        for &(target, _def, mdef) in ctx.targets {
            let dmg = ctx
                .battle
                .calc_magical_damage(ctx.caster_matk, mdef, ctx.caster_base_level, 1, false)
                .damage
                .saturating_mul(power)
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

// ---------------------------------------------------------------------------
// WZ_JUPITEL (84) — Jupitel Donner (magischer Einzelschaden)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WzJupitelThunder;

impl SkillBehavior for WzJupitelThunder {
    fn skill_id(&self) -> u16 {
        84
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
            cast_time_ms: 1000,
            delay_ms: 300,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        let power = [0u32, 100, 100, 100, 100, 100, 100, 100, 100, 100, 100, 100, 100]
            .get(level as usize)
            .copied()
            .unwrap_or(100);
        let mut effects = Vec::new();
        for &(target, _def, mdef) in ctx.targets {
            let dmg = ctx
                .battle
                .calc_magical_damage(ctx.caster_matk, mdef, ctx.caster_base_level, 1, false)
                .damage
                .saturating_mul(power)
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

// ---------------------------------------------------------------------------
// WzSafetyWall (12; DB-Name MG_SAFETYWALL) — Sicherheitmauer (Boden-Schild)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WzSafetyWall;

impl SkillBehavior for WzSafetyWall {
    fn skill_id(&self) -> u16 {
        12
    }
    fn max_level(&self) -> u16 {
        10
    }
    fn is_attack_skill(&self) -> bool {
        false
    }
    fn is_ground_skill(&self) -> bool {
        true
    }
    fn nk(&self) -> SkillNk {
        SkillNk::Nodamage
    }
    fn inf(&self) -> SkillInf {
        SkillInf::SUPPORT | SkillInf::GROUND
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = [0u32, 20, 24, 28, 32, 36, 40, 44, 48, 52, 56, 60, 64]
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
            cast_time_ms: 800,
            delay_ms: 200,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        match ctx.target {
            crate::unit_controller::CastTarget::Position(pos) => {
                let duration = 300000u32.saturating_add(
                    ((level.cast_signed() as i32).saturating_mul(60000i32))
                        .try_into()
                        .unwrap_or(0),
                );
                ExecuteResult::Success {
                    effects: vec![SkillEffect::CreateGroundUnit {
                        center: pos,
                        unit_id: 12,
                        skill_level: level,
                        duration_ms: duration,
                        radius_cells: 3,
                    }],
                }
            }
            crate::unit_controller::CastTarget::Id(_) => ExecuteResult::Failed {
                reason: ExecuteFailure::TargetInvalid,
            },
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
    fn test_storm_gust_ground() {
        let skill = WzStormGust;
        assert_eq!(skill.skill_id(), 89);
        assert!(skill.is_ground_skill());
        let pos = GridCoord { x: 10, y: 10 };
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Position(pos),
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
                SkillEffect::CreateGroundUnit {
                    center, radius_cells, ..
                } => {
                    assert_eq!(*center, pos);
                    assert_eq!(*radius_cells, 5);
                }
                other => panic!("erwartete CreateGroundUnit, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_storm_gust_entity_target_fails() {
        let skill = WzStormGust;
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(5)),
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
            ExecuteResult::Failed { reason } => {
                assert_eq!(reason, ExecuteFailure::TargetInvalid);
            }
            ExecuteResult::Success { .. } => panic!("Storm Gust auf Entity muss fehlschlagen"),
        }
    }

    #[test]
    fn test_frost_nova_magic_damage() {
        let skill = WzFrostNova;
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(20)),
            level: 5,
            battle: battle(),
            caster_atk: 0,
            caster_matk: 130,
            caster_str: 0,
            caster_dex: 0,
            caster_agi: 0,
            caster_int: 0,
            caster_vit: 0,
            caster_luk: 0,
            caster_base_level: 1,
            caster_job_level: 1,
            targets: &[(EntityId(20), 0, 30)],
        };
        match skill.on_execute(5, &ctx) {
            ExecuteResult::Success { effects } => match &effects[0] {
                SkillEffect::Damage {
                    target,
                    amount,
                    damage_type,
                    ..
                } => {
                    assert_eq!(*target, EntityId(20));
                    assert!(*amount > 0);
                    assert_eq!(*damage_type, DamageType::Magical);
                }
                other => panic!("erwartete Damage, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_jupitel_thunder_ids() {
        let skill = WzJupitelThunder;
        assert_eq!(skill.skill_id(), 84);
        assert!(skill.is_attack_skill());
    }

    #[test]
    fn test_safety_wall_ids() {
        let skill = WzSafetyWall;
        assert_eq!(skill.skill_id(), 12);
        assert!(skill.is_ground_skill());
        assert!(!skill.is_attack_skill());
    }

    #[test]
    fn test_meteor_damage() {
        let skill = WzMeteor;
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(20)),
            level: 5,
            battle: battle(),
            caster_atk: 0,
            caster_matk: 150,
            caster_str: 0,
            caster_dex: 0,
            caster_agi: 0,
            caster_int: 0,
            caster_vit: 0,
            caster_luk: 0,
            caster_base_level: 1,
            caster_job_level: 1,
            targets: &[(EntityId(20), 0, 30)],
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
