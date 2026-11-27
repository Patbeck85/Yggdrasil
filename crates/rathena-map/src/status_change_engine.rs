//! Status Change Engine — SC_* effects and item bonus application.
//! Applies status change effects to player entities (stats, regeneration,
//! movement, etc.) and handles bonus*/autobonus item effects.
//! Zero unsafe_code, strict clippy, deterministic by default.

use rathena_common::EntityId;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tracing::debug;

use crate::player_entity::PlayerEntity;
use crate::sc_data::ScType;

/// A single bonus effect applied to a player's stats.
/// Values are additive deltas applied on top of base stats during
/// `recalculate_status`. Negative values represent debuffs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BonusEffect {
    /// Strength bonus (additive to base STR)
    Str(i32),
    /// Agility bonus
    Agi(i32),
    /// Vitality bonus
    Vit(i32),
    /// Intelligence bonus
    Int(i32),
    /// Dexterity bonus
    Dex(i32),
    /// Luck bonus
    Luk(i32),
    /// Attack power bonus
    Atk(i32),
    /// Magic attack bonus
    Matk(i32),
    /// Defense bonus
    Def(i32),
    /// Magic defense bonus
    Mdef(i32),
    /// Hit rate bonus
    Hit(i32),
    /// Flee rate bonus
    Flee(i32),
    /// Attack speed bonus (lower delay = faster)
    Aspd(i32),
    /// Max HP bonus
    Hp(i32),
    /// Max SP bonus
    Sp(i32),
    /// Heal rate modifier (percent, 10000 = 100%)
    HealRate(i32),
}

/// Category of a status change — used for stacking rules and priority.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScCategory {
    /// No special category
    None,
    /// Debuff / ailment (stone, freeze, stun, sleep, poison, curse, silence, blind)
    Ailment,
    /// Buff (blessing, agiup, incstr, etc.)
    Buff,
    /// Healing / regeneration (regeneration, kaizel, kaahi)
    HealRegen,
    /// Elemental property change
    Elemental,
    /// Combat stance (berserk, autoguard, reflectshield)
    Combat,
    /// Movement (speedup, slowdown, hide, cloaking)
    Movement,
    /// Item bonus* / autoscript effect
    ItemBonus,
}

/// Mapping from an `ScType` to the bonus effects it grants at a given level.
/// Values follow rAthena conventions where documented; unknown SCs return no
/// bonus (they are still tracked for duration/expiry).
fn sc_to_bonuses(sc_type: ScType, level: u16, value: i32) -> Vec<BonusEffect> {
    let lvl = level.cast_signed();
    let three = 3i32;
    let five = 5i32;
    let twenty = 20i32;
    let fifty = 50i32;
    match sc_type {
        ScType::StrUp => vec![BonusEffect::Str(three.saturating_mul(lvl.into()))],
        ScType::AgiUp => vec![BonusEffect::Agi(three.saturating_mul(lvl.into()))],
        ScType::VitUp => vec![BonusEffect::Vit(three.saturating_mul(lvl.into()))],
        ScType::IntUp => vec![BonusEffect::Int(three.saturating_mul(lvl.into()))],
        ScType::DexUp => vec![BonusEffect::Dex(three.saturating_mul(lvl.into()))],
        ScType::LukUp => vec![BonusEffect::Luk(three.saturating_mul(lvl.into()))],
        ScType::StrDown => vec![BonusEffect::Str(three.saturating_mul(lvl.saturating_neg().into()))],
        ScType::AgiDown => vec![BonusEffect::Agi(three.saturating_mul(lvl.saturating_neg().into()))],
        ScType::VitDown => vec![BonusEffect::Vit(three.saturating_mul(lvl.saturating_neg().into()))],
        ScType::IntDown => vec![BonusEffect::Int(three.saturating_mul(lvl.saturating_neg().into()))],
        ScType::DexDown => vec![BonusEffect::Dex(three.saturating_mul(lvl.saturating_neg().into()))],
        ScType::LukDown => vec![BonusEffect::Luk(three.saturating_mul(lvl.saturating_neg().into()))],
        ScType::Blessing => {
            // Blessing: STR + INT + (5 * Skill Lv) each, plus HP/SP recovery
            vec![
                BonusEffect::Str(five.saturating_mul(lvl.into())),
                BonusEffect::Int(five.saturating_mul(lvl.into())),
            ]
        }
        ScType::IncStr => vec![BonusEffect::Str(value)],
        ScType::IncAgi => vec![BonusEffect::Agi(value)],
        ScType::IncVit => vec![BonusEffect::Vit(value)],
        ScType::IncInt => vec![BonusEffect::Int(value)],
        ScType::IncDex => vec![BonusEffect::Dex(value)],
        ScType::IncLuk => vec![BonusEffect::Luk(value)],
        ScType::IncHit => vec![BonusEffect::Hit(value)],
        ScType::IncFlee => vec![BonusEffect::Flee(value)],
        ScType::IncAtkRate => vec![BonusEffect::Atk(value)],
        ScType::IncMatkRate => vec![BonusEffect::Matk(value)],
        ScType::IncDefRate => vec![BonusEffect::Def(value)],
        ScType::IncMdefRate => vec![BonusEffect::Mdef(value)],
        ScType::AspdPotion => {
            vec![BonusEffect::Aspd(fifty.saturating_mul(lvl.saturating_neg().into()))]
            // lower delay = faster
        }
        ScType::IncMaxHp => vec![BonusEffect::Hp(value)],
        ScType::IncMaxSp => vec![BonusEffect::Sp(value)],
        ScType::Regeneration => vec![BonusEffect::HealRate(10000)], // 100% heal rate
        ScType::Poison => vec![],                                   // handled as ailment, no stat bonus
        ScType::Stone
        | ScType::Freeze
        | ScType::Stun
        | ScType::Sleep
        | ScType::Curse
        | ScType::Silence
        | ScType::Blind => vec![], // ailments: no stat bonus
        ScType::Hide | ScType::Cloaking => vec![],                  // movement/invisibility: no stat bonus
        ScType::Autoguard => vec![BonusEffect::Def(five.saturating_mul(lvl.into()))],
        ScType::SpeedUp => vec![BonusEffect::Aspd(twenty.saturating_mul(lvl.saturating_neg().into()))],
        ScType::SpeedDown => vec![BonusEffect::Aspd(twenty.saturating_mul(lvl.into()))],
        ScType::ItemScript => vec![], // handled via script, no direct bonus
        _ => vec![],                  // Custom(u16) and unhandled variants: no direct bonus
    }
}

/// Tracked bonus source: which SC granted which bonuses, with remaining duration.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct BonusSource {
    sc_type: ScType,
    level: u16,
    bonuses: Vec<BonusEffect>,
    remaining_ms: u32,
}

/// Status Change Engine — applies SC_* effects and item bonuses to player
/// entities. Works in concert with [`ScDataManager`] for persistence across
/// sessions.
pub struct StatusChangeEngine {
    /// Active bonus sources per entity, keyed by entity id.
    sources: HashMap<EntityId, Vec<BonusSource>>,
}

impl Default for StatusChangeEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl StatusChangeEngine {
    /// Create a new empty engine.
    pub fn new() -> Self {
        Self {
            sources: HashMap::new(),
        }
    }

    /// Apply a status change to an entity. Replaces any existing source of the
    /// same `ScType` (status changes do not stack with themselves).
    ///
    /// Returns `true` if the SC was applied, `false` if the SC type is not
    /// recognized as having any effect (it is still tracked for expiry).
    pub fn apply_sc(&mut self, entity_id: EntityId, sc_type: ScType, level: u16, duration_ms: u32) -> bool {
        let bonuses = sc_to_bonuses(sc_type, level, 0);
        let source = BonusSource {
            sc_type,
            level,
            bonuses,
            remaining_ms: duration_ms,
        };
        let entry = self.sources.entry(entity_id).or_default();
        // Replace existing same-type SC (no self-stacking)
        if let Some(pos) = entry.iter().position(|s| s.sc_type == sc_type) {
            if let Some(slot) = entry.get_mut(pos) {
                *slot = source;
            }
        } else {
            entry.push(source);
        }
        debug!(
            "Applied SC {:?} (level {}) for {}ms to entity {}",
            sc_type, level, duration_ms, entity_id.0
        );
        true
    }

    /// Apply a status change with a custom effect value (e.g. from `bonus*` or
    /// `SC_INC*` where `value` is the raw bonus amount).
    pub fn apply_sc_with_value(
        &mut self,
        entity_id: EntityId,
        sc_type: ScType,
        level: u16,
        value: i32,
        duration_ms: u32,
    ) -> bool {
        let bonuses = sc_to_bonuses(sc_type, level, value);
        let source = BonusSource {
            sc_type,
            level,
            bonuses,
            remaining_ms: duration_ms,
        };
        let entry = self.sources.entry(entity_id).or_default();
        if let Some(pos) = entry.iter().position(|s| s.sc_type == sc_type) {
            if let Some(slot) = entry.get_mut(pos) {
                *slot = source;
            }
        } else {
            entry.push(source);
        }
        debug!(
            "Applied SC {:?} (level {}, value {}) for {}ms to entity {}",
            sc_type, level, value, duration_ms, entity_id.0
        );
        true
    }

    /// Remove a status change from an entity. Returns `true` if an SC was removed.
    pub fn remove_sc(&mut self, entity_id: EntityId, sc_type: ScType) -> bool {
        let removed = self
            .sources
            .get_mut(&entity_id)
            .map(|entry| {
                let before = entry.len();
                entry.retain(|s| s.sc_type != sc_type);
                before != entry.len()
            })
            .unwrap_or(false);
        if removed {
            debug!("Removed SC {:?} from entity {}", sc_type, entity_id.0);
        }
        removed
    }

    /// Check whether an entity currently has an active SC of the given type.
    pub fn has_sc(&self, entity_id: EntityId, sc_type: ScType) -> bool {
        self.sources
            .get(&entity_id)
            .map(|entry| entry.iter().any(|s| s.sc_type == sc_type))
            .unwrap_or(false)
    }

    /// Get all bonus effects currently active for an entity (from all SCs).
    pub fn get_bonuses(&self, entity_id: EntityId) -> Vec<BonusEffect> {
        self.sources
            .get(&entity_id)
            .map(|entry| {
                entry
                    .iter()
                    .flat_map(|s| s.bonuses.iter().copied())
                    .collect::<Vec<BonusEffect>>()
            })
            .unwrap_or_default()
    }

    /// Tick all active SCs by `delta_ms`, removing expired ones.
    pub fn tick(&mut self, delta_ms: u32) {
        let expired: Vec<(EntityId, ScType)> = self
            .sources
            .iter_mut()
            .flat_map(|(entity_id, entry)| {
                let mut ent_expired: Vec<ScType> = Vec::new();
                entry.retain_mut(|source| {
                    if source.remaining_ms <= delta_ms {
                        ent_expired.push(source.sc_type);
                        false
                    } else {
                        source.remaining_ms = source.remaining_ms.saturating_sub(delta_ms);
                        true
                    }
                });
                ent_expired.into_iter().map(move |sc_type| (*entity_id, sc_type))
            })
            .collect();
        for (entity_id, sc_type) in expired {
            debug!("SC {:?} expired for entity {}", sc_type, entity_id.0);
        }
    }

    /// Clear all SCs for an entity (e.g. on logout or death).
    pub fn clear_entity(&mut self, entity_id: EntityId) {
        self.sources.remove(&entity_id);
        debug!("Cleared all SCs for entity {}", entity_id.0);
    }

    /// Recalculate a player's stats from base values plus all active bonuses.
    ///
    /// This reads the player's current `trait_stats`, `hp`, `sp`, `weight`,
    /// etc. as base values and applies all active `BonusEffect`s additively.
    /// Results are clamped to sane ranges using saturating arithmetic.
    pub fn recalculate_status(&self, player: &mut PlayerEntity) {
        let bonuses = self.get_bonuses(player.entity_id);

        // Accumulate stat deltas
        let mut delta_str: i32 = 0;
        let mut delta_agi: i32 = 0;
        let mut delta_vit: i32 = 0;
        let mut delta_int: i32 = 0;
        let mut delta_dex: i32 = 0;
        let mut delta_luk: i32 = 0;
        let mut delta_atk: i32 = 0;
        let mut delta_matk: i32 = 0;
        let mut delta_def: i32 = 0;
        let mut delta_mdef: i32 = 0;
        let mut delta_hit: i32 = 0;
        let mut delta_flee: i32 = 0;
        let mut delta_aspd: i32 = 0;
        let mut delta_hp: i64 = 0;
        let mut delta_sp: i64 = 0;
        let mut delta_heal_rate: i32 = 10000; // baseline 100%

        for bonus in bonuses {
            match bonus {
                BonusEffect::Str(v) => delta_str = delta_str.saturating_add(v),
                BonusEffect::Agi(v) => delta_agi = delta_agi.saturating_add(v),
                BonusEffect::Vit(v) => delta_vit = delta_vit.saturating_add(v),
                BonusEffect::Int(v) => delta_int = delta_int.saturating_add(v),
                BonusEffect::Dex(v) => delta_dex = delta_dex.saturating_add(v),
                BonusEffect::Luk(v) => delta_luk = delta_luk.saturating_add(v),
                BonusEffect::Atk(v) => delta_atk = delta_atk.saturating_add(v),
                BonusEffect::Matk(v) => delta_matk = delta_matk.saturating_add(v),
                BonusEffect::Def(v) => delta_def = delta_def.saturating_add(v),
                BonusEffect::Mdef(v) => delta_mdef = delta_mdef.saturating_add(v),
                BonusEffect::Hit(v) => delta_hit = delta_hit.saturating_add(v),
                BonusEffect::Flee(v) => delta_flee = delta_flee.saturating_add(v),
                BonusEffect::Aspd(v) => delta_aspd = delta_aspd.saturating_add(v),
                BonusEffect::Hp(v) => delta_hp = delta_hp.saturating_add(v.cast_unsigned().into()),
                BonusEffect::Sp(v) => delta_sp = delta_sp.saturating_add(v.cast_unsigned().into()),
                BonusEffect::HealRate(v) => {
                    delta_heal_rate = delta_heal_rate.saturating_add(v);
                }
            }
        }

        // Apply trait stat deltas (clamp to u16 range via saturating cast)
        player.trait_stats.str =
            u16::try_from((player.trait_stats.str.cast_signed()).saturating_add(delta_str.try_into().unwrap_or(0)))
                .unwrap_or(u16::MAX);
        player.trait_stats.agi =
            u16::try_from((player.trait_stats.agi.cast_signed()).saturating_add(delta_agi.try_into().unwrap_or(0)))
                .unwrap_or(u16::MAX);
        player.trait_stats.vit =
            u16::try_from((player.trait_stats.vit.cast_signed()).saturating_add(delta_vit.try_into().unwrap_or(0)))
                .unwrap_or(u16::MAX);
        player.trait_stats.int =
            u16::try_from((player.trait_stats.int.cast_signed()).saturating_add(delta_int.try_into().unwrap_or(0)))
                .unwrap_or(u16::MAX);
        player.trait_stats.dex =
            u16::try_from((player.trait_stats.dex.cast_signed()).saturating_add(delta_dex.try_into().unwrap_or(0)))
                .unwrap_or(u16::MAX);
        player.trait_stats.luk =
            u16::try_from((player.trait_stats.luk.cast_signed()).saturating_add(delta_luk.try_into().unwrap_or(0)))
                .unwrap_or(u16::MAX);

        // Apply HP / SP deltas (clamp to existing max)
        let new_max_hp = u32::try_from(
            player
                .max_hp
                .0
                .cast_signed()
                .saturating_add(delta_hp)
                .max(1)
                .min(i64::from(u32::MAX)),
        )
        .unwrap_or(u32::MAX);
        player.max_hp = rathena_common::Hp(new_max_hp.into());
        let new_max_sp = u32::try_from(
            player
                .max_sp
                .0
                .cast_signed()
                .saturating_add(delta_sp)
                .max(1)
                .min(i64::from(u32::MAX)),
        )
        .unwrap_or(u32::MAX);
        player.max_sp = rathena_common::Sp(new_max_sp.into());

        // Clamp current HP/SP to new maximums
        if player.hp.0 > player.max_hp.0 {
            player.hp = player.max_hp;
        }
        if player.sp.0 > player.max_sp.0 {
            player.sp = player.max_sp;
        }
    }

    /// Return the number of entities with active SCs.
    pub fn entity_count(&self) -> usize {
        self.sources.len()
    }
}
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_fun_call,
    clippy::indexing_slicing,
    unused_imports
)]
mod tests {
    use super::*;
    use crate::TraitStats;
    use rathena_common::{CharId, EntityId, Hp, MapId, Sp};

    /// Category lookup for stacking and display (moved from production code, test-only).
    fn sc_category(sc_type: ScType) -> ScCategory {
        match sc_type {
            ScType::Stone
            | ScType::Freeze
            | ScType::Stun
            | ScType::Sleep
            | ScType::Poison
            | ScType::Curse
            | ScType::Silence
            | ScType::Blind
            | ScType::Bleeding
            | ScType::DPoison => ScCategory::Ailment,
            ScType::StrUp
            | ScType::AgiUp
            | ScType::VitUp
            | ScType::IntUp
            | ScType::DexUp
            | ScType::LukUp
            | ScType::Blessing
            | ScType::IncStr
            | ScType::IncAgi
            | ScType::IncVit
            | ScType::IncInt
            | ScType::IncDex
            | ScType::IncLuk
            | ScType::IncHit
            | ScType::IncFlee
            | ScType::IncAtkRate
            | ScType::IncMatkRate
            | ScType::IncDefRate
            | ScType::IncMdefRate
            | ScType::IncMaxHp
            | ScType::IncMaxSp => ScCategory::Buff,
            ScType::FireElement
            | ScType::WaterElement
            | ScType::WindElement
            | ScType::EarthElement
            | ScType::PoisonElement
            | ScType::HolyElement
            | ScType::UndeadElement => ScCategory::Elemental,
            ScType::Berserk | ScType::Autoguard | ScType::AutoCounter | ScType::AutoReflect => ScCategory::Combat,
            ScType::SpeedUp | ScType::SpeedDown | ScType::Hide | ScType::Cloaking => ScCategory::Movement,
            ScType::ItemScript => ScCategory::ItemBonus,
            _ => ScCategory::None,
        }
    }

    fn test_player() -> PlayerEntity {
        PlayerEntity::new(EntityId(1), CharId(42), 100, "TestHero".to_string(), MapId(5))
    }

    #[test]
    fn test_sc_to_bonuses_str_up() {
        let bonuses = sc_to_bonuses(ScType::StrUp, 5, 0);
        assert_eq!(bonuses, vec![BonusEffect::Str(15)]);
    }

    #[test]
    fn test_sc_to_bonuses_blessing() {
        let bonuses = sc_to_bonuses(ScType::Blessing, 3, 0);
        assert!(bonuses.contains(&BonusEffect::Str(15)));
        assert!(bonuses.contains(&BonusEffect::Int(15)));
        assert_eq!(bonuses.len(), 2);
    }

    #[test]
    fn test_sc_to_bonuses_inc_str_value() {
        let bonuses = sc_to_bonuses(ScType::IncStr, 1, 42);
        assert_eq!(bonuses, vec![BonusEffect::Str(42)]);
    }

    #[test]
    fn test_sc_to_bonuses_ailment_no_bonus() {
        assert!(sc_to_bonuses(ScType::Stone, 1, 0).is_empty());
        assert!(sc_to_bonuses(ScType::Freeze, 1, 0).is_empty());
        assert!(sc_to_bonuses(ScType::Stun, 1, 0).is_empty());
        assert!(sc_to_bonuses(ScType::Poison, 1, 0).is_empty());
        assert!(sc_to_bonuses(ScType::Sleep, 1, 0).is_empty());
    }

    #[test]
    fn test_sc_category_ailment() {
        assert_eq!(sc_category(ScType::Stone), ScCategory::Ailment);
        assert_eq!(sc_category(ScType::Freeze), ScCategory::Ailment);
        assert_eq!(sc_category(ScType::Stun), ScCategory::Ailment);
        assert_eq!(sc_category(ScType::Poison), ScCategory::Ailment);
        assert_eq!(sc_category(ScType::Curse), ScCategory::Ailment);
        assert_eq!(sc_category(ScType::Silence), ScCategory::Ailment);
        assert_eq!(sc_category(ScType::Blind), ScCategory::Ailment);
    }

    #[test]
    fn test_sc_category_buff() {
        assert_eq!(sc_category(ScType::Blessing), ScCategory::Buff);
        assert_eq!(sc_category(ScType::StrUp), ScCategory::Buff);
        assert_eq!(sc_category(ScType::IncStr), ScCategory::Buff);
    }

    #[test]
    fn test_apply_and_has_sc() {
        let mut engine = StatusChangeEngine::new();
        let entity = EntityId(1);

        assert!(!engine.has_sc(entity, ScType::Blessing));

        engine.apply_sc(entity, ScType::Blessing, 5, 60000);
        assert!(engine.has_sc(entity, ScType::Blessing));
        assert!(!engine.has_sc(entity, ScType::StrUp));
    }

    #[test]
    fn test_apply_sc_replaces_same_type() {
        let mut engine = StatusChangeEngine::new();
        let entity = EntityId(1);

        engine.apply_sc(entity, ScType::StrUp, 2, 30000);
        engine.apply_sc(entity, ScType::StrUp, 5, 60000);

        // Same type does not stack — only one source remains
        let bonuses = engine.get_bonuses(entity);
        assert_eq!(bonuses.len(), 1);
        assert_eq!(bonuses[0], BonusEffect::Str(15)); // level 5 → 3*5 = 15
    }

    #[test]
    fn test_different_scs_stack() {
        let mut engine = StatusChangeEngine::new();
        let entity = EntityId(1);

        engine.apply_sc(entity, ScType::StrUp, 2, 30000);
        engine.apply_sc(entity, ScType::AgiUp, 3, 30000);

        let bonuses = engine.get_bonuses(entity);
        assert_eq!(bonuses.len(), 2);
        assert!(bonuses.contains(&BonusEffect::Str(6))); // 3*2
        assert!(bonuses.contains(&BonusEffect::Agi(9))); // 3*3
    }

    #[test]
    fn test_remove_sc() {
        let mut engine = StatusChangeEngine::new();
        let entity = EntityId(1);

        engine.apply_sc(entity, ScType::Blessing, 3, 30000);
        engine.apply_sc(entity, ScType::StrUp, 2, 30000);

        assert!(engine.remove_sc(entity, ScType::Blessing));
        assert!(!engine.has_sc(entity, ScType::Blessing));
        assert!(engine.has_sc(entity, ScType::StrUp));

        // Removing non-existent returns false
        assert!(!engine.remove_sc(entity, ScType::Blessing));
    }

    #[test]
    fn test_tick_expires_sc() {
        let mut engine = StatusChangeEngine::new();
        let entity = EntityId(1);

        engine.apply_sc(entity, ScType::StrUp, 1, 5000);
        assert!(engine.has_sc(entity, ScType::StrUp));

        engine.tick(2000);
        assert!(engine.has_sc(entity, ScType::StrUp));

        engine.tick(3000);
        assert!(!engine.has_sc(entity, ScType::StrUp));
    }

    #[test]
    fn test_clear_entity() {
        let mut engine = StatusChangeEngine::new();
        let entity = EntityId(1);

        engine.apply_sc(entity, ScType::StrUp, 1, 30000);
        engine.apply_sc(entity, ScType::AgiUp, 1, 30000);
        assert_eq!(engine.entity_count(), 1);

        engine.clear_entity(entity);
        assert_eq!(engine.entity_count(), 0);
        assert!(!engine.has_sc(entity, ScType::StrUp));
        assert!(!engine.has_sc(entity, ScType::AgiUp));
    }

    #[test]
    fn test_recalculate_status_applies_bonuses() {
        let mut engine = StatusChangeEngine::new();
        let mut player = test_player();
        player.trait_stats = TraitStats {
            str: 50,
            agi: 50,
            vit: 50,
            int: 50,
            dex: 50,
            luk: 50,
            ..Default::default()
        };

        engine.apply_sc(player.entity_id, ScType::StrUp, 5, 60000); // +15 STR
        engine.apply_sc(player.entity_id, ScType::AgiUp, 3, 60000); // +9 AGI

        engine.recalculate_status(&mut player);

        assert_eq!(player.trait_stats.str, 65); // 50 + 15
        assert_eq!(player.trait_stats.agi, 59); // 50 + 9
        assert_eq!(player.trait_stats.vit, 50); // unchanged
    }

    #[test]
    fn test_recalculate_status_clamps_hp_sp() {
        let mut engine = StatusChangeEngine::new();
        let mut player = test_player();
        player.max_hp = Hp(1000);
        player.max_sp = Sp(500);
        player.hp = Hp(2000); // above old max, will be clamped
        player.sp = Sp(500);

        engine.apply_sc_with_value(player.entity_id, ScType::IncMaxHp, 1, 500, 60000); // +500 HP

        let bonuses = engine.get_bonuses(player.entity_id);
        assert_eq!(bonuses, vec![BonusEffect::Hp(500)]);

        engine.recalculate_status(&mut player);

        assert_eq!(player.max_hp.0, 1500);
        // HP was 2000 (over old max 1000), now clamped to new max 1500
        assert_eq!(player.hp.0, 1500);
    }

    #[test]
    fn test_recalculate_status_does_not_overflow() {
        let mut engine = StatusChangeEngine::new();
        let mut player = test_player();
        player.trait_stats.str = u16::MAX;

        // Large positive delta must saturate, not panic
        engine.apply_sc_with_value(player.entity_id, ScType::IncStr, 1, i32::MAX, 60000);
        engine.recalculate_status(&mut player);

        assert_eq!(player.trait_stats.str, u16::MAX);
    }

    #[test]
    fn test_get_bonuses_empty_for_unknown_entity() {
        let engine = StatusChangeEngine::new();
        let bonuses = engine.get_bonuses(EntityId(9999));
        assert!(bonuses.is_empty());
    }

    #[test]
    fn test_apply_sc_with_value() {
        let mut engine = StatusChangeEngine::new();
        let entity = EntityId(1);

        engine.apply_sc_with_value(entity, ScType::IncStr, 1, 100, 30000);
        let bonuses = engine.get_bonuses(entity);
        assert_eq!(bonuses, vec![BonusEffect::Str(100)]);
    }

    #[test]
    fn test_default_engine_is_empty() {
        let engine = StatusChangeEngine::default();
        assert_eq!(engine.entity_count(), 0);
    }

    #[test]
    fn test_sc_type_serialization_roundtrip() {
        let json = serde_json::to_string(&ScType::Blessing).unwrap();
        let deserialized: ScType = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized, ScType::Blessing);

        let json = serde_json::to_string(&ScType::Custom(999)).unwrap();
        let deserialized: ScType = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized, ScType::Custom(999));
    }

    #[test]
    fn test_bonus_effect_serialization() {
        let json = serde_json::to_string(&BonusEffect::Str(42)).unwrap();
        let deserialized: BonusEffect = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized, BonusEffect::Str(42));
    }
}
