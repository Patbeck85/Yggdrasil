//! SkillBehavior — Ausführungs-Logik für rAthena-Skills.
//!
//! Kapselt pro Skill-ID das Verhalten, das rAthena in `skill_castend`,
//! `skill_check_requirement`, `skill_unit` und den Splash-Handlern verteilt:
//! Requirement-Check (SP/HP/AP/Items/Ammo/Status), Cast-Verzögerung,
//! Ausführung (Schaden/Heilung/Buff/Status), Boden-Unit-Tick und Splash-Effekt.
//!
//! Alle Typen sind bewusst reiner Zustand (keine Server-Referenzen), damit das
//! Trait ohne eine fertige `MapState` unit-testbar ist. Die tatsächliche
//! Anwendung auf `WorldDirectory`/`SlotMap`/`ScDataManager` übernimmt der
//! `SkillExecutor` (siehe `executor.rs`).

use crate::{
    sc_data::ScType,
    skill_factory::{SkillInf, SkillNk},
};
use rathena_common::{EntityId, GridCoord};
use rathena_game::combat::{BattleFormula, DamageType};

use serde::{Deserialize, Serialize};
use std::fmt::Debug;

// ============================================================================
// Requirement check (SP / HP / AP / Items / Ammo / Status)
// ============================================================================

/// Aktuelle Ressourcen des Casters zum Zeitpunkt des Requirement-Checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CasterResources {
    pub hp: u32,
    pub max_hp: u32,
    pub sp: u32,
    pub max_sp: u32,
    pub ap: u32,
    pub ammo: u32,
}

/// Ergebnis von `SkillBehavior::check_require`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RequirementResult {
    /// Alle Voraussetzungen erfüllt.
    Ok,
    /// Nicht genug HP.
    MissingHp,
    /// Nicht genug SP.
    MissingSp,
    /// Nicht genug AP.
    MissingAp,
    /// Erforderliches Item nicht vorhanden.
    MissingItem(u32),
    /// Nicht genug Munition.
    MissingAmmo,
    /// Erforderlicher Status nicht aktiv.
    MissingStatus(ScType),
    /// Falsche Waffengattung.
    WrongWeapon,
    /// Falscher Caster-Zustand (z.B. sitten, tot).
    WrongState,
    /// Caster ist tot.
    Dead,
}

/// Kontext für `check_require`.
#[derive(Clone)]
pub struct RequirementContext<'a> {
    pub resources: CasterResources,
    /// Liefert `true`, wenn mindestens `amount` von `item_id` verfügbar sind.
    pub has_items: &'a (dyn Fn(u32, u32) -> bool + 'a),
    /// Aktive Status-Änderungen des Casters.
    pub active_status: &'a [ScType],
}

/// Prüft, ob der AP-Vorrat des Casters für Kosten `cost` ausreicht.
/// Liefert `RequirementResult::MissingAp` bei zu wenig AP, sonst `RequirementResult::Ok`.
pub fn ap_require_ok(cost: u32, ctx: &RequirementContext<'_>) -> RequirementResult {
    if ctx.resources.ap < cost {
        RequirementResult::MissingAp
    } else {
        RequirementResult::Ok
    }
}

// ============================================================================
// Cast-Verzögerung
// ============================================================================

/// Cast- und Nachverzögerung für ein Skill-Level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CastDelay {
    /// Zeit bis zum Cast-Ende (ms).
    pub cast_time_ms: u32,
    /// Skill-Delay danach (ms, bevor derselbe Skill erneut nutzbar).
    pub delay_ms: u32,
    /// Geh-Verzögerung danach (ms, bevor sich bewegt werden darf).
    pub walk_delay_ms: u32,
}

// ============================================================================
// Ausführung
// ============================================================================

/// Effekt, den ein Skill beim Auslösen bewirkt.
/// Der `SkillExecutor` wendet diese Effekte auf die Welt an.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SkillEffect {
    /// Direkter Schaden an einer Entität.
    Damage {
        target: EntityId,
        amount: u32,
        critical: bool,
        damage_type: DamageType,
    },
    /// Heilung einer Entität.
    Heal { target: EntityId, amount: u32 },
    /// Status-Änderung anwenden / erneuern.
    ApplyStatus {
        target: EntityId,
        sc_type: ScType,
        level: u16,
        duration_ms: u32,
        value: i32,
    },
    /// Status-Änderung entfernen.
    RemoveStatus { target: EntityId, sc_type: ScType },
    /// Boden-Skill-Unit erzeugen (Grundflächen-Skill, z.B. Firewall).
    CreateGroundUnit {
        center: GridCoord,
        unit_id: u16,
        skill_level: u16,
        duration_ms: u32,
        radius_cells: u16,
    },
    /// Buff auf den Caster selbst anwenden.
    SelfBuff {
        sc_type: ScType,
        level: u16,
        duration_ms: u32,
        value: i32,
    },
}

/// Ergebnis von `on_execute`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExecuteResult {
    Success { effects: Vec<SkillEffect> },
    Failed { reason: ExecuteFailure },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExecuteFailure {
    TargetOutOfRange,
    TargetInvalid,
    CasterBusy,
    MapFlagBlocked,
}

/// Kontext für `on_execute`.
#[derive(Clone)]
pub struct ExecuteContext<'a> {
    pub caster: EntityId,
    pub target: crate::unit_controller::CastTarget,
    pub level: u16,
    pub battle: &'a BattleFormula,
    /// Angreifer-ATK (Waffe, inkl. Refine/Items/Boni).
    pub caster_atk: u32,
    /// Angreifer-MATK.
    pub caster_matk: u32,
    /// Angreifer-Statuswerte für Battle-Formel (STR, DEX, AGI, INT, VIT, LUK).
    pub caster_str: u32,
    pub caster_dex: u32,
    pub caster_agi: u32,
    pub caster_int: u32,
    pub caster_vit: u32,
    pub caster_luk: u32,
    /// Angreifer Base-Level für Battle-Formel.
    pub caster_base_level: u32,
    /// Angreifer Job-Level.
    pub caster_job_level: u32,
    /// Einzelziele mit (def, mdef) für Einziel-Skills.
    pub targets: &'a [(EntityId, u32, u32)],
}

// ============================================================================
// Boden-Unit-Tick (Ground-Skill-Units)
// ============================================================================

/// Eine auf dem Boden platzierte Skill-Unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillUnitInstance {
    pub unit_id: u16,
    pub skill_level: u16,
    pub center: GridCoord,
    pub tick: u64,
    /// Angreifer-ATK (Waffe, inkl. Refine/Items/Boni).
    pub caster_atk: u32,
    /// Angreifer-MATK.
    pub caster_matk: u32,
    /// Angreifer-Statuswerte für Battle-Formel.
    pub caster_str: u32,
    pub caster_dex: u32,
    pub caster_agi: u32,
    pub caster_int: u32,
    pub caster_vit: u32,
    pub caster_luk: u32,
    /// Angreifer Base-Level für Battle-Formel.
    pub caster_base_level: u32,
}

/// Ergebnis eines `on_unit_tick`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnitTickResult {
    /// Unit bleibt bestehen.
    Continue,
    /// Unit wird entfernt.
    Remove,
    /// Unit fügt allen betroffenen Zielen in diesem Tick Schaden zu.
    Damage { targets: Vec<(EntityId, u32)> },
}

// ============================================================================
// Splash / Area of Effect
// ============================================================================

/// Kontext für `on_splash`.
#[derive(Clone)]
pub struct SplashContext<'a> {
    pub caster: EntityId,
    pub center: GridCoord,
    pub radius_cells: u16,
    pub level: u16,
    pub battle: &'a BattleFormula,
    /// Angriffsstärke des Casters (für physische Splash-Skills).
    pub caster_atk: u32,
    /// Ziele im Sprungradius mit (def, mdef).
    pub targets: &'a [(EntityId, u32, u32)],
}

/// Ergebnis von `on_splash`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SplashResult {
    Success { effects: Vec<SkillEffect> },
    Failed,
}

// ============================================================================
// SkillBehavior-Trait
// ============================================================================

/// Verhalten eines einzelnen Skills.
///
/// Implementierungen sind pro Skill (oder Skill-Familie) stateless und tragen
/// keine Server-Referenzen. Sie werden von der `SkillRegistry` gehalten und
/// über den `SkillExecutor` auf die Spielwelt angewendet.
pub trait SkillBehavior: Debug + Send + Sync {
    /// Eindeutige Skill-ID (aus `skill_db.yml`).
    fn skill_id(&self) -> u16;

    /// Maximales Skill-Level.
    fn max_level(&self) -> u16 {
        crate::skill_factory::MAX_SKILL_LEVEL
    }

    /// Ob der Skill beim Ausführen eine Boden-Unit platziert (`INF_GROUND`).
    fn is_ground_skill(&self) -> bool {
        false
    }

    /// Ob der Skill ein reiner Angriffsskill ist (`INF_ATTACK`).
    fn is_attack_skill(&self) -> bool {
        false
    }

    /// Skill-NK (Damage Properties).
    fn nk(&self) -> SkillNk {
        SkillNk::Nodamage
    }

    /// Skill-Inf-Flags.
    fn inf(&self) -> SkillInf {
        SkillInf::empty()
    }

    /// AP-Kosten pro Level für diesen Skill (`Requires.ApCost` aus `skill_db.yml`).
    /// Gibt `0` zurück, wenn der Skill keine AP kostet (Default).
    fn ap_cost(&self, _level: u16) -> u32 {
        0
    }

    /// AP-Gewinn bei erfolgreichem Cast (`GiveAp` aus `skill_db.yml`).
    /// Gibt `0` zurück, wenn der Skill keinen AP gewährt (Default).
    fn give_ap(&self, _level: u16) -> u32 {
        0
    }

    /// Prüft die Cast-Voraussetzungen (SP/HP/AP/Items/Ammo/Status) für `level`.
    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult;

    /// Berechnet Cast- und Verzögerungszeit für `level`.
    fn calc_cast_delay(&self, level: u16) -> CastDelay;

    /// Führt den Skill aus und liefert die auszulösenden Effekte.
    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult;

    /// Tick einer auf dem Boden platzierten Skill-Unit.
    fn on_unit_tick(&self, _unit: &SkillUnitInstance, _battle: &BattleFormula, _tick: u64) -> UnitTickResult {
        UnitTickResult::Continue
    }

    /// Splash-/Flächeneffekt (z.B. Magie-Explosion).
    fn on_splash(&self, _level: u16, _ctx: &SplashContext<'_>) -> SplashResult {
        SplashResult::Failed
    }
}
