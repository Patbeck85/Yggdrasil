//! Crusader / Paladin-Skills (`CR_`).
//! Alle Skill-IDs entsprechen `vendor/rathena-ref/db/{pre-re,re}/skill_db.yml`
//! (REGEL NULL: keine erfundenen IDs).

use crate::{
    skill_factory::{SkillInf, SkillNk},
    skills::archetypes::StatusBuffSkill,
    skills::behavior::*,
};
use crate::{DamageType, ScType};
use rathena_common::GridCoord;
use rathena_game::combat::DamageCalcParams;

use serde::{Deserialize, Serialize};
use std::fmt::Debug;

// ---------------------------------------------------------------------------
// CR_DEVOTION (255) — Hingabe (Ziel nimmt Schaden für den Caster auf)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrDevotion;

impl SkillBehavior for CrDevotion {
    fn skill_id(&self) -> u16 {
        255
    }
    fn max_level(&self) -> u16 {
        10
    }
    fn is_attack_skill(&self) -> bool {
        false
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = [0u32, 30, 32, 34, 36, 38, 40, 42, 44, 46, 48, 50, 52]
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
        let duration = 600000u32.saturating_add(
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
                sc_type: ScType::Custom(255), // Devotion (kein eigener SC-Enum-Eintrag)
                level,
                duration_ms: duration,
                value: 1,
            }],
        }
    }
}

// ---------------------------------------------------------------------------
// CR_GRANDCROSS (254) — Großes Kreuz (heiliger Flächenschaden am Caster)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrGrandCross;

impl SkillBehavior for CrGrandCross {
    fn skill_id(&self) -> u16 {
        254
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
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = [0u32, 37, 65, 70, 75, 80, 85, 90, 95, 100, 105, 110, 115]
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
            cast_time_ms: 0,
            delay_ms: 0,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        // CR_GRANDCROSS Formel (rAthena battle.cpp:6172-6206):
        // Pre-RE: damage = max(1, (phys_dmg + mag_dmg)) * (100 + 40 * skill_lv) / 100
        // Referenz: vendor/rathena-ref/src/map/battle.cpp:6172-6206
        // - battle_calc_skill_base_damage für physische Basis
        // - skillratio += 40 * skill_lv (Zeile 6198)
        // - if(ad.damage<1) ad.damage=1 (Zeile 6209)
        let skill_ratio = 100i32 + 40i32 * level as i32;
        let mut effects = Vec::new();
        for &(target, def, mdef) in ctx.targets {
            // Physische Schadensberechnung
            let phys_dmg = ctx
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
            // Magische Schadensberechnung
            let mag_dmg = ctx
                .battle
                .calc_magical_damage(ctx.caster_matk, mdef, ctx.caster_base_level, 1, false)
                .damage;
            // Kombination (Pre-RE: max(1, phys + mag))
            let combined = phys_dmg.saturating_add(mag_dmg).max(1);
            // Skill-Ratio anwenden: damage * (100 + 40 * lv) / 100
            let final_dmg = combined.saturating_mul(skill_ratio as u32).saturating_div(100).max(1);
            effects.push(SkillEffect::Damage {
                target,
                amount: final_dmg,
                critical: false,
                damage_type: DamageType::Physical,
            });
        }
        // Zusätzlich eine Boden-Unit am Zielbereich (visual + Tick).
        let pos = match ctx.target {
            crate::unit_controller::CastTarget::Position(p) => p,
            crate::unit_controller::CastTarget::Id(_) => GridCoord { x: 0, y: 0 },
        };
        effects.push(SkillEffect::CreateGroundUnit {
            center: pos,
            unit_id: 254,
            skill_level: level,
            duration_ms: 10000,
            radius_cells: 7,
        });
        ExecuteResult::Success { effects }
    }
}

// ---------------------------------------------------------------------------
// CR_REFLECTSHIELD (252) — Reflektionsschild (Buff)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrReflectShield;

impl SkillBehavior for CrReflectShield {
    fn skill_id(&self) -> u16 {
        252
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
                sc_type: ScType::Autoguard, // Reflektionsschild nutzt Autoguard-ähnlichen Schutz
                level,
                duration_ms: duration,
                value: <i16 as std::convert::Into<i32>>::into(level.cast_signed()),
            }],
        }
    }
}

// ---------------------------------------------------------------------------
// CR_SHIELDCHARGE (250) — Schild-Ladung (physische Einzelschaden)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrShieldCharge;

impl SkillBehavior for CrShieldCharge {
    fn skill_id(&self) -> u16 {
        250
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
            cast_time_ms: 0,
            delay_ms: 700,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        let power = [0u32, 100, 100, 100, 100, 100, 100, 100, 100, 100, 100, 100, 100]
            .get(level as usize)
            .copied()
            .unwrap_or(100);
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
// CR_AUTOGUARD (249) — Automatische Garde (Buff, ScType existiert bereits)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrAutoguard;

impl SkillBehavior for CrAutoguard {
    fn skill_id(&self) -> u16 {
        249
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
                sc_type: ScType::Autoguard,
                level,
                duration_ms: duration,
                value: <i16 as std::convert::Into<i32>>::into(level.cast_signed()),
            }],
        }
    }
}

// ---------------------------------------------------------------------------
// CR_HOLYCROSS (253) — Heiliges Kreuz (physische Einzelschaden, Feuer-Element)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrHolyCross;

impl SkillBehavior for CrHolyCross {
    fn skill_id(&self) -> u16 {
        253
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
        let sp = [0u32, 11, 28, 31, 34, 37, 40, 43, 46, 49, 52, 55, 58]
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
        &[(EntityId(50), 25, 0)]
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

    #[test]
    fn test_devotion_buff() {
        let skill = CrDevotion;
        assert_eq!(skill.skill_id(), 255);
        let ctx = exec_ctx(EntityId(50), 5, 0, 0);
        match skill.on_execute(5, &ctx) {
            ExecuteResult::Success { effects } => match &effects[0] {
                SkillEffect::ApplyStatus { target, sc_type, .. } => {
                    assert_eq!(*target, EntityId(50));
                    assert_eq!(*sc_type, ScType::Custom(255));
                }
                other => panic!("erwartete ApplyStatus, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_grand_cross_aoe() {
        let skill = CrGrandCross;
        assert_eq!(skill.skill_id(), 254);
        assert!(skill.inf().contains(SkillInf::GROUND));
        let ctx = exec_ctx(EntityId(50), 5, 0, 150);
        match skill.on_execute(5, &ctx) {
            ExecuteResult::Success { effects } => {
                assert!(!effects.is_empty());
                let has_damage = effects.iter().any(|e| matches!(e, SkillEffect::Damage { .. }));
                let has_ground = effects
                    .iter()
                    .any(|e| matches!(e, SkillEffect::CreateGroundUnit { .. }));
                assert!(has_damage, "Grand Cross sollte Schaden erzeugen");
                assert!(has_ground, "Grand Cross sollte eine Boden-Unit erzeugen");
            }
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    /// Test: CR_GRANDCROSS muss mit Level skalieren (rAthena battle.cpp:6198: skillratio += 40 * skill_lv)
    /// Level 1: ratio=140, Level 10: ratio=500 → Schaden bei L10 deutlich höher als bei L1
    #[test]
    fn test_grand_cross_damage_scales_with_level() {
        let skill = CrGrandCross;

        let ctx_lvl1 = exec_ctx(EntityId(50), 1, 200, 100);
        let ctx_lvl10 = exec_ctx(EntityId(50), 10, 200, 100);

        let dmg_lvl1 = match skill.on_execute(1, &ctx_lvl1) {
            ExecuteResult::Success { effects } => effects
                .iter()
                .find_map(|e| match e {
                    SkillEffect::Damage { amount, .. } => Some(*amount),
                    _ => None,
                })
                .unwrap_or(0),
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        };

        let dmg_lvl10 = match skill.on_execute(10, &ctx_lvl10) {
            ExecuteResult::Success { effects } => effects
                .iter()
                .find_map(|e| match e {
                    SkillEffect::Damage { amount, .. } => Some(*amount),
                    _ => None,
                })
                .unwrap_or(0),
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        };

        // Skill-Ratio: 140 (L1) vs 500 (L10) → Schaden bei L10 muss deutlich höher sein
        assert!(
            dmg_lvl10 > dmg_lvl1,
            "CR_GRANDCROSS muss mit Level skalieren (rAthena battle.cpp:6198: skillratio += 40 * skill_lv). L1: {}, L10: {}",
            dmg_lvl1, dmg_lvl10
        );

        // Mindestschaden > 0 (rAthena battle.cpp:6209: if(ad.damage<1) ad.damage=1)
        assert!(dmg_lvl1 > 0, "CR_GRANDCROSS muss mindestens 1 Schaden erzeugen");
    }

    #[test]
    fn test_reflect_shield_selfbuff() {
        let skill = CrReflectShield;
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
                SkillEffect::SelfBuff {
                    sc_type, duration_ms, ..
                } => {
                    assert_eq!(*sc_type, ScType::Autoguard);
                    assert!(*duration_ms > 0);
                }
                other => panic!("erwartete SelfBuff, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_autoguard_ids() {
        let skill = CrAutoguard;
        assert_eq!(skill.skill_id(), 249);
        assert!(!skill.is_attack_skill());
    }

    #[test]
    fn test_shield_charge_damage() {
        let skill = CrShieldCharge;
        let ctx = exec_ctx(EntityId(50), 5, 110, 0);
        match skill.on_execute(5, &ctx) {
            ExecuteResult::Success { effects } => match &effects[0] {
                SkillEffect::Damage { amount, .. } => assert!(*amount > 0),
                other => panic!("erwartete Damage, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }
}

// ---------------------------------------------------------------------------
// PA_SACRIFICE (368) — Martyr's Reckoning (Opfer, Selbst-Buff, Paladin)
// ---------------------------------------------------------------------------
pub const PA_SACRIFICE: StatusBuffSkill = StatusBuffSkill {
    skill_id: 368,
    max_level: 5,
    sp_cost: [0, 100, 100, 100, 100, 100, 0, 0, 0, 0, 0, 0, 0],
    cast_time_ms: 0,
    delay_ms: 2000,
    walk_delay_ms: 0,
    sc_type: ScType::Custom(368),
    base_duration_ms: 60000,
    duration_per_level: 0,
    value: 1,
    self_only: true,
};
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_fun_call,
    clippy::panic,
    clippy::indexing_slicing,
    unused_imports
)]
mod pa_sacrifice_tests {
    use super::*;
    use crate::{BattleConfig, BattleFormula};
    use rathena_common::{EntityId, GridCoord};

    fn battle() -> &'static BattleFormula {
        Box::leak(Box::new(BattleFormula::new(BattleConfig::default())))
    }

    #[test]
    fn test_sacrifice_ids_and_selfbuff() {
        let skill = PA_SACRIFICE;
        assert_eq!(skill.skill_id(), 368);
        assert_eq!(skill.max_level(), 5);
        assert!(!skill.is_attack_skill());
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(1)),
            level: 3,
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
        match skill.on_execute(3, &ctx) {
            ExecuteResult::Success { effects } => match &effects[0] {
                SkillEffect::SelfBuff { sc_type, .. } => {
                    assert_eq!(*sc_type, ScType::Custom(368));
                }
                other => panic!("erwartete SelfBuff, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }
}
