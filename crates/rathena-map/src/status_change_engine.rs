//! Status Change Engine — SC_* effects and item bonus application.
//! Applies status change effects to player entities (stats, regeneration,
//! movement, etc.) and handles bonus*/autobonus item effects.
//! Zero unsafe_code, strict clippy, deterministic by default.

use crate::player_entity::PlayerEntity;
use crate::sc_data::ScType;
use rathena_common::EntityId;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tracing::debug;

// ---------------------------------------------------------------------------
// SC Combat Flags — mirrors rAthena `unit_can_move` / `unit_can_attack` logic
// ---------------------------------------------------------------------------

/// Which actions a given SC blocks. Derived from vendor/rathena-ref/src/map/unit.cpp
/// (`unit_can_move`, `unit_can_attack`) and status.cpp (`status_change_start_`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ScCombatFlags {
    /// Blocks movement (unit_can_move returns false)
    pub cant_move: bool,
    /// Blocks attacking (unit_can_attack returns false)
    pub cant_attack: bool,
    /// Blocks skill usage
    pub cant_use_skill: bool,
    /// Blocks item usage
    pub cant_use_item: bool,
    /// Removed when the entity takes damage (e.g. Freeze, Stun, Sleep)
    pub remove_on_damage: bool,
    /// Damage taken is multiplied by this per-mille (1000 = 100%, 0 = invuln)
    pub dmg_mod_permille: i32,
    /// Flat damage absorption barrier (Kyrie). Remaining HP the barrier absorbs.
    pub barrier_hp: i32,
    /// Barrier hit count limit (Kyrie val3). 0 = unlimited.
    pub barrier_hits: i32,
    /// Next physical hit is doubled (Lex Aeterna / SC_AETERNA). Consumed on hit.
    pub next_hit_double: bool,
    /// EDP: bonus damage per-mille added to weapon attacks
    pub edp_bonus_permille: i32,
    /// Poison/DoT: HP drain per tick
    pub dot_hp_per_tick: i32,
    /// Poison: DEF reduction per-mille (SC_POISON gives -25% DEF)
    pub def_mod_permille: i32,
    /// Whether this SC hides the entity from normal attacks (Hiding, Cloaking)
    pub hidden_from_attacks: bool,
}

/// Combat effect metadata per SC type. Mirrors rAthena status_db behavior.
fn sc_combat_flags(sc_type: ScType, level: u16, value: i32) -> ScCombatFlags {
    match sc_type {
        // --- Hard CC: blocks move + act + skill, removed on hit ---
        ScType::Stone => ScCombatFlags {
            cant_move: true,
            cant_attack: true,
            cant_use_skill: true,
            cant_use_item: false,
            remove_on_damage: true,
            dmg_mod_permille: 1000,
            ..Default::default()
        },
        ScType::Freeze => ScCombatFlags {
            cant_move: true,
            cant_attack: true,
            cant_use_skill: true,
            cant_use_item: false,
            remove_on_damage: true,
            dmg_mod_permille: 1000,
            ..Default::default()
        },
        ScType::Stun => ScCombatFlags {
            cant_move: true,
            cant_attack: true,
            cant_use_skill: true,
            cant_use_item: false,
            remove_on_damage: false,
            dmg_mod_permille: 1000,
            ..Default::default()
        },
        ScType::Sleep => ScCombatFlags {
            cant_move: true,
            cant_attack: true,
            cant_use_skill: true,
            cant_use_item: false,
            remove_on_damage: true,
            dmg_mod_permille: 1000,
            ..Default::default()
        },
        // --- Silence: blocks skills only ---
        ScType::Silence => ScCombatFlags {
            cant_use_skill: true,
            dmg_mod_permille: 1000,
            ..Default::default()
        },
        // --- Blind: reduces hit ---
        ScType::Blind => ScCombatFlags {
            dmg_mod_permille: 1000,
            ..Default::default()
        },
        // --- Confusion: random actions, treated as cant_attack/cant_skill ---
        ScType::Confusion => ScCombatFlags {
            cant_attack: true,
            cant_use_skill: true,
            dmg_mod_permille: 1000,
            ..Default::default()
        },
        // --- DoTs ---
        ScType::Poison => ScCombatFlags {
            // -25% DEF + HP drain per tick
            def_mod_permille: 750,
            dot_hp_per_tick: 10i32.saturating_mul(level as i32).saturating_neg(), // -10 HP per level per tick
            dmg_mod_permille: 1000,
            ..Default::default()
        },
        ScType::Burning => ScCombatFlags {
            dot_hp_per_tick: 15i32.saturating_mul(level as i32).saturating_neg(),
            dmg_mod_permille: 1000,
            ..Default::default()
        },
        ScType::Bleeding => ScCombatFlags {
            dot_hp_per_tick: 12i32.saturating_mul(level as i32).saturating_neg(),
            dmg_mod_permille: 1000,
            ..Default::default()
        },
        // --- Stealth: hidden from normal attacks ---
        ScType::Hide => ScCombatFlags {
            hidden_from_attacks: true,
            dmg_mod_permille: 1000,
            ..Default::default()
        },
        ScType::Cloaking => ScCombatFlags {
            hidden_from_attacks: true,
            dmg_mod_permille: 1000,
            ..Default::default()
        },
        // --- Kyrie: hit barrier ---
        ScType::Kyrie => ScCombatFlags {
            barrier_hp: value,          // val1 = damage absorption limit
            barrier_hits: level as i32, // val2 = hit count limit
            dmg_mod_permille: 1000,
            ..Default::default()
        },
        // --- Lex Aeterna: next hit doubled ---
        ScType::Aeterna => ScCombatFlags {
            next_hit_double: true,
            dmg_mod_permille: 1000,
            ..Default::default()
        },
        // --- EDP: big ATK boost ---
        ScType::Edp => ScCombatFlags {
            edp_bonus_permille: 250i32.saturating_add((level as i32).saturating_mul(30)), // 250 + 30*lvl per-mille
            dmg_mod_permille: 1000,
            ..Default::default()
        },
        // --- Steel Body: damage reduced to 1/10 ---
        ScType::SteelBody => ScCombatFlags {
            dmg_mod_permille: 100, // 10% damage
            ..Default::default()
        },
        // --- Berserk: CAN move (allows walking), blocks skills/items, big ATK boost ---
        ScType::Berserk => ScCombatFlags {
            cant_move: false,
            cant_use_skill: true,
            cant_use_item: true,
            dmg_mod_permille: 1000,
            ..Default::default()
        },
        // --- Assumptio: DEF bonus (handled via BonusEffect in recalc) ---
        ScType::Assumptio => ScCombatFlags {
            dmg_mod_permille: 1000,
            ..Default::default()
        },
        // --- Twohand Quicken / Adrenaline: ASPD boost ---
        ScType::TwohandQuicken | ScType::Adrenaline => ScCombatFlags {
            dmg_mod_permille: 1000,
            ..Default::default()
        },
        // --- Quagmire: slow + hit/flee penalty ---
        ScType::Quagmire => ScCombatFlags {
            dmg_mod_permille: 1000,
            ..Default::default()
        },
        // --- Chasewalk: reduced move speed but can move ---
        _ => ScCombatFlags::default(),
    }
}

// ---------------------------------------------------------------------------
// Active SC entry — tracks per-entity status change state
// ---------------------------------------------------------------------------

/// A single active status change on an entity.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActiveSc {
    pub sc_type: ScType,
    pub level: u16,
    pub value: i32,
    pub remaining_ms: u32,
    pub tick_interval_ms: u32,
    pub next_tick_ms: u32,
    pub combat_flags: ScCombatFlags,
    pub bonuses: Vec<BonusEffect>,
}

// ---------------------------------------------------------------------------
// BonusEffect — additive stat deltas (existing, kept for compatibility)
// ---------------------------------------------------------------------------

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
fn sc_to_bonuses(sc_type: ScType, level: u16, value: i32) -> Vec<BonusEffect> {
    let lvl = level as i32;
    match sc_type {
        ScType::StrUp => vec![BonusEffect::Str(3i32.saturating_mul(lvl))],
        ScType::AgiUp => vec![BonusEffect::Agi(3i32.saturating_mul(lvl))],
        ScType::VitUp => vec![BonusEffect::Vit(3i32.saturating_mul(lvl))],
        ScType::IntUp => vec![BonusEffect::Int(3i32.saturating_mul(lvl))],
        ScType::DexUp => vec![BonusEffect::Dex(3i32.saturating_mul(lvl))],
        ScType::LukUp => vec![BonusEffect::Luk(3i32.saturating_mul(lvl))],
        ScType::StrDown => vec![BonusEffect::Str(3i32.saturating_mul(lvl).saturating_neg())],
        ScType::AgiDown => vec![BonusEffect::Agi(3i32.saturating_mul(lvl).saturating_neg())],
        ScType::VitDown => vec![BonusEffect::Vit(3i32.saturating_mul(lvl).saturating_neg())],
        ScType::IntDown => vec![BonusEffect::Int(3i32.saturating_mul(lvl).saturating_neg())],
        ScType::DexDown => vec![BonusEffect::Dex(3i32.saturating_mul(lvl).saturating_neg())],
        ScType::LukDown => vec![BonusEffect::Luk(3i32.saturating_mul(lvl).saturating_neg())],
        ScType::Blessing => {
            vec![
                BonusEffect::Str(5i32.saturating_mul(lvl)),
                BonusEffect::Int(5i32.saturating_mul(lvl)),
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
            vec![BonusEffect::Aspd(50i32.saturating_mul(lvl).saturating_neg())] // lower delay = faster
        }
        ScType::IncMaxHp => vec![BonusEffect::Hp(value)],
        ScType::IncMaxSp => vec![BonusEffect::Sp(value)],
        ScType::Regeneration => vec![BonusEffect::HealRate(10000)], // 100% heal rate
        ScType::Assumptio => {
            // Pre-RE: def += val1 * 50 (status.cpp:7778). Flat DEF bonus.
            vec![BonusEffect::Def(value.saturating_mul(50))]
        }
        ScType::Poison => vec![], // handled as ailment + DoT, no stat bonus
        ScType::Stone
        | ScType::Freeze
        | ScType::Stun
        | ScType::Sleep
        | ScType::Curse
        | ScType::Silence
        | ScType::Blind => vec![], // ailments: no stat bonus
        ScType::Hide | ScType::Cloaking => vec![], // movement/invisibility: no stat bonus
        ScType::Autoguard => vec![BonusEffect::Def(5i32.saturating_mul(lvl))],
        ScType::SpeedUp => vec![BonusEffect::Aspd(20i32.saturating_mul(lvl).saturating_neg())],
        ScType::SpeedDown => vec![BonusEffect::Aspd(20i32.saturating_mul(lvl))],
        ScType::Berserk => vec![], // handled via combat flags, no direct stat bonus
        ScType::Kyrie | ScType::Aeterna | ScType::Edp | ScType::SteelBody => vec![], // combat flags
        ScType::ItemScript => vec![], // handled via script, no direct bonus
        _ => vec![],               // Custom(u16) and unhandled variants: no direct bonus
    }
}

/// Result of applying a damage modifier through the SC engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DamageModResult {
    /// Final damage after all SC modifiers (barrier, steel body, etc.)
    pub final_damage: i64,
    /// Damage absorbed by Kyrie barrier (if any)
    pub barrier_absorbed: i64,
    /// Whether Kyrie barrier was consumed (hits remaining == 0 or HP == 0)
    pub barrier_consumed: bool,
    /// Whether Lex Aeterna was consumed (next hit was doubled)
    pub aeterna_consumed: bool,
    /// Whether the hit should be completely blocked (damage == 0 due to barrier)
    pub blocked: bool,
}

/// Status Change Engine — applies SC_* effects and item bonuses to player
/// entities. Works in concert with [`ScDataManager`] for persistence across
/// sessions.
pub struct StatusChangeEngine {
    /// Active SCs per entity, keyed by entity id.
    scs: HashMap<EntityId, Vec<ActiveSc>>,
}

impl Default for StatusChangeEngine {
    fn default() -> Self {
        Self::new()
    }
}

/// Result of [`StatusChangeEngine::tick`].
pub type TickResult = (Vec<(EntityId, ScType)>, Vec<(EntityId, i32)>);

impl StatusChangeEngine {
    /// Create a new empty engine.
    pub fn new() -> Self {
        Self { scs: HashMap::new() }
    }

    // -----------------------------------------------------------------------
    // SC Application / Removal
    // -----------------------------------------------------------------------

    /// Apply a status change to an entity. Replaces any existing SC of the
    /// same type (status changes do not stack with themselves).
    ///
    /// Returns the computed `ScCombatFlags` for the applied SC.
    pub fn apply_sc(
        &mut self,
        entity_id: EntityId,
        sc_type: ScType,
        level: u16,
        value: i32,
        duration_ms: u32,
    ) -> ScCombatFlags {
        let tick_interval = match sc_type {
            ScType::Poison | ScType::Burning | ScType::Bleeding => 1000, // 1 second ticks
            _ => 0,                                                      // no periodic tick
        };
        let flags = sc_combat_flags(sc_type, level, value);
        let bonuses = sc_to_bonuses(sc_type, level, value);
        let entry = ActiveSc {
            sc_type,
            level,
            value,
            remaining_ms: duration_ms,
            tick_interval_ms: tick_interval,
            next_tick_ms: tick_interval,
            combat_flags: flags,
            bonuses,
        };
        let entity_scs = self.scs.entry(entity_id).or_default();
        // Replace existing same-type SC (no self-stacking)
        if let Some(pos) = entity_scs.iter().position(|s| s.sc_type == sc_type) {
            if let Some(slot) = entity_scs.get_mut(pos) {
                *slot = entry;
            }
        } else {
            entity_scs.push(entry);
        }
        debug!(
            "Applied SC {:?} (level {}, value {}) for {}ms to entity {}",
            sc_type, level, value, duration_ms, entity_id.0
        );
        flags
    }

    /// Remove a status change from an entity. Returns `true` if an SC was removed.
    pub fn remove_sc(&mut self, entity_id: EntityId, sc_type: ScType) -> bool {
        let removed = self
            .scs
            .get_mut(&entity_id)
            .map(|entry| {
                let before = entry.len();
                entry.retain(|s| s.sc_type != sc_type);
                before != entry.len()
            })
            .unwrap_or_else(|| false);
        if removed {
            debug!("Removed SC {:?} from entity {}", sc_type, entity_id.0);
        }
        removed
    }

    /// Remove all SCs of a given type from an entity.
    pub fn remove_all_sc_of_type(&mut self, entity_id: EntityId, sc_type: ScType) -> usize {
        let removed = self
            .scs
            .get_mut(&entity_id)
            .map(|entry| {
                let before = entry.len();
                entry.retain(|s| s.sc_type != sc_type);
                before - entry.len()
            })
            .unwrap_or_else(|| 0);
        if removed > 0 {
            debug!(
                "Removed {} SCs of type {:?} from entity {}",
                removed, sc_type, entity_id.0
            );
        }
        removed
    }

    /// Check whether an entity currently has an active SC of the given type.
    pub fn has_sc(&self, entity_id: EntityId, sc_type: ScType) -> bool {
        self.scs
            .get(&entity_id)
            .map(|entry| entry.iter().any(|s| s.sc_type == sc_type))
            .unwrap_or_else(|| false)
    }

    /// Get the combat flags for an active SC on an entity, if any.
    pub fn sc_flags(&self, entity_id: EntityId, sc_type: ScType) -> Option<ScCombatFlags> {
        self.scs
            .get(&entity_id)
            .and_then(|entry| entry.iter().find(|s| s.sc_type == sc_type))
            .map(|s| s.combat_flags)
    }

    /// Get the raw effect `value` of an active SC on an entity, if any.
    /// Wird z. B. für den Rolling-Cutter-Counter (val1) benötigt.
    pub fn sc_value(&self, entity_id: EntityId, sc_type: ScType) -> Option<i32> {
        self.scs
            .get(&entity_id)
            .and_then(|entry| entry.iter().find(|s| s.sc_type == sc_type))
            .map(|s| s.value)
    }

    /// Check if an entity can move (no blocking SC active).
    /// Mirrors C++ `unit_can_move` (status_change `cant.move` flag).
    pub fn can_move(&self, entity_id: EntityId) -> bool {
        self.scs
            .get(&entity_id)
            .is_none_or(|entry| !entry.iter().any(|s| s.combat_flags.cant_move))
    }

    /// Check if an entity can attack (no blocking SC active).
    /// Mirrors C++ `unit_can_attack` (status_change `cant.attack` flag).
    pub fn can_attack(&self, entity_id: EntityId) -> bool {
        self.scs
            .get(&entity_id)
            .is_none_or(|entry| !entry.iter().any(|s| s.combat_flags.cant_attack))
    }

    /// Check if an entity can use skills.
    pub fn can_use_skill(&self, entity_id: EntityId) -> bool {
        self.scs
            .get(&entity_id)
            .is_none_or(|entry| !entry.iter().any(|s| s.combat_flags.cant_use_skill))
    }

    /// Check if an entity can use items.
    pub fn can_use_item(&self, entity_id: EntityId) -> bool {
        self.scs
            .get(&entity_id)
            .is_none_or(|entry| !entry.iter().any(|s| s.combat_flags.cant_use_item))
    }

    /// Check if the entity is hidden from normal attacks (Hiding, Cloaking).
    pub fn is_hidden_from_attacks(&self, entity_id: EntityId) -> bool {
        self.scs
            .get(&entity_id)
            .is_some_and(|entry| entry.iter().any(|s| s.combat_flags.hidden_from_attacks))
    }

    /// Get all bonus effects currently active for an entity (from all SCs).
    pub fn get_bonuses(&self, entity_id: EntityId) -> Vec<BonusEffect> {
        self.scs
            .get(&entity_id)
            .map(|entry| {
                entry
                    .iter()
                    .flat_map(|s| s.bonuses.iter().copied())
                    .collect::<Vec<BonusEffect>>()
            })
            .unwrap_or_default()
    }

    // -----------------------------------------------------------------------
    // Damage modification — called by battle formula before damage is applied
    // -----------------------------------------------------------------------

    /// Apply all SC damage modifiers to incoming damage for `target_id`.
    ///
    /// This handles:
    ///   - Kyrie barrier (absorbs HP, decrements hit count, consumed when empty)
    ///   - Lex Aeterna (doubles damage, then consumed)
    ///   - Steel Body (damage to 1/10)
    ///   - EDP (bonus damage per-mille on attacker — handled by caller)
    ///
    /// Returns a `DamageModResult` with the final damage and consumption flags.
    pub fn modify_damage(&mut self, target_id: EntityId, damage: i64) -> DamageModResult {
        let mut final_damage = damage;
        let mut barrier_absorbed: i64 = 0;
        let mut barrier_consumed = false;
        let mut aeterna_consumed = false;
        let mut blocked = false;
        let mut scs_to_end: Vec<ScType> = Vec::new();

        if let Some(entity_scs) = self.scs.get_mut(&target_id) {
            // First pass: compute damage modifications
            for sc in entity_scs.iter() {
                match sc.sc_type {
                    ScType::Kyrie => {
                        if final_damage > 0 && sc.combat_flags.barrier_hp > 0 {
                            let absorb = final_damage.min(sc.combat_flags.barrier_hp as i64);
                            barrier_absorbed = barrier_absorbed.saturating_add(absorb);
                            final_damage = final_damage.saturating_sub(absorb);
                            if final_damage == 0 {
                                blocked = true;
                            }
                            // Decrement hit count
                            if sc.combat_flags.barrier_hits > 0 {
                                let new_hits = sc.combat_flags.barrier_hits.saturating_sub(1);
                                if new_hits == 0 {
                                    barrier_consumed = true;
                                    scs_to_end.push(ScType::Kyrie);
                                }
                            }
                        }
                    }
                    ScType::Aeterna => {
                        // Lex Aeterna: double damage, then consume
                        final_damage = final_damage.saturating_mul(2);
                        aeterna_consumed = true;
                        scs_to_end.push(ScType::Aeterna);
                    }
                    ScType::SteelBody => {
                        // Damage reduced to 1/10 (min 1)
                        final_damage = if final_damage > 10 { final_damage / 10 } else { 1 };
                    }
                    ScType::Stone | ScType::Freeze | ScType::Stun | ScType::Sleep => {
                        // Hard CC: damage removes the CC (handled by caller via remove_on_damage)
                        scs_to_end.push(sc.sc_type);
                    }
                    _ => {}
                }
            }

            // Second pass: apply mutable updates (Kyrie barrier HP depletion)
            for sc in entity_scs.iter_mut() {
                if sc.sc_type == ScType::Kyrie && barrier_absorbed > 0 {
                    let new_hp = sc
                        .combat_flags
                        .barrier_hp
                        .saturating_sub(i32::try_from(barrier_absorbed).unwrap_or(0));
                    sc.combat_flags = ScCombatFlags {
                        barrier_hp: new_hp,
                        ..sc.combat_flags
                    };
                    if new_hp <= 0 {
                        barrier_consumed = true;
                        scs_to_end.push(ScType::Kyrie);
                    }
                }
            }

            // Remove consumed/ended SCs
            entity_scs.retain(|sc| !scs_to_end.contains(&sc.sc_type));
        }

        DamageModResult {
            final_damage,
            barrier_absorbed,
            barrier_consumed,
            aeterna_consumed,
            blocked,
        }
    }

    /// Apply `remove_on_damage` SCs (Freeze, Stun, Stone, Sleep break on hit).
    /// Called when the target takes damage.
    pub fn break_cc_on_damage(&mut self, target_id: EntityId) -> Vec<ScType> {
        let mut broken: Vec<ScType> = Vec::new();
        if let Some(entity_scs) = self.scs.get_mut(&target_id) {
            let to_remove: Vec<ScType> = entity_scs
                .iter()
                .filter(|s| s.combat_flags.remove_on_damage)
                .map(|s| s.sc_type)
                .collect();
            for sc_type in &to_remove {
                entity_scs.retain(|s| s.sc_type != *sc_type);
                broken.push(*sc_type);
                debug!("SC {:?} broken by damage on entity {}", sc_type, target_id.0);
            }
        }
        broken
    }

    // -----------------------------------------------------------------------
    // Tick processing — called by the 100ms server tick
    // -----------------------------------------------------------------------

    /// Tick all active SCs by `delta_ms`. Handles:
    ///   - Expiration (removes SCs whose remaining_ms <= 0)
    ///   - DoT ticks (Poison, Burning, Bleeding) — returns (entity_id, hp_delta)
    ///   - Returns expired SC types and DoT damage events.
    pub fn tick(&mut self, delta_ms: u32) -> TickResult {
        let mut expired: Vec<(EntityId, ScType)> = Vec::new();
        let mut dot_damage: Vec<(EntityId, i32)> = Vec::new();

        let entity_ids: Vec<EntityId> = self.scs.keys().copied().collect();
        for entity_id in entity_ids {
            let Some(entry) = self.scs.get_mut(&entity_id) else {
                continue;
            };

            let mut ent_expired: Vec<ScType> = Vec::new();
            let mut ent_dot: Vec<i32> = Vec::new();

            for sc in entry.iter_mut() {
                // Reduce remaining time
                if sc.remaining_ms <= delta_ms {
                    ent_expired.push(sc.sc_type);
                    continue;
                }
                sc.remaining_ms = sc.remaining_ms.saturating_sub(delta_ms);

                // DoT tick
                if sc.tick_interval_ms > 0 {
                    sc.next_tick_ms = sc.next_tick_ms.saturating_sub(delta_ms);
                    if sc.next_tick_ms == 0 {
                        // Apply DoT HP delta
                        ent_dot.push(sc.combat_flags.dot_hp_per_tick);
                        sc.next_tick_ms = sc.tick_interval_ms;
                    }
                }
            }

            for sc_type in &ent_expired {
                expired.push((entity_id, *sc_type));
                debug!("SC {:?} expired for entity {}", sc_type, entity_id.0);
            }
            entry.retain(|sc| !ent_expired.contains(&sc.sc_type));

            for delta_hp in ent_dot {
                dot_damage.push((entity_id, delta_hp));
            }

            if entry.is_empty() {
                self.scs.remove(&entity_id);
            }
        }

        (expired, dot_damage)
    }

    /// Clear all SCs for an entity (e.g. on logout or death).
    pub fn clear_entity(&mut self, entity_id: EntityId) {
        self.scs.remove(&entity_id);
        debug!("Cleared all SCs for entity {}", entity_id.0);
    }

    /// Return the number of entities with active SCs.
    pub fn entity_count(&self) -> usize {
        self.scs.len()
    }

    /// Recalculate a player's stats from base values plus all active bonuses.
    /// This is the same logic as before, operating on `PlayerEntity`.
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
}

// ---------------------------------------------------------------------------
// ZC_MSG_STATE_CHANGE packet helpers
// ---------------------------------------------------------------------------

/// Builds the body for a `ZC_MSG_STATE_CHANGE` / `ZC_MSG_STATE_CHANGE3` packet.
///
/// Wire format (from vendor/rodecomp-ref PACKET_ZC_MSG_STATE_CHANGE3, 0x1D bytes):
///   packetType(2) | type(2) | targetId(4) | state(1) | duration(4) |
///   remainingTime(4) | value1(4) | value2(4) | value3(4)
///
/// `state`: 1 = start, 0 = end
#[derive(Debug, Clone, Copy)]
pub struct StateChangePacketParams {
    pub sc_type: ScType,
    pub target_id: EntityId,
    pub started: bool,
    pub duration_ms: u32,
    pub remaining_ms: u32,
    pub val1: i32,
    pub val2: i32,
    pub val3: i32,
}

/// Wandelt einen `ScType` in die numerische clientseitige Status-ID um
/// (wie vom Client über `ZC_MSG_STATE_CHANGE3` erwartet).
/// Interne DEPTH-2-IDs liegen im Bereich 500..; nicht zugeordnete Typen liefern 0.
pub fn sc_type_to_id(sc_type: ScType) -> u16 {
    match sc_type {
        ScType::Stone => 0,
        ScType::Freeze => 1,
        ScType::Stun => 2,
        ScType::Sleep => 3,
        ScType::Poison => 4,
        ScType::Curse => 5,
        ScType::Silence => 6,
        ScType::Confusion => 7,
        ScType::Blind => 8,
        ScType::Bleeding => 9,
        ScType::DPoison => 10,
        ScType::TwohandQuicken => 25,
        ScType::Hide => 27,
        ScType::Cloaking => 28,
        ScType::Quagmire => 31,
        ScType::Kyrie => 42,
        ScType::Aeterna => 45,
        ScType::Adrenaline => 46,
        ScType::Berserk => 114,
        ScType::Assumptio => 118,
        ScType::Edp => 122,
        ScType::SteelBody => 139,
        ScType::Burning => 310,
        // Interne IDs für DEPTH-2-Status-Änderungen (keine offiziellen rAthena sc_type-Zahlen,
        // dienen der clientseitigen Anzeige über ZC_MSG_STATE_CHANGE3)
        ScType::MillenniumShield => 500,
        ScType::RollingCutter => 501,
        ScType::MaxPain => 502,
        ScType::Stoneskin => 503,
        ScType::Antimagic => 504,
        ScType::Invincible => 505,
        ScType::HallucinationWalk => 506,
        _ => 0,
    }
}

pub fn build_zc_msg_state_change_body(params: StateChangePacketParams) -> Vec<u8> {
    let StateChangePacketParams {
        sc_type,
        target_id,
        started,
        duration_ms,
        remaining_ms,
        val1,
        val2,
        val3,
    } = params;
    let sc_id = sc_type_to_id(sc_type);
    let state_byte: u8 = if started { 1 } else { 0 };
    let mut body = Vec::with_capacity(27);
    body.extend_from_slice(&sc_id.to_le_bytes()); // type(2)
    body.extend_from_slice(&target_id.0.to_le_bytes()); // targetId(4)
    body.push(state_byte); // state(1)
    body.extend_from_slice(&duration_ms.to_le_bytes()); // duration(4)
    body.extend_from_slice(&remaining_ms.to_le_bytes()); // remainingTime(4)
    body.extend_from_slice(&val1.to_le_bytes()); // value1(4)
    body.extend_from_slice(&val2.to_le_bytes()); // value2(4)
    body.extend_from_slice(&val3.to_le_bytes()); // value3(4)
    body
}

// ---------------------------------------------------------------------------
// status_get_sc_def — echte CC-Resistenzen nach vendor/rathena-ref/src/map/status.cpp
// (Zeile 9620 ff., func status_get_sc_def)
// Berechnet angepasste Rate und Dauer basierend auf VIT/LUK/INT/MDEF,
// Level-Differenz und Boss-Immunität. Pre-RE und Renewal.
// Alle Zwischenergebnisse in i128, checked_* Arithmetik, kein Overflow.
// ---------------------------------------------------------------------------

/// Eingabeparameter für status_get_sc_def.
#[derive(Debug, Clone, Copy)]
pub struct StatusDefInputs {
    /// Level des Angriffenden (für Level-Differenz, Renewal)
    pub src_level: u32,
    /// Level des Ziels
    pub bl_level: u32,
    /// VIT des Ziels
    pub bl_vit: u32,
    /// LUK des Ziels
    pub bl_luk: u32,
    /// INT des Ziels
    pub bl_int: u32,
    /// MDEF des Ziels
    pub bl_mdef: u32,
    /// AGI des Ziels
    pub bl_agi: u32,
    /// Ziel ist Boss (Boss-Immunität gegen manche CC)
    pub is_boss: bool,
    /// Ziel ist immun (GTB-Karte / Wand of Hermod)
    pub is_immune: bool,
    /// Renewal-Formeln verwenden (true) oder Pre-RE (false)
    pub renewal: bool,
}

/// Ergebnis von status_get_sc_def.
#[derive(Debug, Clone, Copy)]
pub struct StatusDefResult {
    /// Angepasste Rate in Per-Mille (0-10000, 0 = 0% Chance, 10000 = 100%)
    pub adjusted_rate_permille: u32,
    /// Angepasste Dauer in ms
    pub adjusted_tick_ms: u32,
    /// Ziel ist immun (GTB-Karte / Wand of Hermod / Boss vs. bestimmte SCs)
    pub immune: bool,
}

/// Port von C++ `status_get_sc_def` (status.cpp:9620).
/// Gibt die nach Resistenzen angepasste Rate und Dauer zurück.
pub fn status_get_sc_def(inputs: &StatusDefInputs, sc_type: ScType, rate: u32, tick: u32) -> StatusDefResult {
    // --- Immunitäts-Prüfung (GTB-Karte, Wand of Hermod, Boss-Immunität) ---
    if inputs.is_immune {
        return StatusDefResult {
            adjusted_rate_permille: 0,
            adjusted_tick_ms: 0,
            immune: true,
        };
    }

    // --- Level-Differenz (Renewal only) ---
    // C++: levelAdv = (pow(max(0, src_lv - bl_lv), 2) / 5) * 100
    let level_adv: i64 = if inputs.renewal {
        let diff = inputs.src_level.saturating_sub(inputs.bl_level);
        let diff_sq = i128::from(diff).saturating_mul(i128::from(diff));
        i64::try_from(diff_sq / 5).unwrap_or(i64::MAX).saturating_mul(100)
    } else {
        0
    };

    // Berechne (sc_def, tick_def2) als Match-Ergebnis, um unnötige Initialisierungen zu vermeiden.
    let (sc_def, tick_def2): (i64, i64) = match sc_type {
        // --- Gift / Vergiftung: VIT-basiert ---
        ScType::Poison | ScType::DPoison => {
            if inputs.renewal {
                (
                    (inputs.bl_vit as i64).saturating_mul(100).saturating_sub(level_adv),
                    -2000,
                )
            } else {
                let _sc_def2 = (inputs.bl_luk as i64)
                    .saturating_mul(10)
                    .saturating_add(inputs.bl_level as i64 * 10)
                    .saturating_sub(inputs.src_level as i64 * 10);
                (
                    (inputs.bl_vit as i64).saturating_mul(100),
                    (inputs.bl_luk as i64).saturating_mul(100),
                )
            }
        }
        // --- Betäubung: VIT-basiert ---
        ScType::Stun => {
            if inputs.renewal {
                (
                    (inputs.bl_vit as i64).saturating_mul(100).saturating_sub(level_adv),
                    -500,
                )
            } else {
                let _sc_def2 = (inputs.bl_luk as i64)
                    .saturating_mul(10)
                    .saturating_add(inputs.bl_level as i64 * 10)
                    .saturating_sub(inputs.src_level as i64 * 10);
                (
                    (inputs.bl_vit as i64).saturating_mul(100),
                    (inputs.bl_luk as i64).saturating_mul(10),
                )
            }
        }
        // --- Stille: INT-basiert (Renewal) / VIT-basiert (Pre-RE) ---
        ScType::Silence => {
            if inputs.renewal {
                (
                    (inputs.bl_int as i64).saturating_mul(100).saturating_sub(level_adv),
                    -2000,
                )
            } else {
                let _sc_def2 = (inputs.bl_luk as i64)
                    .saturating_mul(10)
                    .saturating_add(inputs.bl_level as i64 * 10)
                    .saturating_sub(inputs.src_level as i64 * 10);
                (
                    (inputs.bl_vit as i64).saturating_mul(100),
                    (inputs.bl_luk as i64).saturating_mul(10),
                )
            }
        }
        // --- Blutung: AGI-basiert (Renewal) / VIT-basiert (Pre-RE) ---
        ScType::Bleeding => {
            if inputs.renewal {
                (
                    (inputs.bl_agi as i64).saturating_mul(100).saturating_sub(level_adv),
                    -12000,
                )
            } else {
                let _sc_def2 = (inputs.bl_luk as i64)
                    .saturating_mul(10)
                    .saturating_add(inputs.bl_level as i64 * 10)
                    .saturating_sub(inputs.src_level as i64 * 10);
                (
                    (inputs.bl_vit as i64).saturating_mul(100),
                    (inputs.bl_luk as i64).saturating_mul(10),
                )
            }
        }
        // --- Schlaf: AGI-basiert (Renewal) / INT-basiert (Pre-RE) ---
        ScType::Sleep => {
            if inputs.renewal {
                (
                    (inputs.bl_agi as i64).saturating_mul(100).saturating_sub(level_adv),
                    -2000,
                )
            } else {
                let _sc_def2 = (inputs.bl_luk as i64)
                    .saturating_mul(10)
                    .saturating_add(inputs.bl_level as i64 * 10)
                    .saturating_sub(inputs.src_level as i64 * 10);
                (
                    (inputs.bl_int as i64).saturating_mul(100),
                    (inputs.bl_luk as i64).saturating_mul(10),
                )
            }
        }
        // --- Stein: MDEF-basiert ---
        ScType::Stone => {
            if inputs.renewal {
                (
                    (inputs.bl_mdef as i64).saturating_mul(100).saturating_sub(level_adv),
                    -3000,
                )
            } else {
                let _sc_def2 = (inputs.bl_luk as i64)
                    .saturating_mul(10)
                    .saturating_add(inputs.bl_level as i64 * 10)
                    .saturating_sub(inputs.src_level as i64 * 10);
                ((inputs.bl_mdef as i64).saturating_mul(100), 0)
            }
        }
        // --- Einfrieren: MDEF-basiert ---
        ScType::Freeze => {
            if inputs.renewal {
                (
                    (inputs.bl_mdef as i64).saturating_mul(100).saturating_sub(level_adv),
                    -3000,
                )
            } else {
                let _sc_def2 = (inputs.bl_luk as i64)
                    .saturating_mul(10)
                    .saturating_add(inputs.bl_level as i64 * 10)
                    .saturating_sub(inputs.src_level as i64 * 10);
                (
                    (inputs.bl_mdef as i64).saturating_mul(100),
                    (inputs.src_level as i64).saturating_mul(10).saturating_neg(),
                )
            }
        }
        // --- Fluch: LUK-basiert, immun bei LUK=0 ---
        ScType::Curse => {
            if inputs.bl_luk == 0 {
                return StatusDefResult {
                    adjusted_rate_permille: 0,
                    adjusted_tick_ms: 0,
                    immune: true,
                };
            }
            if inputs.renewal {
                (
                    (inputs.bl_luk as i64).saturating_mul(100).saturating_sub(level_adv),
                    -2000,
                )
            } else {
                let _sc_def2 = (inputs.bl_luk as i64)
                    .saturating_mul(10)
                    .saturating_sub(inputs.src_level as i64 * 10);
                (
                    (inputs.bl_luk as i64).saturating_mul(100),
                    (inputs.bl_luk as i64).saturating_mul(10),
                )
            }
        }
        // --- Sonstige CC: kein Widerstand ---
        _ => (0, 0),
    };

    // --- Rate-Anpassung: rate = rate * (10000 - sc_def) / 10000 ---
    // sc_def ist Per-Mille (0-10000). 10000 = 100% Widerstand = Rate auf 0.
    let sc_def_clamped = sc_def.clamp(0, 10000);
    let resistance_factor = 10000i64.saturating_sub(sc_def_clamped);
    let rate_i64 = rate as i64;
    let adjusted_rate = i128::from(rate_i64)
        .saturating_mul(i128::from(resistance_factor))
        .saturating_div(10000);
    let adjusted_rate_permille = u32::try_from(adjusted_rate).unwrap_or(0);

    // --- Dauer-Anpassung: tick = tick * (10000 + tick_def2) / 10000 ---
    // tick_def2 kann negativ sein (Dauer verkürzen)
    let adjusted_tick = if tick_def2 != 0 {
        let tick_i64 = tick as i64;
        let factor = 10000i64.saturating_add(tick_def2);
        let adjusted = i128::from(tick_i64)
            .saturating_mul(i128::from(factor))
            .saturating_div(10000);
        i64::try_from(adjusted).unwrap_or(0).max(0) as u32
    } else {
        tick
    };

    StatusDefResult {
        adjusted_rate_permille,
        adjusted_tick_ms: adjusted_tick,
        immune: false,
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
    use crate::player_entity::PlayerEntity;
    use rathena_common::{CharId, EntityId, Hp, MapId, Sp};

    fn test_player() -> PlayerEntity {
        PlayerEntity::new(EntityId(1), CharId(42), 100, "TestHero".to_string(), MapId(5))
    }

    // --- SC application / query ---

    #[test]
    fn test_sc_apply_and_has() {
        let mut engine = StatusChangeEngine::new();
        let entity = EntityId(1);
        assert!(!engine.has_sc(entity, ScType::Blessing));
        engine.apply_sc(entity, ScType::Blessing, 5, 0, 60000);
        assert!(engine.has_sc(entity, ScType::Blessing));
        assert!(!engine.has_sc(entity, ScType::StrUp));
    }

    #[test]
    fn test_sc_replace_same_type() {
        let mut engine = StatusChangeEngine::new();
        let entity = EntityId(1);
        engine.apply_sc(entity, ScType::StrUp, 2, 0, 30000);
        engine.apply_sc(entity, ScType::StrUp, 5, 0, 60000);
        let bonuses = engine.get_bonuses(entity);
        assert_eq!(bonuses.len(), 1);
        assert_eq!(bonuses[0], BonusEffect::Str(15)); // level 5 -> 3*5 = 15
    }

    #[test]
    fn test_sc_tick_expires() {
        let mut engine = StatusChangeEngine::new();
        let entity = EntityId(1);
        engine.apply_sc(entity, ScType::StrUp, 1, 0, 5000);
        assert!(engine.has_sc(entity, ScType::StrUp));
        engine.tick(2000);
        assert!(engine.has_sc(entity, ScType::StrUp));
        engine.tick(3000);
        assert!(!engine.has_sc(entity, ScType::StrUp));
    }

    // --- Combat flags ---

    #[test]
    fn test_sc_freeze_blocks_move_attack() {
        let mut engine = StatusChangeEngine::new();
        let entity = EntityId(1);
        assert!(engine.can_move(entity));
        assert!(engine.can_attack(entity));
        engine.apply_sc(entity, ScType::Freeze, 1, 0, 30000);
        assert!(!engine.can_move(entity));
        assert!(!engine.can_attack(entity));
        assert!(!engine.can_use_skill(entity));
    }

    #[test]
    fn test_sc_stun_blocks_move_attack() {
        let mut engine = StatusChangeEngine::new();
        let entity = EntityId(1);
        engine.apply_sc(entity, ScType::Stun, 1, 0, 30000);
        assert!(!engine.can_move(entity));
        assert!(!engine.can_attack(entity));
    }

    #[test]
    fn test_sc_silence_blocks_skill_only() {
        let mut engine = StatusChangeEngine::new();
        let entity = EntityId(1);
        engine.apply_sc(entity, ScType::Silence, 1, 0, 30000);
        assert!(engine.can_move(entity));
        assert!(engine.can_attack(entity));
        assert!(!engine.can_use_skill(entity));
    }

    #[test]
    fn test_sc_hiding_hidden_from_attacks() {
        let mut engine = StatusChangeEngine::new();
        let entity = EntityId(1);
        assert!(!engine.is_hidden_from_attacks(entity));
        engine.apply_sc(entity, ScType::Hide, 1, 0, 30000);
        assert!(engine.is_hidden_from_attacks(entity));
    }

    // --- CC broken by damage ---

    #[test]
    fn test_sc_freeze_broken_by_damage() {
        let mut engine = StatusChangeEngine::new();
        let entity = EntityId(1);
        engine.apply_sc(entity, ScType::Freeze, 1, 0, 30000);
        assert!(engine.has_sc(entity, ScType::Freeze));
        let broken = engine.break_cc_on_damage(entity);
        assert!(broken.contains(&ScType::Freeze));
        assert!(!engine.has_sc(entity, ScType::Freeze));
    }

    #[test]
    fn test_sc_stone_broken_by_damage() {
        let mut engine = StatusChangeEngine::new();
        let entity = EntityId(1);
        engine.apply_sc(entity, ScType::Stone, 1, 0, 30000);
        let broken = engine.break_cc_on_damage(entity);
        assert!(broken.contains(&ScType::Stone));
        assert!(!engine.has_sc(entity, ScType::Stone));
    }

    // --- Poison DoT tick ---

    #[test]
    fn test_sc_poison_dot_tick() {
        let mut engine = StatusChangeEngine::new();
        let entity = EntityId(1);
        engine.apply_sc(entity, ScType::Poison, 5, 0, 60000);
        // Poison: -10 HP per level per tick = -50 per tick
        let (_expired, dots) = engine.tick(1000);
        assert_eq!(dots, vec![(entity, -50)]);
        // After one second, still active (60000ms duration)
        assert!(engine.has_sc(entity, ScType::Poison));
    }

    // --- Damage modification ---

    #[test]
    fn test_sc_steelbody_reduces_damage() {
        let mut engine = StatusChangeEngine::new();
        let target = EntityId(1);
        engine.apply_sc(target, ScType::SteelBody, 1, 0, 60000);
        let result = engine.modify_damage(target, 100);
        assert_eq!(result.final_damage, 10); // 100 / 10
        assert!(!result.blocked);
    }

    #[test]
    fn test_sc_steelbody_min_damage_1() {
        let mut engine = StatusChangeEngine::new();
        let target = EntityId(1);
        engine.apply_sc(target, ScType::SteelBody, 1, 0, 60000);
        let result = engine.modify_damage(target, 5);
        assert_eq!(result.final_damage, 1); // min 1
    }

    #[test]
    fn test_sc_lex_aeterna_doubles_and_consumes() {
        let mut engine = StatusChangeEngine::new();
        let target = EntityId(1);
        engine.apply_sc(target, ScType::Aeterna, 1, 0, 60000);
        let result = engine.modify_damage(target, 100);
        assert_eq!(result.final_damage, 200);
        assert!(result.aeterna_consumed);
        assert!(!engine.has_sc(target, ScType::Aeterna)); // consumed
    }

    #[test]
    fn test_sc_kyrie_absorbs_damage() {
        let mut engine = StatusChangeEngine::new();
        let target = EntityId(1);
        // Kyrie: val1 = 500 barrier HP, level = 3 hits
        engine.apply_sc(target, ScType::Kyrie, 3, 500, 60000);
        let result = engine.modify_damage(target, 200);
        assert_eq!(result.final_damage, 0);
        assert_eq!(result.barrier_absorbed, 200);
        assert!(!result.barrier_consumed); // 300 HP left, hits still > 0
        assert!(engine.has_sc(target, ScType::Kyrie));
    }

    #[test]
    fn test_sc_kyrie_consumed_when_empty() {
        let mut engine = StatusChangeEngine::new();
        let target = EntityId(1);
        engine.apply_sc(target, ScType::Kyrie, 1, 100, 60000); // 100 HP barrier, 1 hit
        let result = engine.modify_damage(target, 200);
        assert_eq!(result.final_damage, 100); // 200 - 100 absorbed
        assert_eq!(result.barrier_absorbed, 100);
        assert!(result.barrier_consumed);
        assert!(!engine.has_sc(target, ScType::Kyrie));
    }

    // --- Bonus effects ---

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
    fn test_sc_to_bonuses_assumptio() {
        let bonuses = sc_to_bonuses(ScType::Assumptio, 1, 10);
        assert_eq!(bonuses, vec![BonusEffect::Def(500)]); // 10 * 50
    }

    #[test]
    fn test_recalculate_status_applies_bonuses() {
        let mut engine = StatusChangeEngine::new();
        let mut player = test_player();
        player.trait_stats = crate::TraitStats {
            str: 50,
            agi: 50,
            vit: 50,
            int: 50,
            dex: 50,
            luk: 50,
            ..Default::default()
        };
        engine.apply_sc(player.entity_id, ScType::StrUp, 5, 0, 60000); // +15 STR
        engine.apply_sc(player.entity_id, ScType::AgiUp, 3, 0, 60000); // +9 AGI
        engine.recalculate_status(&mut player);
        assert_eq!(player.trait_stats.str, 65); // 50 + 15
        assert_eq!(player.trait_stats.agi, 59); // 50 + 9
    }

    // --- Packet builder ---

    #[test]
    fn test_build_zc_msg_state_change_body() {
        let body = build_zc_msg_state_change_body(StateChangePacketParams {
            sc_type: ScType::Freeze,
            target_id: EntityId(42),
            started: true,
            duration_ms: 30000,
            remaining_ms: 30000,
            val1: 0,
            val2: 0,
            val3: 0,
        });
        // Expected: type(2)=6, targetId(4)=42, state(1)=1, duration(4)=30000,
        // remaining(4)=30000, val1(4)=0, val2(4)=0, val3(4)=0
        assert_eq!(body.len(), 27);
        let sc_type_from_bytes = u16::from_le_bytes([body[0], body[1]]);
        let sc_type_id: u16 = match ScType::Freeze {
            ScType::Freeze => 1,
            _ => 0,
        };
        assert_eq!(sc_type_from_bytes, sc_type_id);
        let state = body[6];
        assert_eq!(state, 1); // started
    }
}
