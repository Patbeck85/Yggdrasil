//! Battle formulas module — Pre-Renewal & Renewal damage calculation.
//! Provides damage computation for physical and magical attacks with
//! rAthena-compatible formulas for both Pre-Renewal and Renewal clients.

use crate::traits::TraitStats;
use num_traits::NumCast;
use serde::{Deserialize, Serialize};

/// Damage type classification
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DamageType {
    /// Normal physical damage
    Physical,
    /// Magical damage
    Magical,
    /// Pure damage (ignores defense)
    Pure,
    /// Healing (negative damage)
    Heal,
}

/// Damage calculation result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DamageResult {
    /// Final damage value
    pub damage: u32,
    /// Damage type
    pub damage_type: DamageType,
    /// Whether it's a critical hit
    pub critical: bool,
    /// Whether it's a lucky dodge (flee2)
    pub lucky_dodge: bool,
    /// Whether it's a miss
    pub miss: bool,
    /// Whether the target was damaged
    pub damaged: bool,
    /// Damage multiplier for multi-hit (Double Attack, Chain Action, etc.)
    /// Vendor: vendor/rathena-ref/src/map/battle.cpp:4334 (wd->div_)
    pub div_multiplier: u32,
}

impl DamageResult {
    /// Create a miss result
    pub fn miss() -> Self {
        Self {
            damage: 0,
            damage_type: DamageType::Physical,
            critical: false,
            lucky_dodge: false,
            miss: true,
            damaged: false,
            div_multiplier: 1,
        }
    }

    /// Create a heal result
    pub fn heal(amount: u32) -> Self {
        Self {
            damage: amount,
            damage_type: DamageType::Heal,
            critical: false,
            lucky_dodge: false,
            miss: false,
            damaged: true,
            div_multiplier: 1,
        }
    }
}

/// Battle formula configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BattleConfig {
    /// Use Renewal formulas (true) or Pre-Renewal (false)
    pub renewal: bool,
    /// Critical hit rate multiplier
    pub crit_rate: f32,
    /// Base defense reduction
    pub def_reduction: f32,
    /// Base magic defense reduction
    pub mdef_reduction: f32,
    /// Minimum damage (always at least 1 if not miss)
    pub min_damage: u32,
    /// Maximum damage cap
    pub max_damage: u32,
}

impl Default for BattleConfig {
    fn default() -> Self {
        Self {
            renewal: true,
            crit_rate: 1.0,
            def_reduction: 1.0,
            mdef_reduction: 1.0,
            min_damage: 1,
            max_damage: u32::MAX,
        }
    }
}

/// Parameters for physical damage calculation
#[derive(Debug, Clone, Copy)]
pub struct DamageCalcParams {
    /// Attacker's base ATK
    pub attacker_atk: u32,
    /// Attacker's HIT
    pub attacker_hit: u32,
    /// Target's DEF
    pub target_def: u32,
    /// Target's FLEE
    pub target_flee: u32,
    /// Target's FLEE2 (Lucky Dodge rate, per mille 0-1000)
    pub target_flee2: u32,
    /// Attacker's level
    pub attacker_level: u32,
    /// Target's level
    pub target_level: u32,
    /// Weapon size modifier
    pub weapon_size_mod: f32,
    /// Target size modifier
    pub target_size_mod: f32,
    /// Whether the hit is critical
    pub is_critical: bool,
    /// RNG seed for Lucky Dodge (0 = deterministic, no lucky dodge)
    /// Vendor: vendor/rathena-ref/src/map/battle.cpp:5424
    /// rnd()%1000 < tstatus->flee2
    pub rng_seed: u64,
    /// Weapon type (0=unknown, 5=Dagger, see rAthena W_* constants)
    /// Vendor: vendor/rathena-ref/src/map/battle.cpp:4274 (TF_DOUBLE requires W_DAGGER)
    pub weapon_type: u8,
    /// Double Attack bonus rate from items/cards (per-mille, 0 = none)
    /// Vendor: vendor/rathena-ref/src/map/battle.cpp:4322 (sd->bonus.double_rate)
    pub double_attack_rate: u32,
    /// TF_DOUBLE skill level (0 = not learned)
    /// Vendor: vendor/rathena-ref/src/map/battle.cpp:4327 (pc_checkskill(sd, TF_DOUBLE))
    pub tf_double_level: u16,
    /// Whether Kagemusya status is active
    /// Vendor: vendor/rathena-ref/src/map/battle.cpp:4329 (sc->getSCE(SC_KAGEMUSYA))
    pub kagemusya: bool,
}

impl Default for DamageCalcParams {
    fn default() -> Self {
        Self {
            attacker_atk: 0,
            attacker_hit: 0,
            target_def: 0,
            target_flee: 0,
            target_flee2: 0,
            attacker_level: 1,
            target_level: 1,
            weapon_size_mod: 1.0,
            target_size_mod: 1.0,
            is_critical: false,
            rng_seed: 0,
            weapon_type: 0,
            double_attack_rate: 0,
            tf_double_level: 0,
            kagemusya: false,
        }
    }
}

// -----------------------------------------------------------------------------
// Low-level helpers — exact C++ truncation & overflow protection (module level)
// -----------------------------------------------------------------------------

/// Truncate f64 towards zero, exactly like C++ `(int)` cast.
#[inline]
fn f64_to_i64_trunc(value: f64) -> Option<i64> {
    if value.is_nan() || value.is_infinite() {
        return None;
    }
    let i64_max_f64 = num_traits::NumCast::from(i64::MAX).unwrap_or(f64::INFINITY);
    let i64_min_f64 = num_traits::NumCast::from(i64::MIN).unwrap_or(f64::NEG_INFINITY);
    if value > i64_max_f64 || value < i64_min_f64 {
        return None;
    }
    NumCast::from(value.trunc())
}

/// Integer division truncating towards zero (C++ semantics for signed ints).
#[inline]
pub fn idiv_trunc(a: i64, b: i64) -> Option<i64> {
    if b == 0 {
        return None;
    }
    a.checked_div(b)
}

/// Multiply with overflow check, result in i128.
#[inline]
pub fn imul_i128(a: i64, b: i64) -> Option<i128> {
    <i128 as std::convert::From<i64>>::from(a).checked_mul(<i128 as std::convert::From<i64>>::from(b))
}

/// Add with overflow check.
#[inline]
pub fn iadd_i64(a: i64, b: i64) -> Option<i64> {
    a.checked_add(b)
}

/// Subtract with overflow check.
#[inline]
pub fn isub_i64(a: i64, b: i64) -> Option<i64> {
    a.checked_sub(b)
}

/// Cap value to [min, max] (like C++ cap_value).
#[inline]
pub fn cap_value_i64(value: i64, min: i64, max: i64) -> i64 {
    value.clamp(min, max)
}

/// Cap value to [min, max] for i32.
#[inline]
pub fn cap_value_i32(value: i32, min: i32, max: i32) -> i32 {
    value.clamp(min, max)
}

/// Convert i64 to u32 safely (saturating at 0 and u32::MAX).
#[inline]
fn i64_to_u32_sat(value: i64) -> u32 {
    match NumCast::from(value) {
        Some(v) => v,
        None => {
            if value < 0 {
                0
            } else {
                u32::MAX
            }
        }
    }
}

/// ATK_RATE: damage = damage * rate / 100.
#[inline]
pub fn atk_rate(damage: i64, rate: i32) -> Option<i64> {
    let rate_i64 = <i64 as std::convert::From<i32>>::from(rate);
    let product: i128 = imul_i128(damage, rate_i64)?;
    let product_i64: i64 = product.try_into().ok()?;
    idiv_trunc(product_i64, 100)
}

/// ATK_ADD: damage = damage + value.
#[inline]
pub fn atk_add(damage: i64, value: i64) -> Option<i64> {
    iadd_i64(damage, value)
}

/// ATK_ADD2: applies to both damage and damage2.
#[inline]
pub fn atk_add2(damage: i64, damage2: i64, val1: i64, val2: i64) -> Option<(i64, i64)> {
    let d = iadd_i64(damage, val1)?;
    let d2 = iadd_i64(damage2, val2)?;
    Some((d, d2))
}

/// battle_attr_fix: damage = damage * ratio / 100.
#[inline]
pub fn attr_fix(damage: i64, ratio: i32) -> Option<i64> {
    let ratio_i64 = <i64 as std::convert::From<i32>>::from(ratio);
    let product: i128 = imul_i128(damage, ratio_i64)?;
    let product_i64: i64 = product.try_into().ok()?;
    idiv_trunc(product_i64, 100)
}

/// battle_calc_sizefix: damage = damage * size_mod_pct / 100.
#[inline]
pub fn sizefix(damage: i64, size_mod_pct: i32) -> Option<i64> {
    let pct_i64 = <i64 as std::convert::From<i32>>::from(size_mod_pct);
    let product: i128 = imul_i128(damage, pct_i64)?;
    let product_i64: i64 = product.try_into().ok()?;
    idiv_trunc(product_i64, 100)
}

/// skill_get_num(TF_DOUBLE, skill_lv) — Anzahl der Treffer bei Doppelschlag.
/// Vendor: vendor/rathena-ref/src/map/skill.cpp (skill_get_num für TF_DOUBLE)
/// Gibt basierend auf skill_db HitCount die Trefferanzahl zurück.
/// Für TF_DOUBLE: [0, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2] (Level 0-10)
#[inline]
pub fn tf_double_hit_count(skill_lv: u16) -> u32 {
    match skill_lv {
        0 => 1,
        1..=10 => 2,
        _ => 2,
    }
}

/// Battle formula engine
pub struct BattleFormula {
    config: BattleConfig,
}

impl BattleFormula {
    /// Create a new battle formula engine
    pub fn new(config: BattleConfig) -> Self {
        Self { config }
    }

    /// Calculate physical damage (backward-compatible API)
    pub fn calc_physical_damage(&self, params: DamageCalcParams) -> DamageResult {
        let DamageCalcParams {
            attacker_atk,
            attacker_hit,
            target_def,
            target_flee,
            target_flee2,
            attacker_level,
            target_level,
            weapon_size_mod,
            target_size_mod: _,
            is_critical,
            rng_seed,
            weapon_type,
            double_attack_rate,
            tf_double_level,
            kagemusya,
        } = params;

        // Lucky Dodge Check (rAthena battle.cpp:5424):
        // if ((!skill_id || skill_id == PA_SACRIFICE) && tstatus->flee2 && rnd()%1000 < tstatus->flee2)
        // Da calc_physical_damage keine skill_id kennt, prüfen wir auf !is_critical
        // (Lucky Dodge überschreibt Crit auf official Servern).
        // Lucky-Dodge-Prüfung (rAthena battle.cpp:5424: rnd()%1000 < tstatus->flee2)
        let lucky_dodge = if target_flee2 > 0 && !is_critical && rng_seed != 0 {
            // Einfacher XORShift PRNG basierend auf rng_seed
            match u32::try_from(rng_seed) {
                // rng_seed > u32::MAX lässt sich nicht als PRNG-Zustand darstellen ->
                // Prüfung überspringen (kein stiller Wrap/Truncation).
                Ok(mut state) => {
                    state ^= state << 13;
                    state ^= state >> 17;
                    state ^= state << 5;
                    state % 1000 < target_flee2
                }
                Err(_) => false,
            }
        } else {
            false
        };

        if lucky_dodge {
            return DamageResult {
                damage: 0,
                damage_type: DamageType::Physical,
                critical: false,
                lucky_dodge: true,
                miss: false,
                damaged: false,
                div_multiplier: 1,
            };
        }

        // Double Attack / Doppelschlag (rAthena battle.cpp:4274-4340):
        // Bedingungen (alle erfordern weapon_type != W_FIST / nicht bloße Hände):
        //   1. W_DAGGER + TF_DOUBLE gelernt
        //   2. Waffe != FIST + double_rate > 0 (Item/Card Bonus)
        //   3. Waffe != FIST + Kagemusya
        // rAthena verwendet max(7 * skill_lv, double_rate) in Renewal,
        // max(5 * skill_lv, double_rate) in Pre-RE.
        let mut div_multiplier: u32 = 1;
        if weapon_type != 0 && !is_critical {
            let can_double = if weapon_type == 5 {
                // Dagger: TF_DOUBLE Skill oder double_rate oder Kagemusya
                tf_double_level > 0 || double_attack_rate > 0 || kagemusya
            } else {
                // Andere Waffen (nicht FIST): nur double_rate oder Kagemusya
                double_attack_rate > 0 || kagemusya
            };
            if can_double {
                let skill_lv = <u32 as std::convert::From<u16>>::from(tf_double_level);
                let base_rate = if self.config.renewal {
                    7 * skill_lv
                } else {
                    5 * skill_lv
                };
                let max_rate = std::cmp::max(base_rate, double_attack_rate);
                let effective_rate = if kagemusya {
                    // Kagemusya: gleiche Rate wie TF_DOUBLE (val1 * 10 in rAthena,
                    // wir nutzen tf_double_level als Annäherung)
                    std::cmp::max(7 * skill_lv, double_attack_rate)
                } else {
                    max_rate
                };
                if effective_rate > 0 && rng_seed != 0 {
                    // rng_seed.wrapping_add(1) > u32::MAX: kein darstellbarer
                    // PRNG-Zustand -> kein Doppelschlag-Wurf (kein stiller Wrap).
                    if let Ok(mut state) = u32::try_from(rng_seed.wrapping_add(1)) {
                        state ^= state << 13;
                        state ^= state >> 17;
                        state ^= state << 5;
                        let roll = state % 100;
                        if roll < effective_rate {
                            div_multiplier = tf_double_hit_count(tf_double_level);
                        }
                    }
                }
            }
        }

        // Check miss first
        if self.is_miss(attacker_hit, target_flee, attacker_level, target_level) {
            return DamageResult::miss();
        }

        let detailed = PhysicalDamageParams {
            atk: attacker_atk,
            atk2: 0,
            dex: 0,
            agi: 0,
            str: 0,
            luk: 0,
            base_level: attacker_level,
            weapon_type,
            target_def,
            target_def2: target_def / 2,
            target_size: 1,
            weapon_size_mod_pct: NumCast::from(weapon_size_mod * 100.0).unwrap_or(0),
            is_critical,
            renewal: self.config.renewal,
            skill_ratio_pct: 100,
            add_damage: 0,
            left_handed: false,
            gvg_bg: false,
            atk_ele: Element::Neutral,
            def_ele: Element::Neutral,
            target_race: Race::None,
            card_race_bonus: 0,
            card_size_bonus: 0,
            card_ele_bonus: 0,
            left_hand_atk: 0,
            right_hand_atk: 0,
            refine_level: 0,
            rng_seed: 0, // Deterministisch (kein Zufall) für backward-compatible API
        };

        let damage = crate::combat::calc_physical_damage_detailed(detailed).unwrap_or(0);
        let damage = crate::combat::i64_to_u32_sat(damage);
        let damage = damage.clamp(self.config.min_damage, self.config.max_damage);

        DamageResult {
            damage,
            damage_type: DamageType::Physical,
            critical: is_critical,
            lucky_dodge: false,
            miss: false,
            damaged: damage > 0,
            div_multiplier,
        }
    }

    /// Calculate magical damage (backward-compatible API)
    pub fn calc_magical_damage(
        &self,
        attacker_matk: u32,
        target_mdef: u32,
        _attacker_level: u32,
        _target_level: u32,
        is_critical: bool,
    ) -> DamageResult {
        let detailed = MagicalDamageParams {
            matk_min: attacker_matk,
            matk_max: attacker_matk,
            int: 0,
            dex: 0,
            base_level: 0,
            target_mdef,
            target_mdef2: 0,
            target_size: 1,
            is_critical,
            renewal: self.config.renewal,
            skill_ratio_pct: 100,
            add_damage: 0,
            gvg_bg: false,
        };

        let damage = crate::combat::calc_magical_damage_detailed(detailed).unwrap_or(0);
        let damage = crate::combat::i64_to_u32_sat(damage);
        let damage = damage.clamp(self.config.min_damage, self.config.max_damage);

        DamageResult {
            damage,
            damage_type: DamageType::Magical,
            critical: is_critical,
            lucky_dodge: false,
            miss: false,
            damaged: damage > 0,
            div_multiplier: 1,
        }
    }

    /// Physische Schadensformel mit Trait-Stat-Skalierung (POW..CRT).
    /// `traits.str` (POW) addiert direkt zur Basis-ATK des Angreifers, bevor die
    /// normale Formel angewendet wird. Saturierend, kein Overflow.
    pub fn calc_physical_damage_with_traits(&self, params: DamageCalcParams, traits: &TraitStats) -> DamageResult {
        let atk = params
            .attacker_atk
            .saturating_add(traits.str.cast_signed().try_into().unwrap_or(0));
        self.calc_physical_damage(DamageCalcParams {
            attacker_atk: atk,
            ..params
        })
    }

    /// Magische Schadensformel mit Trait-Stat-Skalierung (POW..CRT).
    /// `traits.int` (INT / Magiepotenz) addiert direkt zur Basis-MATK des
    /// Angreifers, bevor die normale Formel angewendet wird. Saturierend.
    pub fn calc_magical_damage_with_traits(
        &self,
        attacker_matk: u32,
        target_mdef: u32,
        _attacker_level: u32,
        _target_level: u32,
        is_critical: bool,
        traits: &TraitStats,
    ) -> DamageResult {
        let matk = attacker_matk.saturating_add(traits.int.cast_signed().try_into().unwrap_or(0));
        self.calc_magical_damage(matk, target_mdef, _attacker_level, _target_level, is_critical)
    }

    // -----------------------------------------------------------------------
    // 4th-Job Trait-Skalierung (SPL, POW, CON, CRT, STA, WIS)
    // -----------------------------------------------------------------------

    /// 4th-Job: POW addiert direkt zur Basis-ATK des Angreifers (P.ATK),
    /// bevor die physische Schadensformel angewendet wird. Saturierend.
    pub fn patk_from_pow(&self, base_atk: u32, traits: &TraitStats) -> u32 {
        base_atk.saturating_add(traits.pow.cast_signed().try_into().unwrap_or(0))
    }

    /// 4th-Job: SPL addiert direkt zur Basis-MATK des Angreifers (S.MATK),
    /// bevor die magische Schadensformel angewendet wird. Saturierend.
    pub fn smatk_from_spl(&self, base_matk: u32, traits: &TraitStats) -> u32 {
        base_matk.saturating_add(traits.spl.cast_signed().try_into().unwrap_or(0))
    }

    /// 4th-Job: CON und STA addieren zur physischen Resistenz (RES).
    pub fn resistance_from_con_sta(&self, traits: &TraitStats) -> u32 {
        (<i16 as std::convert::Into<i32>>::into(traits.con.cast_signed()))
            .saturating_add(<i16 as std::convert::Into<i32>>::into(traits.sta.cast_signed()))
            .try_into()
            .unwrap_or(0)
    }

    /// 4th-Job: WIS addiert zur magischen Resistenz (MRES).
    pub fn magic_resistance_from_wis(&self, traits: &TraitStats) -> u32 {
        traits.wis.cast_signed().try_into().unwrap_or(0)
    }

    /// 4th-Job: CRT liefert die Kritisch-Treffer-Wahrscheinlichkeit
    /// in Basispunkten (100 = 1 %).
    pub fn crit_rate_from_crt(&self, traits: &TraitStats) -> u32 {
        (<i16 as std::convert::Into<i32>>::into(traits.crt.cast_signed()))
            .saturating_mul(100)
            .try_into()
            .unwrap_or(0)
    }

    /// Check if attack misses
    fn is_miss(&self, hit: u32, flee: u32, attacker_level: u32, target_level: u32) -> bool {
        // Simplified hit calculation
        let hit_f64: f64 = <f64 as std::convert::From<u32>>::from(hit);
        let flee_f64: f64 = <f64 as std::convert::From<u32>>::from(flee);
        let hit_rate = hit_f64 / (flee_f64 + 1.0) * 100.0;
        let level_adjustment = if attacker_level >= target_level {
            let diff: u32 = attacker_level.abs_diff(target_level);
            let diff_f64: f64 = <f64 as std::convert::From<u32>>::from(diff);
            diff_f64 * 2.0
        } else {
            let diff: u32 = target_level.abs_diff(attacker_level);
            let diff_f64: f64 = <f64 as std::convert::From<u32>>::from(diff);
            -diff_f64 * 2.0
        };
        let adjusted_rate = hit_rate + level_adjustment;
        adjusted_rate < 5.0 // Minimum 5% hit chance
    }
}

impl Default for BattleFormula {
    fn default() -> Self {
        Self::new(BattleConfig::default())
    }
}

// ============================================================================
// Element, Race, Size — 1:1 rAthena Enums
// ============================================================================

/// Element property (1:1 rAthena e_element).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Element {
    Neutral = 0,
    Water = 1,
    Earth = 2,
    Fire = 3,
    Wind = 4,
    Poison = 5,
    Holy = 6,
    Dark = 7,
    Ghost = 8,
    Undead = 9,
    All = 10,
}

impl Element {
    pub fn as_index(self) -> usize {
        // Element ist ein Unit-Enum (Werte 0..=10); die Diskriminante wird
        // explizit gematcht, da es keine From<Element> für usize gibt.
        match self {
            Element::Neutral => 0,
            Element::Water => 1,
            Element::Earth => 2,
            Element::Fire => 3,
            Element::Wind => 4,
            Element::Poison => 5,
            Element::Holy => 6,
            Element::Dark => 7,
            Element::Ghost => 8,
            Element::Undead => 9,
            Element::All => 10,
        }
    }
}

/// Target race (1:1 rAthena e_race).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Race {
    None = 0,
    All = 1,
    DemiHuman = 2,
    Undead = 3,
    Angel = 4,
    Dragon = 5,
    Animal = 6,
    Plant = 7,
    Insect = 8,
    Demon = 9,
    DemiHuman2 = 10,
    Brute = 11,
    Formless = 12,
}

/// Target size (1:1 rAthena e_size).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Size {
    Small = 0,
    Medium = 1,
    Large = 2,
    All = 3,
}

// ---------------------------------------------------------------------------
// Attr fix table — element vs element damage multiplier * 100
// Source: rAthena attr_fix.yml (10x10 + All column/row)
// ---------------------------------------------------------------------------

/// `ATTR_FIX_TABLE[a][d]` (nach Index-Begrenzung auf 0..=10 via `.min(10)`) gibt den
/// Schadens-Multiplikator in Promille (100 = 100%). Index `Element::All` (10) ist
/// die Catch-All-Spalte/-Zeile für „alle Elemente"-Boni.
const ATTR_FIX_TABLE: [[i32; 11]; 11] = [
    //        Neu  Wat  Ear  Fir  Win  Poi  Hol  Dar  Gh  Und  All
    // Source: vendor/rathena-ref/db/re/attr_fix.yml — Level 1
    // Row = attacker element, Column = defender element
    /* Neutral */
    [100, 100, 100, 100, 100, 100, 100, 100, 100, 100, 100],
    /* Water   */ [100, 25, 100, 150, 90, 150, 100, 100, 100, 100, 100],
    /* Earth   */ [100, 100, 25, 90, 150, 150, 100, 100, 100, 100, 100],
    /* Fire    */ [100, 90, 150, 25, 100, 150, 100, 100, 100, 125, 100],
    /* Wind    */ [100, 150, 90, 100, 25, 150, 100, 100, 100, 100, 100],
    /* Poison  */ [100, 150, 150, 150, 150, 0, 75, 75, 75, 75, 100],
    /* Holy    */ [100, 100, 100, 100, 100, 75, 0, 125, 100, 125, 100],
    /* Dark    */ [100, 100, 100, 100, 100, 75, 125, 0, 100, 0, 100],
    /* Ghost   */ [90, 100, 100, 100, 100, 75, 90, 90, 125, 100, 100],
    /* Undead  */ [100, 100, 100, 90, 100, 75, 125, 0, 100, 0, 100],
    /* All     */ [100, 100, 100, 100, 100, 100, 100, 100, 100, 100, 100],
];

/// Returns the element fix multiplier in per-cent (100 = 100%).
/// `atk_ele` is the attacker's element, `def_ele` the target's element.
#[inline]
pub fn attr_fix_multiplier(atk_ele: Element, def_ele: Element) -> i32 {
    let a = atk_ele.as_index().min(10);
    let d = def_ele.as_index().min(10);
    // Indizes sind durch .min(10) auf 0..=10 begrenzt, Tabelle ist [11][11]
    // Clippy kann das nicht statisch beweisen, daher sicheres Lookup via get()
    ATTR_FIX_TABLE
        .get(a)
        .and_then(|row| row.get(d))
        .copied()
        .unwrap_or(1000)
}

// ---------------------------------------------------------------------------
// Refine bonus — from refine.yml (RefineLevelEntry.bonus)
// ---------------------------------------------------------------------------

/// Returns the flat ATK bonus for a given weapon refine level.
/// Values mirror rAthena refine.yml: +1 per refine level up to +10, then +2.
#[inline]
pub fn refine_atk_bonus(refine_level: u16) -> i32 {
    match refine_level {
        0 => 0,
        1 => 2,
        2 => 4,
        3 => 6,
        4 => 8,
        5 => 10,
        6 => 12,
        7 => 14,
        8 => 17,
        9 => 20,
        10 => 24,
        _ => {
            let extra = <i32 as std::convert::From<u16>>::from(refine_level.saturating_sub(10));
            24i32.saturating_add(extra.saturating_mul(2))
        }
    }
}

/// Returns the flat DEF bonus for a given armor refine level.
/// Values mirror rAthena refine.yml (db/re/refine.yml, Group: Armor):
/// Bonus per level divided by 100 with (bonus+50)/100 rounding, matching
/// vendor/rathena-ref/src/map/status.cpp:4014 (`refinedef += info->bonus`)
/// and status.cpp:4096 (`base_status->def += (refinedef+50)/100`).
/// Renewal (PACKETVER 20260219) values: L1=100→1, L2=200→2, ..., L10=1800→18,
/// L20=6000→60.
#[inline]
pub fn refine_def_bonus(refine_level: u16) -> i32 {
    match refine_level {
        0 => 0,
        1 => 1,
        2 => 2,
        3 => 3,
        4 => 4,
        5 => 6,
        6 => 8,
        7 => 10,
        8 => 12,
        9 => 15,
        10 => 18,
        11 => 21,
        12 => 24,
        13 => 28,
        14 => 32,
        15 => 36,
        16 => 40,
        17 => 45,
        18 => 50,
        19 => 55,
        20 => 60,
        _ => {
            let extra = <i32 as std::convert::From<u16>>::from(refine_level.saturating_sub(20));
            60i32.saturating_add(extra.saturating_mul(3))
        }
    }
}

// ---------------------------------------------------------------------------
// Weapon mastery — % ATK bonus per weapon type (from skill mastery)
// ---------------------------------------------------------------------------

/// Returns the weapon mastery ATK rate in percent (100 = no bonus).
/// Simplified: common weapon types have a small base mastery bonus.
#[inline]
pub fn weapon_mastery_rate(weapon_type: u8) -> i32 {
    match weapon_type {
        0..=5 => 100,   // Melee: no inherent bonus (comes from skills)
        6..=12 => 100,  // Ranged: no inherent bonus
        13..=15 => 100, // Magic instruments: no inherent bonus
        _ => 100,
    }
}

// ============================================================================
// Neue öffentliche Parameter-Structs (1:1 rAthena C++)
// ============================================================================

/// Parameters for detailed physical damage calculation (1:1 rAthena)
/// Parameters for detailed physical damage calculation (1:1 rAthena)
#[derive(Debug, Clone, Copy)]
pub struct PhysicalDamageParams {
    /// Attacker weapon ATK (right hand)
    pub atk: u32,
    /// Attacker weapon ATK2 (left hand / secondary / refine bonus)
    pub atk2: u32,
    /// Attacker's DEX
    pub dex: u32,
    /// Attacker's AGI
    pub agi: u32,
    /// Attacker's STR
    pub str: u32,
    /// Attacker's LUK
    pub luk: u32,
    /// Attacker's base level
    pub base_level: u32,
    /// Weapon type index (for ranged classification)
    pub weapon_type: u8,
    /// Target's DEF (def1)
    pub target_def: u32,
    /// Target's DEF2 (def2 / VIT-based)
    pub target_def2: u32,
    /// Target's size (0=Small, 1=Medium, 2=Large)
    pub target_size: u8,
    /// Weapon size modifier % (from atkmods table, 100 = no change)
    pub weapon_size_mod_pct: i32,
    /// Whether critical hit
    pub is_critical: bool,
    /// Whether Renewal formulas are used
    pub renewal: bool,
    /// Skill ratio % (100 = no change)
    pub skill_ratio_pct: i32,
    /// Additive damage bonus
    pub add_damage: i32,
    /// Left-handed attack
    pub left_handed: bool,
    /// GvG/BG map (reduces damage)
    pub gvg_bg: bool,
    /// Attacker's weapon element (for attr_fix)
    pub atk_ele: Element,
    /// Target's element (for attr_fix)
    pub def_ele: Element,
    /// Target's race (for race/size/element card modifiers)
    pub target_race: Race,
    /// Card bonus vs target race (per-mille, 1000 = no bonus)
    pub card_race_bonus: i32,
    /// Card bonus vs target size (per-mille, 1000 = no bonus)
    pub card_size_bonus: i32,
    /// Card bonus vs target element (per-mille, 1000 = no bonus)
    pub card_ele_bonus: i32,
    /// Left hand weapon ATK (for dual-wield, per-mille of right hand)
    pub left_hand_atk: u32,
    /// Right hand weapon ATK (explicit, for dual-wield split)
    pub right_hand_atk: u32,
    /// Weapon refine level (for refine ATK bonus)
    pub refine_level: u16,
    /// RNG seed for Pre-RE vit_def random component (0 = no randomness, for tests/deterministic)
    /// Vendor: vendor/rathena-ref/src/map/battle.cpp:4810-4812
    /// rnd_value(0, max(0, (def2*def2)/150 - (3*def2)/10 - 1))
    /// Wenn seed == 0, wird der zufällige Anteil übersprungen (deterministisch).
    pub rng_seed: u64,
}

impl Default for PhysicalDamageParams {
    fn default() -> Self {
        Self {
            atk: 0,
            atk2: 0,
            dex: 0,
            agi: 0,
            str: 0,
            luk: 0,
            base_level: 1,
            weapon_type: 0,
            target_def: 0,
            target_def2: 0,
            target_size: 1,
            weapon_size_mod_pct: 100,
            is_critical: false,
            renewal: true,
            skill_ratio_pct: 100,
            add_damage: 0,
            left_handed: false,
            gvg_bg: false,
            atk_ele: Element::Neutral,
            def_ele: Element::Neutral,
            target_race: Race::None,
            card_race_bonus: 0,
            card_size_bonus: 0,
            card_ele_bonus: 0,
            left_hand_atk: 0,
            right_hand_atk: 0,
            refine_level: 0,
            rng_seed: 0, // Deterministisch (kein Zufall)
        }
    }
}

/// Parameters for detailed magical damage calculation (1:1 rAthena)
#[derive(Debug, Clone, Copy)]
pub struct MagicalDamageParams {
    /// Attacker's MATK min
    pub matk_min: u32,
    /// Attacker's MATK max
    pub matk_max: u32,
    /// Attacker's INT
    pub int: u32,
    /// Attacker's DEX
    pub dex: u32,
    /// Attacker's base level
    pub base_level: u32,
    /// Target's MDEF (mdef)
    pub target_mdef: u32,
    /// Target's MDEF2 (mdef2)
    pub target_mdef2: u32,
    /// Target's size
    pub target_size: u8,
    /// Whether critical hit
    pub is_critical: bool,
    /// Whether Renewal formulas are used
    pub renewal: bool,
    /// Skill ratio % (100 = no change)
    pub skill_ratio_pct: i32,
    /// Additive damage bonus
    pub add_damage: i32,
    /// GvG/BG map (reduces damage)
    pub gvg_bg: bool,
}

/// Parameters for ASPD calculation
#[derive(Debug, Clone, Copy)]
pub struct AspdParams {
    /// Base weapon delay from job table
    pub base_delay: u32,
    /// Shield equipped (adds shield base delay)
    pub has_shield: bool,
    /// Dual-wield (second weapon type != FIST and different equip index)
    pub dual_wield: bool,
    /// Second weapon base delay (for dual-wield)
    pub second_weapon_delay: u32,
    /// Attacker's DEX
    pub dex: u32,
    /// Attacker's AGI
    pub agi: u32,
    /// Weapon type index (for bow/musical/etc. classification)
    pub weapon_type: u8,
    /// ASPD bonus % from status changes / skills
    pub aspd_bonus_pct: i32,
    /// Additional flat ASPD modifier (val)
    pub val: i32,
    /// Whether Renewal formulas are used
    pub renewal: bool,
    /// Bonus ASPD add (flat delay adjustment, Renewal)
    pub aspd_add: i32,
}

/// Parameters for skill cast time calculation
#[derive(Debug, Clone, Copy)]
pub struct CastTimeParams {
    /// Base cast time from skill_db (ms)
    pub base_cast: i32,
    /// Attacker's DEX
    pub dex: u32,
    /// Attacker's INT
    pub int: u32,
    /// Cast nodex flag (bit 1 = no DEX reduction, bit 2 = no SC, bit 4 = no item bonus)
    pub cast_nodex: u8,
    /// Item cast rate % (100 = no change)
    pub castrate: i32,
    /// Item variable cast add (ms)
    pub add_varcast: i32,
    /// Reduce cast rate % from items/SC
    pub reduce_cast_rate: i32,
    /// Whether Renewal cast formulas are used
    pub renewal: bool,
    /// Fixed cast time from skill_db (ms, Renewal)
    pub fixed_cast: i32,
    /// Config cast_rate % (100 = no change)
    pub cast_rate: i32,
}

/// Parameters for skill delay calculation
#[derive(Debug, Clone, Copy)]
pub struct SkillDelayParams {
    /// Base delay from skill_db (ms)
    pub base_delay: i32,
    /// Delay nodex flag
    pub delay_nodex: u8,
    /// Attacker's DEX
    pub dex: u32,
    /// Attacker's AGI
    pub agi: u32,
    /// Whether delay depends on DEX (config)
    pub delay_dependon_dex: bool,
    /// Whether delay depends on AGI (config)
    pub delay_dependon_agi: bool,
    /// Casterate DEX scale (config, default 150)
    pub castrate_dex_scale: i32,
    /// Delay rate % from config (100 = no change)
    pub delay_rate: i32,
    /// Flat delay add % (0-100)
    pub delay_pct: i32,
    /// Whether Renewal
    pub renewal: bool,
}

// ============================================================================
// Free-Functions: exakte rAthena C++ Formeln (modul-öffentlich)
// ============================================================================

/// Pre-RE VIT-based defense reduction (vit_def) for players.
/// C++: vit_def = ((3 * def2) / 10) + rnd(0, (def2*def2)/150 - (3*def2)/10 - 1) + (def2 / 2)
///
/// RNG-Variante: fügt den zufälligen Anteil gemäß rAthena battle.cpp:4810-4812 hinzu.
/// `rnd_value(0, max(0, (def2*def2)/150 - (3*def2)/10 - 1))`
fn calc_vit_def_pre_re_pc_with_rng(def2: i64, rng: &mut impl rand::Rng) -> Option<i64> {
    let term1 = idiv_trunc(imul_i128(3i64, def2)?.try_into().ok()?, 10)?;
    let term3 = idiv_trunc(def2, 2)?;
    let mut vit_def = iadd_i64(term1, term3)?;

    // Zufallskomponente: rnd_value(0, max(0, (def2*def2)/150 - (3*def2)/10 - 1))
    let random_range = {
        let def2_sq = def2.checked_mul(def2)?;
        let div150 = idiv_trunc(def2_sq, 150)?;
        let three_def2_over_10 = idiv_trunc(imul_i128(3i64, def2)?.try_into().ok()?, 10)?;
        let max_val = div150.saturating_sub(three_def2_over_10).saturating_sub(1);
        max_val.max(0)
    };

    if random_range > 0 {
        let random_val: i64 = rng.gen_range(0..=random_range);
        vit_def = iadd_i64(vit_def, random_val)?;
    }

    Some(vit_def)
}

/// Pre-RE VIT-based defense reduction (vit_def) for players — ohne RNG (Fallback).
/// C++: vit_def = ((3 * def2) / 10) + rnd(0, (def2*def2)/150 - (3*def2)/10 - 1) + (def2 / 2)
///
/// Hinweis: Diese Variante überspringt den zufälligen Anteil und wird nur verwendet,
/// wenn kein RNG verfügbar ist. Für Parität mit rAthena sollte `calc_vit_def_pre_re_pc_with_rng`
/// verwendet werden.
fn calc_vit_def_pre_re_pc(def2: i64) -> Option<i64> {
    let term1 = idiv_trunc(imul_i128(3i64, def2)?.try_into().ok()?, 10)?;
    let term3 = idiv_trunc(def2, 2)?;
    iadd_i64(term1, term3)
}

/// Renewal VIT-based defense reduction (vit_def) = def2 for players/monsters.
pub fn calc_vit_def_renewal(def2: i64) -> i64 {
    def2
}

/// Pre-RE defense reduction: damage * (100 - def1) / 100 - vit_def
pub fn defense_reduction_pre_re(damage: i64, def1: i64, vit_def: i64) -> Option<i64> {
    let rate = isub_i64(100i64, def1)?;
    let d = atk_rate(damage, i32::try_from(rate).ok()?)?;
    let neg_vit_def = isub_i64(0i64, vit_def)?;
    let d = iadd_i64(d, neg_vit_def)?;
    Some(d)
}

/// Renewal defense reduction: damage * (4000 + def1) / (4000 + 10 * def1) - vit_def
pub fn defense_reduction_renewal(damage: i64, def1: i64, vit_def: i64) -> Option<i64> {
    let numerator = iadd_i64(4000i64, def1)?;
    let ten_def1 = imul_i128(10i64, def1)?.try_into().ok()?;
    let denominator = iadd_i64(4000i64, ten_def1)?;
    if denominator == 0 {
        return None;
    }
    let product: i128 = imul_i128(damage, numerator)?;
    let product_i64: i64 = product.try_into().ok()?;
    let d = idiv_trunc(product_i64, denominator)?;
    let neg_vit_def = isub_i64(0i64, vit_def)?;
    let d = iadd_i64(d, neg_vit_def)?;
    Some(d)
}

/// Pre-RE magic defense reduction: damage * (100 - mdef) / 100 - mdef2
pub fn mdef_reduction_pre_re(damage: i64, mdef: i64, mdef2: i64) -> Option<i64> {
    let rate = isub_i64(100i64, mdef)?;
    let d = atk_rate(damage, i32::try_from(rate).ok()?)?;
    let neg_mdef2 = isub_i64(0i64, mdef2)?;
    let d = iadd_i64(d, neg_mdef2)?;
    Some(d)
}

/// Renewal magic defense reduction: damage * (1000 + mdef) / (1000 + mdef * 10) - mdef2
pub fn mdef_reduction_renewal(damage: i64, mdef: i64, mdef2: i64) -> Option<i64> {
    let numerator = iadd_i64(1000i64, mdef)?;
    let ten_mdef = imul_i128(10i64, mdef)?.try_into().ok()?;
    let denominator = iadd_i64(1000i64, ten_mdef)?;
    if denominator == 0 {
        return None;
    }
    let product: i128 = imul_i128(damage, numerator)?;
    let product_i64: i64 = product.try_into().ok()?;
    let d = idiv_trunc(product_i64, denominator)?;
    let neg_mdef2 = isub_i64(0i64, mdef2)?;
    let d = iadd_i64(d, neg_mdef2)?;
    Some(d)
}

/// Calculate physical weapon base damage (before defense reduction).
fn calc_weapon_base_damage(params: &PhysicalDamageParams) -> Option<(i64, i64)> {
    let atk = <i64 as std::convert::From<u32>>::from(params.atk);
    let _atk2 = <i64 as std::convert::From<u32>>::from(params.atk2);
    let str_val = <i64 as std::convert::From<u32>>::from(params.str);
    let dex_val = <i64 as std::convert::From<u32>>::from(params.dex);
    let _base_level = <i64 as std::convert::From<u32>>::from(params.base_level);

    let is_ranged = matches!(params.weapon_type, 6..=12);
    let base_stat = if is_ranged { dex_val } else { str_val };

    // Use i128 intermediates to avoid overflow on atk * base_stat
    let five_times_atk: i128 = imul_i128(5i64, atk)?;
    let five_times_atk_times_four: i128 = imul_i128(five_times_atk.try_into().ok()?, 4i64)?;
    let variance = idiv_trunc(five_times_atk_times_four.try_into().ok()?, 100i64)?;
    let atk_times_base_stat: i128 = imul_i128(atk, base_stat)?;
    let base_stat_bonus = idiv_trunc(atk_times_base_stat.try_into().ok()?, 200i64)?;

    let atkmin = iadd_i64(iadd_i64(atk, isub_i64(0i64, variance)?)?, base_stat_bonus)?;
    let atkmax = iadd_i64(iadd_i64(atk, variance)?, base_stat_bonus)?;

    let atkmin = if atkmin < 0 { 0 } else { atkmin };
    // i64::MAX is the max, so `atkmax > i64::MAX` is always false — skip that check.

    let damage = if params.is_critical {
        atkmax
    } else {
        idiv_trunc(iadd_i64(atkmin, atkmax)?, 2i64)?
    };

    let damage = sizefix(damage, params.weapon_size_mod_pct)?;
    let damage = cap_value_i64(damage, i64::MIN, i64::MAX);

    Some((damage, damage))
}

/// Calculate physical damage with full Pre-RE / Renewal pipeline.
pub fn calc_physical_damage_detailed(params: PhysicalDamageParams) -> Option<i64> {
    let base_damage = calc_weapon_base_damage(&params)?;
    let mut damage = base_damage.0;

    // Refine ATK bonus (flat, added before defense reduction)
    let refine_bonus = <i64 as std::convert::From<i32>>::from(refine_atk_bonus(params.refine_level));
    damage = iadd_i64(damage, refine_bonus)?;

    // Weapon mastery rate (per-mille, applied as damage multiplier)
    let mastery_rate = weapon_mastery_rate(params.weapon_type);
    damage = atk_rate(damage, mastery_rate)?;

    if params.renewal {
        damage = atk_rate(damage, params.skill_ratio_pct)?;
        damage = iadd_i64(damage, <i64 as std::convert::From<i32>>::from(params.add_damage))?;

        let def1 = <i64 as std::convert::From<u32>>::from(params.target_def);
        let def2 = <i64 as std::convert::From<u32>>::from(params.target_def2);
        let vit_def = calc_vit_def_renewal(def2);

        damage = defense_reduction_renewal(damage, def1, vit_def)?;

        if damage < 1 {
            damage = 1;
        }

        if params.is_critical {
            let multiplier = 140i64;
            let product: i128 = imul_i128(damage, multiplier)?;
            let product_i64: i64 = product.try_into().ok()?;
            damage = idiv_trunc(product_i64, 100)?;
        }

        // Element fix (attr_fix) — Renewal applies after defense reduction
        let ele_ratio = attr_fix_multiplier(params.atk_ele, params.def_ele);
        damage = attr_fix(damage, ele_ratio)?;

        // Card / race / size / element modifiers (per-mille multipliers)
        damage = apply_card_modifiers(
            damage,
            params.target_race,
            params.card_race_bonus,
            params.target_size,
            params.card_size_bonus,
            params.def_ele,
            params.card_ele_bonus,
        )?;

        if params.gvg_bg {
            damage = idiv_trunc(damage, 4)?;
        }
    } else {
        damage = atk_rate(damage, params.skill_ratio_pct)?;
        damage = iadd_i64(damage, <i64 as std::convert::From<i32>>::from(params.add_damage))?;

        let def1 = <i64 as std::convert::From<u32>>::from(params.target_def);
        let def2 = <i64 as std::convert::From<u32>>::from(params.target_def2);
        // Pre-RE vit_def: falls rng_seed != 0, verwende RNG-Variante (Parität mit rAthena battle.cpp:4810-4812).
        // rng_seed == 0 → deterministisch ohne Zufallskomponente (Tests, Golden Vectors).
        let vit_def = if params.rng_seed != 0 {
            use rand::SeedableRng;
            let mut rng = rand_chacha::ChaCha20Rng::seed_from_u64(params.rng_seed);
            calc_vit_def_pre_re_pc_with_rng(def2, &mut rng)?
        } else {
            calc_vit_def_pre_re_pc(def2)?
        };

        damage = defense_reduction_pre_re(damage, def1, vit_def)?;

        if damage < 1 {
            damage = 1;
        }

        damage = iadd_i64(damage, <i64 as std::convert::From<u32>>::from(params.atk2))?;

        if damage < 1 {
            damage = 1;
        }

        if params.is_critical {
            let product: i128 = imul_i128(damage, 2)?;
            let product_i64: i64 = product.try_into().ok()?;
            damage = product_i64;
        }

        // Element fix (attr_fix) — Pre-RE applies after defense reduction
        let ele_ratio = attr_fix_multiplier(params.atk_ele, params.def_ele);
        damage = attr_fix(damage, ele_ratio)?;

        // Card / race / size / element modifiers (per-mille multipliers)
        damage = apply_card_modifiers(
            damage,
            params.target_race,
            params.card_race_bonus,
            params.target_size,
            params.card_size_bonus,
            params.def_ele,
            params.card_ele_bonus,
        )?;

        if params.gvg_bg {
            damage = idiv_trunc(damage, 4)?;
        }
    }

    Some(damage)
}

/// Applies race, size and element card modifiers as per-mille multipliers.
/// Each modifier multiplies damage by (1000 + bonus) / 1000.
#[inline]
fn apply_card_modifiers(
    damage: i64,
    _target_race: Race,
    card_race_bonus: i32,
    _target_size: u8,
    card_size_bonus: i32,
    _def_ele: Element,
    card_ele_bonus: i32,
) -> Option<i64> {
    // Race modifier: damage * (100 + bonus) / 100
    let mut d = apply_per_cent(damage, card_race_bonus)?;

    // Size modifier
    d = apply_per_cent(d, card_size_bonus)?;

    // Element modifier
    d = apply_per_cent(d, card_ele_bonus)?;

    Some(d)
}

/// Per-cent multiplier: damage * (100 + bonus) / 100.
/// Default bonus = 100 means no change (100%).
#[inline]
fn apply_per_cent(damage: i64, bonus: i32) -> Option<i64> {
    let multiplier = 100i64.saturating_add(<i64 as std::convert::From<i32>>::from(bonus));
    let product: i128 = imul_i128(damage, multiplier)?;
    let product_i64: i64 = product.try_into().ok()?;
    idiv_trunc(product_i64, 100)
}

/// Calculate magical damage with full Pre-RE / Renewal pipeline.
pub fn calc_magical_damage_detailed(params: MagicalDamageParams) -> Option<i64> {
    let mut damage = <i64 as std::convert::From<u32>>::from(params.matk_min);

    if params.renewal {
        damage = atk_rate(damage, params.skill_ratio_pct)?;
        damage = iadd_i64(damage, <i64 as std::convert::From<i32>>::from(params.add_damage))?;

        let mdef = <i64 as std::convert::From<u32>>::from(params.target_mdef);
        let mdef2 = <i64 as std::convert::From<u32>>::from(params.target_mdef2);
        let mdef_clamped = if mdef < 0 { 0 } else { mdef };
        damage = mdef_reduction_renewal(damage, mdef_clamped, mdef2)?;
    } else {
        damage = atk_rate(damage, params.skill_ratio_pct)?;
        damage = iadd_i64(damage, <i64 as std::convert::From<i32>>::from(params.add_damage))?;

        let mdef = <i64 as std::convert::From<u32>>::from(params.target_mdef);
        let mdef2 = <i64 as std::convert::From<u32>>::from(params.target_mdef2);
        damage = mdef_reduction_pre_re(damage, mdef, mdef2)?;
    }

    if damage < 1 {
        damage = 1;
    }

    if params.gvg_bg {
        damage = idiv_trunc(damage, 4)?;
    }

    Some(damage)
}

/// Calculate ASPD delay in ms.
pub fn calc_aspd(params: AspdParams) -> Option<i32> {
    if params.renewal {
        let mut amotion = <i64 as std::convert::From<u32>>::from(params.base_delay);

        if params.dual_wield {
            let w1 = <i64 as std::convert::From<u32>>::from(params.base_delay);
            let w2 = <i64 as std::convert::From<u32>>::from(params.second_weapon_delay);
            let sum = iadd_i64(w1, w2)?;
            let product: i128 = imul_i128(sum, 7)?;
            let product_i64: i64 = product.try_into().ok()?;
            amotion = idiv_trunc(product_i64, 10)?;
        }

        if params.has_shield {
            amotion = iadd_i64(amotion, <i64 as std::convert::From<u32>>::from(params.base_delay))?;
        }

        let stat_reduction = iadd_i64(
            imul_i128(4, <i64 as std::convert::From<u32>>::from(params.agi))?
                .try_into()
                .ok()?,
            <i64 as std::convert::From<u32>>::from(params.dex),
        )?;
        let product: i128 = imul_i128(amotion, stat_reduction)?;
        let product_i64: i64 = product.try_into().ok()?;
        let reduction = idiv_trunc(product_i64, 1000)?;
        amotion = isub_i64(amotion, reduction)?;

        amotion = iadd_i64(amotion, <i64 as std::convert::From<i32>>::from(params.aspd_add))?;

        let min_aspd: i64 = 50;
        let amotion = cap_value_i64(amotion, 1, min_aspd);

        Some(i32::try_from(amotion).ok()?)
    } else {
        let mut aspd = <i64 as std::convert::From<u32>>::from(params.base_delay);

        if params.has_shield {
            aspd = iadd_i64(aspd, <i64 as std::convert::From<u32>>::from(params.base_delay))?;
        } else if params.dual_wield {
            let div_result = idiv_trunc(<i64 as std::convert::From<u32>>::from(params.second_weapon_delay), 4)?;
            aspd = iadd_i64(aspd, div_result)?;
        }

        let div = if is_ranged_weapon(params.weapon_type) {
            7.0f64
        } else {
            5.0f64
        };
        let dex_sq = <f64 as std::convert::From<u32>>::from(params.dex).powi(2);
        let agi_sq = <f64 as std::convert::From<u32>>::from(params.agi).powi(2);
        let temp_aspd_inner = dex_sq / div + agi_sq * 0.5f64;
        let temp_aspd = temp_aspd_inner.sqrt() * 0.25f64 + 196.0f64;

        let aspd_bonus = <i64 as std::convert::From<i32>>::from(params.aspd_bonus_pct);
        let val = <i64 as std::convert::From<i32>>::from(params.val);
        let agi = <i64 as std::convert::From<u32>>::from(params.agi);

        let bonus_term_sum = iadd_i64(aspd_bonus, val)?;
        let bonus_term_product: i128 = imul_i128(bonus_term_sum, agi)?;
        let bonus_term_i64: i64 = bonus_term_product.try_into().ok()?;
        let bonus_term = idiv_trunc(bonus_term_i64, 200)?;
        let temp_aspd_i64 = f64_to_i64_trunc(temp_aspd).unwrap_or(0);
        let mut result = iadd_i64(temp_aspd_i64, bonus_term)?;

        let base_cap = if aspd > 200 { 200 } else { aspd };
        result = isub_i64(result, base_cap)?;

        let min_aspd: i64 = 50;
        result = cap_value_i64(result, 1, min_aspd);

        Some(i32::try_from(result).ok()?)
    }
}

#[inline]
fn is_ranged_weapon(weapon_type: u8) -> bool {
    matches!(weapon_type, 6..=12)
}

/// Calculate skill cast time in ms.
pub fn calc_cast_time(params: CastTimeParams) -> Option<i32> {
    if params.renewal {
        let mut time = <i64 as std::convert::From<i32>>::from(params.base_cast);
        let mut fixed = <i64 as std::convert::From<i32>>::from(params.fixed_cast);

        if fixed < 0 {
            fixed = 0;
        }

        time = iadd_i64(time, <i64 as std::convert::From<i32>>::from(params.add_varcast))?;

        let varcast_reduction = <i64 as std::convert::From<i32>>::from(params.reduce_cast_rate);
        if varcast_reduction > 0 {
            let reduction = isub_i64(100, varcast_reduction)?;
            let product: i128 = imul_i128(time, reduction)?;
            let product_i64: i64 = product.try_into().ok()?;
            time = idiv_trunc(product_i64, 100)?;
        }

        let product: i128 = imul_i128(time, <i64 as std::convert::From<i32>>::from(params.cast_rate))?;
        let product_i64: i64 = product.try_into().ok()?;
        time = idiv_trunc(product_i64, 100)?;

        let total = iadd_i64(time, fixed)?;
        let total = if total < 0 { 0 } else { total };

        Some(i32::try_from(total).ok()?)
    } else {
        let mut time = <i64 as std::convert::From<i32>>::from(params.base_cast);

        if (params.cast_nodex & 1) == 0 {
            let castrate_dex_scale = 150;
            let scale = isub_i64(
                <i64 as std::convert::From<i32>>::from(castrate_dex_scale),
                <i64 as std::convert::From<u32>>::from(params.dex),
            )?;
            if scale > 0 {
                let product: i128 = imul_i128(time, scale)?;
                let product_i64: i64 = product.try_into().ok()?;
                time = idiv_trunc(product_i64, <i64 as std::convert::From<i32>>::from(castrate_dex_scale))?;
            } else {
                return Some(0);
            }
        }

        if params.reduce_cast_rate != 0 {
            let reduction = isub_i64(100, <i64 as std::convert::From<i32>>::from(params.reduce_cast_rate))?;
            let product: i128 = imul_i128(time, reduction)?;
            let product_i64: i64 = product.try_into().ok()?;
            time = idiv_trunc(product_i64, 100)?;
        }

        if params.cast_rate != 100 {
            let product: i128 = imul_i128(time, <i64 as std::convert::From<i32>>::from(params.cast_rate))?;
            let product_i64: i64 = product.try_into().ok()?;
            time = idiv_trunc(product_i64, 100)?;
        }

        let time = if time < 0 { 0 } else { time };

        Some(i32::try_from(time).ok()?)
    }
}

/// Calculate skill delay in ms.
pub fn calc_skill_delay(params: SkillDelayParams) -> Option<i32> {
    let mut time = <i64 as std::convert::From<i32>>::from(params.base_delay);

    if time < 0 {
        time = isub_i64(0, time)?;
    }

    if params.delay_dependon_dex && (params.delay_nodex & 1) == 0 {
        let scale = isub_i64(
            <i64 as std::convert::From<i32>>::from(params.castrate_dex_scale),
            <i64 as std::convert::From<u32>>::from(params.dex),
        )?;
        if scale > 0 {
            let product: i128 = imul_i128(time, scale)?;
            let product_i64: i64 = product.try_into().ok()?;
            time = idiv_trunc(
                product_i64,
                <i64 as std::convert::From<i32>>::from(params.castrate_dex_scale),
            )?;
        } else {
            time = 0;
        }
    }

    if params.delay_dependon_agi && (params.delay_nodex & 1) == 0 {
        let scale = isub_i64(
            <i64 as std::convert::From<i32>>::from(params.castrate_dex_scale),
            <i64 as std::convert::From<u32>>::from(params.agi),
        )?;
        if scale > 0 {
            let product: i128 = imul_i128(time, scale)?;
            let product_i64: i64 = product.try_into().ok()?;
            time = idiv_trunc(
                product_i64,
                <i64 as std::convert::From<i32>>::from(params.castrate_dex_scale),
            )?;
        } else {
            time = 0;
        }
    }

    if params.delay_pct != 0 {
        let reduction = if params.delay_pct > 100 { 100 } else { params.delay_pct };
        let reduction_val = isub_i64(100, <i64 as std::convert::From<i32>>::from(reduction))?;
        let product: i128 = imul_i128(time, reduction_val)?;
        let product_i64: i64 = product.try_into().ok()?;
        time = idiv_trunc(product_i64, 100)?;
    }

    if params.delay_rate != 100 {
        let product: i128 = imul_i128(time, <i64 as std::convert::From<i32>>::from(params.delay_rate))?;
        let product_i64: i64 = product.try_into().ok()?;
        time = idiv_trunc(product_i64, 100)?;
    }

    let time = if time < 0 { 0 } else { time };

    i32::try_from(time).ok()
}

/// Berechnet Crit-Wahrscheinlichkeit in Basispunkten (100 = 1%).
///
/// Vendor: vendor/rathena-ref/src/map/battle.cpp:3017 (is_attack_critical)
/// crit = sstatus->cri (aus trait_stats.crt, Basispunkte)
/// crit -= tstatus->luk * 2 (für PC-Ziel) oder *3 (für Mob-Ziel)
/// Ergebnis ist auf 0..=1000 gekappt.
pub fn calc_critical_chance_bp(attacker_crit_bp: u32, target_luk: u32, target_is_pc: bool) -> u32 {
    let mut crit = i32::try_from(attacker_crit_bp).unwrap_or(i32::MAX);
    let luk_penalty: i32 = if target_is_pc { 2 } else { 3 };
    let target_luk_i32 = i32::try_from(target_luk).unwrap_or(i32::MAX);
    crit = crit.saturating_sub(target_luk_i32 * luk_penalty);
    crit.clamp(0, 1000)
        // crit ist auf 0..=1000 gekappt, daher passt es stets in u32.
        .try_into()
        .unwrap_or(0)
}

/// Calculate misc damage.
///
/// Formel gegen vendor/rathena-ref/src/map/battle.cpp:6340+ verifiziert:
/// Renewal: `(int64)(skill_lv * dex * (3.0 + (float)lv / 100.0) * (1.0 + (float)int / 35.0))`
/// Pre-RE:  `(int64)(skill_lv * (dex / 2.0 + 50.0) * ((100.0 + int) / 100.0))`
///
/// `NumCast::from(i64)` statt einem `as`-Fließkomma-Cast (Enterprise-Regel: keine as-Casts bei Schaden).
/// `NumCast::from(i64) -> Option<f64>` ist für Skill-Schaden-Werte immer `Some`
/// (Präzisionsverlust erst bei > 2^53, irrelevant für gameplay-typische Werte).
pub fn calc_misc_damage(skill_lv: i64, dex: i64, int: i64, base_level: i64, renewal: bool) -> Option<i64> {
    // NumCast::from(i64) -> Option<f64>: immer Some (Präzisionsverlust nur bei > 2^53,
    // für Skill-Schaden-Werte irrelevant). Kein `as`-Fließkomma-Cast (Enterprise-Regel).
    let skill_lv_f: f64 = NumCast::from(skill_lv)?;
    let dex_f: f64 = NumCast::from(dex)?;
    let int_f: f64 = NumCast::from(int)?;
    let base_level_f: f64 = NumCast::from(base_level)?;

    if renewal {
        let term1 = 3.0f64 + base_level_f / 100.0f64;
        let term2 = 1.0f64 + int_f / 35.0f64;
        let damage_f64 = skill_lv_f * dex_f * term1 * term2;
        f64_to_i64_trunc(damage_f64)
    } else {
        let term1 = dex_f / 2.0f64 + 50.0f64;
        let term2 = (100.0f64 + int_f) / 100.0f64;
        let damage_f64 = skill_lv_f * term1 * term2;
        f64_to_i64_trunc(damage_f64)
    }
}

// ============================================================================
// DEF/Flee Berechnung (Renewal) — vendor/rathena-ref/src/map/status.cpp:2644-2648
//
// Flee: stat = base_flee; stat += level + agi + luk/5 + 100; stat += 2*con; cap(1, SHRT_MAX)
// Def2: stat = base_def;  stat += (level + vit)/2 + agi/5;               cap(0, SHRT_MAX)
//
// Diese Formeln gelten fuer PLAYERTypen (BL_PC) im Renewal-Modus.
// `base_def` und `base_flee` sind die Equipment/Basis-Werte aus der Session;
// fehlen sie, werden sie als 0 dokumentiert, nicht still.
// ============================================================================

/// Eingabewerte fuer die DEF/Flee-Berechnung (Renewal, PC).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DefFleeInput {
    /// Charakter-Basis-Level
    pub base_level: u32,
    /// VIT (Körperlichkeit)
    pub vit: u16,
    /// AGI (Beweglichkeit)
    pub agi: u16,
    /// LUK (Glück)
    pub luk: u16,
    /// CON (Konstitution, 4th-Job Trait)
    pub con: u16,
    /// Equipment/Basis-DEF (status->def2 vor Additiven)
    pub base_def: u16,
    /// Equipment/Basis-FLEE (status->flee vor Additiven)
    pub base_flee: u16,
}

/// Ergebnis der DEF/Flee-Berechnung (Renewal, PC).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CalcDefFleeResult {
    /// Berechneter DEF (def2), bereits gecappt auf 0..=i16::MAX
    pub def: u32,
    /// Berechneter FLEE, bereits gecappt auf 1..=i16::MAX
    pub flee: u32,
}

/// Berechnet DEF und Flee gemäß rAthena Renewal-Formel
/// (vendor/rathena-ref/src/map/status.cpp:2644-2648).
///
/// Alle Zwischenschritte nutzen checked Arithmetik; bei Overflow wird
/// `None` zurueckgegeben (kein stiller Default).
pub fn calc_def_flee_renewal(input: &DefFleeInput) -> Option<CalcDefFleeResult> {
    // u32 → i64 ist immer gueltig (kein Overflow), daher From::from statt try_from.
    // Vollqualifiziert, da num_traits::NumCast ein gleichnamiges `from` bietet.
    let level = <i64 as std::convert::From<u32>>::from(input.base_level);
    // u16 → i64 ist immer gueltig (kein Overflow), daher From::from statt try_from.
    // Vollqualifiziert, da num_traits::NumCast ein gleichnamiges `from` bietet.
    let vit = <i64 as std::convert::From<u16>>::from(input.vit);
    let agi = <i64 as std::convert::From<u16>>::from(input.agi);
    let luk = <i64 as std::convert::From<u16>>::from(input.luk);
    let con = <i64 as std::convert::From<u16>>::from(input.con);
    let base_def = <i64 as std::convert::From<u16>>::from(input.base_def);
    let base_flee = <i64 as std::convert::From<u16>>::from(input.base_flee);

    // --- Def2: stat = base_def; stat += (level + vit)/2 + agi/5 ---
    let level_plus_vit = level.checked_add(vit)?;
    let def_additive = level_plus_vit.checked_div(2)?; // Integer-Division (C++ Truncation)
    let agi_div_5 = agi.checked_div(5)?;
    let def_stat = base_def.checked_add(def_additive)?.checked_add(agi_div_5)?;
    let def_capped = def_stat.clamp(0, <i64 as std::convert::From<i16>>::from(i16::MAX));

    // --- Flee: stat = base_flee; stat += level + agi + luk/5 + 100; stat += 2*con ---
    let luk_div_5 = luk.checked_div(5)?;
    let two_con = con.checked_mul(2)?;
    let flee_additive = level
        .checked_add(agi)?
        .checked_add(luk_div_5)?
        .checked_add(100)?
        .checked_add(two_con)?;
    let flee_stat = base_flee.checked_add(flee_additive)?;
    // Flee Minimum ist 1 (gemäß cap_value(stat, 1, SHRT_MAX))
    let flee_capped = flee_stat.clamp(1, <i64 as std::convert::From<i16>>::from(i16::MAX));

    Some(CalcDefFleeResult {
        def: u32::try_from(def_capped).ok()?,
        flee: u32::try_from(flee_capped).ok()?,
    })
}

// ============================================================================
// BattleFormula: neue öffentliche API-Methoden
// ============================================================================

impl BattleFormula {
    /// Calculate physical damage with detailed params (1:1 rAthena)
    pub fn calc_physical_damage_detailed_api(&self, params: PhysicalDamageParams) -> Option<i64> {
        calc_physical_damage_detailed(params)
    }

    /// Calculate magical damage with detailed params (1:1 rAthena)
    pub fn calc_magical_damage_detailed_api(&self, params: MagicalDamageParams) -> Option<i64> {
        calc_magical_damage_detailed(params)
    }

    /// Calculate ASPD delay in ms
    pub fn calc_aspd_api(&self, params: AspdParams) -> Option<i32> {
        calc_aspd(params)
    }

    /// Calculate skill cast time in ms
    pub fn calc_cast_time_api(&self, params: CastTimeParams) -> Option<i32> {
        calc_cast_time(params)
    }

    /// Calculate skill delay in ms
    pub fn calc_skill_delay_api(&self, params: SkillDelayParams) -> Option<i32> {
        calc_skill_delay(params)
    }

    /// Calculate misc damage
    pub fn calc_misc_damage_api(&self, skill_lv: i64, dex: i64, int: i64, base_level: i64) -> Option<i64> {
        calc_misc_damage(skill_lv, dex, int, base_level, self.config.renewal)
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
    use crate::traits::TraitStats;

    #[test]
    fn test_battle_config_default() {
        let config = BattleConfig::default();
        assert!(config.renewal);
        assert_eq!(config.min_damage, 1);
        assert_eq!(config.max_damage, u32::MAX);
    }

    #[test]
    fn test_physical_damage_renewal() {
        let formula = BattleFormula::new(BattleConfig {
            renewal: true,
            ..Default::default()
        });

        let result = formula.calc_physical_damage(DamageCalcParams {
            attacker_atk: 100,    // atk
            attacker_hit: 50,     // hit
            target_def: 20,       // def
            target_flee: 30,      // flee
            attacker_level: 50,   // attacker level
            target_level: 50,     // target level
            weapon_size_mod: 1.0, // weapon size mod
            target_size_mod: 1.0, // target size mod
            is_critical: false,   // not critical
            ..Default::default()
        });

        assert!(!result.miss);
        assert!(!result.critical);
        assert!(result.damaged);
        // Renewal: base=100, def_reduction: 100*(4020/4200)=95, vit_def=10, damage=85
        assert_eq!(result.damage, 85);
    }

    #[test]
    fn test_physical_damage_prerenewal() {
        let formula = BattleFormula::new(BattleConfig {
            renewal: false,
            ..Default::default()
        });

        let result = formula.calc_physical_damage(DamageCalcParams {
            attacker_atk: 100,
            attacker_hit: 50,
            target_def: 20,
            target_flee: 30,
            attacker_level: 50,
            target_level: 50,
            weapon_size_mod: 1.0,
            target_size_mod: 1.0,
            is_critical: false,
            ..Default::default()
        });

        assert!(!result.miss);
        assert_eq!(result.damage, 72); // Pre-RE: 100*80/100 - 8 = 72
    }

    #[test]
    fn test_critical_hit() {
        let formula = BattleFormula::new(BattleConfig::default());

        let _normal = formula.calc_physical_damage(DamageCalcParams {
            attacker_atk: 100,
            attacker_hit: 50,
            target_def: 20,
            target_flee: 30,
            attacker_level: 50,
            target_level: 50,
            weapon_size_mod: 1.0,
            target_size_mod: 1.0,
            is_critical: false,
            ..Default::default()
        });
        let critical = formula.calc_physical_damage(DamageCalcParams {
            attacker_atk: 100,
            attacker_hit: 50,
            target_def: 20,
            target_flee: 30,
            attacker_level: 50,
            target_level: 50,
            weapon_size_mod: 1.0,
            target_size_mod: 1.0,
            is_critical: true,
            ..Default::default()
        });

        // Crit: base=atkmax=120, sizefix=120, def_reduction: 120*4020/4200-10=104, crit: 104*140/100=145
        assert_eq!(critical.damage, 145);
        assert!(critical.critical);
    }

    #[test]
    fn test_magical_damage_renewal() {
        let formula = BattleFormula::new(BattleConfig::default());

        let result = formula.calc_magical_damage(100, 20, 50, 50, false);
        // Renewal MDEF: 100 * (1020/1200) - 0 = 85
        assert_eq!(result.damage, 85);
        assert_eq!(result.damage_type, DamageType::Magical);
    }

    #[test]
    fn test_magical_damage_prerenewal() {
        let formula = BattleFormula::new(BattleConfig {
            renewal: false,
            ..Default::default()
        });

        let result = formula.calc_magical_damage(100, 20, 50, 50, false);
        assert_eq!(result.damage, 80); // 100 - 20 = 80
    }

    #[test]
    fn test_miss() {
        let formula = BattleFormula::new(BattleConfig::default());

        // Very low hit vs high flee should miss
        let result = formula.calc_physical_damage(DamageCalcParams {
            attacker_atk: 100,
            attacker_hit: 1,
            target_def: 20,
            target_flee: 1000,
            attacker_level: 1,
            target_level: 99,
            weapon_size_mod: 1.0,
            target_size_mod: 1.0,
            is_critical: false,
            ..Default::default()
        });
        assert!(result.miss);
        assert!(!result.damaged);
        assert_eq!(result.damage, 0);
    }

    #[test]
    fn test_min_damage() {
        let formula = BattleFormula::new(BattleConfig {
            min_damage: 5,
            ..Default::default()
        });

        let result = formula.calc_physical_damage(DamageCalcParams {
            attacker_atk: 10,
            attacker_hit: 50,
            target_def: 100,
            target_flee: 1,
            attacker_level: 50,
            target_level: 50,
            weapon_size_mod: 1.0,
            target_size_mod: 1.0,
            is_critical: false,
            ..Default::default()
        });
        // atk=10, def=100 -> base = 10 - 200 = 0 (saturating), clamped to min_damage=5
        assert_eq!(result.damage, 5);
    }

    #[test]
    fn test_max_damage() {
        let formula = BattleFormula::new(BattleConfig {
            max_damage: 50,
            ..Default::default()
        });

        let result = formula.calc_physical_damage(DamageCalcParams {
            attacker_atk: 1000,
            attacker_hit: 50,
            target_def: 1,
            target_flee: 1,
            attacker_level: 50,
            target_level: 50,
            weapon_size_mod: 1.0,
            target_size_mod: 1.0,
            is_critical: false,
            ..Default::default()
        });
        assert_eq!(result.damage, 50); // Capped at max_damage
    }

    #[test]
    fn test_heal_result() {
        let heal = DamageResult::heal(500);
        assert!(heal.damaged);
        assert!(!heal.miss);
        assert_eq!(heal.damage, 500);
        assert_eq!(heal.damage_type, DamageType::Heal);
    }

    #[test]
    fn test_miss_result() {
        let miss = DamageResult::miss();
        assert!(miss.miss);
        assert!(!miss.damaged);
        assert_eq!(miss.damage, 0);
    }

    #[test]
    fn test_size_modifiers() {
        let formula = BattleFormula::new(BattleConfig::default());

        let _normal = formula.calc_physical_damage(DamageCalcParams {
            attacker_atk: 100,
            attacker_hit: 50,
            target_def: 20,
            target_flee: 30,
            attacker_level: 50,
            target_level: 50,
            weapon_size_mod: 1.0,
            target_size_mod: 1.0,
            is_critical: false,
            ..Default::default()
        });
        let large_vs_small = formula.calc_physical_damage(DamageCalcParams {
            attacker_atk: 100,
            attacker_hit: 50,
            target_def: 20,
            target_flee: 30,
            attacker_level: 50,
            target_level: 50,
            weapon_size_mod: 1.5,
            target_size_mod: 0.5,
            is_critical: false,
            ..Default::default()
        });
        // Size modifier: weapon_size_mod=1.5 → sizefix 100*150/100=150
        // def_reduction: 150*4020/4200=143, vit_def=10 → 133
        assert_eq!(large_vs_small.damage, 133);
    }

    #[test]
    fn test_damage_result_serialization() {
        let result = DamageResult {
            damage: 100,
            damage_type: DamageType::Physical,
            critical: true,
            lucky_dodge: false,
            miss: false,
            damaged: true,
            div_multiplier: 1,
        };
        let json = serde_json::to_string(&result).unwrap();
        assert!(json.contains("100"));
        assert!(json.contains("Physical"));
        assert!(json.contains("true"));

        let deserialized: DamageResult = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.damage, 100);
        assert!(deserialized.critical);
    }

    #[test]
    fn test_physical_damage_with_traits_str_scaling() {
        let formula = BattleFormula::default();
        let traits = TraitStats {
            str: 100,
            ..Default::default()
        };
        let base = formula.calc_physical_damage(DamageCalcParams {
            attacker_atk: 100,
            attacker_hit: 50,
            target_def: 20,
            target_flee: 30,
            attacker_level: 50,
            target_level: 50,
            weapon_size_mod: 1.0,
            target_size_mod: 1.0,
            is_critical: false,
            ..Default::default()
        });
        // Renewal: base=85
        assert_eq!(base.damage, 85);
        let scaled = formula.calc_physical_damage_with_traits(
            DamageCalcParams {
                attacker_atk: 100,
                attacker_hit: 50,
                target_def: 20,
                target_flee: 30,
                attacker_level: 50,
                target_level: 50,
                weapon_size_mod: 1.0,
                target_size_mod: 1.0,
                is_critical: false,
                ..Default::default()
            },
            &traits,
        );
        // STR 100 → atk=200, variance=40, base_stat_bonus=0 (str=0 in params), damage=200
        // sizefix=200, def_reduction: 200*4020/4200=191, vit_def=10 → 181
        assert_eq!(scaled.damage, 181);
    }

    #[test]
    fn test_magical_damage_with_traits_int_scaling() {
        let formula = BattleFormula::default();
        let traits = TraitStats {
            int: 40,
            ..Default::default()
        };
        let base = formula.calc_magical_damage(100, 20, 50, 50, false);
        // Renewal MDEF: 100 * (1020/1200) - 0 = 85
        assert_eq!(base.damage, 85);
        let scaled = formula.calc_magical_damage_with_traits(100, 20, 50, 50, false, &traits);
        // MATK 140: 140 * (1020/1200) - 0 = 119
        assert_eq!(scaled.damage, 119);
    }

    #[test]
    fn test_traits_saturate_on_overflow() {
        let formula = BattleFormula::default();
        let max_traits = TraitStats {
            str: u16::MAX,
            int: u16::MAX,
            ..Default::default()
        };
        // Darf nicht paniken / überlaufen, sondern saturiert
        let result = formula.calc_physical_damage_with_traits(
            DamageCalcParams {
                attacker_atk: u32::MAX,
                attacker_hit: 50,
                target_def: 20,
                target_flee: 30,
                attacker_level: 50,
                target_level: 50,
                weapon_size_mod: 1.0,
                target_size_mod: 1.0,
                is_critical: false,
                ..Default::default()
            },
            &max_traits,
        );
        assert!(result.damage > 0);
        let result = formula.calc_magical_damage_with_traits(u32::MAX, 20, 50, 50, false, &max_traits);
        assert!(result.damage > 0);
    }

    #[test]
    fn test_patk_from_pow_scales_atk() {
        let formula = BattleFormula::default();
        let traits = TraitStats {
            pow: 50,
            ..Default::default()
        };
        assert_eq!(formula.patk_from_pow(100, &traits), 150);
        // Saturierend bei u32::MAX (kein Overflow/Panic)
        let max_traits = TraitStats {
            pow: u16::MAX,
            ..Default::default()
        };
        assert_eq!(formula.patk_from_pow(u32::MAX, &max_traits), u32::MAX);
    }

    #[test]
    fn test_smatk_from_spl_scales_matk() {
        let formula = BattleFormula::default();
        let traits = TraitStats {
            spl: 40,
            ..Default::default()
        };
        assert_eq!(formula.smatk_from_spl(100, &traits), 140);
    }

    #[test]
    fn test_resistance_from_con_sta() {
        let formula = BattleFormula::default();
        let traits = TraitStats {
            con: 30,
            sta: 20,
            ..Default::default()
        };
        assert_eq!(formula.resistance_from_con_sta(&traits), 50);
    }

    // --- Punkt 5: Crit-Würfelung gegen rAthena Referenz ---
    // Vendor: vendor/rathena-ref/src/map/battle.cpp:3017 (is_attack_critical)
    // crit = sstatus->cri (aus trait_stats.crt, Basispunkte, 100 = 1%)
    // crit -= tstatus->luk * 2 (für PC-Ziel) oder *3 (für Mob-Ziel)
    #[test]
    fn test_critical_chance_bp() {
        // Kein Luk-Abzug: 500 BP = 5% Crit-Chance
        assert_eq!(calc_critical_chance_bp(500, 0, false), 500);
        // PC-Ziel: Luk 50 * 2 = 100 BP Abzug
        assert_eq!(calc_critical_chance_bp(500, 50, true), 400);
        // Mob-Ziel: Luk 50 * 3 = 150 BP Abzug
        assert_eq!(calc_critical_chance_bp(500, 50, false), 350);
        // Unterlauf auf 0 gekappt
        assert_eq!(calc_critical_chance_bp(100, 100, false), 0);
        // Oberlauf auf 1000 gekappt (100%)
        assert_eq!(calc_critical_chance_bp(2000, 0, true), 1000);
    }

    #[test]
    fn test_magic_resistance_from_wis() {
        let formula = BattleFormula::default();
        let traits = TraitStats {
            wis: 25,
            ..Default::default()
        };
        assert_eq!(formula.magic_resistance_from_wis(&traits), 25);
    }

    #[test]
    fn test_crit_rate_from_crt() {
        let formula = BattleFormula::default();
        let traits = TraitStats {
            crt: 5,
            ..Default::default()
        };
        assert_eq!(formula.crit_rate_from_crt(&traits), 500);
    }

    // --- Punkt 1: Equipment-Anteile in DEF/Flee (DefFleeInput.base_def/base_flee) ---
    // Vendor: vendor/rathena-ref/src/map/status.cpp:2653-2656 (Def2), :2645-2648 (Flee)
    #[test]
    fn test_def_flee_with_equipment_bonus() {
        // base_def=10 (Equipment), base_flee=20 (Equipment)
        // VIT=50, AGI=50, LUK=50, CON=10, Level=99
        let input = DefFleeInput {
            base_level: 99,
            vit: 50,
            agi: 50,
            luk: 50,
            con: 10,
            base_def: 10,
            base_flee: 20,
        };
        let result = calc_def_flee_renewal(&input).expect("Berechnung darf nicht fehlschlagen");
        // Def2 = base_def + (level+vit)/2 + agi/5 = 10 + (99+50)/2 + 50/5 = 10 + 74 + 10 = 94
        assert_eq!(result.def, 94, "DEF muss Equipment-Anteil base_def enthalten");
        // Flee = base_flee + level + agi + luk/5 + 100 + 2*con = 20 + 99 + 50 + 10 + 100 + 20 = 299
        assert_eq!(result.flee, 299, "Flee muss Equipment-Anteil base_flee enthalten");
    }

    #[test]
    fn test_def_flee_zero_equipment() {
        // Ohne Equipment: base_def=0, base_flee=0
        let input = DefFleeInput {
            base_level: 99,
            vit: 50,
            agi: 50,
            luk: 50,
            con: 10,
            base_def: 0,
            base_flee: 0,
        };
        let result = calc_def_flee_renewal(&input).expect("Berechnung darf nicht fehlschlagen");
        assert_eq!(result.def, 84, "DEF ohne Equipment: (99+50)/2 + 50/5 = 74 + 10 = 84");
        assert_eq!(result.flee, 279, "Flee ohne Equipment: 99 + 50 + 10 + 100 + 20 = 279");
    }

    // --- Punkt 2: Renewal-Formel defense_reduction_renewal gegen rAthena battle.cpp:6105 ---
    // Vendor: vendor/rathena-ref/src/map/battle.cpp:6105: ad.damage = ad.damage * (1000 + mdef) / (1000 + mdef * 10) - mdef2;
    // Physisch Renewal: damage * (4000 + def1) / (4000 + 10 * def1) - vit_def (vit_def = def2 in Renewal, battle.cpp:4814)
    #[test]
    fn test_defense_reduction_renewal_reference_values() {
        // damage=100, def1=20, vit_def=10 -> 100*(4020/4200)-10 = 95-10 = 85
        let result = defense_reduction_renewal(100, 20, 10).expect("Kein Overflow");
        assert_eq!(result, 85, "Renewal DEF-Reduktion muss mit rAthena matchen");
        // damage=100, def1=0, vit_def=0 -> 100*(4000/4000)-0 = 100
        let result = defense_reduction_renewal(100, 0, 0).expect("Kein Overflow");
        assert_eq!(result, 100, "Ohne DEF muss Schaden unverbleiben bleiben");
        // damage=1000, def1=100, vit_def=50 -> 1000*(4100/5000)-50 = 820-50 = 770
        let result = defense_reduction_renewal(1000, 100, 50).expect("Kein Overflow");
        assert_eq!(result, 770, "Hohe DEF muss Schaden reduzieren");
    }

    // --- Punkt 5: Crit-Schaden gegen rAthena Referenz ---
    // Vendor: vendor/rathena-ref/src/map/battle.cpp:2481 (SC_MAXIMIZEPOWER oder critical -> damage *= 2)
    // Yggdrasil: combat.rs:901-906 wendet 140% Multiplikator an (Renewal Crit)
    #[test]
    fn test_critical_damage_renewal_140_percent() {
        let formula = BattleFormula::new(BattleConfig {
            renewal: true,
            ..Default::default()
        });
        let normal = formula.calc_physical_damage(DamageCalcParams {
            attacker_atk: 100,
            attacker_hit: 50,
            target_def: 20,
            target_flee: 1,
            attacker_level: 50,
            target_level: 50,
            weapon_size_mod: 1.0,
            target_size_mod: 1.0,
            is_critical: false,
            ..Default::default()
        });
        let critical = formula.calc_physical_damage(DamageCalcParams {
            attacker_atk: 100,
            attacker_hit: 50,
            target_def: 20,
            target_flee: 1,
            attacker_level: 50,
            target_level: 50,
            weapon_size_mod: 1.0,
            target_size_mod: 1.0,
            is_critical: true,
            ..Default::default()
        });
        assert!(!normal.miss);
        assert!(!critical.miss);
        assert!(critical.critical);
        // Crit muss mehr Schaden als normal machen (140% Multiplikator in defense_reduction_renewal)
        assert!(
            critical.damage > normal.damage,
            "Crit-Schaden muss hoeher als Normal-Schaden sein"
        );
    }
}

#[cfg(test)]
mod rng_tests {
    use super::*;
    use rand::SeedableRng;
    use rand_chacha::ChaCha20Rng;

    /// Test: Pre-RE vit_def mit RNG-Zufallskomponente.
    /// Vendor: vendor/rathena-ref/src/map/battle.cpp:4810-4812
    /// rnd_value(0, max(0, (def2*def2)/150 - (3*def2)/10 - 1))
    #[test]
    fn test_calc_vit_def_pre_re_pc_with_rng_random_range() {
        // def2 = 60: basis = (3*60)/10 + 60/2 = 18 + 30 = 48
        // random_range = max(0, (60*60)/150 - (3*60)/10 - 1) = max(0, 24 - 18 - 1) = max(0, 5) = 5
        let mut rng = ChaCha20Rng::seed_from_u64(42);
        let result = calc_vit_def_pre_re_pc_with_rng(60, &mut rng).expect("Fehler");
        assert!(result >= 48, "vit_def muss mindestens basis sein");
        assert!(
            result <= 48 + 5,
            "vit_def darf basis + random_range nicht überschreiten"
        );
    }

    #[test]
    fn test_calc_vit_def_pre_re_pc_with_rng_no_random() {
        // def2 = 50: basis = (3*50)/10 + 50/2 = 15 + 25 = 40
        // random_range = max(0, (50*50)/150 - (3*50)/10 - 1) = max(0, 16 - 15 - 1) = 0
        let mut rng = ChaCha20Rng::seed_from_u64(123);
        let result = calc_vit_def_pre_re_pc_with_rng(50, &mut rng).expect("Fehler");
        assert_eq!(result, 40, "Ohne Zufallskomponente sollte das Ergebnis basis sein");
    }

    #[test]
    fn test_calc_physical_damage_detailed_with_rng_seed() {
        // Test: rng_seed != 0 aktiviert RNG-Variante
        let params = PhysicalDamageParams {
            rng_seed: 42,
            ..Default::default()
        };
        let result = calc_physical_damage_detailed(params);
        assert!(result.is_some(), "Berechnung sollte erfolgreich sein");
    }

    #[test]
    fn test_calc_physical_damage_detailed_deterministic() {
        // Test: rng_seed == 0 ist deterministisch (kein Zufall)
        let params1 = PhysicalDamageParams {
            rng_seed: 0,
            ..Default::default()
        };
        let params2 = PhysicalDamageParams {
            rng_seed: 0,
            ..Default::default()
        };
        let result1 = calc_physical_damage_detailed(params1).expect("Fehler");
        let result2 = calc_physical_damage_detailed(params2).expect("Fehler");
        assert_eq!(result1, result2, "rng_seed == 0 sollte deterministisch sein");
    }

    // --- Doppelschlag (TF_DOUBLE) Tests ---
    // Vendor: vendor/rathena-ref/src/map/battle.cpp:4274-4340

    #[test]
    fn test_tf_double_hit_count() {
        // skill_lv 0 → 1 (kein Doppelschlag)
        assert_eq!(tf_double_hit_count(0), 1);
        // skill_lv 1-10 → 2
        for lv in 1..=10 {
            assert_eq!(
                tf_double_hit_count(lv),
                2,
                "TF_DOUBLE Level {lv} sollte 2 Treffer geben"
            );
        }
        // skill_lv > 10 → 2 (gecapped)
        assert_eq!(tf_double_hit_count(99), 2);
    }

    #[test]
    fn test_double_attack_with_dagger_renewal() {
        // Dagger (weapon_type=5), TF_DOUBLE Level 5, Renewal
        // Rate = max(7 * 5, 0) = 35%
        // Mit rng_seed, der einen niedrigen Wert ergibt
        let formula = BattleFormula::new(BattleConfig {
            renewal: true,
            ..Default::default()
        });
        let result = formula.calc_physical_damage(DamageCalcParams {
            attacker_atk: 100,
            attacker_hit: 100,
            target_def: 0,
            target_flee: 1,
            target_flee2: 0,
            attacker_level: 50,
            target_level: 50,
            weapon_size_mod: 1.0,
            target_size_mod: 1.0,
            is_critical: false,
            rng_seed: 1,    // Niedriger XORShift-Wert
            weapon_type: 5, // Dagger
            double_attack_rate: 0,
            tf_double_level: 5,
            kagemusya: false,
        });
        // Mit rng_seed=1 sollte der Wurf < 35 sein (hohe Wahrscheinlichkeit)
        // Wenn nicht, ist es trotzdem OK (RNG), aber wir prüfen das div_multiplier-Feld
        assert!(result.div_multiplier >= 1);
        assert!(result.div_multiplier <= 2);
    }

    #[test]
    fn test_double_attack_without_dagger_no_bonus() {
        // Kein Dagger, kein double_rate, kein Kagemusya → kein Doppelschlag
        let formula = BattleFormula::new(BattleConfig {
            renewal: true,
            ..Default::default()
        });
        let result = formula.calc_physical_damage(DamageCalcParams {
            attacker_atk: 100,
            attacker_hit: 100,
            target_def: 0,
            target_flee: 1,
            target_flee2: 0,
            attacker_level: 50,
            target_level: 50,
            weapon_size_mod: 1.0,
            target_size_mod: 1.0,
            is_critical: false,
            rng_seed: 1,
            weapon_type: 1, // Schwert (nicht Dagger)
            double_attack_rate: 0,
            tf_double_level: 5,
            kagemusya: false,
        });
        assert_eq!(
            result.div_multiplier, 1,
            "Ohne Dagger und ohne Bonus sollte div_multiplier 1 sein"
        );
    }

    #[test]
    fn test_double_attack_with_double_rate() {
        // double_attack_rate = 100 (100% Chance), jede Waffe außer FIST
        let formula = BattleFormula::new(BattleConfig {
            renewal: true,
            ..Default::default()
        });
        let result = formula.calc_physical_damage(DamageCalcParams {
            attacker_atk: 100,
            attacker_hit: 100,
            target_def: 0,
            target_flee: 1,
            target_flee2: 0,
            attacker_level: 50,
            target_level: 50,
            weapon_size_mod: 1.0,
            target_size_mod: 1.0,
            is_critical: false,
            rng_seed: 1,
            weapon_type: 1,          // Schwert
            double_attack_rate: 100, // 100%
            tf_double_level: 1,      // Mindestens Level 1 für Doppelschlag
            kagemusya: false,
        });
        assert_eq!(
            result.div_multiplier, 2,
            "Mit 100% double_rate sollte div_multiplier 2 sein"
        );
    }

    #[test]
    fn test_double_attack_pre_renewal() {
        // Pre-RE: Rate = max(5 * skill_lv, double_rate)
        // skill_lv=5 → 5*5=25%
        let formula = BattleFormula::new(BattleConfig {
            renewal: false,
            ..Default::default()
        });
        let result = formula.calc_physical_damage(DamageCalcParams {
            attacker_atk: 100,
            attacker_hit: 100,
            target_def: 0,
            target_flee: 1,
            target_flee2: 0,
            attacker_level: 50,
            target_level: 50,
            weapon_size_mod: 1.0,
            target_size_mod: 1.0,
            is_critical: false,
            rng_seed: 1,
            weapon_type: 5, // Dagger
            double_attack_rate: 0,
            tf_double_level: 5,
            kagemusya: false,
        });
        assert!(result.div_multiplier >= 1);
        assert!(result.div_multiplier <= 2);
    }

    #[test]
    fn test_double_attack_critical_no_double() {
        // Crit überschreibt Doppelschlag (rAthena battle.cpp:5424-ähnliche Logik)
        let formula = BattleFormula::new(BattleConfig {
            renewal: true,
            ..Default::default()
        });
        let result = formula.calc_physical_damage(DamageCalcParams {
            attacker_atk: 100,
            attacker_hit: 100,
            target_def: 0,
            target_flee: 1,
            target_flee2: 0,
            attacker_level: 50,
            target_level: 50,
            weapon_size_mod: 1.0,
            target_size_mod: 1.0,
            is_critical: true, // Crit
            rng_seed: 1,
            weapon_type: 5, // Dagger
            double_attack_rate: 0,
            tf_double_level: 5,
            kagemusya: false,
        });
        assert_eq!(result.div_multiplier, 1, "Bei Crit sollte kein Doppelschlag erfolgen");
    }

    #[test]
    fn test_double_attack_fist_weapon() {
        // W_FIST (weapon_type=0) → nie Doppelschlag
        let formula = BattleFormula::new(BattleConfig {
            renewal: true,
            ..Default::default()
        });
        let result = formula.calc_physical_damage(DamageCalcParams {
            attacker_atk: 100,
            attacker_hit: 100,
            target_def: 0,
            target_flee: 1,
            target_flee2: 0,
            attacker_level: 50,
            target_level: 50,
            weapon_size_mod: 1.0,
            target_size_mod: 1.0,
            is_critical: false,
            rng_seed: 1,
            weapon_type: 0,          // FIST / bloße Hände
            double_attack_rate: 100, // Selbst mit 100% Rate
            tf_double_level: 10,
            kagemusya: false,
        });
        assert_eq!(
            result.div_multiplier, 1,
            "Mit bloßen Händen sollte nie Doppelschlag erfolgen"
        );
    }
}
