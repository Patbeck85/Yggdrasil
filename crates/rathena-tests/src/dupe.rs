//! Concurrency dupe tests — Item-Duplikation unter Last.
//! Zero unsafe_code, strict clippy, deterministic by default.

use crate::TestConfig;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;
use tracing::{info, warn};

// ============================================================================
// Dupe Test Configuration
// ============================================================================

/// Types of concurrent operations that can cause dupes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DupeOperation {
    /// Item transfer between characters
    ItemTransfer,
    /// NPC purchase
    NpcPurchase,
    /// NPC sale
    NpcSale,
    /// Guild creation
    GuildCreate,
    /// Guild join
    GuildJoin,
    /// Guild leave
    GuildLeave,
    /// Storage deposit
    StorageDeposit,
    /// Storage withdrawal
    StorageWithdrawal,
}

/// Configuration for dupe tests.
#[derive(Debug, Clone)]
pub struct DupeConfig {
    /// Number of concurrent operations
    pub concurrency: usize,
    /// Number of operation rounds
    pub rounds: u32,
    /// Random seed for reproducibility
    pub seed: u64,
}

impl Default for DupeConfig {
    fn default() -> Self {
        Self {
            concurrency: 100,
            rounds: 10,
            seed: 42,
        }
    }
}

/// Result of a dupe test run.
#[derive(Debug, Clone)]
pub struct DupeResult {
    /// Whether the test passed
    pub passed: bool,
    /// Total operations performed
    pub operations: u64,
    /// Duplicates detected
    pub duplicates: usize,
    /// Inconsistencies detected
    pub inconsistencies: usize,
    /// Error message if failed
    pub error: Option<String>,
}

// ============================================================================
// Shared State for Dupe Tests
// ============================================================================

/// Simulated item database for dupe testing.
#[derive(Debug, Clone, Default)]
pub struct ItemDatabase {
    /// item_id -> quantity
    pub items: HashMap<u32, u64>,
}

/// Simulated character inventory.
#[derive(Debug, Clone, Default)]
pub struct CharacterInventory {
    /// char_id -> (item_id -> quantity)
    pub inventories: HashMap<u32, HashMap<u32, u64>>,
}

/// Shared state for concurrent dupe testing.
#[derive(Debug, Default)]
pub struct DupeTestState {
    item_db: Arc<Mutex<ItemDatabase>>,
    char_inventories: Arc<Mutex<CharacterInventory>>,
    total_items_created: Arc<Mutex<u64>>,
    total_items_destroyed: Arc<Mutex<u64>>,
}

impl DupeTestState {
    /// Create a new empty state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Get total item count across all inventories.
    pub async fn total_item_count(&self) -> u64 {
        let inventories = self.char_inventories.lock().await;
        inventories
            .inventories
            .values()
            .map(|inv| inv.values().sum::<u64>())
            .sum()
    }

    /// Get item count in item database.
    pub async fn item_db_count(&self) -> u64 {
        let db = self.item_db.lock().await;
        db.items.values().sum()
    }

    /// Transfer an item between characters.
    pub async fn transfer_item(&self, from_char: u32, to_char: u32, item_id: u32, quantity: u64) -> Result<(), String> {
        let mut inventories = self.char_inventories.lock().await;

        let from_inv = inventories
            .inventories
            .get_mut(&from_char)
            .ok_or_else(|| format!("Character {} not found", from_char))?;

        let current = from_inv.get(&item_id).copied().unwrap_or(0);
        if current < quantity {
            return Err(format!(
                "Insufficient items: char {} has {} of item {}, need {}",
                from_char, current, item_id, quantity
            ));
        }

        // Remove from source
        if current == quantity {
            from_inv.remove(&item_id);
        } else {
            from_inv.insert(item_id, current.saturating_sub(quantity));
        }

        // Add to destination
        let to_inv = inventories.inventories.entry(to_char).or_default();
        let entry = to_inv.entry(item_id).or_insert(0);
        *entry = entry.saturating_add(quantity);

        Ok(())
    }

    /// Create an item in character inventory.
    pub async fn create_item(&self, char_id: u32, item_id: u32, quantity: u64) {
        let mut inventories = self.char_inventories.lock().await;
        let mut db = self.item_db.lock().await;
        let mut created = self.total_items_created.lock().await;

        let inv = inventories.inventories.entry(char_id).or_default();
        let entry = inv.entry(item_id).or_insert(0);
        *entry = entry.saturating_add(quantity);

        let entry = db.items.entry(item_id).or_insert(0);
        *entry = entry.saturating_add(quantity);

        *created = created.saturating_add(quantity);
    }

    /// Destroy an item from character inventory.
    pub async fn destroy_item(&self, char_id: u32, item_id: u32, quantity: u64) -> Result<(), String> {
        let mut inventories = self.char_inventories.lock().await;
        let mut db = self.item_db.lock().await;
        let mut destroyed = self.total_items_destroyed.lock().await;

        let inv = inventories
            .inventories
            .get_mut(&char_id)
            .ok_or_else(|| format!("Character {} not found", char_id))?;

        let current = inv.get(&item_id).copied().unwrap_or(0);
        if current < quantity {
            return Err(format!(
                "Insufficient items: char {} has {} of item {}, need {}",
                char_id, current, item_id, quantity
            ));
        }

        if current == quantity {
            inv.remove(&item_id);
        } else {
            inv.insert(item_id, current.saturating_sub(quantity));
        }

        let db_count = db.items.get_mut(&item_id).copied().unwrap_or(0);
        if db_count >= quantity {
            db.items.insert(item_id, db_count.saturating_sub(quantity));
        }

        *destroyed = destroyed.saturating_add(quantity);
        Ok(())
    }

    /// Verify no duplicates: total items in inventories == item_db count.
    pub async fn verify_no_dupes(&self) -> Result<(), String> {
        let inventory_count = self.total_item_count().await;
        let db_count = self.item_db_count().await;

        if inventory_count != db_count {
            return Err(format!(
                "Dupe detected: inventory count {} != db count {}",
                inventory_count, db_count
            ));
        }

        Ok(())
    }
}

// ============================================================================
// Dupe Test Engine
// ============================================================================

/// Runs concurrency dupe tests.
pub struct DupeEngine {
    config: DupeConfig,
}

impl DupeEngine {
    /// Create a new dupe engine.
    pub fn new(config: DupeConfig) -> Self {
        Self { config }
    }

    /// Run the dupe test.
    pub async fn run(&self) -> DupeResult {
        let state = Arc::new(DupeTestState::new());
        let mut duplicates: usize = 0;
        let mut inconsistencies: usize = 0;
        let mut operations: u64 = 0;

        info!(
            "Starting dupe test: {} concurrent operations, {} rounds",
            self.config.concurrency, self.config.rounds
        );

        // Initialize some test data
        for char_id in 1..=10 {
            state.create_item(char_id, 1001, 100).await;
            state.create_item(char_id, 1002, 50).await;
        }

        for round in 0..self.config.rounds {
            let mut handles = Vec::with_capacity(self.config.concurrency);

            for op_idx in 0..self.config.concurrency {
                let state_clone = Arc::clone(&state);
                let round_val = round;
                let op_idx_val = op_idx;

                let handle = tokio::spawn(async move {
                    let char_a = 1u32.saturating_add(u32::try_from(op_idx_val % 10).unwrap_or(0));
                    let char_b = 1u32.saturating_add(u32::try_from(op_idx_val.saturating_add(1)).unwrap_or(0) % 10);
                    let item_id = 1001u32.saturating_add(u32::try_from(op_idx_val % 5).unwrap_or(0));
                    let quantity = 1;

                    // Perform transfer
                    let _ = state_clone.transfer_item(char_a, char_b, item_id, quantity).await;

                    // Verify consistency after each operation
                    if let Err(e) = state_clone.verify_no_dupes().await {
                        warn!("Round {}, op {}: dupe detected: {}", round_val, op_idx_val, e);
                        return (false, e);
                    }

                    (true, String::new())
                });

                handles.push(handle);
            }

            // Wait for all operations in this round
            for handle in handles {
                let (ok, error) = handle.await.unwrap_or((false, "join error".to_string()));
                operations = operations.saturating_add(1);
                if !ok {
                    if error.contains("dupe") {
                        duplicates = duplicates.saturating_add(1);
                    } else {
                        inconsistencies = inconsistencies.saturating_add(1);
                    }
                }

                // Stop early if too many dupes
                if duplicates > 10 {
                    return DupeResult {
                        passed: false,
                        operations,
                        duplicates,
                        inconsistencies,
                        error: Some(format!("Too many duplicates: {}", duplicates)),
                    };
                }
            }

            // Full consistency check after each round
            if let Err(e) = state.verify_no_dupes().await {
                inconsistencies = inconsistencies.saturating_add(1);
                warn!("Round {}: inconsistency: {}", round, e);
            }
        }

        let final_check = state.verify_no_dupes().await.is_ok();

        info!(
            "Dupe test completed: {} operations, {} duplicates, {} inconsistencies",
            operations, duplicates, inconsistencies
        );

        DupeResult {
            passed: final_check && duplicates == 0 && inconsistencies == 0,
            operations,
            duplicates,
            inconsistencies,
            error: if duplicates > 0 || inconsistencies > 0 {
                Some(format!(
                    "Found {} duplicates and {} inconsistencies",
                    duplicates, inconsistencies
                ))
            } else {
                None
            },
        }
    }
}

impl Default for DupeEngine {
    fn default() -> Self {
        Self::new(DupeConfig::default())
    }
}

// ============================================================================
// Conversion from TestConfig
// ============================================================================

impl From<&TestConfig> for DupeConfig {
    fn from(config: &TestConfig) -> Self {
        Self {
            concurrency: config.dupe_concurrency,
            rounds: 10,
            seed: config.seed,
        }
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dupe_config_default() {
        let config = DupeConfig::default();
        assert_eq!(config.concurrency, 100);
        assert_eq!(config.rounds, 10);
        assert_eq!(config.seed, 42);
    }

    #[test]
    fn test_dupe_config_custom() {
        let config = DupeConfig {
            concurrency: 50,
            rounds: 5,
            seed: 123,
        };
        assert_eq!(config.concurrency, 50);
        assert_eq!(config.rounds, 5);
        assert_eq!(config.seed, 123);
    }

    #[test]
    fn test_dupe_engine_new() {
        let config = DupeConfig::default();
        let engine = DupeEngine::new(config);
        assert_eq!(engine.config.concurrency, 100);
    }

    #[test]
    fn test_dupe_engine_default() {
        let engine = DupeEngine::default();
        assert_eq!(engine.config.concurrency, 100);
    }

    #[tokio::test]
    async fn test_dupe_test_state_create_and_destroy() {
        let state = DupeTestState::new();
        state.create_item(1, 1001, 10).await;
        assert!(state.verify_no_dupes().await.is_ok());

        assert!(state.destroy_item(1, 1001, 5).await.is_ok(), "destroy_item failed");
        assert!(state.verify_no_dupes().await.is_ok());
    }

    #[tokio::test]
    async fn test_dupe_test_state_transfer() {
        let state = DupeTestState::new();
        state.create_item(1, 1001, 10).await;
        state.create_item(2, 1002, 5).await;

        assert!(state.verify_no_dupes().await.is_ok());

        // Transfer 5 items from char 1 to char 2
        assert!(state.transfer_item(1, 2, 1001, 5).await.is_ok(), "transfer_item failed");
        assert!(state.verify_no_dupes().await.is_ok());
    }

    #[tokio::test]
    async fn test_dupe_test_state_insufficient_items() {
        let state = DupeTestState::new();
        state.create_item(1, 1001, 3).await;

        // Try to transfer 5 items (only have 3)
        let result = state.transfer_item(1, 2, 1001, 5).await;
        assert!(result.is_err());
        assert!(state.verify_no_dupes().await.is_ok());
    }

    #[tokio::test]
    async fn test_dupe_engine_run() {
        let config = DupeConfig {
            concurrency: 10,
            rounds: 3,
            seed: 42,
        };
        let engine = DupeEngine::new(config);
        let result = engine.run().await;
        assert!(result.passed);
        assert_eq!(result.duplicates, 0);
        assert_eq!(result.inconsistencies, 0);
    }

    #[test]
    fn test_dupe_result_passed() {
        let result = DupeResult {
            passed: true,
            operations: 1000,
            duplicates: 0,
            inconsistencies: 0,
            error: None,
        };
        assert!(result.passed);
    }

    #[test]
    fn test_dupe_result_failed() {
        let result = DupeResult {
            passed: false,
            operations: 500,
            duplicates: 5,
            inconsistencies: 2,
            error: Some("Found 5 duplicates and 2 inconsistencies".to_string()),
        };
        assert!(!result.passed);
        assert!(result.error.is_some());
    }

    #[test]
    fn test_from_test_config() {
        let test_config = TestConfig {
            dupe_concurrency: 200,
            ..TestConfig::default()
        };
        let dupe_config: DupeConfig = (&test_config).into();
        assert_eq!(dupe_config.concurrency, 200);
    }
}
