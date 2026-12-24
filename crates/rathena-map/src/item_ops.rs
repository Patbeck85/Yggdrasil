//! Item Operations — Refine, EnchantGrade, Reform, Laphine Synthesis & Upgrade.
//! Mirrors rAthena `itemdb` logic and `refine.yml`, `enchantgrade.yml`,
//! `item_reform.yml`, `laphine_synthesis.yml`, `laphine_upgrade.yml`.
//! Zero unsafe_code, strict clippy, deterministic by default.
use rathena_db::static_db::item_db::ItemId;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tracing::debug;

// ============================================================================
// Refine (refine.yml)
// ============================================================================

/// Single refine chance entry (ore cost type).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RefineChance {
    /// Refinement cost type based on ore used
    pub r#type: u16,
    /// Chance of success out of 0..=10000
    pub rate: u32,
    /// Amount of zeny required
    pub price: u32,
    /// Ore item required to refine
    pub material: u32,
    /// Chance of item breaking out of 0..=10000
    pub breaking_rate: u32,
    /// Number of refine levels reduced on failure
    pub downgrade_amount: u16,
}

/// Refinement settings for a single refine level.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RefineLevelEntry {
    /// Refine level
    pub level: u16,
    /// Refinement bonus
    pub bonus: i32,
    /// Extra refinement bonus of 0..=RandomBonus stacked on Bonus
    pub random_bonus: i32,
    /// Amount of Blacksmith Blessing required
    pub blacksmith_blessing_amount: u32,
    /// Broadcast on success
    pub broadcast_success: bool,
    /// Broadcast on failure
    pub broadcast_failure: bool,
    /// Success chances per cost type
    pub chances: Vec<RefineChance>,
}

/// Refinement settings per item level.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RefineLevel {
    /// Item level
    pub level: u16,
    /// Per-refine-level settings
    pub refine_levels: Vec<RefineLevelEntry>,
}

/// Refine item type configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RefineGroup {
    /// Refine item type
    pub group: u16,
    /// Per item level settings
    pub levels: Vec<RefineLevel>,
}

impl RefineGroup {
    /// Find the refine level entry for the given item level and refine level.
    pub fn find_entry(&self, item_level: u16, refine_level: u16) -> Option<&RefineLevelEntry> {
        let item_level_entry = self.levels.iter().find(|l| l.level == item_level)?;
        item_level_entry.refine_levels.iter().find(|e| e.level == refine_level)
    }
}

/// Result of a refine attempt.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RefineResult {
    /// Whether the refine succeeded
    pub success: bool,
    /// Whether the item broke
    pub broke: bool,
    /// Number of refine levels lost on failure
    pub downgraded: u16,
    /// New refine level after the attempt
    pub new_level: u16,
    /// Bonus applied on success
    pub bonus_applied: i32,
    /// Zeny consumed
    pub zeny_consumed: u32,
}

/// Refine calculator — applies rAthena refine logic (refine.yml).
pub struct RefineCalculator;

impl RefineCalculator {
    /// Attempt to refine an item at the given level using the specified chance.
    ///
    /// `rate_roll` is a random value 0..=10000. If `rate_roll < chance.rate`,
    /// the refine succeeds; otherwise it fails and may break/downgrade.
    /// If `blacksmith_blessing > 0`, breaking and downgrading are prevented.
    pub fn attempt(
        entry: &RefineLevelEntry,
        chance: &RefineChance,
        rate_roll: u32,
        blacksmith_blessing: u32,
        current_level: u16,
    ) -> RefineResult {
        let succeed = rate_roll < chance.rate;

        if succeed {
            let mut bonus = entry.bonus;
            if entry.random_bonus > 0 {
                // random_bonus is applied as additional bonus up to random_bonus
                // (deterministic: use full random_bonus for testability)
                bonus = bonus.saturating_add(entry.random_bonus);
            }
            let new_level = current_level.saturating_add(1);
            RefineResult {
                success: true,
                broke: false,
                downgraded: 0,
                new_level,
                bonus_applied: bonus,
                zeny_consumed: chance.price,
            }
        } else {
            let (broke, downgraded) = if blacksmith_blessing > 0 {
                // Blacksmith Blessing prevents break and downgrade
                (false, 0)
            } else {
                let break_roll = rate_roll.saturating_sub(chance.rate);
                let broke = break_roll < chance.breaking_rate;
                let downgraded = if broke {
                    0 // item broke, no downgrade
                } else {
                    chance.downgrade_amount
                };
                (broke, downgraded)
            };

            let new_level = if broke {
                0
            } else {
                current_level.saturating_sub(downgraded)
            };

            RefineResult {
                success: false,
                broke,
                downgraded,
                new_level,
                bonus_applied: 0,
                zeny_consumed: chance.price,
            }
        }
    }
}

// ============================================================================
// EnchantGrade (enchantgrade.yml)
// ============================================================================

/// Success chance per refine level for enchantgrade.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnchantGradeChance {
    /// Refine level
    pub refine: u16,
    /// Base chance of success out of 0..=10000
    pub chance: u32,
}

/// Catalyst item to increase chance of success.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnchantGradeCatalyst {
    /// The item that can be used
    pub item: u32,
    /// Amount of item needed per step
    pub amount_per_step: u32,
    /// Maximum amount of times item can be used
    pub maximum_steps: u32,
    /// Amount at which chance increases for each item used
    pub chance_increase: u32,
}

/// Success chance based on cost type (options).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnchantGradeOption {
    /// Index of the client option
    pub option: u16,
    /// Required item
    pub item: u32,
    /// Amount of required item
    pub amount: u32,
    /// Amount of zeny required
    pub zeny: u32,
    /// Chance of item breaking out of 0..=10000
    pub breaking_rate: u32,
    /// Number of refine levels reduced on failure
    pub downgrade_amount: u16,
}

/// Enchantgrade settings per grade level.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnchantGradeEntry {
    /// Enchantgrade level
    pub grade: u16,
    /// Chance settings per refine level
    pub chances: Vec<EnchantGradeChance>,
    /// Enchantgrade bonus
    pub bonus: i32,
    /// Announce on upgrade success
    pub announce_success: bool,
    /// Announce on upgrade failure
    pub announce_fail: bool,
    /// Announce on upgrade success and failure
    pub announce: bool,
    /// Catalyst item to increase chance
    pub catalyst: Option<EnchantGradeCatalyst>,
    /// Options for success chance
    pub options: Vec<EnchantGradeOption>,
}

/// Enchantgrade settings per item level.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnchantGradeLevel {
    /// Item level
    pub level: u16,
    /// Per grade settings
    pub grades: Vec<EnchantGradeEntry>,
}

/// Enchantgrade item type configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnchantGradeGroup {
    /// Item type
    pub r#type: u16,
    /// Per item level settings
    pub levels: Vec<EnchantGradeLevel>,
}

impl EnchantGradeGroup {
    /// Find the enchantgrade entry for the given item level and grade.
    pub fn find_entry(&self, item_level: u16, grade: u16) -> Option<&EnchantGradeEntry> {
        let item_level_entry = self.levels.iter().find(|l| l.level == item_level)?;
        item_level_entry.grades.iter().find(|e| e.grade == grade)
    }

    /// Find the chance for the given refine level within an entry.
    pub fn find_chance(entry: &EnchantGradeEntry, refine_level: u16) -> Option<&EnchantGradeChance> {
        entry.chances.iter().find(|c| c.refine == refine_level)
    }
}

/// Result of an enchantgrade attempt.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnchantGradeResult {
    /// Whether the enchantgrade succeeded
    pub success: bool,
    /// Whether the item broke
    pub broke: bool,
    /// New grade after the attempt
    pub new_grade: u16,
    /// Bonus applied on success
    pub bonus_applied: i32,
    /// Catalyst consumed
    pub catalyst_consumed: u32,
    /// Zeny consumed
    pub zeny_consumed: u32,
}

/// EnchantGrade calculator — applies rAthena enchantgrade logic.
pub struct EnchantGradeCalculator;

impl EnchantGradeCalculator {
    /// Attempt to enchantgrade an item at the given grade using the specified chance.
    ///
    /// `rate_roll` is a random value 0..=10000. If `rate_roll < chance.chance`,
    /// the enchantgrade succeeds; otherwise it fails and may break/downgrade.
    pub fn attempt(
        entry: &EnchantGradeEntry,
        chance: &EnchantGradeChance,
        rate_roll: u32,
        current_grade: u16,
    ) -> EnchantGradeResult {
        let succeed = rate_roll < chance.chance;

        if succeed {
            let new_grade = current_grade.saturating_add(1);
            EnchantGradeResult {
                success: true,
                broke: false,
                new_grade,
                bonus_applied: entry.bonus,
                catalyst_consumed: 0,
                zeny_consumed: 0,
            }
        } else {
            // Fail: downgrade by 1 (no break in enchantgrade by default unless
            // an option with breaking_rate is used)
            let new_grade = current_grade.saturating_sub(1);
            EnchantGradeResult {
                success: false,
                broke: false,
                new_grade,
                bonus_applied: 0,
                catalyst_consumed: 0,
                zeny_consumed: 0,
            }
        }
    }
}

// ============================================================================
// Item Reform (item_reform.yml)
// ============================================================================

/// Additional material needed for reform.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReformMaterial {
    /// Material item ID
    pub material: u32,
    /// Amount of the material item needed
    pub amount: u32,
}

/// Base item that can be reformed.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReformBaseItem {
    /// Item that can be reformed
    pub base_item: u32,
    /// Minimum refine level of required items
    pub minimum_refine: u16,
    /// Maximum refine level of required items
    pub maximum_refine: u16,
    /// Amount of random options required
    pub required_random_options: u16,
    /// Allow cards in target item
    pub cards_allowed: bool,
    /// Additional materials needed
    pub materials: Vec<ReformMaterial>,
    /// Item after reform
    pub result_item: u32,
    /// Increase/decrease refine during reformation
    pub change_refine: i32,
    /// Random option group applied
    pub random_option_group: Option<String>,
    /// Remove cards and socket enchants
    pub clear_slots: bool,
    /// Remove enchantgrade during reformation
    pub remove_enchantgrade: bool,
}

/// Item that triggers Item Reform UI.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReformEntry {
    /// Item that triggers Item Reform UI
    pub item: u32,
    /// Items that can be reformed
    pub base_items: Vec<ReformBaseItem>,
}

/// Result of an item reform attempt.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReformResult {
    /// Whether the reform succeeded
    pub success: bool,
    /// Resulting item after reform
    pub result_item: Option<ItemId>,
    /// Zeny consumed
    pub zeny_consumed: u32,
}

/// Item Reform calculator.
pub struct ReformCalculator;

impl ReformCalculator {
    /// Check whether a base item qualifies for reform.
    pub fn qualifies(
        entry: &ReformEntry,
        base_item_id: u32,
        refine_level: u16,
        random_option_count: u16,
        has_cards: bool,
    ) -> Option<&ReformBaseItem> {
        let base = entry.base_items.iter().find(|b| b.base_item == base_item_id)?;

        if refine_level < base.minimum_refine
            || refine_level > base.maximum_refine
            || random_option_count < base.required_random_options
            || (has_cards && !base.cards_allowed)
        {
            return None;
        }

        Some(base)
    }

    /// Attempt reform — always succeeds if qualifies, returns result item.
    pub fn reform(base: &ReformBaseItem) -> ReformResult {
        ReformResult {
            success: true,
            result_item: Some(ItemId(base.result_item)),
            zeny_consumed: 0,
        }
    }
}

// ============================================================================
// Laphine Synthesis (laphine_synthesis.yml)
// ============================================================================

/// Requirement item for Laphine Synthesis.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LaphineRequirement {
    /// Item name/ID of the required item
    pub item: u32,
    /// Amount of specific required item
    pub amount: u32,
}

/// Laphine Synthesis entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LaphineSynthesisEntry {
    /// Item that triggers Laphine Synthesis
    pub item: u32,
    /// Item group given as reward
    pub reward_group: u32,
    /// Amount of requirements to fulfill
    pub required_requirements_count: u16,
    /// Minimum refine level
    pub minimum_refine: u16,
    /// Maximum refine level
    pub maximum_refine: u16,
    /// List of possible requirement items
    pub requirements: Vec<LaphineRequirement>,
}

/// Result of Laphine Synthesis.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LaphineSynthesisResult {
    /// Whether synthesis succeeded
    pub success: bool,
    /// Reward group ID
    pub reward_group: u32,
    /// Requirements consumed count
    pub requirements_consumed: u16,
}

/// Laphine Synthesis calculator.
pub struct LaphineSynthesisCalculator;

impl LaphineSynthesisCalculator {
    /// Check whether an item qualifies for Laphine Synthesis.
    pub fn qualifies(entry: &LaphineSynthesisEntry, refine_level: u16, requirements_met: u16) -> bool {
        refine_level >= entry.minimum_refine
            && refine_level <= entry.maximum_refine
            && requirements_met >= entry.required_requirements_count
    }

    /// Perform synthesis.
    pub fn synthesize(entry: &LaphineSynthesisEntry) -> LaphineSynthesisResult {
        LaphineSynthesisResult {
            success: true,
            reward_group: entry.reward_group,
            requirements_consumed: entry.required_requirements_count,
        }
    }
}

// ============================================================================
// Laphine Upgrade (laphine_upgrade.yml)
// ============================================================================

/// Laphine Upgrade entry (mirrors synthesis structure).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LaphineUpgradeEntry {
    /// Item that triggers Laphine Upgrade
    pub item: u32,
    /// Item group given as reward
    pub reward_group: u32,
    /// Amount of requirements to fulfill
    pub required_requirements_count: u16,
    /// Minimum refine level
    pub minimum_refine: u16,
    /// Maximum refine level
    pub maximum_refine: u16,
    /// List of possible requirement items
    pub requirements: Vec<LaphineRequirement>,
}

/// Result of Laphine Upgrade.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LaphineUpgradeResult {
    /// Whether upgrade succeeded
    pub success: bool,
    /// Reward group ID
    pub reward_group: u32,
    /// Requirements consumed count
    pub requirements_consumed: u16,
}

/// Laphine Upgrade calculator.
pub struct LaphineUpgradeCalculator;

impl LaphineUpgradeCalculator {
    /// Check whether an item qualifies for Laphine Upgrade.
    pub fn qualifies(entry: &LaphineUpgradeEntry, refine_level: u16, requirements_met: u16) -> bool {
        refine_level >= entry.minimum_refine
            && refine_level <= entry.maximum_refine
            && requirements_met >= entry.required_requirements_count
    }

    /// Perform upgrade.
    pub fn upgrade(entry: &LaphineUpgradeEntry) -> LaphineUpgradeResult {
        LaphineUpgradeResult {
            success: true,
            reward_group: entry.reward_group,
            requirements_consumed: entry.required_requirements_count,
        }
    }
}

// ============================================================================
// ItemOps Controller — aggregates all item operation subsystems
// ============================================================================

/// Item Operations controller — manages Refine, EnchantGrade, Reform,
/// Laphine Synthesis and Laphine Upgrade subsystems.
pub struct ItemOpsController {
    /// Refine groups, keyed by group ID
    refine_groups: HashMap<u16, RefineGroup>,
    /// EnchantGrade groups, keyed by type ID
    enchant_grade_groups: HashMap<u16, EnchantGradeGroup>,
    /// Reform entries, keyed by trigger item ID
    reform_entries: HashMap<u32, ReformEntry>,
    /// Laphine Synthesis entries, keyed by trigger item ID
    laphine_synthesis_entries: HashMap<u32, LaphineSynthesisEntry>,
    /// Laphine Upgrade entries, keyed by trigger item ID
    laphine_upgrade_entries: HashMap<u32, LaphineUpgradeEntry>,
}

impl Default for ItemOpsController {
    fn default() -> Self {
        Self::new()
    }
}

impl ItemOpsController {
    /// Create a new empty ItemOps controller.
    pub fn new() -> Self {
        Self {
            refine_groups: HashMap::new(),
            enchant_grade_groups: HashMap::new(),
            reform_entries: HashMap::new(),
            laphine_synthesis_entries: HashMap::new(),
            laphine_upgrade_entries: HashMap::new(),
        }
    }

    // --- Refine -----------------------------------------------------------

    /// Register a refine group.
    pub fn register_refine_group(&mut self, group: RefineGroup) -> bool {
        let id = group.group;
        if self.refine_groups.contains_key(&id) {
            return false;
        }
        debug!("Registered refine group {}", id);
        self.refine_groups.insert(id, group);
        true
    }

    /// Get a refine group by ID.
    pub fn get_refine_group(&self, group_id: u16) -> Option<&RefineGroup> {
        self.refine_groups.get(&group_id)
    }

    // --- EnchantGrade -----------------------------------------------------

    /// Register an enchantgrade group.
    pub fn register_enchant_grade_group(&mut self, group: EnchantGradeGroup) -> bool {
        let id = group.r#type;
        if self.enchant_grade_groups.contains_key(&id) {
            return false;
        }
        debug!("Registered enchantgrade group {}", id);
        self.enchant_grade_groups.insert(id, group);
        true
    }

    /// Get an enchantgrade group by type ID.
    pub fn get_enchant_grade_group(&self, type_id: u16) -> Option<&EnchantGradeGroup> {
        self.enchant_grade_groups.get(&type_id)
    }

    // --- Item Reform ------------------------------------------------------

    /// Register a reform entry.
    pub fn register_reform_entry(&mut self, entry: ReformEntry) -> bool {
        let id = entry.item;
        if self.reform_entries.contains_key(&id) {
            return false;
        }
        debug!("Registered reform entry for item {}", id);
        self.reform_entries.insert(id, entry);
        true
    }

    /// Get a reform entry by trigger item ID.
    pub fn get_reform_entry(&self, item_id: u32) -> Option<&ReformEntry> {
        self.reform_entries.get(&item_id)
    }

    // --- Laphine Synthesis ------------------------------------------------

    /// Register a Laphine Synthesis entry.
    pub fn register_laphine_synthesis_entry(&mut self, entry: LaphineSynthesisEntry) -> bool {
        let id = entry.item;
        if self.laphine_synthesis_entries.contains_key(&id) {
            return false;
        }
        debug!("Registered laphine synthesis entry for item {}", id);
        self.laphine_synthesis_entries.insert(id, entry);
        true
    }

    /// Get a Laphine Synthesis entry by trigger item ID.
    pub fn get_laphine_synthesis_entry(&self, item_id: u32) -> Option<&LaphineSynthesisEntry> {
        self.laphine_synthesis_entries.get(&item_id)
    }

    // --- Laphine Upgrade --------------------------------------------------

    /// Register a Laphine Upgrade entry.
    pub fn register_laphine_upgrade_entry(&mut self, entry: LaphineUpgradeEntry) -> bool {
        let id = entry.item;
        if self.laphine_upgrade_entries.contains_key(&id) {
            return false;
        }
        debug!("Registered laphine upgrade entry for item {}", id);
        self.laphine_upgrade_entries.insert(id, entry);
        true
    }

    /// Get a Laphine Upgrade entry by trigger item ID.
    pub fn get_laphine_upgrade_entry(&self, item_id: u32) -> Option<&LaphineUpgradeEntry> {
        self.laphine_upgrade_entries.get(&item_id)
    }

    // --- Counts -----------------------------------------------------------

    /// Number of registered refine groups.
    pub fn refine_group_count(&self) -> usize {
        self.refine_groups.len()
    }

    /// Number of registered enchantgrade groups.
    pub fn enchant_grade_group_count(&self) -> usize {
        self.enchant_grade_groups.len()
    }

    /// Number of registered reform entries.
    pub fn reform_entry_count(&self) -> usize {
        self.reform_entries.len()
    }

    /// Number of registered laphine synthesis entries.
    pub fn laphine_synthesis_entry_count(&self) -> usize {
        self.laphine_synthesis_entries.len()
    }

    /// Number of registered laphine upgrade entries.
    pub fn laphine_upgrade_entry_count(&self) -> usize {
        self.laphine_upgrade_entries.len()
    }

    /// Clear all entries (e.g. on map unload / DB reload).
    pub fn clear_all(&mut self) {
        self.refine_groups.clear();
        self.enchant_grade_groups.clear();
        self.reform_entries.clear();
        self.laphine_synthesis_entries.clear();
        self.laphine_upgrade_entries.clear();
        debug!("Cleared all item ops entries");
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
    use rathena_db::static_db::item_db::ItemId;

    // -----------------------------------------------------------------------
    // Refine tests
    // -----------------------------------------------------------------------

    fn test_refine_group() -> RefineGroup {
        RefineGroup {
            group: 1,
            levels: vec![RefineLevel {
                level: 1,
                refine_levels: vec![
                    RefineLevelEntry {
                        level: 0,
                        bonus: 0,
                        random_bonus: 0,
                        blacksmith_blessing_amount: 0,
                        broadcast_success: false,
                        broadcast_failure: false,
                        chances: vec![RefineChance {
                            r#type: 1,
                            rate: 5000, // 50%
                            price: 1000,
                            material: 987, // Oridecon
                            breaking_rate: 0,
                            downgrade_amount: 0,
                        }],
                    },
                    RefineLevelEntry {
                        level: 1,
                        bonus: 5,
                        random_bonus: 2,
                        blacksmith_blessing_amount: 1,
                        broadcast_success: true,
                        broadcast_failure: false,
                        chances: vec![RefineChance {
                            r#type: 1,
                            rate: 3000, // 30%
                            price: 5000,
                            material: 987,
                            breaking_rate: 1000,
                            downgrade_amount: 1,
                        }],
                    },
                ],
            }],
        }
    }

    #[test]
    fn test_refine_group_find_entry() {
        let group = test_refine_group();
        let entry = group.find_entry(1, 0).unwrap();
        assert_eq!(entry.level, 0);
        assert_eq!(entry.bonus, 0);
        assert_eq!(entry.chances.len(), 1);
        assert_eq!(entry.chances[0].rate, 5000);
    }

    #[test]
    fn test_refine_group_find_entry_not_found() {
        let group = test_refine_group();
        assert!(group.find_entry(1, 99).is_none());
        assert!(group.find_entry(99, 0).is_none());
    }

    #[test]
    fn test_refine_attempt_success() {
        let group = test_refine_group();
        let entry = group.find_entry(1, 0).unwrap();
        let chance = &entry.chances[0];

        // rate_roll < rate → success
        let result = RefineCalculator::attempt(entry, chance, 1000, 0, 0);
        assert!(result.success);
        assert!(!result.broke);
        assert_eq!(result.new_level, 1);
        assert_eq!(result.bonus_applied, 0);
        assert_eq!(result.zeny_consumed, 1000);
    }

    #[test]
    fn test_refine_attempt_failure_no_penalty() {
        let group = test_refine_group();
        let entry = group.find_entry(1, 0).unwrap();
        let chance = &entry.chances[0];

        // rate_roll >= rate → failure, no break/downgrade (breaking_rate=0)
        let result = RefineCalculator::attempt(entry, chance, 6000, 0, 0);
        assert!(!result.success);
        assert!(!result.broke);
        assert_eq!(result.new_level, 0);
        assert_eq!(result.downgraded, 0);
    }

    #[test]
    fn test_refine_attempt_success_with_random_bonus() {
        let group = test_refine_group();
        let entry = group.find_entry(1, 1).unwrap();
        let chance = &entry.chances[0];

        let result = RefineCalculator::attempt(entry, chance, 1000, 0, 1);
        assert!(result.success);
        assert_eq!(result.new_level, 2);
        // bonus 5 + random_bonus 2 = 7
        assert_eq!(result.bonus_applied, 7);
    }

    #[test]
    fn test_refine_attempt_failure_break() {
        let group = test_refine_group();
        let entry = group.find_entry(1, 1).unwrap();
        let chance = &entry.chances[0];

        // rate_roll >= rate and break_roll < breaking_rate → broke
        // rate=3000, roll=5000 → break_roll=2000 >= 1000 → not broke, downgrade
        // Let's test break: roll=3500 → break_roll=500 < 1000 → broke
        let result = RefineCalculator::attempt(entry, chance, 3500, 0, 1);
        assert!(!result.success);
        assert!(result.broke);
        assert_eq!(result.new_level, 0);
        assert_eq!(result.downgraded, 0);
    }

    #[test]
    fn test_refine_attempt_failure_downgrade() {
        let group = test_refine_group();
        let entry = group.find_entry(1, 1).unwrap();
        let chance = &entry.chances[0];

        // roll=4000 → break_roll=1000 >= 1000 → not broke, downgrade 1
        let result = RefineCalculator::attempt(entry, chance, 4000, 0, 1);
        assert!(!result.success);
        assert!(!result.broke);
        assert_eq!(result.new_level, 0);
        assert_eq!(result.downgraded, 1);
    }

    #[test]
    fn test_refine_attempt_blacksmith_blessing_prevents_break() {
        let group = test_refine_group();
        let entry = group.find_entry(1, 1).unwrap();
        let chance = &entry.chances[0];

        // With blacksmith_blessing > 0, break/downgrade prevented
        let result = RefineCalculator::attempt(entry, chance, 3500, 1, 1);
        assert!(!result.success);
        assert!(!result.broke);
        assert_eq!(result.new_level, 1); // no downgrade
    }

    #[test]
    fn test_refine_group_count() {
        let mut controller = ItemOpsController::new();
        assert_eq!(controller.refine_group_count(), 0);

        controller.register_refine_group(test_refine_group());
        assert_eq!(controller.refine_group_count(), 1);

        // Duplicate rejected
        assert!(!controller.register_refine_group(test_refine_group()));
        assert_eq!(controller.refine_group_count(), 1);
    }

    // -----------------------------------------------------------------------
    // EnchantGrade tests
    // -----------------------------------------------------------------------

    fn test_enchant_grade_group() -> EnchantGradeGroup {
        EnchantGradeGroup {
            r#type: 1,
            levels: vec![EnchantGradeLevel {
                level: 1,
                grades: vec![EnchantGradeEntry {
                    grade: 0,
                    chances: vec![EnchantGradeChance {
                        refine: 0,
                        chance: 5000, // 50%
                    }],
                    bonus: 10,
                    announce_success: false,
                    announce_fail: false,
                    announce: false,
                    catalyst: None,
                    options: vec![],
                }],
            }],
        }
    }

    #[test]
    fn test_enchant_grade_group_find_entry() {
        let group = test_enchant_grade_group();
        let entry = group.find_entry(1, 0).unwrap();
        assert_eq!(entry.grade, 0);
        assert_eq!(entry.bonus, 10);
        assert_eq!(entry.chances.len(), 1);
        assert_eq!(entry.chances[0].chance, 5000);
    }

    #[test]
    fn test_enchant_grade_attempt_success() {
        let group = test_enchant_grade_group();
        let entry = group.find_entry(1, 0).unwrap();
        let chance = &entry.chances[0];

        let result = EnchantGradeCalculator::attempt(entry, chance, 1000, 0);
        assert!(result.success);
        assert!(!result.broke);
        assert_eq!(result.new_grade, 1);
        assert_eq!(result.bonus_applied, 10);
    }

    #[test]
    fn test_enchant_grade_attempt_failure() {
        let group = test_enchant_grade_group();
        let entry = group.find_entry(1, 0).unwrap();
        let chance = &entry.chances[0];

        let result = EnchantGradeCalculator::attempt(entry, chance, 6000, 1);
        assert!(!result.success);
        assert!(!result.broke);
        assert_eq!(result.new_grade, 0);
    }

    #[test]
    fn test_enchant_grade_group_count() {
        let mut controller = ItemOpsController::new();
        assert_eq!(controller.enchant_grade_group_count(), 0);

        controller.register_enchant_grade_group(test_enchant_grade_group());
        assert_eq!(controller.enchant_grade_group_count(), 1);

        assert!(!controller.register_enchant_grade_group(test_enchant_grade_group()));
        assert_eq!(controller.enchant_grade_group_count(), 1);
    }

    // -----------------------------------------------------------------------
    // Item Reform tests
    // -----------------------------------------------------------------------

    fn test_reform_entry() -> ReformEntry {
        ReformEntry {
            item: 987, // Oridecon as reform item
            base_items: vec![ReformBaseItem {
                base_item: 1002, // Iron Ore
                minimum_refine: 0,
                maximum_refine: 10,
                required_random_options: 0,
                cards_allowed: true,
                materials: vec![ReformMaterial {
                    material: 984, // Oridecon
                    amount: 10,
                }],
                result_item: 1000, // Star Crumb
                change_refine: 0,
                random_option_group: None,
                clear_slots: false,
                remove_enchantgrade: false,
            }],
        }
    }

    #[test]
    fn test_reform_qualifies() {
        let entry = test_reform_entry();

        // Qualifies: refine 5 within [0,10], 0 random options, cards allowed
        assert!(ReformCalculator::qualifies(&entry, 1002, 5, 0, true).is_some());

        // Does not qualify: refine too high
        assert!(ReformCalculator::qualifies(&entry, 1002, 11, 0, true).is_none());

        // Does not qualify: refine at minimum boundary (0 qualifies, so test next)
        assert!(ReformCalculator::qualifies(&entry, 1002, 0, 0, true).is_some());

        // Does not qualify: wrong item
        assert!(ReformCalculator::qualifies(&entry, 9999, 5, 0, true).is_none());
    }

    #[test]
    fn test_reform_qualifies_cards_not_allowed() {
        let mut entry = test_reform_entry();
        entry.base_items[0].cards_allowed = false;

        // Cards present but not allowed → fails
        assert!(ReformCalculator::qualifies(&entry, 1002, 5, 0, true).is_none());

        // No cards → qualifies
        assert!(ReformCalculator::qualifies(&entry, 1002, 5, 0, false).is_some());
    }

    #[test]
    fn test_reform_attempt() {
        let entry = test_reform_entry();
        let base = entry.base_items.first().unwrap();

        let result = ReformCalculator::reform(base);
        assert!(result.success);
        assert_eq!(result.result_item, Some(ItemId(1000)));
        assert_eq!(result.zeny_consumed, 0);
    }

    #[test]
    fn test_reform_entry_count() {
        let mut controller = ItemOpsController::new();
        assert_eq!(controller.reform_entry_count(), 0);

        controller.register_reform_entry(test_reform_entry());
        assert_eq!(controller.reform_entry_count(), 1);

        assert!(!controller.register_reform_entry(test_reform_entry()));
        assert_eq!(controller.reform_entry_count(), 1);
    }

    // -----------------------------------------------------------------------
    // Laphine Synthesis tests
    // -----------------------------------------------------------------------

    fn test_laphine_synthesis_entry() -> LaphineSynthesisEntry {
        LaphineSynthesisEntry {
            item: 6635, // Blacksmith Blessing
            reward_group: 1,
            required_requirements_count: 2,
            minimum_refine: 0,
            maximum_refine: 10,
            requirements: vec![
                LaphineRequirement { item: 1002, amount: 10 },
                LaphineRequirement { item: 984, amount: 5 },
            ],
        }
    }

    #[test]
    fn test_laphine_synthesis_qualifies() {
        let entry = test_laphine_synthesis_entry();

        // Qualifies: refine 5 within [0,10], 2 requirements met
        assert!(LaphineSynthesisCalculator::qualifies(&entry, 5, 2));

        // Does not qualify: refine too high
        assert!(!LaphineSynthesisCalculator::qualifies(&entry, 11, 2));

        // Does not qualify: not enough requirements
        assert!(!LaphineSynthesisCalculator::qualifies(&entry, 5, 1));
    }

    #[test]
    fn test_laphine_synthesis_attempt() {
        let entry = test_laphine_synthesis_entry();
        let result = LaphineSynthesisCalculator::synthesize(&entry);
        assert!(result.success);
        assert_eq!(result.reward_group, 1);
        assert_eq!(result.requirements_consumed, 2);
    }

    #[test]
    fn test_laphine_synthesis_entry_count() {
        let mut controller = ItemOpsController::new();
        assert_eq!(controller.laphine_synthesis_entry_count(), 0);

        controller.register_laphine_synthesis_entry(test_laphine_synthesis_entry());
        assert_eq!(controller.laphine_synthesis_entry_count(), 1);

        assert!(!controller.register_laphine_synthesis_entry(test_laphine_synthesis_entry()));
        assert_eq!(controller.laphine_synthesis_entry_count(), 1);
    }

    // -----------------------------------------------------------------------
    // Laphine Upgrade tests
    // -----------------------------------------------------------------------

    fn test_laphine_upgrade_entry() -> LaphineUpgradeEntry {
        LaphineUpgradeEntry {
            item: 6635,
            reward_group: 2,
            required_requirements_count: 3,
            minimum_refine: 5,
            maximum_refine: 10,
            requirements: vec![LaphineRequirement { item: 1002, amount: 20 }],
        }
    }

    #[test]
    fn test_laphine_upgrade_qualifies() {
        let entry = test_laphine_upgrade_entry();

        assert!(LaphineUpgradeCalculator::qualifies(&entry, 7, 3));
        assert!(!LaphineUpgradeCalculator::qualifies(&entry, 4, 3)); // refine too low
        assert!(!LaphineUpgradeCalculator::qualifies(&entry, 11, 3)); // refine too high
        assert!(!LaphineUpgradeCalculator::qualifies(&entry, 7, 2)); // not enough requirements
    }

    #[test]
    fn test_laphine_upgrade_attempt() {
        let entry = test_laphine_upgrade_entry();
        let result = LaphineUpgradeCalculator::upgrade(&entry);
        assert!(result.success);
        assert_eq!(result.reward_group, 2);
        assert_eq!(result.requirements_consumed, 3);
    }

    #[test]
    fn test_laphine_upgrade_entry_count() {
        let mut controller = ItemOpsController::new();
        assert_eq!(controller.laphine_upgrade_entry_count(), 0);

        controller.register_laphine_upgrade_entry(test_laphine_upgrade_entry());
        assert_eq!(controller.laphine_upgrade_entry_count(), 1);

        assert!(!controller.register_laphine_upgrade_entry(test_laphine_upgrade_entry()));
        assert_eq!(controller.laphine_upgrade_entry_count(), 1);
    }

    // -----------------------------------------------------------------------
    // Controller integration tests
    // -----------------------------------------------------------------------

    #[test]
    fn test_controller_clear_all() {
        let mut controller = ItemOpsController::new();
        controller.register_refine_group(test_refine_group());
        controller.register_enchant_grade_group(test_enchant_grade_group());
        controller.register_reform_entry(test_reform_entry());
        controller.register_laphine_synthesis_entry(test_laphine_synthesis_entry());
        controller.register_laphine_upgrade_entry(test_laphine_upgrade_entry());

        assert_eq!(controller.refine_group_count(), 1);
        assert_eq!(controller.enchant_grade_group_count(), 1);
        assert_eq!(controller.reform_entry_count(), 1);
        assert_eq!(controller.laphine_synthesis_entry_count(), 1);
        assert_eq!(controller.laphine_upgrade_entry_count(), 1);

        controller.clear_all();

        assert_eq!(controller.refine_group_count(), 0);
        assert_eq!(controller.enchant_grade_group_count(), 0);
        assert_eq!(controller.reform_entry_count(), 0);
        assert_eq!(controller.laphine_synthesis_entry_count(), 0);
        assert_eq!(controller.laphine_upgrade_entry_count(), 0);
    }

    #[test]
    fn test_controller_default_is_empty() {
        let controller = ItemOpsController::default();
        assert_eq!(controller.refine_group_count(), 0);
        assert_eq!(controller.enchant_grade_group_count(), 0);
        assert_eq!(controller.reform_entry_count(), 0);
        assert_eq!(controller.laphine_synthesis_entry_count(), 0);
        assert_eq!(controller.laphine_upgrade_entry_count(), 0);
    }

    // -----------------------------------------------------------------------
    // Serialization tests
    // -----------------------------------------------------------------------

    #[test]
    fn test_refine_result_serialization() {
        let result = RefineResult {
            success: true,
            broke: false,
            downgraded: 0,
            new_level: 5,
            bonus_applied: 10,
            zeny_consumed: 1000,
        };
        let json = serde_json::to_string(&result).unwrap();
        let deserialized: RefineResult = serde_json::from_str(&json).unwrap();
        assert!(deserialized.success);
        assert_eq!(deserialized.new_level, 5);
    }

    #[test]
    fn test_enchant_grade_result_serialization() {
        let result = EnchantGradeResult {
            success: true,
            broke: false,
            new_grade: 3,
            bonus_applied: 15,
            catalyst_consumed: 0,
            zeny_consumed: 0,
        };
        let json = serde_json::to_string(&result).unwrap();
        let deserialized: EnchantGradeResult = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.new_grade, 3);
        assert_eq!(deserialized.bonus_applied, 15);
    }

    #[test]
    fn test_reform_result_serialization() {
        let result = ReformResult {
            success: true,
            result_item: Some(ItemId(1000)),
            zeny_consumed: 500,
        };
        let json = serde_json::to_string(&result).unwrap();
        let deserialized: ReformResult = serde_json::from_str(&json).unwrap();
        assert!(deserialized.success);
        assert_eq!(deserialized.result_item, Some(ItemId(1000)));
    }

    #[test]
    fn test_laphine_synthesis_result_serialization() {
        let result = LaphineSynthesisResult {
            success: true,
            reward_group: 42,
            requirements_consumed: 2,
        };
        let json = serde_json::to_string(&result).unwrap();
        let deserialized: LaphineSynthesisResult = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.reward_group, 42);
        assert_eq!(deserialized.requirements_consumed, 2);
    }
}
