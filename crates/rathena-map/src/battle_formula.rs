//! Battle formulas module — Pre-Renewal & Renewal damage calculation.
//! Provides damage computation for physical and magical attacks with
//! rAthena-compatible formulas for both Pre-Renewal and Renewal clients.

use crate::player_entity::TraitStats;
use serde::{Deserialize, Serialize};
use tracing::debug;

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
    /// Whether it's a miss
    pub miss: bool,
    /// Whether the target was damaged
    pub damaged: bool,
}

impl DamageResult {
    /// Create a miss result
    pub fn miss() -> Self {
        Self {
            damage: 0,
            damage_type: DamageType::Physical,
            critical: false,
            miss: true,
            damaged: false,
        }
    }

    /// Create a heal result
    pub fn heal(amount: u32) -> Self {
        Self {
            damage: amount,
            damage_type: DamageType::Heal,
            critical: false,
            miss: false,
            damaged: true,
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

    /// Calculate physical damage
    pub fn calc_physical_damage(&self, params: DamageCalcParams) -> DamageResult {
        let DamageCalcParams {
            attacker_atk,
            attacker_hit,
            target_def,
            target_flee,
            attacker_level,
            target_level,
            weapon_size_mod,
            target_size_mod,
            is_critical,
        } = params;
        debug!(
            "Calculating physical damage: atk={}, def={}, renewal={}",
            attacker_atk, target_def, self.config.renewal
        );

        // Check miss first
        if self.is_miss(attacker_hit, target_flee, attacker_level, target_level) {
            return DamageResult::miss();
        }

        let mut damage = if self.config.renewal {
            self.calc_physical_damage_renewal(attacker_atk, target_def, weapon_size_mod, target_size_mod)
        } else {
            self.calc_physical_damage_prerenewal(attacker_atk, target_def, weapon_size_mod, target_size_mod)
        };

        // Apply critical hit
        if is_critical {
            damage = damage.saturating_mul(2);
            debug!("Critical hit! damage doubled to {}", damage);
        }

        // Apply min/max damage
        damage = damage.clamp(self.config.min_damage, self.config.max_damage);

        DamageResult {
            damage,
            damage_type: DamageType::Physical,
            critical: is_critical,
            miss: false,
            damaged: damage > 0,
        }
    }

    /// Calculate magical damage
    pub fn calc_magical_damage(
        &self,
        attacker_matk: u32,
        target_mdef: u32,
        _attacker_level: u32,
        _target_level: u32,
        is_critical: bool,
    ) -> DamageResult {
        debug!(
            "Calculating magical damage: matk={}, mdef={}, renewal={}",
            attacker_matk, target_mdef, self.config.renewal
        );

        let mut damage = if self.config.renewal {
            self.calc_magical_damage_renewal(attacker_matk, target_mdef)
        } else {
            self.calc_magical_damage_prerenewal(attacker_matk, target_mdef)
        };

        // Apply critical hit
        if is_critical {
            damage = damage.saturating_mul(2);
        }

        // Apply min/max damage
        damage = damage.clamp(self.config.min_damage, self.config.max_damage);

        DamageResult {
            damage,
            damage_type: DamageType::Magical,
            critical: is_critical,
            miss: false,
            damaged: damage > 0,
        }
    }

    /// Pre-Renewal physical damage formula
    fn calc_physical_damage_prerenewal(&self, atk: u32, def: u32, _weapon_size_mod: f32, _target_size_mod: f32) -> u32 {
        // Pre-Renewal: Damage = ATK - DEF * (some factor)
        // Simplified: ATK - DEF, minimum 1
        atk.saturating_sub(def)
    }

    /// Renewal physical damage formula
    fn calc_physical_damage_renewal(&self, atk: u32, def: u32, weapon_size_mod: f32, target_size_mod: f32) -> u32 {
        // Renewal: Damage = (ATK - DEF * 2) * size modifiers
        let base = atk.saturating_sub(def.saturating_mul(2));
        let base_f64: f64 = base as f64;
        let ws_mod_f64: f64 = weapon_size_mod as f64;
        let ts_mod_f64: f64 = target_size_mod as f64;
        let damage = (base_f64 * ws_mod_f64 * ts_mod_f64).round();
        let damage_u32: u32 = num_traits::NumCast::from(damage).unwrap_or(0);
        damage_u32
    }

    /// Pre-Renewal magical damage formula
    fn calc_magical_damage_prerenewal(&self, matk: u32, mdef: u32) -> u32 {
        // Pre-Renewal: Damage = MATK - MDEF
        matk.saturating_sub(mdef)
    }

    /// Renewal magical damage formula
    fn calc_magical_damage_renewal(&self, matk: u32, mdef: u32) -> u32 {
        // Renewal: Damage = (MATK - MDEF * 2) * 0.75
        let base = matk.saturating_sub(mdef.saturating_mul(2));
        let base_f64: f64 = base as f64;
        let damage = (base_f64 * 0.75).round();
        let damage_u32: u32 = num_traits::NumCast::from(damage).unwrap_or(0);
        damage_u32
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
        let hit_f64: f64 = hit as f64;
        let flee_f64: f64 = flee as f64;
        let hit_rate = hit_f64 / (flee_f64 + 1.0) * 100.0;
        let level_adjustment = if attacker_level >= target_level {
            let diff: u32 = attacker_level.abs_diff(target_level);
            let diff_f64: f64 = diff as f64;
            diff_f64 * 2.0
        } else {
            let diff: u32 = target_level.abs_diff(attacker_level);
            let diff_f64: f64 = diff as f64;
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
    use crate::player_entity::TraitStats;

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
        });

        assert!(!result.miss);
        assert!(!result.critical);
        assert!(result.damaged);
        // (100 - 20*2) * 1.0 * 1.0 = 60
        assert_eq!(result.damage, 60);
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
        });

        assert!(!result.miss);
        assert_eq!(result.damage, 80); // 100 - 20 = 80
    }

    #[test]
    fn test_critical_hit() {
        let formula = BattleFormula::new(BattleConfig::default());

        let normal = formula.calc_physical_damage(DamageCalcParams {
            attacker_atk: 100,
            attacker_hit: 50,
            target_def: 20,
            target_flee: 30,
            attacker_level: 50,
            target_level: 50,
            weapon_size_mod: 1.0,
            target_size_mod: 1.0,
            is_critical: false,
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
        });

        assert_eq!(critical.damage, normal.damage * 2);
        assert!(critical.critical);
    }

    #[test]
    fn test_magical_damage_renewal() {
        let formula = BattleFormula::new(BattleConfig::default());

        let result = formula.calc_magical_damage(100, 20, 50, 50, false);
        // (100 - 20*2) * 0.75 = 60 * 0.75 = 45
        assert_eq!(result.damage, 45);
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

        let normal = formula.calc_physical_damage(DamageCalcParams {
            attacker_atk: 100,
            attacker_hit: 50,
            target_def: 20,
            target_flee: 30,
            attacker_level: 50,
            target_level: 50,
            weapon_size_mod: 1.0,
            target_size_mod: 1.0,
            is_critical: false,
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
        });
        // Size modifiers: 1.5 * 0.5 = 0.75
        let expected = num_traits::NumCast::from(normal.damage as f32 * 0.75).unwrap_or(0);
        assert_eq!(large_vs_small.damage, expected);
    }

    #[test]
    fn test_damage_result_serialization() {
        let result = DamageResult {
            damage: 100,
            damage_type: DamageType::Physical,
            critical: true,
            miss: false,
            damaged: true,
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
        });
        assert_eq!(base.damage, 60); // 100 - 20 * 2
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
            },
            &traits,
        );
        // STR 100 addiert direkt zur ATK: (200 - 40) = 160
        assert_eq!(scaled.damage, 160);
    }

    #[test]
    fn test_magical_damage_with_traits_int_scaling() {
        let formula = BattleFormula::default();
        let traits = TraitStats {
            int: 40,
            ..Default::default()
        };
        let base = formula.calc_magical_damage(100, 20, 50, 50, false);
        assert_eq!(base.damage, 45); // (100 - 40) * 0.75
        let scaled = formula.calc_magical_damage_with_traits(100, 20, 50, 50, false, &traits);
        // MATK 140: (140 - 40) * 0.75 = 75
        assert_eq!(scaled.damage, 75);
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
}
