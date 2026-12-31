//! Priest / High-Priest-Skills (`PR_` + `HP_ASSUMPTIO` + `ALL_RESURRECTION`).
//! Alle Skill-IDs entsprechen `vendor/rathena-ref/db/{pre-re,re}/skill_db.yml`
//! (REGEL NULL: keine erfundenen IDs). `HP_ASSUMPTIO` (ID 361) und
//! `ALL_RESURRECTION` (ID 54) sind Transzendent/Priest-Varianten.

use crate::{
    skill_factory::{SkillInf, SkillNk},
    skills::archetypes::{BoltMagicSkill, StatusBuffSkill, StatusDebuffSkill},
    skills::behavior::*,
};
use crate::{DamageType, ScType};
use rathena_common::EntityId;
use rathena_game::combat::BattleFormula;

use serde::{Deserialize, Serialize};
use std::fmt::Debug;

// ---------------------------------------------------------------------------
// PR_SANCTUARY (70) — Heiligtum (heilender Boden-Bereich)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrSanctuary;

impl SkillBehavior for PrSanctuary {
    fn skill_id(&self) -> u16 {
        70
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
            cast_time_ms: 1000,
            delay_ms: 300,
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
                        unit_id: 70,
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
    fn on_unit_tick(&self, unit: &SkillUnitInstance, _battle: &BattleFormula, _tick: u64) -> UnitTickResult {
        let heal = [0u32, 40, 50, 60, 70, 80, 90, 100, 110, 120, 130, 140, 150]
            .get(unit.skill_level as usize)
            .copied()
            .unwrap_or(40);
        UnitTickResult::Damage {
            targets: vec![(EntityId(unit.unit_id.cast_signed().try_into().unwrap_or(0)), heal)],
        }
    }
}

// ---------------------------------------------------------------------------
// PR_MAGNUS (79) — Magnus Exorcismus (magischer Schaden, anti-Untot)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrMagnus;

impl SkillBehavior for PrMagnus {
    fn skill_id(&self) -> u16 {
        79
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
            delay_ms: 400,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        let power = [0u32, 150, 190, 230, 270, 310, 350, 390, 430, 470, 510, 550, 590]
            .get(level as usize)
            .copied()
            .unwrap_or(150);
        let mut effects = Vec::new();
        for &(target, _def, mdef) in ctx.targets {
            let dmg = ctx
                .battle
                .calc_magical_damage(ctx.caster_matk, mdef, 1, 1, false)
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
// PR_ASPERSIO (68) — Weihwasser (Buff)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrAspersio;

impl SkillBehavior for PrAspersio {
    fn skill_id(&self) -> u16 {
        68
    }
    fn max_level(&self) -> u16 {
        10
    }
    fn is_attack_skill(&self) -> bool {
        false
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
                sc_type: ScType::Custom(68), // Aspersio (Waffe: Heilig-Element)
                level,
                duration_ms: duration,
                value: 1,
            }],
        }
    }
}

// ---------------------------------------------------------------------------
// PR_BENEDICTIO (69) — Benediktion (Buff)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrBenedictio;

impl SkillBehavior for PrBenedictio {
    fn skill_id(&self) -> u16 {
        69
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
                sc_type: ScType::Custom(69), // Benedictio (Schutz vor Untoten)
                level,
                duration_ms: duration,
                value: <i16 as std::convert::Into<i32>>::into(level.cast_signed()),
            }],
        }
    }
}

// ---------------------------------------------------------------------------
// PR_TURNUNDEAD (77) — Untote vertreiben (Marker-Effekt)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrTurnUndead;

impl SkillBehavior for PrTurnUndead {
    fn skill_id(&self) -> u16 {
        77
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
            cast_time_ms: 800,
            delay_ms: 300,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, _level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        let target = match ctx.target {
            crate::unit_controller::CastTarget::Id(id) => id,
            crate::unit_controller::CastTarget::Position(_) => ctx.caster,
        };
        ExecuteResult::Success {
            effects: vec![SkillEffect::ApplyStatus {
                target,
                sc_type: ScType::Custom(77), // Turn Undead (Untote flüchten)
                level: 1,
                duration_ms: 30000,
                value: 0,
            }],
        }
    }
}

// ---------------------------------------------------------------------------
// HP_ASSUMPTIO (361) — Annahme (nimmt Schaden des Ziels auf sich)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HpAssumptio;

impl SkillBehavior for HpAssumptio {
    fn skill_id(&self) -> u16 {
        361
    }
    fn max_level(&self) -> u16 {
        10
    }
    fn is_attack_skill(&self) -> bool {
        false
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = [0u32, 50, 55, 60, 65, 70, 75, 80, 85, 90, 95, 100, 105]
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
                sc_type: ScType::Custom(361), // Assumptio
                level,
                duration_ms: duration,
                value: 1,
            }],
        }
    }
}

// ---------------------------------------------------------------------------
// ALL_RESURRECTION (54) — Auferstehung (belebt Ziel wieder)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AllResurrection;

impl SkillBehavior for AllResurrection {
    fn skill_id(&self) -> u16 {
        54
    }
    fn max_level(&self) -> u16 {
        10
    }
    fn is_attack_skill(&self) -> bool {
        false
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = [0u32, 60, 70, 80, 90, 100, 110, 120, 130, 140, 150, 160, 170]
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
            cast_time_ms: 1500,
            delay_ms: 600,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        let target = match ctx.target {
            crate::unit_controller::CastTarget::Id(id) => id,
            crate::unit_controller::CastTarget::Position(_) => ctx.caster,
        };
        // Auferstehung stellt einen toten Charakter wieder her (HP-Heilung +
        // Auferstehungs-Marker). Der Server führt die tatsächliche Belebung aus.
        ExecuteResult::Success {
            effects: vec![
                SkillEffect::Heal { target, amount: 1 },
                SkillEffect::ApplyStatus {
                    target,
                    sc_type: ScType::Custom(54),
                    level,
                    duration_ms: 60000,
                    value: <i16 as std::convert::Into<i32>>::into(level.cast_signed()),
                },
            ],
        }
    }
}

// ---------------------------------------------------------------------------
// PR_LEXAETERNA (78) — Lex Aeterna (Buff, Ziel zaubert sofort weiter)
// ---------------------------------------------------------------------------
pub const PR_LEXAETERNA: StatusBuffSkill = StatusBuffSkill {
    skill_id: 78,
    max_level: 1,
    sp_cost: [0, 10, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    cast_time_ms: 0,
    delay_ms: 3000,
    walk_delay_ms: 0,
    sc_type: ScType::Custom(78),
    base_duration_ms: 600000,
    duration_per_level: 0,
    value: 1,
    self_only: false,
};

// ---------------------------------------------------------------------------
// PF_SOULBURN (375) — Soul Siphon (magischer Einzelangriff, ignoriert Karten/Element)
// ---------------------------------------------------------------------------
pub const PF_SOULBURN: BoltMagicSkill = BoltMagicSkill {
    skill_id: 375,
    max_level: 5,
    power: [0, 150, 200, 250, 300, 350, 0, 0, 0, 0, 0, 0, 0],
    sp_cost: [0, 25, 30, 35, 40, 45, 0, 0, 0, 0, 0, 0, 0],
    cast_time_ms: 3000,
    delay_ms: 5000,
    walk_delay_ms: 0,
    element: 0, // neutral (ignoriert Element per skill_db.yml)
};

// ---------------------------------------------------------------------------
// PF_SPIDERWEB (405) — Fiber Lock (Spinnennetz, immobilisierender Debuff)
// ---------------------------------------------------------------------------
pub const PF_SPIDERWEB: StatusDebuffSkill = StatusDebuffSkill {
    skill_id: 405,
    max_level: 1,
    sp_cost: [0, 50, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    cast_time_ms: 0,
    delay_ms: 0,
    walk_delay_ms: 0,
    sc_type: ScType::Custom(405),
    base_duration_ms: 16000,
    duration_per_level: 0,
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
mod priest_extra_tests {
    use super::*;
    use crate::{BattleConfig, BattleFormula};
    use rathena_common::{EntityId, GridCoord};

    fn battle() -> &'static BattleFormula {
        Box::leak(Box::new(BattleFormula::new(BattleConfig::default())))
    }

    #[test]
    fn test_lex_aeterna_ids_and_buff() {
        let skill = PR_LEXAETERNA;
        assert_eq!(skill.skill_id(), 78);
        assert_eq!(skill.max_level(), 1);
        let targets: &[(EntityId, u32, u32)] = &[];
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(9)),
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
            targets,
        };
        match skill.on_execute(1, &ctx) {
            ExecuteResult::Success { effects } => match &effects[0] {
                SkillEffect::ApplyStatus { sc_type, .. } => {
                    assert_eq!(*sc_type, ScType::Custom(78));
                }
                other => panic!("erwartete ApplyStatus, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_soulburn_ids_and_magic() {
        let skill = PF_SOULBURN;
        assert_eq!(skill.skill_id(), 375);
        assert_eq!(skill.max_level(), 5);
        assert!(skill.is_attack_skill());
    }

    #[test]
    fn test_spiderweb_debuff() {
        let skill = PF_SPIDERWEB;
        assert_eq!(skill.skill_id(), 405);
        assert_eq!(skill.max_level(), 1);
        let targets: &[(EntityId, u32, u32)] = &[];
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(9)),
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
            targets,
        };
        match skill.on_execute(1, &ctx) {
            ExecuteResult::Success { effects } => match &effects[0] {
                SkillEffect::ApplyStatus { sc_type, .. } => {
                    assert_eq!(*sc_type, ScType::Custom(405));
                }
                other => panic!("erwartete ApplyStatus, bekam {:?}", other),
            },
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
mod tests {
    use super::*;
    use crate::{BattleConfig, BattleFormula};
    use rathena_common::{EntityId, GridCoord};

    fn battle() -> &'static BattleFormula {
        Box::leak(Box::new(BattleFormula::new(BattleConfig::default())))
    }

    fn targets() -> &'static [(EntityId, u32, u32)] {
        &[(EntityId(70), 15, 0)]
    }

    #[test]
    fn test_sanctuary_ground_heal() {
        let skill = PrSanctuary;
        assert_eq!(skill.skill_id(), 70);
        assert!(skill.is_ground_skill());
        let pos = GridCoord { x: 8, y: 8 };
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
        // Unit-Tick liefert Heilung (Level 5 = 80)
        let unit = SkillUnitInstance {
            unit_id: 70,
            skill_level: 5,
            center: pos,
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
                assert_eq!(targets[0].1, 80);
            }
            other => panic!("erwartete UnitTickResult::Damage, bekam {:?}", other),
        }
    }

    #[test]
    fn test_magnus_damage() {
        let skill = PrMagnus;
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(70)),
            level: 5,
            battle: battle(),
            caster_atk: 0,
            caster_matk: 120,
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
                SkillEffect::Damage {
                    amount, damage_type, ..
                } => {
                    assert!(*amount > 0);
                    assert_eq!(*damage_type, DamageType::Magical);
                }
                other => panic!("erwartete Damage, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_astersio_buff() {
        let skill = PrAspersio;
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(70)),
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
                    assert_eq!(*sc_type, ScType::Custom(68));
                }
                other => panic!("erwartete ApplyStatus, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_benedictio_buff() {
        let skill = PrBenedictio;
        assert_eq!(skill.skill_id(), 69);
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
                    assert_eq!(*sc_type, ScType::Custom(69));
                }
                other => panic!("erwartete ApplyStatus, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_turn_undead_marker() {
        let skill = PrTurnUndead;
        assert_eq!(skill.skill_id(), 77);
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(70)),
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
            targets: targets(),
        };
        match skill.on_execute(1, &ctx) {
            ExecuteResult::Success { effects } => match &effects[0] {
                SkillEffect::ApplyStatus { sc_type, .. } => {
                    assert_eq!(*sc_type, ScType::Custom(77));
                }
                other => panic!("erwartete ApplyStatus, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_assumptio_buff() {
        let skill = HpAssumptio;
        assert_eq!(skill.skill_id(), 361);
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(70)),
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
                    assert_eq!(*sc_type, ScType::Custom(361));
                }
                other => panic!("erwartete ApplyStatus, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_resurrection_heal_and_marker() {
        let skill = AllResurrection;
        assert_eq!(skill.skill_id(), 54);
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(70)),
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
                assert_eq!(effects.len(), 2);
                assert!(effects.iter().any(|e| matches!(e, SkillEffect::Heal { .. })));
                assert!(effects.iter().any(|e| matches!(e, SkillEffect::ApplyStatus { .. })));
            }
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }
}
