//! Mage-Skills (`MG_`).

use crate::{
    sc_data::ScType,
    skill_factory::{SkillInf, SkillNk},
    skills::archetypes::{BoltMagicSkill, GroundAreaSkill, StatusBuffSkill},
    skills::behavior::*,
};
use rathena_common::EntityId;
use rathena_game::combat::{BattleFormula, DamageType};

use serde::{Deserialize, Serialize};
use std::fmt::Debug;

// ---------------------------------------------------------------------------
// MG_FIREBOLT (19) — Magischer Einzelschaden
// ---------------------------------------------------------------------------

const FIREBOLT_SP: [u32; 11] = [0, 12, 14, 16, 18, 20, 22, 24, 26, 28, 30];
const FIREBOLT_POWER: [u32; 11] = [0, 100, 120, 140, 160, 180, 200, 220, 240, 260, 280];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MgFireBolt;

impl SkillBehavior for MgFireBolt {
    fn skill_id(&self) -> u16 {
        19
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
        let sp = FIREBOLT_SP.get(level as usize).copied().unwrap_or(0);
        if ctx.resources.sp < sp {
            return RequirementResult::MissingSp;
        }
        RequirementResult::Ok
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay {
            cast_time_ms: 1000,
            delay_ms: 200,
            walk_delay_ms: 0,
        }
    }
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        let idx = level as usize;
        let power = FIREBOLT_POWER.get(idx).copied().unwrap_or(100);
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
// MG_FIREWALL (18) — Boden-Skill (Ground-Unit, Feuerwand)
// ---------------------------------------------------------------------------

const FIREWALL_SP: [u32; 11] = [0, 25, 30, 35, 40, 45, 50, 55, 60, 65, 70];
const FIREWALL_TICK_DMG: [u32; 11] = [0, 20, 25, 30, 35, 40, 45, 50, 55, 60, 65];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MgFireWall;

impl SkillBehavior for MgFireWall {
    fn skill_id(&self) -> u16 {
        18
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
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = FIREWALL_SP.get(level as usize).copied().unwrap_or(0);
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
        match ctx.target {
            crate::unit_controller::CastTarget::Position(pos) => {
                let duration = 30000u32.saturating_add(
                    ((level.cast_signed() as i32).saturating_mul(5000i32))
                        .try_into()
                        .unwrap_or(0),
                );
                ExecuteResult::Success {
                    effects: vec![SkillEffect::CreateGroundUnit {
                        center: pos,
                        unit_id: 119, // rAthena Skill Unit ID für Firewall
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
    fn on_unit_tick(&self, unit: &SkillUnitInstance, _battle: &BattleFormula, _tick: u64) -> UnitTickResult {
        // Jeder Tick fügt allen Einheiten auf der Feuerwand-Schadenszelle Schaden zu.
        let dmg = FIREWALL_TICK_DMG.get(unit.skill_level as usize).copied().unwrap_or(20);
        UnitTickResult::Damage {
            targets: vec![(EntityId(unit.unit_id.cast_signed().try_into().unwrap_or(0)), dmg)], // Platzhalter: Executor löst auf Zellen auf
        }
    }
}

// ---------------------------------------------------------------------------
// MG_SIGHT (10) — Buff (Sichtweite/Genauigkeit)
// ---------------------------------------------------------------------------

const SIGHT_SP: [u32; 11] = [0, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MgSight;

impl SkillBehavior for MgSight {
    fn skill_id(&self) -> u16 {
        10
    }
    fn max_level(&self) -> u16 {
        10
    }
    fn is_attack_skill(&self) -> bool {
        false
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = SIGHT_SP.get(level as usize).copied().unwrap_or(0);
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
        ExecuteResult::Success {
            effects: vec![SkillEffect::ApplyStatus {
                target: match ctx.target {
                    crate::unit_controller::CastTarget::Id(id) => id,
                    crate::unit_controller::CastTarget::Position(_) => ctx.caster,
                },
                sc_type: ScType::Sight,
                level,
                duration_ms: duration,
                value: 10,
            }],
        }
    }
}

// ---------------------------------------------------------------------------
// MG_STONECURSE (16) — Status: Stein (Ziel bewegungsunfähig)
// ---------------------------------------------------------------------------

const STONECURSE_SP: [u32; 11] = [0, 25, 30, 35, 40, 45, 50, 55, 60, 65, 70];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MgStoneCurse;

impl SkillBehavior for MgStoneCurse {
    fn skill_id(&self) -> u16 {
        16
    }
    fn max_level(&self) -> u16 {
        10
    }
    fn is_attack_skill(&self) -> bool {
        false
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = STONECURSE_SP.get(level as usize).copied().unwrap_or(0);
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
        let duration = 5000u32.saturating_mul(
            <i16 as std::convert::Into<i32>>::into(level.cast_signed())
                .try_into()
                .unwrap_or(0),
        );
        ExecuteResult::Success {
            effects: vec![SkillEffect::ApplyStatus {
                target: match ctx.target {
                    crate::unit_controller::CastTarget::Id(id) => id,
                    crate::unit_controller::CastTarget::Position(_) => ctx.caster,
                },
                sc_type: ScType::Stone,
                level,
                duration_ms: duration,
                value: 0,
            }],
        }
    }
}

// ---------------------------------------------------------------------------
// MG_COLDBOLT (14) — Kälteblitz (magischer Einzelschaden, Wasser-Element)
// ---------------------------------------------------------------------------
pub const MG_COLDBOLT: BoltMagicSkill = BoltMagicSkill {
    skill_id: 14,
    max_level: 10,
    power: [0, 100, 120, 140, 160, 180, 200, 220, 240, 260, 280, 300, 320],
    sp_cost: [0, 12, 14, 16, 18, 20, 22, 24, 26, 28, 30, 32, 34],
    cast_time_ms: 1000,
    delay_ms: 200,
    walk_delay_ms: 0,
    element: 1,
};

// ---------------------------------------------------------------------------
// MG_LIGHTNINGBOLT (20) — Blitzschlag (magischer Einzelschaden, Wind-Element)
// ---------------------------------------------------------------------------
pub const MG_LIGHTNINGBOLT: BoltMagicSkill = BoltMagicSkill {
    skill_id: 20,
    max_level: 10,
    power: [0, 110, 140, 170, 200, 230, 260, 290, 320, 350, 380, 410, 440],
    sp_cost: [0, 14, 16, 18, 20, 22, 24, 26, 28, 30, 32, 34, 36],
    cast_time_ms: 1200,
    delay_ms: 200,
    walk_delay_ms: 0,
    element: 2,
};

// ---------------------------------------------------------------------------
// MG_FROSTDIVER (15) — Eistaucher (magischer Einzelschaden, friert ein)
// ---------------------------------------------------------------------------
pub const MG_FROSTDIVER: BoltMagicSkill = BoltMagicSkill {
    skill_id: 15,
    max_level: 10,
    power: [0, 130, 160, 190, 220, 250, 280, 310, 340, 370, 400, 430, 460],
    sp_cost: [0, 16, 19, 22, 25, 28, 31, 34, 37, 40, 43, 46, 49],
    cast_time_ms: 1400,
    delay_ms: 400,
    walk_delay_ms: 0,
    element: 1,
};

// ---------------------------------------------------------------------------
// MG_THUNDERSTORM (21) — Donnersturm (magischer Boden-Flächenschaden)
// ---------------------------------------------------------------------------
pub const MG_THUNDERSTORM: GroundAreaSkill = GroundAreaSkill {
    skill_id: 21,
    max_level: 10,
    sp_cost: [0, 45, 50, 55, 60, 65, 70, 75, 80, 85, 90, 95, 100],
    cast_time_ms: 1500,
    delay_ms: 600,
    walk_delay_ms: 0,
    unit_id: 21,
    duration_ms: 20000,
    duration_per_level: 4000,
    radius_cells: 5,
    tick_damage: [0, 45, 55, 65, 75, 85, 95, 105, 115, 125, 135, 145, 155],
};

// ---------------------------------------------------------------------------
// MG_NAPALMBEAT (11) — Napalmschlag (magischer Einzelschaden, Feuer-Element)
// ---------------------------------------------------------------------------
pub const MG_NAPALMBEAT: BoltMagicSkill = BoltMagicSkill {
    skill_id: 11,
    max_level: 10,
    power: [0, 120, 150, 180, 210, 240, 270, 300, 330, 360, 390, 420, 450],
    sp_cost: [0, 15, 18, 21, 24, 27, 30, 33, 36, 39, 42, 45, 48],
    cast_time_ms: 1300,
    delay_ms: 300,
    walk_delay_ms: 0,
    element: 3,
};

// ---------------------------------------------------------------------------
// MG_SOULSTRIKE (13) — Seelenhieb (magischer Einzelschaden)
// ---------------------------------------------------------------------------
pub const MG_SOULSTRIKE: BoltMagicSkill = BoltMagicSkill {
    skill_id: 13,
    max_level: 10,
    power: [0, 140, 170, 200, 230, 260, 290, 320, 350, 380, 410, 440, 470],
    sp_cost: [0, 18, 21, 24, 27, 30, 33, 36, 39, 42, 45, 48, 51],
    cast_time_ms: 1400,
    delay_ms: 400,
    walk_delay_ms: 0,
    element: 4,
};

// ---------------------------------------------------------------------------
// MG_ENERGYCOAT (157) — Energiemantel (SP-Schutz, Selbst-Buff)
// ---------------------------------------------------------------------------
pub const MG_ENERGYCOAT: StatusBuffSkill = StatusBuffSkill {
    skill_id: 157,
    max_level: 10,
    sp_cost: [0, 40, 44, 48, 52, 56, 60, 64, 68, 72, 76, 80, 84],
    cast_time_ms: 0,
    delay_ms: 0,
    walk_delay_ms: 0,
    sc_type: ScType::Custom(157),
    base_duration_ms: 600000,
    duration_per_level: 60000,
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
mod tests {
    use super::*;
    use crate::{BattleConfig, BattleFormula};
    use rathena_common::{EntityId, GridCoord};

    fn battle() -> &'static BattleFormula {
        Box::leak(Box::new(BattleFormula::new(BattleConfig::default())))
    }

    fn target_mdef() -> &'static [(EntityId, u32, u32)] {
        &[(EntityId(20), 0, 30)]
    }

    #[test]
    fn test_firebolt_ids_and_magic() {
        let skill = MgFireBolt;
        assert_eq!(skill.skill_id(), 19);
        assert_eq!(skill.max_level(), 10);
        assert!(skill.is_attack_skill());
    }

    #[test]
    fn test_firebolt_require_and_damage() {
        let skill = MgFireBolt;
        let req_ctx = RequirementContext {
            resources: CasterResources {
                hp: 100,
                max_hp: 100,
                sp: 20,
                max_sp: 100,
                ap: 0,
                ammo: 0,
            },
            has_items: &|_id, _amt| true,
            active_status: &[],
        };
        assert_eq!(skill.check_require(5, &req_ctx), RequirementResult::Ok);

        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(20)),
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
            targets: target_mdef(),
        };
        match skill.on_execute(5, &ctx) {
            ExecuteResult::Success { effects } => {
                assert_eq!(effects.len(), 1);
                match &effects[0] {
                    SkillEffect::Damage { target, amount, .. } => {
                        assert_eq!(*target, EntityId(20));
                        assert!(*amount > 0);
                    }
                    other => panic!("erwartete Damage, bekam {:?}", other),
                }
            }
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_firewall_ground_unit() {
        let skill = MgFireWall;
        assert!(skill.is_ground_skill());
        let pos = GridCoord { x: 100, y: 50 };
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
            ExecuteResult::Success { effects } => {
                assert_eq!(effects.len(), 1);
                match &effects[0] {
                    SkillEffect::CreateGroundUnit {
                        center,
                        unit_id,
                        skill_level,
                        duration_ms,
                        radius_cells,
                    } => {
                        assert_eq!(*center, pos);
                        assert_eq!(*unit_id, 119);
                        assert_eq!(*skill_level, 5);
                        assert!(*duration_ms > 0);
                        assert_eq!(*radius_cells, 3);
                    }
                    other => panic!("erwartete CreateGroundUnit, bekam {:?}", other),
                }
            }
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_firewall_on_entity_target_fails() {
        let skill = MgFireWall;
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
            ExecuteResult::Success { .. } => panic!("Firewall auf Entity-Ziel muss fehlschlagen"),
        }
    }

    #[test]
    fn test_firewall_unit_tick_damage() {
        let skill = MgFireWall;
        let unit = SkillUnitInstance {
            unit_id: 119,
            skill_level: 5,
            center: GridCoord { x: 10, y: 10 },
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
    fn test_sight_buff() {
        let skill = MgSight;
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
            target: crate::unit_controller::CastTarget::Id(EntityId(2)),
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
        match skill.on_execute(5, &exec_ctx) {
            ExecuteResult::Success { effects } => match &effects[0] {
                SkillEffect::ApplyStatus {
                    target,
                    sc_type,
                    duration_ms,
                    ..
                } => {
                    assert_eq!(*target, EntityId(2));
                    assert_eq!(*sc_type, ScType::Sight);
                    assert!(*duration_ms > 0);
                }
                other => panic!("erwartete ApplyStatus, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_stonecurse_status() {
        let skill = MgStoneCurse;
        let exec_ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(3)),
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
        match skill.on_execute(5, &exec_ctx) {
            ExecuteResult::Success { effects } => {
                match &effects[0] {
                    SkillEffect::ApplyStatus {
                        target,
                        sc_type,
                        duration_ms,
                        ..
                    } => {
                        assert_eq!(*target, EntityId(3));
                        assert_eq!(*sc_type, ScType::Stone);
                        assert_eq!(*duration_ms, 25000); // 5000 * 5
                    }
                    other => panic!("erwartete ApplyStatus, bekam {:?}", other),
                }
            }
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
mod mg_extra_tests {
    use super::*;
    use crate::skills::behavior::*;
    use crate::{BattleConfig, BattleFormula};
    use rathena_common::{EntityId, GridCoord};

    fn battle() -> &'static BattleFormula {
        Box::leak(Box::new(BattleFormula::new(BattleConfig::default())))
    }

    #[test]
    fn test_coldbolt_ids_and_damage() {
        let skill = MG_COLDBOLT;
        assert_eq!(skill.skill_id(), 14);
        assert!(skill.is_attack_skill());
        let targets = [(EntityId(20), 0, 30)];
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(20)),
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
            targets: &targets,
        };
        match skill.on_execute(5, &ctx) {
            ExecuteResult::Success { effects } => match &effects[0] {
                SkillEffect::Damage { target, amount, .. } => {
                    assert_eq!(*target, EntityId(20));
                    assert!(*amount > 0);
                }
                other => panic!("erwartete Damage, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_lightningbolt_ids_and_damage() {
        let skill = MG_LIGHTNINGBOLT;
        assert_eq!(skill.skill_id(), 20);
        let targets = [(EntityId(20), 0, 30)];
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
            targets: &targets,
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
    fn test_frostdiver_ids() {
        let skill = MG_FROSTDIVER;
        assert_eq!(skill.skill_id(), 15);
        assert!(skill.is_attack_skill());
    }

    #[test]
    fn test_thunderstorm_ground() {
        let skill = MG_THUNDERSTORM;
        assert_eq!(skill.skill_id(), 21);
        assert!(skill.is_ground_skill());
    }

    #[test]
    fn test_napalmbeat_ids() {
        let skill = MG_NAPALMBEAT;
        assert_eq!(skill.skill_id(), 11);
    }

    #[test]
    fn test_soulstrike_ids() {
        let skill = MG_SOULSTRIKE;
        assert_eq!(skill.skill_id(), 13);
    }

    #[test]
    fn test_energycoat_selfbuff() {
        let skill = MG_ENERGYCOAT;
        assert_eq!(skill.skill_id(), 157);
        let targets: &[(EntityId, u32, u32)] = &[];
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
            targets,
        };
        match skill.on_execute(5, &ctx) {
            ExecuteResult::Success { effects } => match &effects[0] {
                SkillEffect::SelfBuff { sc_type, .. } => {
                    assert_eq!(*sc_type, ScType::Custom(157));
                }
                other => panic!("erwartete SelfBuff, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }
}
