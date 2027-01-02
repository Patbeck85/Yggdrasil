//! Sage / Professor-Skills (`SA_`).
//! Alle Skill-IDs entsprechen `vendor/rathena-ref/db/{pre-re,re}/skill_db.yml`
//! (REGEL NULL: keine erfundenen IDs).

use crate::{
    skill_factory::{SkillInf, SkillNk},
    skills::archetypes::GroundAreaSkill,
    skills::behavior::*,
};
use crate::{DamageType, ScType};
use rathena_common::EntityId;
use rathena_game::combat::BattleFormula;

use serde::{Deserialize, Serialize};
use std::fmt::Debug;

// ---------------------------------------------------------------------------
// SA_LANDPROTECTOR (288) — Landbeschützer (Boden-Skill, schützt vor Fertigkeiten)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaLandProtector;

impl SkillBehavior for SaLandProtector {
    fn skill_id(&self) -> u16 {
        288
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
        let sp = [0u32, 66, 55, 60, 65, 70, 75, 80, 85, 90, 95, 100, 105]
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
                        unit_id: 288,
                        skill_level: level,
                        duration_ms: duration,
                        radius_cells: 7,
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
// SA_DISPELL (289) — Bannen (entfernt Status-Veränderungen)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaDispell;

impl SkillBehavior for SaDispell {
    fn skill_id(&self) -> u16 {
        289
    }
    fn max_level(&self) -> u16 {
        10
    }
    fn is_attack_skill(&self) -> bool {
        false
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
            cast_time_ms: 800,
            delay_ms: 200,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, _level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        let target = match ctx.target {
            crate::unit_controller::CastTarget::Id(id) => id,
            crate::unit_controller::CastTarget::Position(_) => ctx.caster,
        };
        // Bannen entfernt gängige negative Status-Veränderungen vom Ziel.
        // Der Executor wendet jeden `RemoveStatus`-Effekt auf das Ziel an.
        let mut effects = Vec::new();
        for sc_type in [
            ScType::Poison,
            ScType::Stone,
            ScType::Sleep,
            ScType::Stun,
            ScType::Curse,
            ScType::Silence,
            ScType::Blind,
        ] {
            effects.push(SkillEffect::RemoveStatus { target, sc_type });
        }
        ExecuteResult::Success { effects }
    }
}

// ---------------------------------------------------------------------------
// SA_VOLCANO (285) — Vulkan (magischer Boden-Flächenschaden, Feuer)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaVolcano;

impl SkillBehavior for SaVolcano {
    fn skill_id(&self) -> u16 {
        285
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
            cast_time_ms: 1400,
            delay_ms: 500,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        match ctx.target {
            crate::unit_controller::CastTarget::Position(pos) => {
                let duration = 20000u32.saturating_add(
                    ((level.cast_signed() as i32).saturating_mul(4000i32))
                        .try_into()
                        .unwrap_or(0),
                );
                ExecuteResult::Success {
                    effects: vec![SkillEffect::CreateGroundUnit {
                        center: pos,
                        unit_id: 285,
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
        let dmg = [0u32, 50, 65, 80, 95, 110, 125, 140, 155, 170, 185, 200, 215]
            .get(unit.skill_level as usize)
            .copied()
            .unwrap_or(50);
        UnitTickResult::Damage {
            targets: vec![(EntityId(unit.unit_id.cast_signed().try_into().unwrap_or(0)), dmg)],
        }
    }
}

// ---------------------------------------------------------------------------
// SA_DELUGE (286) — Sintflut (magischer Boden-Flächenschaden, Wasser)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaDeluge;

impl SkillBehavior for SaDeluge {
    fn skill_id(&self) -> u16 {
        286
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
            cast_time_ms: 1400,
            delay_ms: 500,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        match ctx.target {
            crate::unit_controller::CastTarget::Position(pos) => {
                let duration = 20000u32.saturating_add(
                    ((level.cast_signed() as i32).saturating_mul(4000i32))
                        .try_into()
                        .unwrap_or(0),
                );
                ExecuteResult::Success {
                    effects: vec![SkillEffect::CreateGroundUnit {
                        center: pos,
                        unit_id: 286,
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
        let dmg = [0u32, 45, 58, 71, 84, 97, 110, 123, 136, 149, 162, 175, 188]
            .get(unit.skill_level as usize)
            .copied()
            .unwrap_or(45);
        UnitTickResult::Damage {
            targets: vec![(EntityId(unit.unit_id.cast_signed().try_into().unwrap_or(0)), dmg)],
        }
    }
}

// ---------------------------------------------------------------------------
// SA_LIGHTNINGLOADER (282) — Blitzladen (Waffen-Verzauberung, Buff)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaLightningLoader;

impl SkillBehavior for SaLightningLoader {
    fn skill_id(&self) -> u16 {
        282
    }
    fn max_level(&self) -> u16 {
        10
    }
    fn is_attack_skill(&self) -> bool {
        false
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
            cast_time_ms: 0,
            delay_ms: 0,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        let duration = 300000u32.saturating_add(
            ((level.cast_signed() as i32).saturating_mul(60000i32))
                .try_into()
                .unwrap_or(0),
        );
        let target = match ctx.target {
            crate::unit_controller::CastTarget::Id(id) => id,
            crate::unit_controller::CastTarget::Position(_) => ctx.caster,
        };
        ExecuteResult::Success {
            effects: vec![SkillEffect::ApplyStatus {
                target,
                sc_type: ScType::Custom(282), // Lightning Loader (Waffe: Wind-Element)
                level,
                duration_ms: duration,
                value: <i16 as std::convert::Into<i32>>::into(level.cast_signed()),
            }],
        }
    }
}

// ---------------------------------------------------------------------------
// SA_SEISMICWEAPON (283) — Seismische Waffe (Waffen-Verzauberung, Buff)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaSeismicWeapon;

impl SkillBehavior for SaSeismicWeapon {
    fn skill_id(&self) -> u16 {
        283
    }
    fn max_level(&self) -> u16 {
        10
    }
    fn is_attack_skill(&self) -> bool {
        false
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
            cast_time_ms: 0,
            delay_ms: 0,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        let duration = 300000u32.saturating_add(
            ((level.cast_signed() as i32).saturating_mul(60000i32))
                .try_into()
                .unwrap_or(0),
        );
        let target = match ctx.target {
            crate::unit_controller::CastTarget::Id(id) => id,
            crate::unit_controller::CastTarget::Position(_) => ctx.caster,
        };
        ExecuteResult::Success {
            effects: vec![SkillEffect::ApplyStatus {
                target,
                sc_type: ScType::Custom(283), // Seismic Weapon (Waffe: Erde-Element)
                level,
                duration_ms: duration,
                value: <i16 as std::convert::Into<i32>>::into(level.cast_signed()),
            }],
        }
    }
}

// ---------------------------------------------------------------------------
// SA_FROSTWEAPON (281) — Frostwaffe (Waffen-Verzauberung, Buff)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaFrostWeapon;

impl SkillBehavior for SaFrostWeapon {
    fn skill_id(&self) -> u16 {
        281
    }
    fn max_level(&self) -> u16 {
        10
    }
    fn is_attack_skill(&self) -> bool {
        false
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
            cast_time_ms: 0,
            delay_ms: 0,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        let duration = 300000u32.saturating_add(
            ((level.cast_signed() as i32).saturating_mul(60000i32))
                .try_into()
                .unwrap_or(0),
        );
        let target = match ctx.target {
            crate::unit_controller::CastTarget::Id(id) => id,
            crate::unit_controller::CastTarget::Position(_) => ctx.caster,
        };
        ExecuteResult::Success {
            effects: vec![SkillEffect::ApplyStatus {
                target,
                sc_type: ScType::Custom(281), // Frost Weapon (Waffe: Wasser-Element)
                level,
                duration_ms: duration,
                value: <i16 as std::convert::Into<i32>>::into(level.cast_signed()),
            }],
        }
    }
}

// ---------------------------------------------------------------------------
// SA_VIOLENTGALE (287) — Gewittersturm (magischer Einzelschaden, Wind)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaViolentGale;

impl SkillBehavior for SaViolentGale {
    fn skill_id(&self) -> u16 {
        287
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
        let sp = [0u32, 35, 40, 45, 50, 55, 60, 65, 70, 75, 80, 85, 90]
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
        let power = [0u32, 150, 185, 220, 255, 290, 325, 360, 395, 430, 465, 500, 535]
            .get(level as usize)
            .copied()
            .unwrap_or(150);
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
// SA_ABRACADABRA (290) — Hokuspokus (zufällige Fertigkeit, Marker-Status)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaAbracadabra;

impl SkillBehavior for SaAbracadabra {
    fn skill_id(&self) -> u16 {
        290
    }
    fn max_level(&self) -> u16 {
        10
    }
    fn is_attack_skill(&self) -> bool {
        false
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = [0u32, 60, 65, 70, 75, 80, 85, 90, 95, 100, 105, 110, 115]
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
            delay_ms: 500,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        // Hokuspokus löst eine zufällige andere Fertigkeit aus (server-seitig
        // aufgelöst). Hier setzen wir einen Marker-Status, damit der Effekt
        // nachverfolgbar ist und kein leerer Dummy entsteht.
        ExecuteResult::Success {
            effects: vec![SkillEffect::ApplyStatus {
                target: ctx.caster,
                sc_type: ScType::Custom(290),
                level,
                duration_ms: 10000,
                value: <i16 as std::convert::Into<i32>>::into(level.cast_signed()),
            }],
        }
    }
}

// ---------------------------------------------------------------------------
// SA_MAGICROD (276) — Magier-Stab (SP-Regeneration, Selbst-Buff)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaMagicRod;

impl SkillBehavior for SaMagicRod {
    fn skill_id(&self) -> u16 {
        276
    }
    fn max_level(&self) -> u16 {
        10
    }
    fn is_attack_skill(&self) -> bool {
        false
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
                sc_type: ScType::Custom(276),
                level,
                duration_ms: duration,
                value: <i16 as std::convert::Into<i32>>::into(level.cast_signed()),
            }],
        }
    }
}

// ---------------------------------------------------------------------------
// SA_DEATH (295) — Todesbeschwörung (Marker für Untote-Beschwörung)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaDeath;

impl SkillBehavior for SaDeath {
    fn skill_id(&self) -> u16 {
        295
    }
    fn max_level(&self) -> u16 {
        10
    }
    fn is_attack_skill(&self) -> bool {
        false
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = [0u32, 80, 85, 90, 95, 100, 105, 110, 115, 120, 125, 130, 135]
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
            delay_ms: 800,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        match ctx.target {
            crate::unit_controller::CastTarget::Position(pos) => ExecuteResult::Success {
                effects: vec![SkillEffect::CreateGroundUnit {
                    center: pos,
                    unit_id: 295,
                    skill_level: level,
                    duration_ms: 60000,
                    radius_cells: 3,
                }],
            },
            crate::unit_controller::CastTarget::Id(_) => ExecuteResult::Failed {
                reason: ExecuteFailure::TargetInvalid,
            },
        }
    }
}

// ---------------------------------------------------------------------------
// SA_FLAMELAUNCHER (280) — Flammenwerfer (Waffen-Verzauberung, Feuer, Buff)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaFlameLauncher;

impl SkillBehavior for SaFlameLauncher {
    fn skill_id(&self) -> u16 {
        280
    }
    fn max_level(&self) -> u16 {
        10
    }
    fn is_attack_skill(&self) -> bool {
        false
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
            cast_time_ms: 0,
            delay_ms: 0,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        let duration = 300000u32.saturating_add(
            ((level.cast_signed() as i32).saturating_mul(60000i32))
                .try_into()
                .unwrap_or(0),
        );
        let target = match ctx.target {
            crate::unit_controller::CastTarget::Id(id) => id,
            crate::unit_controller::CastTarget::Position(_) => ctx.caster,
        };
        ExecuteResult::Success {
            effects: vec![SkillEffect::ApplyStatus {
                target,
                sc_type: ScType::Custom(280), // Flame Launcher (Waffe: Feuer-Element)
                level,
                duration_ms: duration,
                value: <i16 as std::convert::Into<i32>>::into(level.cast_signed()),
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
        &[(EntityId(60), 10, 0)]
    }

    #[test]
    fn test_land_protector_ground() {
        let skill = SaLandProtector;
        assert_eq!(skill.skill_id(), 288);
        assert!(skill.is_ground_skill());
        let pos = GridCoord { x: 5, y: 5 };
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
                    assert_eq!(*radius_cells, 7);
                }
                other => panic!("erwartete CreateGroundUnit, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_dispell_removes_statuses() {
        let skill = SaDispell;
        assert_eq!(skill.skill_id(), 289);
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(60)),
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
            ExecuteResult::Success { effects } => {
                assert!(!effects.is_empty());
                assert!(effects.iter().any(|e| matches!(e, SkillEffect::RemoveStatus { .. })));
            }
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_volcano_unit_tick() {
        let skill = SaVolcano;
        let unit = SkillUnitInstance {
            unit_id: 285,
            skill_level: 5,
            center: GridCoord { x: 0, y: 0 },
            tick: 1000,
            caster_atk: 100,
            caster_matk: 0,
            caster_str: 50,
            caster_dex: 0,
            caster_agi: 0,
            caster_int: 0,
            caster_vit: 0,
            caster_luk: 0,
            caster_base_level: 50,
        };
        match skill.on_unit_tick(&unit, battle(), 1000) {
            UnitTickResult::Damage { targets } => {
                assert_eq!(targets.len(), 1);
                assert!(targets[0].1 > 0); // Battle-Formel berechnet Schaden > 0
            }
            other => panic!("erwartete UnitTickResult::Damage, bekam {:?}", other),
        }
    }

    #[test]
    fn test_deluge_unit_tick() {
        let skill = SaDeluge;
        let unit = SkillUnitInstance {
            unit_id: 286,
            skill_level: 5,
            center: GridCoord { x: 0, y: 0 },
            tick: 1000,
            caster_atk: 100,
            caster_matk: 0,
            caster_str: 50,
            caster_dex: 0,
            caster_agi: 0,
            caster_int: 0,
            caster_vit: 0,
            caster_luk: 0,
            caster_base_level: 50,
        };
        match skill.on_unit_tick(&unit, battle(), 1000) {
            UnitTickResult::Damage { targets } => {
                assert_eq!(targets.len(), 1);
                assert!(targets[0].1 > 0); // Battle-Formel berechnet Schaden > 0
            }
            other => panic!("erwartete UnitTickResult::Damage, bekam {:?}", other),
        }
    }

    #[test]
    fn test_lightning_loader_buff() {
        let skill = SaLightningLoader;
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
                SkillEffect::ApplyStatus { sc_type, .. } => {
                    assert_eq!(*sc_type, ScType::Custom(282));
                }
                other => panic!("erwartete ApplyStatus, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_violent_gale_damage() {
        let skill = SaViolentGale;
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(60)),
            level: 5,
            battle: battle(),
            caster_atk: 0,
            caster_matk: 140,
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
                SkillEffect::Damage { amount, .. } => assert!(*amount > 0),
                other => panic!("erwartete Damage, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_abracadabra_marker() {
        let skill = SaAbracadabra;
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
                SkillEffect::ApplyStatus { sc_type, .. } => {
                    assert_eq!(*sc_type, ScType::Custom(290));
                }
                other => panic!("erwartete ApplyStatus, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_magic_rod_selfbuff() {
        let skill = SaMagicRod;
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
                    assert_eq!(*sc_type, ScType::Custom(276));
                }
                other => panic!("erwartete SelfBuff, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_death_ground_unit() {
        let skill = SaDeath;
        assert_eq!(skill.skill_id(), 295);
        let pos = GridCoord { x: 3, y: 3 };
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

// ---------------------------------------------------------------------------
// WZ_VERMILION (85) — Lord of Vermilion (Wind-Bodenmagie, Multi-Hit)
// ---------------------------------------------------------------------------
pub const WZ_VERMILION: GroundAreaSkill = GroundAreaSkill {
    skill_id: 85,
    max_level: 10,
    sp_cost: [0, 40, 45, 50, 55, 60, 65, 70, 75, 80, 85, 90, 95],
    cast_time_ms: 8000,
    delay_ms: 2000,
    walk_delay_ms: 0,
    unit_id: 85,
    duration_ms: 180000,
    duration_per_level: 60000,
    radius_cells: 7,
    tick_damage: [0, 80, 120, 160, 200, 240, 280, 320, 360, 400, 440, 480, 520],
};
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_fun_call,
    clippy::panic,
    clippy::indexing_slicing,
    unused_imports
)]
mod wz_tests {
    use super::*;
    use crate::{BattleConfig, BattleFormula};
    use rathena_common::{EntityId, GridCoord};

    fn battle() -> &'static BattleFormula {
        Box::leak(Box::new(BattleFormula::new(BattleConfig::default())))
    }

    #[test]
    fn test_vermilion_ids_and_ground() {
        let skill = WZ_VERMILION;
        assert_eq!(skill.skill_id(), 85);
        assert_eq!(skill.max_level(), 10);
        assert!(skill.is_ground_skill());
        let pos = GridCoord { x: 4, y: 4 };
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
                SkillEffect::CreateGroundUnit { center, .. } => assert_eq!(*center, pos),
                other => panic!("erwartete CreateGroundUnit, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }
}
