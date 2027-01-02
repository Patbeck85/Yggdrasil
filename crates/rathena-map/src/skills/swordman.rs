//! Swordsman-Skills (`SM_`).

use crate::{
    sc_data::ScType,
    skill_factory::{SkillInf, SkillNk},
    skills::archetypes::StatusBuffSkill,
    skills::behavior::*,
};
use rathena_game::combat::{DamageCalcParams, DamageType};

use serde::{Deserialize, Serialize};
use std::fmt::Debug;

// ---------------------------------------------------------------------------
// SM_BASH (5) — Physische Einzelschaden
// ---------------------------------------------------------------------------

const BASH_SP: [u32; 11] = [0, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8];
const BASH_POWER: [u32; 11] = [0, 100, 100, 100, 100, 100, 100, 100, 100, 100, 100];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SmBash;

impl SkillBehavior for SmBash {
    fn skill_id(&self) -> u16 {
        5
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
        let idx = level as usize;
        let sp = BASH_SP.get(idx).copied().unwrap_or(0);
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
        let idx = level as usize;
        let power = BASH_POWER.get(idx).copied().unwrap_or(100);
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
// SM_PROVOKE (6) — Provokation (Ziel greift Caster an; Status-Skill)
// ---------------------------------------------------------------------------

const PROVOKE_SP: [u32; 11] = [0, 4, 10, 10, 10, 10, 10, 10, 10, 10, 10];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SmProvoke;

impl SkillBehavior for SmProvoke {
    fn skill_id(&self) -> u16 {
        6
    }
    fn max_level(&self) -> u16 {
        10
    }
    fn is_attack_skill(&self) -> bool {
        false
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = PROVOKE_SP.get(level as usize).copied().unwrap_or(0);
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
    fn on_execute(&self, _level: u16, _ctx: &ExecuteContext<'_>) -> ExecuteResult {
        // Provokation hat keinen direkten Schaden/Heil-Effekt; die Zielbindung
        // (Target-Lock) wird auf Server-Seite durch die KI aufgelöst. Hier
        // melden wir erfolgreiche Ausführung ohne Welt-Effekt.
        ExecuteResult::Success { effects: vec![] }
    }
}

// ---------------------------------------------------------------------------
// SM_RECOVERY (4) — Erholung (HP-Regeneration, Selbst-Buff)
// ---------------------------------------------------------------------------

const RECOVERY_SP: [u32; 11] = [0, 10, 15, 20, 25, 30, 35, 40, 45, 50, 55];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SmRecovery;

impl SkillBehavior for SmRecovery {
    fn skill_id(&self) -> u16 {
        4
    }
    fn max_level(&self) -> u16 {
        10
    }
    fn is_attack_skill(&self) -> bool {
        false
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        let sp = RECOVERY_SP.get(level as usize).copied().unwrap_or(0);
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
        // Selbst-Buff auf den Caster (Regeneration).
        let duration = 60000u32.saturating_add(
            ((level.cast_signed() as i32).saturating_mul(10000i32))
                .try_into()
                .unwrap_or(0),
        );
        ExecuteResult::Success {
            effects: vec![SkillEffect::SelfBuff {
                sc_type: ScType::Regeneration,
                level,
                duration_ms: duration,
                value: 1,
            }],
        }
    }
}

// ---------------------------------------------------------------------------
// SM_MAGNUM (7) — Magnum Break (physische Area, Feuer-Element)
// ---------------------------------------------------------------------------

const MAGNUM_SP: [u32; 11] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
const MAGNUM_POWER: [u32; 11] = [0, 100, 100, 100, 100, 100, 100, 100, 100, 100, 100];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SmMagnum;

impl SkillBehavior for SmMagnum {
    fn skill_id(&self) -> u16 {
        7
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
        let sp = MAGNUM_SP.get(level as usize).copied().unwrap_or(0);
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
        let idx = level as usize;
        let power = MAGNUM_POWER.get(idx).copied().unwrap_or(150);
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
// SM_ENDURE (8) — Durchhalten (Schadensreduktion, Selbst-Buff)
// ---------------------------------------------------------------------------
pub const SM_ENDURE: StatusBuffSkill = StatusBuffSkill {
    skill_id: 8,
    max_level: 10,
    sp_cost: [0, 20, 24, 28, 32, 36, 40, 44, 48, 52, 56, 60, 64],
    cast_time_ms: 0,
    delay_ms: 0,
    walk_delay_ms: 0,
    sc_type: ScType::Custom(8),
    base_duration_ms: 600000,
    duration_per_level: 60000,
    value: 1,
    self_only: true,
};

// ---------------------------------------------------------------------------
// SM_AUTOBERSERK (146) — Autoberserk (Buff, ScType existiert bereits)
// ---------------------------------------------------------------------------
pub const SM_AUTOBERSERK: StatusBuffSkill = StatusBuffSkill {
    skill_id: 146,
    max_level: 10,
    sp_cost: [0, 30, 34, 38, 42, 46, 50, 54, 58, 62, 66, 70, 74],
    cast_time_ms: 0,
    delay_ms: 0,
    walk_delay_ms: 0,
    sc_type: ScType::AutoBerserk,
    base_duration_ms: 600000,
    duration_per_level: 60000,
    value: 1,
    self_only: true,
};

// ---------------------------------------------------------------------------
// Passive-Skills (Meisterschaften etc.) als PassiveSkill-Archetyp
// ---------------------------------------------------------------------------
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

    #[test]
    fn test_bash_ids() {
        let skill = SmBash;
        assert_eq!(skill.skill_id(), 5);
        assert_eq!(skill.max_level(), 10);
        assert!(skill.is_attack_skill());
    }

    #[test]
    fn test_bash_require_ok() {
        let skill = SmBash;
        let ctx = RequirementContext {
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
        assert_eq!(skill.check_require(5, &ctx), RequirementResult::Ok);
    }

    #[test]
    fn test_bash_require_missing_sp() {
        let skill = SmBash;
        let ctx = RequirementContext {
            resources: CasterResources {
                hp: 100,
                max_hp: 100,
                sp: 5,
                max_sp: 100,
                ap: 0,
                ammo: 0,
            },
            has_items: &|_id, _amt| true,
            active_status: &[],
        };
        assert_eq!(skill.check_require(5, &ctx), RequirementResult::MissingSp);
    }

    #[test]
    fn test_bash_damage() {
        let skill = SmBash;
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(10)),
            level: 5,
            battle: battle(),
            caster_atk: 100,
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
                    SkillEffect::Damage {
                        target,
                        amount,
                        damage_type,
                        ..
                    } => {
                        assert_eq!(*target, EntityId(10));
                        assert!(*amount > 0);
                        assert_eq!(*damage_type, DamageType::Physical);
                    }
                    other => panic!("erwartete Damage, bekam {:?}", other),
                }
            }
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_bash_damage_level_independent() {
        // rAthena-Referenz: SM_BASH hat keinen speziellen Damage-Case in
        // vendor/rathena-ref/src/map/battle.cpp:3977-4137 (default case),
        // daher 100% Waffe-Schaden bei allen Levels (skill ratio 100%,
        // battle_get_atkpercent bei battle.cpp:4355-4397 zurück 100 für PC).
        // Yggdrasil skaliert aktuell mit BASH_POWER (100→280) – Abweichung.
        let skill = SmBash;
        let base_ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(10)),
            level: 1,
            battle: battle(),
            caster_atk: 100,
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

        let ctx_lvl1 = ExecuteContext { level: 1, ..base_ctx };
        let ctx_lvl10 = ExecuteContext { level: 10, ..base_ctx };

        let dmg_lvl1 = match skill.on_execute(1, &ctx_lvl1) {
            ExecuteResult::Success { effects } => match &effects[0] {
                SkillEffect::Damage { amount, .. } => *amount,
                other => panic!("erwartete Damage, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        };

        let dmg_lvl10 = match skill.on_execute(10, &ctx_lvl10) {
            ExecuteResult::Success { effects } => match &effects[0] {
                SkillEffect::Damage { amount, .. } => *amount,
                other => panic!("erwartete Damage, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        };

        // rAthena: gleicher Schaden bei Level 1 und 10 (kein Level-Scaling)
        assert_eq!(
            dmg_lvl1, dmg_lvl10,
            "SM_BASH muss bei allen Levels denselben Schaden liefern (rAthena: 100% Waffe-Schaden, kein Level-Scaling)"
        );
    }

    #[test]
    fn test_magnum_damage_level_independent() {
        // rAthena-Referenz: SM_MAGNUM hat keinen speziellen Damage-Case in
        // vendor/rathena-ref/src/map/battle.cpp:3977-4137 (default case),
        // daher 100% Waffe-Schaden bei allen Levels.
        // Yggdrasil skaliert aktuell mit MAGNUM_POWER (150→330) – Abweichung.
        let skill = SmMagnum;
        let base_ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(10)),
            level: 1,
            battle: battle(),
            caster_atk: 100,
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

        let ctx_lvl1 = ExecuteContext { level: 1, ..base_ctx };
        let ctx_lvl10 = ExecuteContext { level: 10, ..base_ctx };

        let dmg_lvl1 = match skill.on_execute(1, &ctx_lvl1) {
            ExecuteResult::Success { effects } => match &effects[0] {
                SkillEffect::Damage { amount, .. } => *amount,
                other => panic!("erwartete Damage, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        };

        let dmg_lvl10 = match skill.on_execute(10, &ctx_lvl10) {
            ExecuteResult::Success { effects } => match &effects[0] {
                SkillEffect::Damage { amount, .. } => *amount,
                other => panic!("erwartete Damage, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        };

        // rAthena: gleicher Schaden bei Level 1 und 10 (kein Level-Scaling)
        assert_eq!(
            dmg_lvl1, dmg_lvl10,
            "SM_MAGNUM muss bei allen Levels denselben Schaden liefern (rAthena: 100% Waffe-Schaden, kein Level-Scaling)"
        );
    }

    #[test]
    fn test_provoke_returns_success() {
        let skill = SmProvoke;
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(10)),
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
            ExecuteResult::Success { effects } => assert!(effects.is_empty()),
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_recovery_selfbuff() {
        let skill = SmRecovery;
        let ctx = RequirementContext {
            resources: CasterResources {
                hp: 100,
                max_hp: 100,
                sp: 30,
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
            ExecuteResult::Success { effects } => {
                assert_eq!(effects.len(), 1);
                match &effects[0] {
                    SkillEffect::SelfBuff {
                        sc_type,
                        level,
                        duration_ms,
                        ..
                    } => {
                        assert_eq!(*sc_type, ScType::Regeneration);
                        assert_eq!(*level, 5);
                        assert!(*duration_ms > 0);
                    }
                    other => panic!("erwartete SelfBuff, bekam {:?}", other),
                }
            }
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_magnum_damage() {
        let skill = SmMagnum;
        let ctx = ExecuteContext {
            caster: EntityId(1),
            target: crate::unit_controller::CastTarget::Id(EntityId(10)),
            level: 5,
            battle: battle(),
            caster_atk: 120,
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
                match &effects[0] {
                    SkillEffect::Damage { amount, .. } => assert!(*amount > 0),
                    other => panic!("erwartete Damage, bekam {:?}", other),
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
mod sm_extra_tests {
    use super::*;
    use crate::{BattleConfig, BattleFormula};
    use rathena_common::EntityId;

    fn battle() -> &'static BattleFormula {
        Box::leak(Box::new(BattleFormula::new(BattleConfig::default())))
    }

    #[test]
    fn test_endure_selfbuff() {
        let skill = SM_ENDURE;
        assert_eq!(skill.skill_id(), 8);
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
                    assert_eq!(*sc_type, ScType::Custom(8));
                }
                other => panic!("erwartete SelfBuff, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_autoberserk_ids_and_sc() {
        let skill = SM_AUTOBERSERK;
        assert_eq!(skill.skill_id(), 146);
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
                    assert_eq!(*sc_type, ScType::AutoBerserk);
                }
                other => panic!("erwartete SelfBuff, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }
}
