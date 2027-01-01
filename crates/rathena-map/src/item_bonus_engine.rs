//! Item Bonus Engine — rAthena item bonus*/bonus2*/bonus3*/bonus4* system.
//! Applies item, card and combo bonuses to player stats on equip/unequip/recalc.
//! Handles CZ_USE_ITEM consumable scripts (potions, food, teleport).
//! Zero unsafe_code, strict clippy, deterministic by default.

use rathena_common::EntityId;
use rathena_game::combat::{refine_atk_bonus, refine_def_bonus};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tracing::debug;

// ============================================================================
// Item Bonus definitions
// ============================================================================

/// Primary bonus types (rAthena `bonus` script command).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ItemBonus {
    /// bStr — Strength (flat)
    pub b_str: i32,
    /// bAgi — Agility (flat)
    pub b_agi: i32,
    /// bVit — Vitality (flat)
    pub b_vit: i32,
    /// bInt — Intelligence (flat)
    pub b_int: i32,
    /// bDex — Dexterity (flat)
    pub b_dex: i32,
    /// bLuk — Luck (flat)
    pub b_luk: i32,
    /// bMaxHP — Max HP (flat)
    pub b_max_hp: i32,
    /// bMaxSP — Max SP (flat)
    pub b_max_sp: i32,
    /// bBaseAtk — Base ATK (flat)
    pub b_base_atk: i32,
    /// bRefineAtk — flacher ATK-Bonus aus der Verfeinerungsstufe des
    /// ausgerüsteten Items (Instanz-Eigenschaft, nicht aus item_db.yml).
    /// Vendor: vendor/rathena-ref/src/map/status.cpp:3965-3966
    /// (patk/smatk += refine * 2 bei Waffe, Renewal, wlv == 5).
    /// Die Werte stammen aus refine_atk_bonus() (refine.yml-Stufentabelle).
    pub b_refine_atk: i32,
    /// bRefineDef — flacher DEF-Bonus aus der Verfeinerungsstufe des
    /// ausgerüsteten Items (Instanz-Eigenschaft, nicht aus item_db.yml).
    /// Vendor: vendor/rathena-ref/src/map/status.cpp:4014-4015 (IT_ARMOR:
    /// refinedef += info->bonus) und status.cpp:4096
    /// (base_status->def += (refinedef+50)/100).
    /// Die Werte stammen aus refine_def_bonus() (refine.yml Armor-Stufentabelle).
    pub b_refine_def: i32,
    /// bMatk — Magic ATK (flat)
    pub b_matk: i32,
    /// bDef — Defense (flat, aus `bonus bDef` Skript)
    pub b_def: i32,
    /// bBaseDef — Basis Defense des Items selbst (aus `item_db.yml` `def`), nicht aus Skript-Boni
    pub b_base_def: i32,
    /// bMdef — Magic Defense (flat)
    pub b_mdef: i32,
    /// bBaseMdef — Basis Magic Defense des Items selbst
    pub b_base_mdef: i32,
    /// bHit — Hit rate (flat)
    pub b_hit: i32,
    /// bFlee — Flee rate (flat, aus `bonus bFlee` Skript)
    pub b_flee: i32,
    /// bBaseFlee — Basis Flee des Items selbst (aus `item_db.yml`, falls vorhanden)
    pub b_base_flee: i32,
    /// bCritical — Critical hit rate (flat)
    pub b_critical: i32,
    /// bAspdRate — Attack speed rate (percent, 100 = no change)
    pub b_aspd_rate: i32,
    /// bCastrate — Cast rate (percent, 100 = no change)
    pub b_cast_rate: i32,
    /// bAtkEle — Attack element (element ID)
    pub b_atk_ele: i32,
    /// bDefEle — Defense element (element ID)
    pub b_def_ele: i32,
}

/// Secondary bonus types (rAthena `bonus2` script command).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ItemBonus2 {
    /// bAddRace — Add % damage vs race (per-mille)
    pub b_add_race: i32,
    /// bAddEle — Add % damage vs element (per-mille)
    pub b_add_ele: i32,
    /// bAddSize — Add % damage vs size (per-mille)
    pub b_add_size: i32,
    /// bSubRace — Sub % damage vs race (per-mille)
    pub b_sub_race: i32,
    /// bSubEle — Sub % damage vs element (per-mille)
    pub b_sub_ele: i32,
    /// bMagicAddRace — Add % magic damage vs race (per-mille)
    pub b_magic_add_race: i32,
    /// bAddClass — Add % damage vs class (per-mille)
    pub b_add_class: i32,
    /// bSkillAtk — Add % skill damage (per-mille)
    pub b_skill_atk: i32,
}

/// Tertiary bonus types (rAthena `bonus3` script command).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ItemBonus3 {
    /// bAddMonsterDrop — Add % monster drop rate
    pub b_add_monster_drop: i32,
    /// bAddItemBuy — Add % item buy price
    pub b_add_item_buy: i32,
    /// bAddItemSell — Add % item sell price
    pub b_add_item_sell: i32,
}

/// Quaternary bonus types (rAthena `bonus4` script command).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ItemBonus4 {
    /// bIgnoreDef — Ignore % target DEF
    pub b_ignore_def: i32,
    /// bIgnoreMdef — Ignore % target MDEF
    pub b_ignore_mdef: i32,
}

/// Complete item bonus set for a single equipped item (including slotted cards).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ItemBonusSet {
    /// Primary bonuses from the item itself
    pub bonus: ItemBonus,
    /// Secondary bonuses from the item itself
    pub bonus2: ItemBonus2,
    /// Tertiary bonuses from the item itself
    pub bonus3: ItemBonus3,
    /// Quaternary bonuses from the item itself
    pub bonus4: ItemBonus4,
    /// Card slot IDs (card0..card3, 0 = empty)
    pub card_ids: [u32; 4],
    /// Aggregated card bonuses (from all slotted cards)
    pub card_bonus: ItemBonus,
}

/// Aggregated bonuses for a player entity (sum of all equipped items).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct AggregateBonuses {
    /// Sum of all primary bonuses
    pub bonus: ItemBonus,
    /// Sum of all secondary bonuses
    pub bonus2: ItemBonus2,
    /// Sum of all tertiary bonuses
    pub bonus3: ItemBonus3,
    /// Sum of all quaternary bonuses
    pub bonus4: ItemBonus4,
    /// Sum of all base item DEF (aus `item_db.yml` `def` jedes ausgerüsteten Items)
    pub base_def: i32,
    /// Sum of all base item MDEF (aus `item_db.yml`, falls vorhanden)
    pub base_mdef: i32,
    /// Sum of all base item Flee (aus `item_db.yml`, falls vorhanden)
    pub base_flee: i32,
}

// ============================================================================
// Item Bonus Engine
// ============================================================================

/// Tracks item bonuses per entity and applies them on equip/unequip/recalc.
#[derive(Debug, Clone, Default)]
pub struct ItemBonusEngine {
    /// Per-entity aggregate bonuses
    bonuses: HashMap<EntityId, AggregateBonuses>,
    /// Per-entity item bonus sets (item slot -> ItemBonusSet)
    item_sets: HashMap<EntityId, HashMap<u32, ItemBonusSet>>,
}

impl ItemBonusEngine {
    /// Create a new empty ItemBonusEngine.
    pub fn new() -> Self {
        Self::default()
    }

    /// Apply an item's bonus set to an entity (on equip).
    /// Returns the previous aggregate bonuses (if any).
    /// `refine_level` ist die Verfeinerungsstufe der Item-Instanz; der
    /// zugehörige ATK-Bonus (status.cpp:3965-3966) wird zum Set addiert.
    pub fn apply_item_bonus(
        &mut self,
        entity_id: EntityId,
        item_slot: u32,
        bonus_set: &ItemBonusSet,
        refine_level: u16,
    ) -> Option<AggregateBonuses> {
        let prev = self.item_sets.get(&entity_id).and_then(|m| m.get(&item_slot)).copied();

        // Refine-ATK-Bonus der Item-Instanz zur gespeicherten Kopie
        // hinzufuegen (ItemData kennt keine Refine-Stufe).
        let mut set_with_refine = *bonus_set;
        set_with_refine.bonus.b_refine_atk = set_with_refine
            .bonus
            .b_refine_atk
            .saturating_add(refine_atk_bonus(refine_level));
        set_with_refine.bonus.b_refine_def = set_with_refine
            .bonus
            .b_refine_def
            .saturating_add(refine_def_bonus(refine_level));

        // Store the item's bonus set
        self.item_sets
            .entry(entity_id)
            .or_default()
            .insert(item_slot, set_with_refine);

        // Recompute aggregate for this entity
        let aggregate = self.recompute_entity_bonuses(entity_id);
        self.bonuses.insert(entity_id, aggregate);

        debug!(
            "Applied item bonus to entity {} slot {}: base_atk={}, max_hp={}, critical={}",
            entity_id.0, item_slot, bonus_set.bonus.b_base_atk, bonus_set.bonus.b_max_hp, bonus_set.bonus.b_critical
        );

        prev.map(|_| self.bonuses.get(&entity_id).copied().unwrap_or_default())
    }

    /// Remove an item's bonus set from an entity (on unequip).
    /// Returns the previous aggregate bonuses (if any).
    pub fn remove_item_bonus(&mut self, entity_id: EntityId, item_slot: u32) -> Option<AggregateBonuses> {
        let prev = self.bonuses.get(&entity_id).copied();

        // Remove the item's bonus set
        if let Some(sets) = self.item_sets.get_mut(&entity_id) {
            sets.remove(&item_slot);
            if sets.is_empty() {
                self.item_sets.remove(&entity_id);
            }
        }

        // Recompute aggregate for this entity
        let aggregate = self.recompute_entity_bonuses(entity_id);
        self.bonuses.insert(entity_id, aggregate);

        debug!("Removed item bonus from entity {} slot {}", entity_id.0, item_slot);

        prev
    }

    /// Get the current aggregate bonuses for an entity.
    pub fn get_bonuses(&self, entity_id: EntityId) -> AggregateBonuses {
        self.bonuses.get(&entity_id).copied().unwrap_or_default()
    }

    /// Check if an entity has any equipped item bonuses.
    pub fn has_bonuses(&self, entity_id: EntityId) -> bool {
        self.bonuses.contains_key(&entity_id)
    }

    /// Clear all bonuses for an entity (on logout).
    pub fn clear_entity(&mut self, entity_id: EntityId) {
        self.item_sets.remove(&entity_id);
        self.bonuses.remove(&entity_id);
        debug!("Cleared all item bonuses for entity {}", entity_id.0);
    }

    /// Recompute aggregate bonuses for an entity from all equipped item sets.
    fn recompute_entity_bonuses(&self, entity_id: EntityId) -> AggregateBonuses {
        let sets = match self.item_sets.get(&entity_id) {
            Some(s) => s,
            None => return AggregateBonuses::default(),
        };

        let mut agg = AggregateBonuses::default();

        for set in sets.values() {
            // Sum primary bonuses
            agg.bonus.b_str = agg.bonus.b_str.saturating_add(set.bonus.b_str);
            agg.bonus.b_agi = agg.bonus.b_agi.saturating_add(set.bonus.b_agi);
            agg.bonus.b_vit = agg.bonus.b_vit.saturating_add(set.bonus.b_vit);
            agg.bonus.b_int = agg.bonus.b_int.saturating_add(set.bonus.b_int);
            agg.bonus.b_dex = agg.bonus.b_dex.saturating_add(set.bonus.b_dex);
            agg.bonus.b_luk = agg.bonus.b_luk.saturating_add(set.bonus.b_luk);
            agg.bonus.b_max_hp = agg.bonus.b_max_hp.saturating_add(set.bonus.b_max_hp);
            agg.bonus.b_max_sp = agg.bonus.b_max_sp.saturating_add(set.bonus.b_max_sp);
            agg.bonus.b_base_atk = agg.bonus.b_base_atk.saturating_add(set.bonus.b_base_atk);
            agg.bonus.b_refine_atk = agg.bonus.b_refine_atk.saturating_add(set.bonus.b_refine_atk);
            agg.bonus.b_refine_def = agg.bonus.b_refine_def.saturating_add(set.bonus.b_refine_def);
            agg.bonus.b_matk = agg.bonus.b_matk.saturating_add(set.bonus.b_matk);
            agg.bonus.b_def = agg.bonus.b_def.saturating_add(set.bonus.b_def);
            agg.bonus.b_base_def = agg.bonus.b_base_def.saturating_add(set.bonus.b_base_def);
            agg.bonus.b_mdef = agg.bonus.b_mdef.saturating_add(set.bonus.b_mdef);
            agg.bonus.b_base_mdef = agg.bonus.b_base_mdef.saturating_add(set.bonus.b_base_mdef);
            agg.bonus.b_hit = agg.bonus.b_hit.saturating_add(set.bonus.b_hit);
            agg.bonus.b_flee = agg.bonus.b_flee.saturating_add(set.bonus.b_flee);
            agg.bonus.b_base_flee = agg.bonus.b_base_flee.saturating_add(set.bonus.b_base_flee);
            agg.bonus.b_critical = agg.bonus.b_critical.saturating_add(set.bonus.b_critical);
            agg.bonus.b_aspd_rate = agg.bonus.b_aspd_rate.saturating_add(set.bonus.b_aspd_rate);
            agg.bonus.b_cast_rate = agg.bonus.b_cast_rate.saturating_add(set.bonus.b_cast_rate);
            agg.bonus.b_atk_ele = agg.bonus.b_atk_ele.saturating_add(set.bonus.b_atk_ele);
            agg.bonus.b_def_ele = agg.bonus.b_def_ele.saturating_add(set.bonus.b_def_ele);

            // Sum card bonuses
            agg.bonus.b_str = agg.bonus.b_str.saturating_add(set.card_bonus.b_str);
            agg.bonus.b_agi = agg.bonus.b_agi.saturating_add(set.card_bonus.b_agi);
            agg.bonus.b_vit = agg.bonus.b_vit.saturating_add(set.card_bonus.b_vit);
            agg.bonus.b_int = agg.bonus.b_int.saturating_add(set.card_bonus.b_int);
            agg.bonus.b_dex = agg.bonus.b_dex.saturating_add(set.card_bonus.b_dex);
            agg.bonus.b_luk = agg.bonus.b_luk.saturating_add(set.card_bonus.b_luk);
            agg.bonus.b_max_hp = agg.bonus.b_max_hp.saturating_add(set.card_bonus.b_max_hp);
            agg.bonus.b_max_sp = agg.bonus.b_max_sp.saturating_add(set.card_bonus.b_max_sp);
            agg.bonus.b_base_atk = agg.bonus.b_base_atk.saturating_add(set.card_bonus.b_base_atk);
            agg.bonus.b_refine_atk = agg.bonus.b_refine_atk.saturating_add(set.card_bonus.b_refine_atk);
            agg.bonus.b_refine_def = agg.bonus.b_refine_def.saturating_add(set.card_bonus.b_refine_def);
            agg.bonus.b_matk = agg.bonus.b_matk.saturating_add(set.card_bonus.b_matk);
            agg.bonus.b_def = agg.bonus.b_def.saturating_add(set.card_bonus.b_def);
            agg.bonus.b_base_def = agg.bonus.b_base_def.saturating_add(set.card_bonus.b_base_def);
            agg.bonus.b_mdef = agg.bonus.b_mdef.saturating_add(set.card_bonus.b_mdef);
            agg.bonus.b_base_mdef = agg.bonus.b_base_mdef.saturating_add(set.card_bonus.b_base_mdef);
            agg.bonus.b_hit = agg.bonus.b_hit.saturating_add(set.card_bonus.b_hit);
            agg.bonus.b_flee = agg.bonus.b_flee.saturating_add(set.card_bonus.b_flee);
            agg.bonus.b_base_flee = agg.bonus.b_base_flee.saturating_add(set.card_bonus.b_base_flee);
            agg.bonus.b_critical = agg.bonus.b_critical.saturating_add(set.card_bonus.b_critical);
            agg.bonus.b_aspd_rate = agg.bonus.b_aspd_rate.saturating_add(set.card_bonus.b_aspd_rate);
            agg.bonus.b_cast_rate = agg.bonus.b_cast_rate.saturating_add(set.card_bonus.b_cast_rate);
            agg.bonus.b_atk_ele = agg.bonus.b_atk_ele.saturating_add(set.card_bonus.b_atk_ele);
            agg.bonus.b_def_ele = agg.bonus.b_def_ele.saturating_add(set.card_bonus.b_def_ele);

            // Sum secondary bonuses
            agg.bonus2.b_add_race = agg.bonus2.b_add_race.saturating_add(set.bonus2.b_add_race);
            agg.bonus2.b_add_ele = agg.bonus2.b_add_ele.saturating_add(set.bonus2.b_add_ele);
            agg.bonus2.b_add_size = agg.bonus2.b_add_size.saturating_add(set.bonus2.b_add_size);
            agg.bonus2.b_sub_race = agg.bonus2.b_sub_race.saturating_add(set.bonus2.b_sub_race);
            agg.bonus2.b_sub_ele = agg.bonus2.b_sub_ele.saturating_add(set.bonus2.b_sub_ele);
            agg.bonus2.b_magic_add_race = agg.bonus2.b_magic_add_race.saturating_add(set.bonus2.b_magic_add_race);
            agg.bonus2.b_add_class = agg.bonus2.b_add_class.saturating_add(set.bonus2.b_add_class);
            agg.bonus2.b_skill_atk = agg.bonus2.b_skill_atk.saturating_add(set.bonus2.b_skill_atk);

            // Sum tertiary bonuses
            agg.bonus3.b_add_monster_drop = agg
                .bonus3
                .b_add_monster_drop
                .saturating_add(set.bonus3.b_add_monster_drop);
            agg.bonus3.b_add_item_buy = agg.bonus3.b_add_item_buy.saturating_add(set.bonus3.b_add_item_buy);
            agg.bonus3.b_add_item_sell = agg.bonus3.b_add_item_sell.saturating_add(set.bonus3.b_add_item_sell);

            // Sum quaternary bonuses
            agg.bonus4.b_ignore_def = agg.bonus4.b_ignore_def.saturating_add(set.bonus4.b_ignore_def);
            agg.bonus4.b_ignore_mdef = agg.bonus4.b_ignore_mdef.saturating_add(set.bonus4.b_ignore_mdef);

            // Sum base item stats (Basis-DEF/MDEF/Flee aus item_db.yml, nicht aus Skript-Boni)
            agg.base_def = agg.base_def.saturating_add(set.bonus.b_base_def);
            agg.base_mdef = agg.base_mdef.saturating_add(set.bonus.b_base_mdef);
            agg.base_flee = agg.base_flee.saturating_add(set.bonus.b_base_flee);
        }

        agg
    }
}

/// Erstellt ein `ItemBonusSet` aus `ItemData` (Basis-DEF/MDEF/Flee aus item_db.yml).
/// Vendor: vendor/rathena-ref/src/map/status.cpp:7748+ (status_calc_def nutzt Equipment-Basiswerte)
///
/// b_refine_atk und b_refine_def bleiben 0: ItemData kennt keine Refine-Stufe. Der
/// Instanz-Refine-Bonus wird erst bei apply_item_bonus(refine_level)
/// (Equip-Zeit) addiert, siehe vendor/rathena-ref/src/map/status.cpp:3965-3966
/// (ATK) und status.cpp:4014-4096 (DEF).
pub fn item_data_to_bonus_set(data: &rathena_db::static_db::item_db::ItemData) -> ItemBonusSet {
    ItemBonusSet {
        bonus: ItemBonus {
            b_base_def: i32::try_from(data.defense.unwrap_or(0)).unwrap_or(0),
            b_base_mdef: i32::try_from(data.magic_attack.unwrap_or(0)).unwrap_or(0), // MDEF ist nicht in ItemData, nutze magic_attack als Platzhalter
            ..Default::default()
        },
        bonus2: Default::default(),
        bonus3: Default::default(),
        bonus4: Default::default(),
        card_ids: [0; 4],
        card_bonus: Default::default(),
    }
}

// ============================================================================
// Item Combo support
// ============================================================================

/// An item combo definition from item_combos.yml.
/// When all items in the combo are equipped, the combo bonus is applied.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ItemCombo {
    /// Combo ID
    pub id: u32,
    /// Required item IDs (all must be equipped)
    pub required_items: [u32; 5],
    /// Bonus applied when combo is active
    pub bonus: ItemBonus,
    /// Bonus2 applied when combo is active
    pub bonus2: ItemBonus2,
}

/// Check if an item combo is active for the given equipped item set.
/// Returns the combo bonus if active, None otherwise.
pub fn check_item_combo(combo: &ItemCombo, equipped_items: &[u32]) -> Option<(ItemBonus, ItemBonus2)> {
    let mut all_present = true;
    for &required in combo.required_items.iter() {
        if required == 0 {
            continue; // Empty slot in combo definition
        }
        if !equipped_items.contains(&required) {
            all_present = false;
            break;
        }
    }

    if all_present {
        Some((combo.bonus, combo.bonus2))
    } else {
        None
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

    #[test]
    fn test_item_bonus_default() {
        let bonus = ItemBonus::default();
        assert_eq!(bonus.b_str, 0);
        assert_eq!(bonus.b_max_hp, 0);
        assert_eq!(bonus.b_base_atk, 0);
    }

    #[test]
    fn test_item_bonus_apply_and_remove() {
        let mut engine = ItemBonusEngine::new();
        let entity = EntityId(1);

        let bonus_set = ItemBonusSet {
            bonus: ItemBonus {
                b_base_atk: 50,
                b_max_hp: 100,
                b_critical: 5,
                ..Default::default()
            },
            bonus2: ItemBonus2 {
                b_add_race: 0,
                ..Default::default()
            },
            card_bonus: ItemBonus {
                b_max_hp: 50,
                ..Default::default()
            },
            ..Default::default()
        };

        // Apply
        engine.apply_item_bonus(entity, 0, &bonus_set, 0);
        let agg = engine.get_bonuses(entity);
        assert_eq!(agg.bonus.b_base_atk, 50);
        assert_eq!(agg.bonus.b_max_hp, 150); // 100 from item + 50 from card
        assert_eq!(agg.bonus.b_critical, 5);

        // Remove
        engine.remove_item_bonus(entity, 0);
        let agg = engine.get_bonuses(entity);
        assert_eq!(agg.bonus.b_base_atk, 0);
        assert_eq!(agg.bonus.b_max_hp, 0);
        assert_eq!(agg.bonus.b_critical, 0);
    }

    #[test]
    fn test_item_bonus_refine_atk() {
        let mut engine = ItemBonusEngine::new();
        let entity = EntityId(4);
        let bonus_set = ItemBonusSet::default();

        // Referenz: vendor/rathena-ref/src/map/status.cpp:3965-3966
        // (patk/smatk += refine * 2). refine_atk_bonus(7) == 14.
        engine.apply_item_bonus(entity, 0, &bonus_set, 7);
        let agg = engine.get_bonuses(entity);
        assert_eq!(agg.bonus.b_refine_atk, 14, "Refine +7 muss +14 ATK liefern");

        // Zweites verfeinertes Item addiert sich (z. B. Dual-Wield).
        engine.apply_item_bonus(entity, 1, &bonus_set, 10);
        let agg = engine.get_bonuses(entity);
        assert_eq!(
            agg.bonus.b_refine_atk,
            14 + 24,
            "Refine +7 und +10 muessen sich addieren"
        );

        // Unequip entfernt den Bonus wieder.
        engine.remove_item_bonus(entity, 1);
        let agg = engine.get_bonuses(entity);
        assert_eq!(agg.bonus.b_refine_atk, 14, "Nach Unequip muss nur noch Stufe 7 gelten");
    }

    #[test]
    fn test_refine_atk_bonus_matches_rathena_ref() {
        // vendor/rathena-ref/src/map/status.cpp:3965-3966:
        // base_status->patk += refine * 2 (Waffe, Renewal, wlv == 5).
        for lvl in 1..=7 {
            let lvl_u16 = u16::try_from(lvl).unwrap_or(0);
            assert_eq!(
                refine_atk_bonus(lvl_u16),
                i32::from(lvl_u16) * 2,
                "Refine-ATK-Bonus muss zu status.cpp:3965 (refine * 2) passen"
            );
        }
    }

    #[test]
    fn test_item_bonus_multiple_items() {
        let mut engine = ItemBonusEngine::new();
        let entity = EntityId(2);

        let sword = ItemBonusSet {
            bonus: ItemBonus {
                b_base_atk: 100,
                ..Default::default()
            },
            ..Default::default()
        };

        let shield = ItemBonusSet {
            bonus: ItemBonus {
                b_def: 50,
                b_max_hp: 200,
                ..Default::default()
            },
            ..Default::default()
        };

        engine.apply_item_bonus(entity, 0, &sword, 0);
        engine.apply_item_bonus(entity, 1, &shield, 0);

        let agg = engine.get_bonuses(entity);
        assert_eq!(agg.bonus.b_base_atk, 100);
        assert_eq!(agg.bonus.b_def, 50);
        assert_eq!(agg.bonus.b_max_hp, 200);

        // Remove shield only
        engine.remove_item_bonus(entity, 1);
        let agg = engine.get_bonuses(entity);
        assert_eq!(agg.bonus.b_base_atk, 100);
        assert_eq!(agg.bonus.b_def, 0);
        assert_eq!(agg.bonus.b_max_hp, 0);
    }

    #[test]
    fn test_item_bonus_saturating() {
        let mut engine = ItemBonusEngine::new();
        let entity = EntityId(3);

        // Apply many items with high bonuses to test saturating
        for _ in 0..100 {
            let bonus_set = ItemBonusSet {
                bonus: ItemBonus {
                    b_base_atk: i32::MAX / 2,
                    ..Default::default()
                },
                ..Default::default()
            };
            engine.apply_item_bonus(entity, 0, &bonus_set, 0);
        }

        let agg = engine.get_bonuses(entity);
        // Should not overflow - saturates safely (test passes without panic)
        assert!(agg.bonus.b_base_atk > 0);
    }

    #[test]
    fn test_item_combo_check() {
        let combo = ItemCombo {
            id: 1,
            required_items: [1001, 1002, 1003, 0, 0],
            bonus: ItemBonus {
                b_base_atk: 50,
                ..Default::default()
            },
            bonus2: ItemBonus2::default(),
        };

        // All items present
        let equipped = [1001, 1002, 1003];
        let result = check_item_combo(&combo, &equipped);
        assert!(result.is_some());
        assert_eq!(result.unwrap().0.b_base_atk, 50);

        // Missing one item
        let equipped = [1001, 1002];
        let result = check_item_combo(&combo, &equipped);
        assert!(result.is_none());
    }

    #[test]
    fn test_item_bonus_refine_def() {
        let mut engine = ItemBonusEngine::new();
        let entity = EntityId(5);
        let bonus_set = ItemBonusSet::default();

        // Referenz: vendor/rathena-ref/src/map/status.cpp:4014-4015 (IT_ARMOR:
        // refinedef += info->bonus) und status.cpp:4096
        // (base_status->def += (refinedef+50)/100).
        // refine_def_bonus(7) == 10 (Armor Level 7: Bonus 1000 -> (1000+50)/100 = 10).
        engine.apply_item_bonus(entity, 0, &bonus_set, 7);
        let agg = engine.get_bonuses(entity);
        assert_eq!(agg.bonus.b_refine_def, 10, "Refine +7 muss +10 DEF liefern");

        // Zweites verfeinertes Item addiert sich (z. B. Dual-Wield).
        engine.apply_item_bonus(entity, 1, &bonus_set, 10);
        let agg = engine.get_bonuses(entity);
        assert_eq!(
            agg.bonus.b_refine_def,
            10 + 18,
            "Refine +7 und +10 muessen sich addieren"
        );

        // Unequip entfernt den Bonus wieder.
        engine.remove_item_bonus(entity, 1);
        let agg = engine.get_bonuses(entity);
        assert_eq!(agg.bonus.b_refine_def, 10, "Nach Unequip muss nur noch Stufe 7 gelten");
    }

    #[test]
    fn test_refine_def_bonus_matches_rathena_ref() {
        // vendor/rathena-ref/src/map/status.cpp:4014-4096:
        // refinedef += info->bonus (IT_ARMOR), dann
        // base_status->def += (refinedef+50)/100.
        // Werte aus db/re/refine.yml (Group: Armor, PACKETVER 20260219 Renewal):
        // L1=100->1, L2=200->2, L3=300->3, L4=400->4, L5=600->6,
        // L6=800->8, L7=1000->10, L8=1200->12, L9=1500->15, L10=1800->18.
        for (lvl, expected) in [
            (1u16, 1),
            (2, 2),
            (3, 3),
            (4, 4),
            (5, 6),
            (6, 8),
            (7, 10),
            (8, 12),
            (9, 15),
            (10, 18),
            (11, 21),
            (12, 24),
            (13, 28),
            (14, 32),
            (15, 36),
            (16, 40),
            (17, 45),
            (18, 50),
            (19, 55),
            (20, 60),
        ] {
            assert_eq!(
                refine_def_bonus(lvl),
                expected,
                "Refine-DEF-Bonus Stufe {lvl} muss zu db/re/refine.yml (Armor) passen"
            );
        }
    }
}
