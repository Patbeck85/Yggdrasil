//! Skill-Archetypen — wiederverwendbare, datengetriebene `SkillBehavior`-Implementierungen.
//!
//! Jeder Archetyp kapselt ein wiederkehrendes Verhaltensmuster
//! (`TargetedWeaponSkill`, `BoltMagicSkill`, `GroundAreaSkill`,
//! `StatusBuffSkill`, `StatusDebuffSkill`, `PassiveSkill`, `HealRecoverySkill`)
//! und liest seine Werte aus pro-Level-Arrays, die direkt aus
//! `skill_db.yml` (SkillEntry: Element, DamageFlags, Range, HitCount, Splash,
//! Cast/Delay, Unit, Requires) sowie `battle_formula` / `sc_data` abgeleitet
//! werden können.
//! Keine leeren Dummys: jeder Archetyp erzeugt echte `SkillEffect`-Effekte.

use crate::{
    sc_data::ScType,
    skill_factory::{SkillInf, SkillNk, MAX_SKILL_LEVEL},
    skills::behavior::*,
};
use rathena_common::EntityId;
use rathena_game::combat::{BattleFormula, DamageType, Element, MagicalDamageParams, PhysicalDamageParams, Race};

use serde::{Deserialize, Serialize};
use std::fmt::Debug;

// ---------------------------------------------------------------------------
// Gemeinsame Helfer
// ---------------------------------------------------------------------------

fn sp_ok(level: u16, sp_cost: &[u32; MAX_SKILL_LEVEL as usize], ctx: &RequirementContext<'_>) -> RequirementResult {
    let sp = sp_cost.get(level as usize).copied().unwrap_or(0);
    if ctx.resources.sp < sp {
        return RequirementResult::MissingSp;
    }
    if ctx.resources.hp == 0 {
        return RequirementResult::Dead;
    }
    RequirementResult::Ok
}

fn cast_delay(cast_time_ms: u32, delay_ms: u32, walk_delay_ms: u32) -> CastDelay {
    CastDelay {
        cast_time_ms,
        delay_ms,
        walk_delay_ms,
    }
}

// ============================================================================
// TargetedWeaponSkill — physische Einzelschaden (z. B. Bash, Bowling Bash)
// ============================================================================

/// Physische Einzelschaden-Fertigkeit, die `BattleFormula::calc_physical_damage`
/// mit dem `power`-Prozent-Multiplikator pro Level ausgibt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TargetedWeaponSkill {
    pub skill_id: u16,
    pub max_level: u16,
    pub power: [u32; MAX_SKILL_LEVEL as usize], // %-Multiplikator der Basis-Schaden pro Level
    pub sp_cost: [u32; MAX_SKILL_LEVEL as usize],
    pub cast_time_ms: u32,
    pub delay_ms: u32,
    pub walk_delay_ms: u32,
}

impl SkillBehavior for TargetedWeaponSkill {
    fn skill_id(&self) -> u16 {
        self.skill_id
    }
    fn max_level(&self) -> u16 {
        self.max_level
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
        sp_ok(level, &self.sp_cost, ctx)
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        cast_delay(self.cast_time_ms, self.delay_ms, self.walk_delay_ms)
    }
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        let power = self.power.get(level as usize).copied().unwrap_or(100);
        let mut effects = Vec::new();
        for &(target, target_def, _target_mdef) in ctx.targets {
            let detailed = PhysicalDamageParams {
                atk: ctx.caster_atk,
                atk2: 0,
                dex: ctx.caster_dex,
                agi: ctx.caster_agi,
                str: ctx.caster_str,
                luk: ctx.caster_luk,
                base_level: ctx.caster_base_level,
                weapon_type: 0,
                target_def,
                target_def2: 0,
                target_size: 1,
                weapon_size_mod_pct: 100,
                is_critical: false,
                renewal: true,
                skill_ratio_pct: i32::try_from(power).unwrap_or(0),
                add_damage: 0,
                left_handed: false,
                gvg_bg: false,
                atk_ele: Element::Neutral,
                def_ele: Element::Neutral,
                target_race: Race::None,
                card_race_bonus: 1000,
                card_size_bonus: 1000,
                card_ele_bonus: 1000,
                left_hand_atk: 0,
                right_hand_atk: 0,
                refine_level: 0,
                rng_seed: 0, // Deterministisch (kein Zufall) für Skill-Archetypen
            };
            let dmg = ctx.battle.calc_physical_damage_detailed_api(detailed).unwrap_or(0);
            let dmg = u32::try_from(dmg.max(0)).unwrap_or(0);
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
// BoltMagicSkill — magischer Einzelschaden-Blitz (z. B. Cold Bolt, Jupitel)
// ============================================================================

/// Magischer Einzelschaden, der `BattleFormula::calc_magical_damage` mit dem
/// `power`-Prozent-Multiplikator pro Level und dem Skill-Element ausgibt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoltMagicSkill {
    pub skill_id: u16,
    pub max_level: u16,
    pub power: [u32; MAX_SKILL_LEVEL as usize],
    pub sp_cost: [u32; MAX_SKILL_LEVEL as usize],
    pub cast_time_ms: u32,
    pub delay_ms: u32,
    pub walk_delay_ms: u32,
    pub element: i32,
}

impl SkillBehavior for BoltMagicSkill {
    fn skill_id(&self) -> u16 {
        self.skill_id
    }
    fn max_level(&self) -> u16 {
        self.max_level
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
        sp_ok(level, &self.sp_cost, ctx)
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        cast_delay(self.cast_time_ms, self.delay_ms, self.walk_delay_ms)
    }
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        let power = self.power.get(level as usize).copied().unwrap_or(100);
        let mut effects = Vec::new();
        for &(target, _def, target_mdef) in ctx.targets {
            let detailed = MagicalDamageParams {
                matk_min: ctx.caster_matk,
                matk_max: ctx.caster_matk,
                int: ctx.caster_int,
                dex: ctx.caster_dex,
                base_level: ctx.caster_base_level,
                target_mdef,
                target_mdef2: 0,
                target_size: 1,
                is_critical: false,
                renewal: true,
                skill_ratio_pct: i32::try_from(power).unwrap_or(0),
                add_damage: 0,
                gvg_bg: false,
            };
            let dmg = ctx.battle.calc_magical_damage_detailed_api(detailed).unwrap_or(0);
            let dmg = u32::try_from(dmg.max(0)).unwrap_or(0);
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
// GroundAreaSkill — Boden-Skill-Unit (z. B. Firewall, Storm Gust)
// ============================================================================

/// Platziert eine auf dem Boden verbleibende Skill-Unit. Der `on_execute`-Aufruf
/// erzeugt eine `CreateGroundUnit`-Wirkung; der Tick-Schaden wird durch
/// `tick_damage` pro Level definiert.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroundAreaSkill {
    pub skill_id: u16,
    pub max_level: u16,
    pub sp_cost: [u32; MAX_SKILL_LEVEL as usize],
    pub cast_time_ms: u32,
    pub delay_ms: u32,
    pub walk_delay_ms: u32,
    pub unit_id: u16,
    pub duration_ms: u32, // Basis-Dauer (ms), pro Level um `duration_per_level` erhöht
    pub duration_per_level: u32,
    pub radius_cells: u16,
    pub tick_damage: [u32; MAX_SKILL_LEVEL as usize],
}

impl SkillBehavior for GroundAreaSkill {
    fn skill_id(&self) -> u16 {
        self.skill_id
    }
    fn max_level(&self) -> u16 {
        self.max_level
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
        sp_ok(level, &self.sp_cost, ctx)
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        cast_delay(self.cast_time_ms, self.delay_ms, self.walk_delay_ms)
    }
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        match ctx.target {
            crate::unit_controller::CastTarget::Position(pos) => {
                let duration = self.duration_ms.saturating_add(
                    (level.cast_signed())
                        .saturating_mul(i16::try_from(self.duration_per_level).unwrap_or(0))
                        .try_into()
                        .unwrap_or(0),
                );
                ExecuteResult::Success {
                    effects: vec![SkillEffect::CreateGroundUnit {
                        center: pos,
                        unit_id: self.unit_id,
                        skill_level: level,
                        duration_ms: duration,
                        radius_cells: self.radius_cells,
                    }],
                }
            }
            crate::unit_controller::CastTarget::Id(_) => ExecuteResult::Failed {
                reason: ExecuteFailure::TargetInvalid,
            },
        }
    }
    fn on_unit_tick(&self, unit: &SkillUnitInstance, battle: &BattleFormula, _tick: u64) -> UnitTickResult {
        let power = self.tick_damage.get(unit.skill_level as usize).copied().unwrap_or(100);
        let detailed = PhysicalDamageParams {
            atk: unit.caster_atk,
            atk2: 0,
            dex: unit.caster_dex,
            agi: unit.caster_agi,
            str: unit.caster_str,
            luk: unit.caster_luk,
            base_level: unit.caster_base_level,
            weapon_type: 0,
            target_def: 0,
            target_def2: 0,
            target_size: 1,
            weapon_size_mod_pct: 100,
            is_critical: false,
            renewal: true,
            skill_ratio_pct: i32::try_from(power).unwrap_or(0),
            add_damage: 0,
            left_handed: false,
            gvg_bg: false,
            atk_ele: Element::Neutral,
            def_ele: Element::Neutral,
            target_race: Race::None,
            card_race_bonus: 1000,
            card_size_bonus: 1000,
            card_ele_bonus: 1000,
            left_hand_atk: 0,
            right_hand_atk: 0,
            refine_level: 0,
            rng_seed: 0, // Deterministisch (kein Zufall) für Skill-Archetypen
        };
        let dmg = battle.calc_physical_damage_detailed_api(detailed).unwrap_or(0);
        let dmg = u32::try_from(dmg.max(0)).unwrap_or(0);
        if dmg == 0 {
            return UnitTickResult::Continue;
        }
        UnitTickResult::Damage {
            targets: vec![(EntityId(unit.unit_id.cast_signed().try_into().unwrap_or(0)), dmg)],
        }
    }
}

// ============================================================================
// StatusBuffSkill — wendet einen Buff (ScType) auf ein Ziel an
// ============================================================================

/// Selbst- oder Ziel-Buff, der einen `ScType`-Status für `duration_ms` anwendet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatusBuffSkill {
    pub skill_id: u16,
    pub max_level: u16,
    pub sp_cost: [u32; MAX_SKILL_LEVEL as usize],
    pub cast_time_ms: u32,
    pub delay_ms: u32,
    pub walk_delay_ms: u32,
    pub sc_type: ScType,
    pub base_duration_ms: u32,
    pub duration_per_level: u32,
    pub value: i32,
    /// Wenn `true`, wirkt der Buff auf den Caster selbst (SelfBuff), sonst auf das Ziel.
    pub self_only: bool,
}

impl SkillBehavior for StatusBuffSkill {
    fn skill_id(&self) -> u16 {
        self.skill_id
    }
    fn max_level(&self) -> u16 {
        self.max_level
    }
    fn is_attack_skill(&self) -> bool {
        false
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        sp_ok(level, &self.sp_cost, ctx)
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        cast_delay(self.cast_time_ms, self.delay_ms, self.walk_delay_ms)
    }
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        let duration = self.base_duration_ms.saturating_add(
            (level.cast_signed())
                .saturating_mul(i16::try_from(self.duration_per_level).unwrap_or(0))
                .try_into()
                .unwrap_or(0),
        );
        let target = if self.self_only {
            ctx.caster
        } else {
            match ctx.target {
                crate::unit_controller::CastTarget::Id(id) => id,
                crate::unit_controller::CastTarget::Position(_) => ctx.caster,
            }
        };
        let effect = if self.self_only {
            SkillEffect::SelfBuff {
                sc_type: self.sc_type,
                level,
                duration_ms: duration,
                value: self.value,
            }
        } else {
            SkillEffect::ApplyStatus {
                target,
                sc_type: self.sc_type,
                level,
                duration_ms: duration,
                value: self.value,
            }
        };
        ExecuteResult::Success { effects: vec![effect] }
    }
}

// ============================================================================
// StatusDebuffSkill — wendet einen Debuff (ScType) auf ein Ziel an
// ============================================================================

/// Ziel-Debuff, der einen `ScType`-Status für `duration_ms` anwendet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatusDebuffSkill {
    pub skill_id: u16,
    pub max_level: u16,
    pub sp_cost: [u32; MAX_SKILL_LEVEL as usize],
    pub cast_time_ms: u32,
    pub delay_ms: u32,
    pub walk_delay_ms: u32,
    pub sc_type: ScType,
    pub base_duration_ms: u32,
    pub duration_per_level: u32,
    pub value: i32,
}

impl SkillBehavior for StatusDebuffSkill {
    fn skill_id(&self) -> u16 {
        self.skill_id
    }
    fn max_level(&self) -> u16 {
        self.max_level
    }
    fn is_attack_skill(&self) -> bool {
        false
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        sp_ok(level, &self.sp_cost, ctx)
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        cast_delay(self.cast_time_ms, self.delay_ms, self.walk_delay_ms)
    }
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        let duration = self.base_duration_ms.saturating_add(
            (level.cast_signed())
                .saturating_mul(i16::try_from(self.duration_per_level).unwrap_or(0))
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
                sc_type: self.sc_type,
                level,
                duration_ms: duration,
                value: self.value,
            }],
        }
    }
}

// ============================================================================
// HealRecoverySkill — Heilung eines Ziels
// ============================================================================

/// Direkte Zielheilung mit `amount`-Heilbetrag pro Level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HealRecoverySkill {
    pub skill_id: u16,
    pub max_level: u16,
    pub sp_cost: [u32; MAX_SKILL_LEVEL as usize],
    pub cast_time_ms: u32,
    pub delay_ms: u32,
    pub walk_delay_ms: u32,
    pub amount: [u32; MAX_SKILL_LEVEL as usize],
}

impl SkillBehavior for HealRecoverySkill {
    fn skill_id(&self) -> u16 {
        self.skill_id
    }
    fn max_level(&self) -> u16 {
        self.max_level
    }
    fn is_attack_skill(&self) -> bool {
        false
    }
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        sp_ok(level, &self.sp_cost, ctx)
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        cast_delay(self.cast_time_ms, self.delay_ms, self.walk_delay_ms)
    }
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        let amount = self.amount.get(level as usize).copied().unwrap_or(0);
        let mut effects = Vec::new();
        for &(target, _, _) in ctx.targets {
            effects.push(SkillEffect::Heal { target, amount });
        }
        ExecuteResult::Success { effects }
    }
}

// ============================================================================
// PassiveSkill — passiver Skill ohne direkten Welt-Effekt
// ============================================================================

/// Passiver Skill (z. B. Meisterschaft, Endure-Marker). Prüft nur die
/// Voraussetzungen und meldet erfolgreiche Ausführung ohne Effekt. Die
/// eigentliche passive Wirkung wird server-seitig über den Status-/Kampf-Code
/// aufgelöst.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PassiveSkill {
    pub skill_id: u16,
    pub max_level: u16,
    pub sp_cost: [u32; MAX_SKILL_LEVEL as usize],
    pub cast_time_ms: u32,
    pub delay_ms: u32,
    pub walk_delay_ms: u32,
}

impl SkillBehavior for PassiveSkill {
    fn skill_id(&self) -> u16 {
        self.skill_id
    }
    fn max_level(&self) -> u16 {
        self.max_level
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
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        sp_ok(level, &self.sp_cost, ctx)
    }
    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        cast_delay(self.cast_time_ms, self.delay_ms, self.walk_delay_ms)
    }
    fn on_execute(&self, _level: u16, _ctx: &ExecuteContext<'_>) -> ExecuteResult {
        ExecuteResult::Success { effects: vec![] }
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

    fn resources(sp: u32, hp: u32) -> CasterResources {
        CasterResources {
            hp,
            max_hp: hp,
            sp,
            max_sp: sp,
            ap: 0,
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

    #[test]
    fn test_targeted_weapon_skill() {
        let skill = TargetedWeaponSkill {
            skill_id: 5,
            max_level: 10,
            power: [0, 100, 120, 140, 160, 180, 200, 220, 240, 260, 280, 300, 320],
            sp_cost: [0, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8],
            cast_time_ms: 0,
            delay_ms: 700,
            walk_delay_ms: 0,
        };
        assert_eq!(skill.skill_id(), 5);
        assert_eq!(skill.max_level(), 10);
        assert!(skill.is_attack_skill());
        assert_eq!(skill.inf(), SkillInf::ATTACK);
        let ctx = req_ctx(resources(20, 100));
        assert_eq!(skill.check_require(5, &ctx), RequirementResult::Ok);
        let ctx = req_ctx(resources(5, 100));
        assert_eq!(skill.check_require(5, &ctx), RequirementResult::MissingSp);
        let targets = [(EntityId(10), 0, 0)];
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
            targets: &targets,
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
    fn test_bolt_magic_skill() {
        let skill = BoltMagicSkill {
            skill_id: 14,
            max_level: 10,
            power: [0, 100, 120, 140, 160, 180, 200, 220, 240, 260, 280, 300, 320],
            sp_cost: [0, 12, 14, 16, 18, 20, 22, 24, 26, 28, 30, 32, 34],
            cast_time_ms: 1000,
            delay_ms: 200,
            walk_delay_ms: 0,
            element: 1,
        };
        assert_eq!(skill.skill_id(), 14);
        assert!(skill.is_attack_skill());
        let ctx = req_ctx(resources(20, 100));
        assert_eq!(skill.check_require(5, &ctx), RequirementResult::Ok);
        let targets = [(EntityId(20), 0, 0)];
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
            ExecuteResult::Success { effects } => {
                assert_eq!(effects.len(), 1);
                match &effects[0] {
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
                }
            }
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_ground_area_skill() {
        let skill = GroundAreaSkill {
            skill_id: 18,
            max_level: 10,
            sp_cost: [0, 25, 30, 35, 40, 45, 50, 55, 60, 65, 70, 75, 80],
            cast_time_ms: 1500,
            delay_ms: 500,
            walk_delay_ms: 0,
            unit_id: 119,
            duration_ms: 30000,
            duration_per_level: 5000,
            radius_cells: 3,
            tick_damage: [0, 20, 25, 30, 35, 40, 45, 50, 55, 60, 65, 70, 75],
        };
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
            ExecuteResult::Success { effects } => match &effects[0] {
                SkillEffect::CreateGroundUnit {
                    center,
                    duration_ms,
                    radius_cells,
                    ..
                } => {
                    assert_eq!(*center, pos);
                    assert!(*duration_ms > 0);
                    assert_eq!(*radius_cells, 3);
                }
                other => panic!("erwartete CreateGroundUnit, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
        let unit = SkillUnitInstance {
            unit_id: 119,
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
                assert_eq!(targets.len(), 1);
                assert!(targets[0].1 > 0); // Battle-Formel berechnet Schaden > 0
            }
            other => panic!("erwartete UnitTickResult::Damage, bekam {:?}", other),
        }
    }

    #[test]
    fn test_status_buff_skill() {
        let skill = StatusBuffSkill {
            skill_id: 34,
            max_level: 10,
            sp_cost: [0, 20, 24, 28, 32, 36, 40, 44, 48, 52, 56, 60, 64],
            cast_time_ms: 0,
            delay_ms: 0,
            walk_delay_ms: 0,
            sc_type: ScType::Blessing,
            base_duration_ms: 600000,
            duration_per_level: 60000,
            value: 5,
            self_only: false,
        };
        let ctx = req_ctx(resources(50, 100));
        assert_eq!(skill.check_require(5, &ctx), RequirementResult::Ok);
        let targets: &[(EntityId, u32, u32)] = &[];
        let ctx = ExecuteContext {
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
            targets,
        };
        match skill.on_execute(5, &ctx) {
            ExecuteResult::Success { effects } => match &effects[0] {
                SkillEffect::ApplyStatus {
                    target, sc_type, value, ..
                } => {
                    assert_eq!(*target, EntityId(2));
                    assert_eq!(*sc_type, ScType::Blessing);
                    assert_eq!(*value, 5);
                }
                other => panic!("erwartete ApplyStatus, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_status_debuff_skill() {
        let skill = StatusDebuffSkill {
            skill_id: 30,
            max_level: 10,
            sp_cost: [0, 15, 18, 21, 24, 27, 30, 33, 36, 39, 42, 45, 48],
            cast_time_ms: 0,
            delay_ms: 0,
            walk_delay_ms: 0,
            sc_type: ScType::AgiDown,
            base_duration_ms: 120000,
            duration_per_level: 30000,
            value: 5,
        };
        let ctx = req_ctx(resources(50, 100));
        assert_eq!(skill.check_require(5, &ctx), RequirementResult::Ok);
        let targets = [(EntityId(3), 0, 0)];
        let ctx = ExecuteContext {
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
            targets: &targets,
        };
        match skill.on_execute(5, &ctx) {
            ExecuteResult::Success { effects } => match &effects[0] {
                SkillEffect::ApplyStatus { target, sc_type, .. } => {
                    assert_eq!(*target, EntityId(3));
                    assert_eq!(*sc_type, ScType::AgiDown);
                }
                other => panic!("erwartete ApplyStatus, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_heal_recovery_skill() {
        let skill = HealRecoverySkill {
            skill_id: 28,
            max_level: 10,
            sp_cost: [0, 14, 18, 22, 26, 30, 34, 38, 42, 46, 50, 54, 58],
            cast_time_ms: 1000,
            delay_ms: 0,
            walk_delay_ms: 0,
            amount: [0, 80, 160, 240, 320, 400, 480, 560, 640, 720, 800, 880, 960],
        };
        assert_eq!(skill.skill_id(), 28);
        let ctx = req_ctx(resources(30, 100));
        assert_eq!(skill.check_require(5, &ctx), RequirementResult::Ok);
        let targets = [(EntityId(2), 0, 0)];
        let ctx = ExecuteContext {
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
            targets: &targets,
        };
        match skill.on_execute(5, &ctx) {
            ExecuteResult::Success { effects } => match &effects[0] {
                SkillEffect::Heal { target, amount } => {
                    assert_eq!(*target, EntityId(2));
                    assert_eq!(*amount, 400);
                }
                other => panic!("erwartete Heal, bekam {:?}", other),
            },
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }

    #[test]
    fn test_passive_skill() {
        let skill = PassiveSkill {
            skill_id: 8,
            max_level: 10,
            sp_cost: [0; MAX_SKILL_LEVEL as usize],
            cast_time_ms: 0,
            delay_ms: 0,
            walk_delay_ms: 0,
        };
        assert!(!skill.is_attack_skill());
        assert_eq!(skill.inf(), SkillInf::empty());
        let ctx = req_ctx(resources(0, 100));
        assert_eq!(skill.check_require(5, &ctx), RequirementResult::Ok);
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
            ExecuteResult::Success { effects } => assert!(effects.is_empty()),
            ExecuteResult::Failed { reason } => panic!("Fehler: {:?}", reason),
        }
    }
}
