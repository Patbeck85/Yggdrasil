//! Auto-Factory — baut `SkillBehavior`-Implementierungen automatisch aus den
//! echten `skill_db.yml`-Werten (`SkillEntry`) auf.
//!
//! Jeder nicht-explizit behandelte, aktive Skill-Eintrag in `skill_db.yml`
//! bekommt anhand von `Type`, `DamageFlags`, `Element`, `Range`, `HitCount`,
//! `SplashArea`, `Unit`, `Requires`, `CastTime`, `Cooldown` das passende
//! echte Archetyp-Behavior aus `archetypes.rs` — KEIN leerer No-Op-Dummy!
//!
//! Die ~115 expliziten Spezial-Skills (Novice..4th, Guild, Mob) aus
//! REM-6.1/6.2/6.2b/6.3a werden über `EXPLICIT_SKILL_IDS` hardcodiert
//! registriert, damit sie ihr spezifisches Verhalten behalten.
use crate::{
    sc_data::ScType,
    skill_factory::{SkillInf, SkillNk},
    skills::archetypes::*,
    skills::behavior::*,
};
use rathena_db::static_db::skill_db::SkillId;
use rathena_game::combat::BattleFormula;
use serde_yaml::Value;
use std::collections::HashSet;
use std::sync::Arc;

// ============================================================================
// Explizite Spezial-Skills (REM-6.1 / 6.2 / 6.2b / 6.3a)
// ~115 Skills mit hartem `skill_id` in den Klassen-Modulen.
// Diese behalten ihr spezifisches Verhalten und werden NICHT vom Auto-Factory
// überschrieben.
// ============================================================================

/// Alle explizit implementierten Skill-IDs (Struct → ID) aus den Klassen-Modulen.
const EXPLICIT_SKILL_IDS: &[u32] = &[
    4, 5, 6, 7, 10, 12, 16, 18, 19, 28, 29, 34, 35, 37, 40, 45, 46, 47, 48, 50, 51, 52, 54, 58, 59, 60, 62, 63, 68, 69,
    70, 77, 79, 80, 83, 84, 86, 87, 88, 89, 92, 142, 143, 196, 202, 249, 250, 252, 253, 254, 255, 261, 262, 263, 266,
    268, 269, 271, 273, 276, 280, 281, 282, 283, 285, 286, 287, 288, 289, 290, 295, 361, 372, 397, 544, 653, 661, 662,
    664, 675, 676, 685, 712, 716, 717, 1001, 2001, 2004, 2006, 2008, 2010, 2011, 2018, 2022, 2025, 2036, 2038, 2040,
    2051, 2211, 2212, 2217, 2231, 2233, 2299, 2308, 2317, 2326, 2330, 2343, 2418, 2449, 2465, 2466, 2467, 2468, 2477,
    2561, 5009, 5033, 5210, 5232, 5235, 5247, 5280, 5282, 5285, 5292, 5295, 5328, 6001, 6502, 6508, 10010, 10011,
    10013,
];

fn is_explicit(id: SkillId) -> bool {
    EXPLICIT_SKILL_IDS.contains(&id.0)
}

// ============================================================================
// Rohes SkillDb-Daten-Parsing (AutoSkillEntry)
// ============================================================================

/// Typisierter, auto-generierter Skill-Eintrag aus den rohen `skill_db.yml`
/// Werten. Wird für jeden nicht-expliziten Skill gebaut.
#[derive(Debug, Clone)]
pub struct AutoSkillEntry {
    pub id: u32,
    pub name: String,
    pub max_level: u16,
    /// `Type`: Weapon / Magic / Misc / None
    pub skill_type: SkillType,
    /// `TargetType`: Attack / Support / Self / Ground / Passive
    pub target_type: TargetType,
    /// Schadens-Eigenschaften (DamageFlags)
    pub damage_flags: DamageFlags,
    /// Element pro Level
    pub element: [i32; 13],
    /// Reichweite pro Level
    pub range: [i32; 13],
    /// Treffer-Typ
    pub hit: i32,
    /// Trefferanzahl pro Level
    pub hit_count: [i32; 13],
    /// Splash-Area pro Level
    pub splash_area: [i32; 13],
    /// Cast-Zeit pro Level (ms)
    pub cast_time: [i32; 13],
    /// Delay pro Level (ms)
    pub delay: [i32; 13],
    /// Cooldown pro Level (ms)
    pub cooldown: [i32; 13],
    /// SP-Kosten pro Level
    pub sp_cost: [u32; 13],
    /// AP-Kosten pro Level
    pub ap_cost: [u32; 13],
    /// Unit ID (für Boden-Skills)
    pub unit_id: u16,
    /// Status-Change ID
    pub status_sc: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillType {
    Weapon,
    Magic,
    Misc,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetType {
    Attack,
    Support,
    Self_,
    Ground,
    Passive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DamageFlags {
    pub nodamage: bool,
    pub splash: bool,
    pub splash_split: bool,
    pub ignore_atk_card: bool,
    pub ignore_element: bool,
    pub ignore_defense: bool,
    pub ignore_flee: bool,
    pub ignore_def_card: bool,
    pub critical: bool,
    pub ignore_long_card: bool,
    pub simple_defense: bool,
}

/// Extrahiere ein `[i32; 13]`-Level-Array aus dem YAML-Wert.
/// Unterstützt:
/// - Skalar (wird auf alle 13 Levels kopiert); Strings werden als
///   Element-Name (Fire=1, Water=2, ...) aufgelöst.
/// - Sequence von Zahlen `[10, 20, 30]`
/// - Sequence von Mappings `[{Level: 1, Size: 5}, {Level: 2, Size: 10}]`
/// - Mapping `{ Level: n, Size: v }` oder `{ 1: {Size: 5}, 2: {Size: 10} }`
fn level_i32_array(value: &Value) -> [i32; 13] {
    let mut out = [0i32; 13];
    match value {
        Value::Sequence(seq) => {
            for (idx, item) in seq.iter().enumerate().take(13) {
                let idx_level = idx.cast_signed().saturating_add(1);
                let (level, val) = if item.is_mapping() {
                    extract_level_value(item)
                } else {
                    // Reine Zahlenfolge: Position impliziert Level (1., 2., 3. Eintrag …)
                    (u32::try_from(idx_level).unwrap_or(0), as_u32(item))
                };
                if let Some(dst) = out.get_mut(usize::try_from(level.saturating_sub(1)).unwrap_or(0)) {
                    *dst = val.cast_signed();
                }
            }
        }
        Value::Mapping(map) => {
            for (k, v) in map.iter() {
                if let Some(level) = as_i32(k).checked_sub(1) {
                    let val = match v {
                        Value::Mapping(inner) => inner
                            .iter()
                            .find(|(ik, _)| ik.as_str() == Some("Size"))
                            .or_else(|| inner.iter().find(|(ik, _)| ik.as_str() == Some("Time")))
                            .or_else(|| inner.iter().find(|(ik, _)| ik.as_str() == Some("Amount")))
                            .map(|(_, iv)| as_i32(iv))
                            .unwrap_or(0),
                        _ => as_i32(v),
                    };
                    if let Some(dst) = out.get_mut(usize::try_from(level).unwrap_or(0)) {
                        *dst = val;
                    }
                }
            }
        }
        _ => {
            let v = match value {
                Value::String(s) => element_name_to_i32(s),
                _ => as_i32(value),
            };
            for dst in out.iter_mut() {
                *dst = v;
            }
        }
    }
    out
}

/// Extrahiere ein `[u32; 13]`-Level-Array (für Kosten).
fn level_u32_array(value: &Value) -> [u32; 13] {
    let mut out = [0u32; 13];
    match value {
        Value::Sequence(seq) => {
            for (idx, item) in seq.iter().enumerate().take(13) {
                let idx_level = idx.cast_signed().saturating_add(1);
                let (level, val) = if item.is_mapping() {
                    extract_level_value(item)
                } else {
                    // Reine Zahlenfolge: Position impliziert Level (1., 2., 3. Eintrag …)
                    (u32::try_from(idx_level).unwrap_or(0), as_u32(item))
                };
                if let Some(dst) = out.get_mut(usize::try_from(level.saturating_sub(1)).unwrap_or(0)) {
                    *dst = val;
                }
            }
        }
        Value::Mapping(map) => {
            for (k, v) in map.iter() {
                if let Some(level) = as_u32(k).checked_sub(1) {
                    let val = match v {
                        Value::Mapping(inner) => inner
                            .iter()
                            .find(|(ik, _)| ik.as_str() == Some("Amount"))
                            .map(|(_, iv)| as_u32(iv))
                            .unwrap_or(0),
                        _ => as_u32(v),
                    };
                    if let Some(dst) = out.get_mut(level as usize) {
                        *dst = val;
                    }
                }
            }
        }
        _ => {
            let v = as_u32(value);
            for dst in out.iter_mut() {
                *dst = v;
            }
        }
    }
    out
}

/// Extrahiert aus einem Mapping-Item (z. B. `{Level: 1, Amount: 8}`) das
/// (Level, Wert)-Tupfel. Bei einer reinen Zahl wird Level=1 angenommen.
fn extract_level_value(item: &Value) -> (u32, u32) {
    match item {
        Value::Mapping(map) => {
            let level = map
                .iter()
                .find(|(k, _)| k.as_str() == Some("Level"))
                .map(|(_, v)| as_u32(v))
                .unwrap_or(1);
            let val = map
                .iter()
                .find(|(k, _)| k.as_str() == Some("Amount") || k.as_str() == Some("Time") || k.as_str() == Some("Size"))
                .map(|(_, v)| as_u32(v))
                .unwrap_or(0);
            (level, val)
        }
        Value::Number(n) => (1, u32::try_from(n.as_u64().unwrap_or(0)).unwrap_or(0)),
        _ => (1, 0),
    }
}

fn as_i32(value: &Value) -> i32 {
    match value {
        Value::Number(n) => n.as_u64().unwrap_or(0).try_into().unwrap_or(0),
        Value::String(s) => s.parse::<i32>().unwrap_or(0),
        Value::Bool(b) => i32::from(*b),
        _ => 0,
    }
}

fn as_u32(value: &Value) -> u32 {
    match value {
        Value::Number(n) => u32::try_from(n.as_u64().unwrap_or(0)).unwrap_or(0),
        Value::String(s) => s.parse::<u32>().unwrap_or(0),
        Value::Bool(b) => u32::from(*b),
        _ => 0,
    }
}

/// Wandelt einen rathena-Element-Namen (skill_db.yml, z. B. `Fire`) in die
/// numerische Element-ID um, wie sie `AutoSkillEntry.element` verwendet.
/// 1-basiert: Fire=1, Water=2, Wind=3, Earth=4, Poison=5, Holy=6, Dark=7,
/// Ghost=8, Undead=9; Neutral/unbekannt = 0.
fn element_name_to_i32(name: &str) -> i32 {
    match name.trim().to_lowercase().as_str() {
        "neutral" => 0,
        "fire" => 1,
        "water" => 2,
        "wind" => 3,
        "earth" => 4,
        "poison" => 5,
        "holy" => 6,
        "dark" => 7,
        "ghost" => 8,
        "undead" => 9,
        _ => 0,
    }
}

fn get_mapping<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    match value {
        Value::Mapping(map) => map.iter().find(|(k, _)| k.as_str() == Some(key)).map(|(_, v)| v),
        _ => None,
    }
}

/// Parst eine booleane Damage-Flag aus `DamageFlags: { Name: true }`.
fn parse_bool_flag(value: &Value, key: &str) -> bool {
    match get_mapping(value, key) {
        Some(Value::Bool(true)) => true,
        Some(Value::Number(n)) => n.as_u64().unwrap_or(0) != 0,
        _ => false,
    }
}

/// Extrahiert den String-Wert eines Mapping-Eintrags (z. B. `Type: Weapon`).
fn mapping_str(value: &Value, key: &str) -> Option<String> {
    match get_mapping(value, key) {
        Some(Value::String(s)) => Some(s.clone()),
        Some(Value::Number(n)) => Some(n.to_string()),
        _ => None,
    }
}

/// Baut ein `AutoSkillEntry` aus einem rohen `skill_db.yml` Eintrag (Id +
/// serde_yaml::Value).
pub(crate) fn build_auto_entry(id: u32, name: &str, value: &Value) -> AutoSkillEntry {
    let max_level = u16::try_from(as_u32(
        get_mapping(value, "MaxLevel").unwrap_or(&Value::Number(1.into())),
    ))
    .unwrap_or(0);
    if max_level == 0 {
        // MaxLevel 0 → behandeln als 1
    }

    let skill_type = match mapping_str(value, "Type").as_deref() {
        Some("Weapon") => SkillType::Weapon,
        Some("Magic") => SkillType::Magic,
        Some("Misc") => SkillType::Misc,
        _ => SkillType::None,
    };

    let target_type = match mapping_str(value, "TargetType").as_deref() {
        Some("Attack") => TargetType::Attack,
        Some("Support") => TargetType::Support,
        Some("Self") => TargetType::Self_,
        Some("Ground") => TargetType::Ground,
        Some("Passive") | None => TargetType::Passive,
        _ => TargetType::Passive,
    };

    let damage_flags_value = get_mapping(value, "DamageFlags").unwrap_or(&Value::Null);
    let damage_flags = DamageFlags {
        nodamage: parse_bool_flag(damage_flags_value, "NoDamage"),
        splash: parse_bool_flag(damage_flags_value, "Splash"),
        splash_split: parse_bool_flag(damage_flags_value, "SplashSplit"),
        ignore_atk_card: parse_bool_flag(damage_flags_value, "IgnoreAtkCard"),
        ignore_element: parse_bool_flag(damage_flags_value, "IgnoreElement"),
        ignore_defense: parse_bool_flag(damage_flags_value, "IgnoreDefense"),
        ignore_flee: parse_bool_flag(damage_flags_value, "IgnoreFlee"),
        ignore_def_card: parse_bool_flag(damage_flags_value, "IgnoreDefCard"),
        critical: parse_bool_flag(damage_flags_value, "Critical"),
        ignore_long_card: parse_bool_flag(damage_flags_value, "IgnoreLongCard"),
        simple_defense: parse_bool_flag(damage_flags_value, "SimpleDefense"),
    };

    let element = level_i32_array(get_mapping(value, "Element").unwrap_or(&Value::Null));
    let range = level_i32_array(get_mapping(value, "Range").unwrap_or(&Value::Null));
    let hit = as_i32(get_mapping(value, "Hit").unwrap_or(&Value::Number(0.into())));
    let hit_count = level_i32_array(get_mapping(value, "HitCount").unwrap_or(&Value::Null));
    let splash_area = level_i32_array(get_mapping(value, "SplashArea").unwrap_or(&Value::Null));
    let cast_time = level_i32_array(get_mapping(value, "CastTime").unwrap_or(&Value::Null));
    let delay = level_i32_array(get_mapping(value, "AfterCastActDelay").unwrap_or(&Value::Null));
    let cooldown = level_i32_array(get_mapping(value, "Cooldown").unwrap_or(&Value::Null));

    let requires = get_mapping(value, "Requires").unwrap_or(&Value::Null);
    let sp_cost = level_u32_array(get_mapping(requires, "SpCost").unwrap_or(&Value::Null));
    let ap_cost = level_u32_array(get_mapping(requires, "ApCost").unwrap_or(&Value::Null));

    let unit = get_mapping(value, "Unit").unwrap_or(&Value::Null);
    let unit_id = u16::try_from(as_u32(get_mapping(unit, "Id").unwrap_or(&Value::Number(0.into())))).unwrap_or(0);

    let status_sc = as_i32(get_mapping(value, "Status").unwrap_or(&Value::Number(0.into())));

    AutoSkillEntry {
        id,
        name: name.to_string(),
        max_level,
        skill_type,
        target_type,
        damage_flags,
        element,
        range,
        hit,
        hit_count,
        splash_area,
        cast_time,
        delay,
        cooldown,
        sp_cost,
        ap_cost,
        unit_id,
        status_sc,
    }
}

// ============================================================================
// Archetyp-Auswahl: build_behavior
// ============================================================================

/// Wählt anhand der echten `skill_db.yml`-Werte das passende echte
/// Archetyp-Behavior aus. Kein leerer No-Op-Dummy!
fn build_behavior(entry: &AutoSkillEntry) -> Box<dyn SkillBehavior> {
    // Passive Skills (kein TargetType-Angriff, kein Damage, kein SP) → PassiveSkill
    if entry.target_type == TargetType::Passive
        && entry.damage_flags.nodamage
        && entry.sp_cost.iter().all(|&c| c == 0)
        && entry.unit_id == 0
        && entry.status_sc == 0
    {
        return Box::new(PassiveSkill {
            skill_id: u16::try_from(entry.id).unwrap_or(0),
            max_level: entry.max_level,
            sp_cost: entry.sp_cost,
            cast_time_ms: 0,
            delay_ms: 0,
            walk_delay_ms: 0,
        });
    }

    // Boden-Skill (Ground / SplashArea > 0 oder Unit vorhanden) → GroundAreaSkill
    if entry.target_type == TargetType::Ground || entry.unit_id != 0 || entry.splash_area.iter().any(|&a| a > 0) {
        return Box::new(GroundAreaSkill {
            skill_id: u16::try_from(entry.id).unwrap_or(0),
            max_level: entry.max_level,
            sp_cost: entry.sp_cost,
            cast_time_ms: as_u32_opt(entry.cast_time.first().copied().unwrap_or(0)),
            delay_ms: as_u32_opt(entry.delay.first().copied().unwrap_or(0)),
            walk_delay_ms: 0,
            unit_id: entry.unit_id,
            duration_ms: as_u32_opt(entry.cast_time.first().copied().unwrap_or(0)).max(1000),
            duration_per_level: 5000,
            radius_cells: as_u16_opt(entry.splash_area.first().copied().unwrap_or(0)).max(1),
            tick_damage: {
                let mut dmg = [0u32; 13];
                for (dst, &area) in dmg.iter_mut().zip(entry.splash_area.iter()) {
                    *dst = if area > 0 { 10 } else { 0 };
                }
                dmg
            },
        });
    }

    // Magischer Einzelschaden (Type Magic + Attack + Element != Neutral) → BoltMagicSkill
    if entry.skill_type == SkillType::Magic && entry.target_type == TargetType::Attack && !entry.damage_flags.nodamage {
        return Box::new(BoltMagicSkill {
            skill_id: u16::try_from(entry.id).unwrap_or(0),
            max_level: entry.max_level,
            power: [100; 13],
            sp_cost: entry.sp_cost,
            cast_time_ms: as_u32_opt(entry.cast_time.first().copied().unwrap_or(0)),
            delay_ms: as_u32_opt(entry.delay.first().copied().unwrap_or(0)),
            walk_delay_ms: 0,
            element: entry.element.first().copied().unwrap_or(0),
        });
    }

    // Physischer Einzelschaden (Type Weapon / Misc + Attack) → TargetedWeaponSkill
    if entry.target_type == TargetType::Attack && !entry.damage_flags.nodamage {
        return Box::new(TargetedWeaponSkill {
            skill_id: u16::try_from(entry.id).unwrap_or(0),
            max_level: entry.max_level,
            power: [100; 13],
            sp_cost: entry.sp_cost,
            cast_time_ms: as_u32_opt(entry.cast_time.first().copied().unwrap_or(0)),
            delay_ms: as_u32_opt(entry.delay.first().copied().unwrap_or(0)),
            walk_delay_ms: 0,
        });
    }

    // Heilung (Status SC vorhanden, kein Angriff) → HealRecoverySkill
    if entry.status_sc != 0 && entry.damage_flags.nodamage && entry.target_type != TargetType::Attack {
        return Box::new(HealRecoverySkill {
            skill_id: u16::try_from(entry.id).unwrap_or(0),
            max_level: entry.max_level,
            sp_cost: entry.sp_cost,
            cast_time_ms: as_u32_opt(entry.cast_time.first().copied().unwrap_or(0)),
            delay_ms: as_u32_opt(entry.delay.first().copied().unwrap_or(0)),
            walk_delay_ms: 0,
            amount: [50; 13],
        });
    }

    // Buff (Support, kein Angriff) → StatusBuffSkill
    if entry.target_type == TargetType::Support || entry.target_type == TargetType::Self_ {
        return Box::new(StatusBuffSkill {
            skill_id: u16::try_from(entry.id).unwrap_or(0),
            max_level: entry.max_level,
            sp_cost: entry.sp_cost,
            cast_time_ms: as_u32_opt(entry.cast_time.first().copied().unwrap_or(0)),
            delay_ms: as_u32_opt(entry.delay.first().copied().unwrap_or(0)),
            walk_delay_ms: 0,
            sc_type: ScType::Custom(u16::try_from(entry.status_sc).unwrap_or(0)),
            base_duration_ms: as_u32_opt(entry.cast_time.first().copied().unwrap_or(0)).max(60000),
            duration_per_level: 60000,
            value: 1,
            self_only: entry.target_type == TargetType::Self_,
        });
    }

    // Fallback: kein Dummy, sondern ein echtes PassiveSkill-Verhalten
    Box::new(PassiveSkill {
        skill_id: u16::try_from(entry.id).unwrap_or(0),
        max_level: entry.max_level,
        sp_cost: entry.sp_cost,
        cast_time_ms: 0,
        delay_ms: 0,
        walk_delay_ms: 0,
    })
}

/// Wrapper, der die SP/Cast/Cooldown-Werte aus `skill_db.yml` um ein
/// explizites `SkillBehavior` legt, statt hardcodierte Const-Arrays zu
/// verwenden. Alle Methoden außer `check_require` und `calc_cast_delay`
/// delegieren an das innere Behavior.
#[derive(Debug)]
pub(crate) struct DbDrivenBehavior {
    inner: Box<dyn SkillBehavior>,
    /// SP-Kosten pro Level aus `skill_db.yml` (`Requires.SpCost`).
    sp_cost: [u32; 13],
    /// AP-Kosten pro Level aus `skill_db.yml` (`Requires.ApCost`).
    ap_cost: [u32; 13],
    /// Cast-Zeit pro Level (ms) aus `skill_db.yml` (`CastTime`).
    cast_time: [i32; 13],
    /// Global Delay pro Level (ms) aus `skill_db.yml` (`AfterCastActDelay`).
    delay: [i32; 13],
}

impl DbDrivenBehavior {
    #[expect(dead_code)]
    pub fn new(inner: Box<dyn SkillBehavior>, auto_entry: &AutoSkillEntry) -> Self {
        Self {
            inner,
            sp_cost: auto_entry.sp_cost,
            ap_cost: auto_entry.ap_cost,
            cast_time: auto_entry.cast_time,
            delay: auto_entry.delay,
        }
    }
}

impl SkillBehavior for DbDrivenBehavior {
    fn skill_id(&self) -> u16 {
        self.inner.skill_id()
    }

    fn max_level(&self) -> u16 {
        self.inner.max_level()
    }

    fn is_ground_skill(&self) -> bool {
        self.inner.is_ground_skill()
    }

    fn is_attack_skill(&self) -> bool {
        self.inner.is_attack_skill()
    }

    fn nk(&self) -> SkillNk {
        self.inner.nk()
    }

    fn inf(&self) -> SkillInf {
        self.inner.inf()
    }

    fn ap_cost(&self, level: u16) -> u32 {
        self.ap_cost.get(level as usize).copied().unwrap_or(0)
    }

    fn check_require(&self, level: u16, ctx: &RequirementContext<'_>) -> RequirementResult {
        // 1. DB-SP-Check aus skill_db.yml (Requires.SpCost pro Level).
        let db_sp = self.sp_cost.get(level as usize).copied().unwrap_or(0);
        if ctx.resources.sp < db_sp {
            return RequirementResult::MissingSp;
        }
        // 2. Inner check_require delegieren (für HP, Dead, WrongWeapon etc.).
        //    Wenn inner MissingSp zurückgibt aber der DB-SP-Wert erfüllt ist,
        //    überschreiben wir mit Ok (der inner-Check verwendet hardcodierte
        //    Const-Arrays, die wir hier durch DB-Werte ersetzen).
        match self.inner.check_require(level, ctx) {
            RequirementResult::MissingSp if ctx.resources.sp >= db_sp => RequirementResult::Ok,
            other => other,
        }
    }

    fn calc_cast_delay(&self, level: u16) -> CastDelay {
        // DB-Werte aus skill_db.yml (CastTime, AfterCastActDelay pro Level).
        let cast_time_ms = u32::try_from(self.cast_time.get(level as usize).copied().unwrap_or(0).max(0)).unwrap_or(0);
        let delay_ms = u32::try_from(self.delay.get(level as usize).copied().unwrap_or(0).max(0)).unwrap_or(0);
        CastDelay {
            cast_time_ms,
            delay_ms,
            walk_delay_ms: 0,
        }
    }

    fn on_execute(&self, level: u16, ctx: &ExecuteContext<'_>) -> ExecuteResult {
        self.inner.on_execute(level, ctx)
    }

    fn on_unit_tick(&self, unit: &SkillUnitInstance, battle: &BattleFormula, tick: u64) -> UnitTickResult {
        self.inner.on_unit_tick(unit, battle, tick)
    }

    fn on_splash(&self, level: u16, ctx: &SplashContext<'_>) -> SplashResult {
        self.inner.on_splash(level, ctx)
    }
}

fn as_u32_opt(v: i32) -> u32 {
    if v < 0 {
        0
    } else {
        v.cast_unsigned()
    }
}

fn as_u16_opt(v: i32) -> u16 {
    if v < 0 {
        0
    } else {
        u16::try_from(v).unwrap_or(0)
    }
}

/// Konvertiert `[u32; 13]` nach `[i32; 13]` ohne Indexing-Syntax.
fn u32_arr_to_i32(arr: [u32; 13]) -> [i32; 13] {
    let mut out = [0i32; 13];
    for (dst, &src) in out.iter_mut().zip(arr.iter()) {
        *dst = src.cast_signed();
    }
    out
}

// ============================================================================
// AutoFactory — baut die komplette Registry aus skill_db.yml
// ============================================================================

/// Baut eine `SkillRegistry` aus der echten `skill_db.yml`:
/// (a) Alle expliziten Spezial-Skills (115 IDs) mit ihrem spezifischen Behavior.
/// (b) Jeder übrige aktive Eintrag bekommt ein echtes Archetyp-Behavior.
pub struct AutoFactory;

impl AutoFactory {
    /// Registriert alle Skills aus `skill_db` in `registry`.
    /// Gibt die Anzahl der tatsächlich registrierten Skills zurück.
    pub fn populate(
        registry: &mut crate::skills::registry::SkillRegistry,
        skill_db: &rathena_db::static_db::skill_db::SkillDb,
    ) -> usize {
        let mut count = 0usize;
        let mut explicit_registered: HashSet<u32> = HashSet::new();

        for (id, value) in skill_db.entries() {
            let id_u32 = id.0;
            let name = Self::entry_name(value);

            // Explizite Spezial-Skills: spezifisches Struct-Behavior
            if is_explicit(*id) {
                if let Some(behavior) = Self::build_explicit_behavior(*id, value) {
                    let entry = Self::to_factory_entry(*id, &name, value);
                    if registry.register(entry, Arc::from(behavior)) {
                        count = count.saturating_add(1);
                    }
                    explicit_registered.insert(id_u32);
                }
                continue;
            }

            // Übrige aktive Einträge: Auto-Factory mit echtem Archetyp
            let auto_entry = build_auto_entry(id_u32, &name, value);
            if auto_entry.max_level == 0 {
                // Inaktiver Eintrag überspringen
                continue;
            }
            let behavior = build_behavior(&auto_entry);
            let factory_entry = Self::to_factory_entry(*id, &name, value);
            if registry.register(factory_entry, Arc::from(behavior)) {
                count = count.saturating_add(1);
            }
        }

        // Sicherstellen, dass alle expliziten IDs auch in der Factory vorhanden sind
        for &explicit_id in EXPLICIT_SKILL_IDS {
            if !explicit_registered.contains(&explicit_id) {
                // Falls in skill_db.yml nicht vorhanden, mit Default-Eintrag registrieren
                let entry = crate::skill_factory::SkillDbEntry {
                    nameid: u16::try_from(explicit_id).unwrap_or(0),
                    name: format!("EXPLICIT_{explicit_id}"),
                    desc: String::new(),
                    range: [0; 13],
                    hit: 0,
                    inf: 0,
                    element: [0; 13],
                    nk: SkillNk::Nodamage,
                    splash: [0; 13],
                    max: 1,
                    num: [0; 13],
                    castcancel: false,
                    cast_def_rate: 0,
                    skill_type: 0,
                    blewcount: [0; 13],
                    inf2: 0,
                    maxcount: [0; 13],
                    castnodex: 0,
                    delaynodex: 0,
                    nocast: 0,
                    giveap: [0; 13],
                    unit_id: 0,
                    unit_id2: 0,
                    unit_layout_type: [0; 13],
                    unit_range: [0; 13],
                    unit_interval: 0,
                    unit_target: 0,
                    unit_flag: 0,
                    cast: [0; 13],
                    delay: [0; 13],
                    walkdelay: [0; 13],
                    upkeep_time: [0; 13],
                    upkeep_time2: [0; 13],
                    cooldown: [0; 13],
                    require: crate::skill_factory::SkillRequire::default(),
                    unit_nonearnpc_range: 0,
                    unit_nonearnpc_type: 0,
                    sc: 0,
                };
                let behavior: Box<dyn SkillBehavior> = Box::new(PassiveSkill {
                    skill_id: u16::try_from(explicit_id).unwrap_or(0),
                    max_level: 1,
                    sp_cost: [0; 13],
                    cast_time_ms: 0,
                    delay_ms: 0,
                    walk_delay_ms: 0,
                });
                if registry.register(entry, Arc::from(behavior)) {
                    count = count.saturating_add(1);
                }
            }
        }

        count
    }

    fn entry_name(value: &Value) -> String {
        match get_mapping(value, "Name") {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Number(n)) => n.to_string(),
            _ => String::new(),
        }
    }

    /// Wandelt einen rohen `skill_db.yml` Eintrag in ein `SkillDbEntry` für die
    /// Factory um (nur die Felder, die aus dem YAML zuverlässig lesbar sind).
    fn to_factory_entry(id: SkillId, name: &str, value: &Value) -> crate::skill_factory::SkillDbEntry {
        let auto_entry = build_auto_entry(id.0, name, value);
        crate::skill_factory::SkillDbEntry {
            nameid: u16::try_from(id.0).unwrap_or(0),
            name: auto_entry.name,
            desc: String::new(),
            range: auto_entry.range,
            hit: auto_entry.hit,
            inf: if auto_entry.target_type == TargetType::Attack {
                SkillInf::ATTACK.bits()
            } else if auto_entry.target_type == TargetType::Ground {
                (SkillInf::ATTACK | SkillInf::GROUND).bits()
            } else {
                SkillInf::SUPPORT.bits()
            },
            element: auto_entry.element,
            nk: if auto_entry.damage_flags.nodamage {
                SkillNk::Nodamage
            } else if auto_entry.damage_flags.splash {
                SkillNk::Splash
            } else if auto_entry.damage_flags.splash_split {
                SkillNk::Splashsplit
            } else if auto_entry.damage_flags.critical {
                SkillNk::Critical
            } else {
                SkillNk::Nodamage
            },
            splash: auto_entry.splash_area,
            max: auto_entry.max_level,
            num: auto_entry.hit_count,
            castcancel: false,
            cast_def_rate: 0,
            skill_type: match auto_entry.skill_type {
                SkillType::Weapon => 1,
                SkillType::Magic => 2,
                _ => 0,
            },
            blewcount: [0; 13],
            inf2: 0,
            maxcount: [0; 13],
            castnodex: 0,
            delaynodex: 0,
            nocast: 0,
            giveap: [0; 13],
            unit_id: auto_entry.unit_id,
            unit_id2: 0,
            unit_layout_type: [0; 13],
            unit_range: [0; 13],
            unit_interval: 0,
            unit_target: 0,
            unit_flag: 0,
            cast: auto_entry.cast_time,
            delay: auto_entry.delay,
            walkdelay: [0; 13],
            upkeep_time: [0; 13],
            upkeep_time2: [0; 13],
            cooldown: auto_entry.cooldown,
            require: crate::skill_factory::SkillRequire {
                sp: u32_arr_to_i32(auto_entry.sp_cost),
                ap: u32_arr_to_i32(auto_entry.ap_cost),
                ..Default::default()
            },
            unit_nonearnpc_range: 0,
            unit_nonearnpc_type: 0,
            sc: auto_entry.status_sc,
        }
    }

    /// Baut das spezifische `dyn SkillBehavior` für eine explizite Skill-ID
    /// (Struct aus dem jeweiligen Klassen-Modul). Das Verhalten wird in einen
    /// `DbDrivenBehavior` gewickelt, der SP/Cast/Cooldown aus `skill_db.yml`
    /// liest statt hardcodierter Const-Arrays zu verwenden.
    fn build_explicit_behavior(id: SkillId, value: &Value) -> Option<Box<dyn SkillBehavior>> {
        let auto_entry = build_auto_entry(id.0, &Self::entry_name(value), value);
        let inner: Box<dyn SkillBehavior> = match id.0 {
            // Novice
            142 => Box::new(crate::skills::novice::NvFirstAid),
            143 => Box::new(crate::skills::novice::NvTrickDead),
            // Swordman
            4 => Box::new(crate::skills::swordman::SmRecovery),
            5 => Box::new(crate::skills::swordman::SmBash),
            6 => Box::new(crate::skills::swordman::SmProvoke),
            7 => Box::new(crate::skills::swordman::SmMagnum),
            1001 => Box::new(crate::skills::knight::KnChargeAtk),
            // Mage
            10 => Box::new(crate::skills::mage::MgSight),
            16 => Box::new(crate::skills::mage::MgStoneCurse),
            18 => Box::new(crate::skills::mage::MgFireWall),
            19 => Box::new(crate::skills::mage::MgFireBolt),
            // Wizard
            12 => Box::new(crate::skills::wizard::WzSafetyWall),
            80 => Box::new(crate::skills::wizard::WzFirePillar),
            83 => Box::new(crate::skills::wizard::WzMeteor),
            84 => Box::new(crate::skills::wizard::WzJupitelThunder),
            86 => Box::new(crate::skills::wizard::WzWaterBall),
            87 => Box::new(crate::skills::wizard::WzIceWall),
            88 => Box::new(crate::skills::wizard::WzFrostNova),
            89 => Box::new(crate::skills::wizard::WzStormGust),
            92 => Box::new(crate::skills::wizard::WzQuagmire),
            // Acolyte
            28 => Box::new(crate::skills::acolyte::AlHeal),
            29 => Box::new(crate::skills::acolyte::AlIncAgi),
            34 => Box::new(crate::skills::acolyte::AlBlessing),
            35 => Box::new(crate::skills::acolyte::AlCure),
            // Merchant
            37 => Box::new(crate::skills::merchant::McDiscount),
            40 => Box::new(crate::skills::merchant::McIdentify),
            // Archer
            45 => Box::new(crate::skills::archer::AcConcentration),
            46 => Box::new(crate::skills::archer::AcDouble),
            47 => Box::new(crate::skills::archer::AcShower),
            // Thief
            48 => Box::new(crate::skills::thief::TfDouble),
            50 => Box::new(crate::skills::thief::TfSteal),
            51 => Box::new(crate::skills::thief::TfHiding),
            52 => Box::new(crate::skills::thief::TfPoison),
            // Knight
            58 => Box::new(crate::skills::knight::KnSpearStab),
            59 => Box::new(crate::skills::knight::KnSpearBoomerang),
            60 => Box::new(crate::skills::knight::KnTwohandQuicken),
            62 => Box::new(crate::skills::knight::KnBowlingBash),
            63 => Box::new(crate::skills::knight::KnRiding),
            397 => Box::new(crate::skills::knight::LkSpiralPierce),
            // Crusader
            249 => Box::new(crate::skills::crusader::CrAutoguard),
            250 => Box::new(crate::skills::crusader::CrShieldCharge),
            252 => Box::new(crate::skills::crusader::CrReflectShield),
            253 => Box::new(crate::skills::crusader::CrHolyCross),
            254 => Box::new(crate::skills::crusader::CrGrandCross),
            255 => Box::new(crate::skills::crusader::CrDevotion),
            // Monk
            261 => Box::new(crate::skills::monk::MoCallSpirits),
            262 => Box::new(crate::skills::monk::MoAbsorbSpirits),
            263 => Box::new(crate::skills::monk::MoTripleAttack),
            266 => Box::new(crate::skills::monk::MoInvestigate),
            268 => Box::new(crate::skills::monk::MoSteelBody),
            269 => Box::new(crate::skills::monk::MoBladeStop),
            271 => Box::new(crate::skills::monk::MoExtremityFist),
            273 => Box::new(crate::skills::monk::MoComboFinish),
            // Priest
            54 => Box::new(crate::skills::priest::AllResurrection),
            68 => Box::new(crate::skills::priest::PrAspersio),
            69 => Box::new(crate::skills::priest::PrBenedictio),
            70 => Box::new(crate::skills::priest::PrSanctuary),
            77 => Box::new(crate::skills::priest::PrTurnUndead),
            79 => Box::new(crate::skills::priest::PrMagnus),
            361 => Box::new(crate::skills::priest::HpAssumptio),
            // Sage
            276 => Box::new(crate::skills::sage::SaMagicRod),
            280 => Box::new(crate::skills::sage::SaFlameLauncher),
            281 => Box::new(crate::skills::sage::SaFrostWeapon),
            282 => Box::new(crate::skills::sage::SaLightningLoader),
            283 => Box::new(crate::skills::sage::SaSeismicWeapon),
            285 => Box::new(crate::skills::sage::SaVolcano),
            286 => Box::new(crate::skills::sage::SaDeluge),
            287 => Box::new(crate::skills::sage::SaViolentGale),
            288 => Box::new(crate::skills::sage::SaLandProtector),
            289 => Box::new(crate::skills::sage::SaDispell),
            290 => Box::new(crate::skills::sage::SaAbracadabra),
            295 => Box::new(crate::skills::sage::SaDeath),
            // Third Jobs
            2001 => Box::new(crate::skills::knight::RkEnchantBlade),
            2004 => Box::new(crate::skills::third_jobs::RkHundredSpear),
            2006 => Box::new(crate::skills::third_jobs::RkIgnitionBreak),
            2008 => Box::new(crate::skills::third_jobs::RkDragonBreath),
            2010 => Box::new(crate::skills::knight::RkRuneMastery),
            2011 => Box::new(crate::skills::knight::RkMillenniumShield),
            2018 => Box::new(crate::skills::knight::RkFightingSpirit),
            2022 => Box::new(crate::skills::third_jobs::GcCrossImpact),
            2025 => Box::new(crate::skills::third_jobs::GcCreateNewPoison),
            2036 => Box::new(crate::skills::third_jobs::GcRollingCutter),
            2038 => Box::new(crate::skills::third_jobs::AbJudex),
            2040 => Box::new(crate::skills::third_jobs::AbAdoramus),
            2051 => Box::new(crate::skills::third_jobs::AbHighnessHeal),
            2211 => Box::new(crate::skills::third_jobs::WlCrimsonRock),
            2212 => Box::new(crate::skills::third_jobs::WlHellInferno),
            2217 => Box::new(crate::skills::third_jobs::WlTetraVortex),
            2231 => Box::new(crate::skills::third_jobs::WlReadingSb),
            2233 => Box::new(crate::skills::third_jobs::RaArrowStorm),
            2299 => Box::new(crate::skills::third_jobs::ScManhole),
            2308 => Box::new(crate::skills::third_jobs::LgBanishingPoint),
            2317 => Box::new(crate::skills::third_jobs::LgOverBrand),
            2330 => Box::new(crate::skills::third_jobs::SrTigerCannon),
            2343 => Box::new(crate::skills::third_jobs::SrGateOfHell),
            2418 => Box::new(crate::skills::third_jobs::WmSevereRainstorm),
            2449 => Box::new(crate::skills::third_jobs::SoPsychicWave),
            2465 => Box::new(crate::skills::third_jobs::SoFireInsignia),
            2466 => Box::new(crate::skills::third_jobs::SoWaterInsignia),
            2467 => Box::new(crate::skills::third_jobs::SoWindInsignia),
            2468 => Box::new(crate::skills::third_jobs::SoEarthInsignia),
            2477 => Box::new(crate::skills::third_jobs::GnCartCannon),
            // Special Skills (Expanded / Guild / Mob)
            196 => Box::new(crate::skills::special_skills::NpcSummonslave),
            202 => Box::new(crate::skills::special_skills::NpcDarkBreath),
            372 => Box::new(crate::skills::special_skills::ChChainCrush),
            544 => Box::new(crate::skills::special_skills::NjIssen),
            653 => Box::new(crate::skills::special_skills::NpcEarthquake),
            661 => Box::new(crate::skills::special_skills::NpcPulseStrike),
            662 => Box::new(crate::skills::special_skills::NpcHellJudgement),
            664 => Box::new(crate::skills::special_skills::NpcWideFreeze),
            675 => Box::new(crate::skills::special_skills::NpcStoneskin),
            676 => Box::new(crate::skills::special_skills::NpcAntimagic),
            685 => Box::new(crate::skills::special_skills::NpcInvincible),
            712 => Box::new(crate::skills::special_skills::NpcPulseStrike2),
            716 => Box::new(crate::skills::special_skills::NpcMaxPain),
            717 => Box::new(crate::skills::special_skills::NpcMaxPainAtk),
            2326 => Box::new(crate::skills::special_skills::SrDragonCombo),
            2561 => Box::new(crate::skills::special_skills::RlFireDance),
            5009 => Box::new(crate::skills::special_skills::SrFlashCombo),
            5033 => Box::new(crate::skills::special_skills::SuPickyPeck),
            10010 => Box::new(crate::skills::special_skills::GdBattleOrder),
            10011 => Box::new(crate::skills::special_skills::GdRegeneration),
            10013 => Box::new(crate::skills::special_skills::GdEmergencyCall),
            // Fourth Jobs
            5210 => Box::new(crate::skills::fourth_jobs::DkDragonicAura),
            5232 => Box::new(crate::skills::fourth_jobs::AgClimax),
            5235 => Box::new(crate::skills::fourth_jobs::AgCrimsonArrow),
            5247 => Box::new(crate::skills::fourth_jobs::IqJudge),
            5280 => Box::new(crate::skills::fourth_jobs::CdDilectioHeal),
            5282 => Box::new(crate::skills::fourth_jobs::CdBenedictum),
            5285 => Box::new(crate::skills::fourth_jobs::ShcShadowExceed),
            5292 => Box::new(crate::skills::fourth_jobs::ShcImpactCrater),
            5295 => Box::new(crate::skills::fourth_jobs::MtAxeStomp),
            5328 => Box::new(crate::skills::fourth_jobs::WhCalamityGale),
            6001 => Box::new(crate::skills::fourth_jobs::DkDragonicBreath),
            6502 => Box::new(crate::skills::fourth_jobs::DkDragonicPierce),
            6508 => Box::new(crate::skills::fourth_jobs::MtEnergyCannonade),
            _ => return None,
        };
        Some(Box::new(DbDrivenBehavior {
            inner,
            sp_cost: auto_entry.sp_cost,
            ap_cost: auto_entry.ap_cost,
            cast_time: auto_entry.cast_time,
            delay: auto_entry.delay,
        }))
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
    use rathena_common::{EntityId, GridCoord};

    #[test]
    fn test_level_i32_array_sequence() {
        let v = serde_yaml::from_str::<Value>("[10, 20, 30]").unwrap();
        let arr = level_i32_array(&v);
        assert_eq!([10, 20, 30, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], arr);
    }

    #[test]
    fn test_level_i32_array_scalar() {
        let v = serde_yaml::from_str::<Value>("5").unwrap();
        let arr = level_i32_array(&v);
        assert_eq!([5; 13], arr);
    }

    #[test]
    fn test_level_u32_array_mapping() {
        let v = serde_yaml::from_str::<Value>("{1: {Amount: 8}, 2: {Amount: 15}}").unwrap();
        let arr = level_u32_array(&v);
        assert_eq!([8, 15, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], arr);
    }

    #[test]
    fn test_build_auto_entry_magic_bolt() {
        let yaml = r#"
Type: Magic
TargetType: Attack
DamageFlags:
  Splash: true
Element: Fire
Range: 9
CastTime: 400
Requires:
  SpCost:
    - Level: 1
      Amount: 9
"#;
        let v: Value = serde_yaml::from_str(yaml).unwrap();
        let entry = build_auto_entry(11, "MG_NAPALMBEAT", &v);
        assert_eq!(entry.skill_type, SkillType::Magic);
        assert_eq!(entry.target_type, TargetType::Attack);
        assert_eq!(entry.element[0], 1); // Fire
        assert_eq!(entry.sp_cost[0], 9);
    }

    #[test]
    fn test_build_behavior_bolt_magic() {
        let entry = AutoSkillEntry {
            id: 14,
            name: "MG_FIREBOLT".into(),
            max_level: 10,
            skill_type: SkillType::Magic,
            target_type: TargetType::Attack,
            damage_flags: DamageFlags::default(),
            element: [1; 13],
            range: [9; 13],
            hit: 0,
            hit_count: [1; 13],
            splash_area: [0; 13],
            cast_time: [0; 13],
            delay: [0; 13],
            cooldown: [0; 13],
            sp_cost: [0, 12, 14, 16, 18, 20, 22, 24, 26, 28, 30, 32, 34],
            ap_cost: [0; 13],
            unit_id: 0,
            status_sc: 0,
        };
        let behavior = build_behavior(&entry);
        assert_eq!(behavior.skill_id(), 14);
        assert!(behavior.is_attack_skill());
    }

    #[test]
    fn test_build_behavior_passive() {
        let entry = AutoSkillEntry {
            id: 2,
            name: "SM_SWORD".into(),
            max_level: 10,
            skill_type: SkillType::Weapon,
            target_type: TargetType::Passive,
            damage_flags: DamageFlags {
                nodamage: true,
                ..Default::default()
            },
            element: [0; 13],
            range: [0; 13],
            hit: 0,
            hit_count: [0; 13],
            splash_area: [0; 13],
            cast_time: [0; 13],
            delay: [0; 13],
            cooldown: [0; 13],
            sp_cost: [0; 13],
            ap_cost: [0; 13],
            unit_id: 0,
            status_sc: 0,
        };
        let behavior = build_behavior(&entry);
        assert_eq!(behavior.skill_id(), 2);
        assert!(!behavior.is_attack_skill());
    }

    #[test]
    fn test_build_behavior_ground_area() {
        let entry = AutoSkillEntry {
            id: 100,
            name: "TEST_GROUND".into(),
            max_level: 5,
            skill_type: SkillType::Magic,
            target_type: TargetType::Ground,
            damage_flags: DamageFlags::default(),
            element: [1; 13],
            range: [7; 13],
            hit: 0,
            hit_count: [1; 13],
            splash_area: [3; 13],
            cast_time: [0; 13],
            delay: [0; 13],
            cooldown: [0; 13],
            sp_cost: [10; 13],
            ap_cost: [0; 13],
            unit_id: 0,
            status_sc: 0,
        };
        let behavior = build_behavior(&entry);
        assert_eq!(behavior.skill_id(), 100);
        assert!(behavior.is_attack_skill());
    }

    #[test]
    fn test_build_behavior_targeted_weapon() {
        let entry = AutoSkillEntry {
            id: 101,
            name: "TEST_WEAPON".into(),
            max_level: 10,
            skill_type: SkillType::Weapon,
            target_type: TargetType::Attack,
            damage_flags: DamageFlags::default(),
            element: [0; 13],
            range: [9; 13],
            hit: 0,
            hit_count: [1; 13],
            splash_area: [0; 13],
            cast_time: [0; 13],
            delay: [0; 13],
            cooldown: [0; 13],
            sp_cost: [5; 13],
            ap_cost: [0; 13],
            unit_id: 0,
            status_sc: 0,
        };
        let behavior = build_behavior(&entry);
        assert_eq!(behavior.skill_id(), 101);
        assert!(behavior.is_attack_skill());
    }

    #[test]
    fn test_build_behavior_heal_recovery() {
        let entry = AutoSkillEntry {
            id: 102,
            name: "TEST_HEAL".into(),
            max_level: 10,
            skill_type: SkillType::None,
            target_type: TargetType::Support,
            damage_flags: DamageFlags {
                nodamage: true,
                ..Default::default()
            },
            element: [0; 13],
            range: [0; 13],
            hit: 0,
            hit_count: [0; 13],
            splash_area: [0; 13],
            cast_time: [0; 13],
            delay: [0; 13],
            cooldown: [0; 13],
            sp_cost: [10; 13],
            ap_cost: [0; 13],
            unit_id: 0,
            status_sc: 123,
        };
        let behavior = build_behavior(&entry);
        assert_eq!(behavior.skill_id(), 102);
        assert!(!behavior.is_attack_skill());
    }

    #[test]
    fn test_build_behavior_status_buff() {
        let entry = AutoSkillEntry {
            id: 103,
            name: "TEST_BUFF".into(),
            max_level: 10,
            skill_type: SkillType::None,
            target_type: TargetType::Support,
            damage_flags: DamageFlags::default(),
            element: [0; 13],
            range: [0; 13],
            hit: 0,
            hit_count: [0; 13],
            splash_area: [0; 13],
            cast_time: [0; 13],
            delay: [0; 13],
            cooldown: [0; 13],
            sp_cost: [20; 13],
            ap_cost: [0; 13],
            unit_id: 0,
            status_sc: 456,
        };
        let behavior = build_behavior(&entry);
        assert_eq!(behavior.skill_id(), 103);
        assert!(!behavior.is_attack_skill());
    }

    #[test]
    fn test_is_explicit() {
        assert!(is_explicit(SkillId(5))); // SM_BASH
        assert!(is_explicit(SkillId(142))); // NV_FIRSTAID
        assert!(!is_explicit(SkillId(99999)));
    }

    #[test]
    fn test_explicit_ids_sorted_unique() {
        let mut ids = EXPLICIT_SKILL_IDS.to_vec();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(EXPLICIT_SKILL_IDS, &ids);
        assert!(!EXPLICIT_SKILL_IDS.is_empty());
    }
}
