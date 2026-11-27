//! Regs module — player variable management (#var, #account variables).
//! Manages persistent per-character and per-account variables.

use rathena_common::{AccountId, CharId, EntityId};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::debug;

/// Variable scope
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum RegScope {
    #[default]
    /// Character-specific variable (#var)
    Character,
    /// Account-wide variable (#@var)
    Account,
    /// Global variable (all characters on account)
    Global,
}

/// Target scope identifier for a registry variable (replaces separate char_id/account_id Options)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RegTarget {
    /// Global variable
    Global,
    /// Account-specific variable
    Account(AccountId),
    /// Character-specific variable
    Character(CharId),
}

/// Variable value
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum RegValue {
    Integer(i32),
    String(String),
}

impl Default for RegValue {
    fn default() -> Self {
        RegValue::Integer(0)
    }
}

/// A single variable entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegEntry {
    pub name: String,
    pub value: RegValue,
    pub scope: RegScope,
    pub char_id: Option<CharId>,
    pub account_id: Option<AccountId>,
    pub last_modified: u64,
}

impl RegEntry {
    /// Create a new variable entry
    pub fn new(
        name: String,
        value: RegValue,
        scope: RegScope,
        char_id: Option<CharId>,
        account_id: Option<AccountId>,
        now: u64,
    ) -> Self {
        Self {
            name,
            value,
            scope,
            char_id,
            account_id,
            last_modified: now,
        }
    }
}

/// Player variables registry
#[derive(Debug, Clone, Default)]
pub struct Regs {
    /// Variables indexed by (scope, char_id, account_id, name)
    vars: HashMap<String, RegEntry>,
}

impl Regs {
    /// Create empty regs
    pub fn new() -> Self {
        Self::default()
    }

    /// Set a variable
    pub fn set_var(
        &mut self,
        name: &str,
        value: RegValue,
        scope: RegScope,
        char_id: Option<CharId>,
        account_id: Option<AccountId>,
        now: u64,
    ) {
        let value_debug = format!("{:?}", value);
        let entry = RegEntry::new(name.to_string(), value, scope, char_id, account_id, now);

        let key = Self::make_key(scope, char_id, account_id, name);
        self.vars.insert(key, entry);

        debug!("Set var {} = {} (scope={:?})", name, value_debug, scope);
    }

    /// Get a variable value
    pub fn get_var(
        &self,
        name: &str,
        scope: RegScope,
        char_id: Option<CharId>,
        account_id: Option<AccountId>,
    ) -> Option<RegValue> {
        let key = Self::make_key(scope, char_id, account_id, name);
        self.vars.get(&key).map(|e| e.value.clone())
    }

    /// Remove a variable
    pub fn remove_var(
        &mut self,
        name: &str,
        scope: RegScope,
        char_id: Option<CharId>,
        account_id: Option<AccountId>,
    ) -> Option<RegValue> {
        let key = Self::make_key(scope, char_id, account_id, name);
        self.vars.remove(&key).map(|e| e.value)
    }

    /// Set an integer variable
    pub fn set_int(
        &mut self,
        name: &str,
        value: i32,
        scope: RegScope,
        char_id: Option<CharId>,
        account_id: Option<AccountId>,
        now: u64,
    ) {
        self.set_var(name, RegValue::Integer(value), scope, char_id, account_id, now);
    }

    /// Get an integer variable (defaults to 0)
    pub fn get_int(&self, name: &str, scope: RegScope, char_id: Option<CharId>, account_id: Option<AccountId>) -> i32 {
        self.get_var(name, scope, char_id, account_id)
            .and_then(|v| match v {
                RegValue::Integer(i) => Some(i),
                _ => None,
            })
            .unwrap_or(0)
    }

    /// Set a string variable
    pub fn set_string(
        &mut self,
        name: &str,
        value: String,
        scope: RegScope,
        char_id: Option<CharId>,
        account_id: Option<AccountId>,
        now: u64,
    ) {
        self.set_var(name, RegValue::String(value), scope, char_id, account_id, now);
    }

    /// Get a string variable (defaults to empty)
    pub fn get_string(
        &self,
        name: &str,
        scope: RegScope,
        char_id: Option<CharId>,
        account_id: Option<AccountId>,
    ) -> String {
        self.get_var(name, scope, char_id, account_id)
            .and_then(|v| match v {
                RegValue::String(s) => Some(s),
                _ => None,
            })
            .unwrap_or_default()
    }

    /// Delete a variable
    pub fn delete_var(
        &mut self,
        name: &str,
        scope: RegScope,
        char_id: Option<CharId>,
        account_id: Option<AccountId>,
    ) -> bool {
        self.remove_var(name, scope, char_id, account_id).is_some()
    }

    /// Get all variables for a character
    pub fn get_vars_for_char(&self, char_id: CharId) -> Vec<RegEntry> {
        self.vars
            .values()
            .filter(|e| e.char_id == Some(char_id))
            .cloned()
            .collect()
    }

    /// Get all variables for an account
    pub fn get_vars_for_account(&self, account_id: AccountId) -> Vec<RegEntry> {
        self.vars
            .values()
            .filter(|e| e.account_id == Some(account_id))
            .cloned()
            .collect()
    }

    /// Get all global variables
    pub fn get_global_vars(&self) -> Vec<RegEntry> {
        self.vars
            .values()
            .filter(|e| e.scope == RegScope::Global)
            .cloned()
            .collect()
    }

    /// Get variable count
    pub fn var_count(&self) -> usize {
        self.vars.len()
    }

    /// Clear all variables for a character
    pub fn clear_char_vars(&mut self, char_id: CharId) {
        let to_remove: Vec<String> = self
            .vars
            .iter()
            .filter(|(_, e)| e.char_id == Some(char_id))
            .map(|(k, _)| k.clone())
            .collect();

        for key in to_remove {
            self.vars.remove(&key);
        }
        debug!("Cleared all vars for char {}", char_id.0);
    }

    /// Clear all variables for an account
    pub fn clear_account_vars(&mut self, account_id: AccountId) {
        let to_remove: Vec<String> = self
            .vars
            .iter()
            .filter(|(_, e)| e.account_id == Some(account_id))
            .map(|(k, _)| k.clone())
            .collect();

        for key in to_remove {
            self.vars.remove(&key);
        }
        debug!("Cleared all vars for account {}", account_id.0);
    }

    /// Make a unique key for variable lookup
    fn make_key(scope: RegScope, char_id: Option<CharId>, account_id: Option<AccountId>, name: &str) -> String {
        format!("{:?}|{:?}|{:?}|{}", scope, char_id, account_id, name)
    }
}

/// Regs manager — manages regs for all player entities
#[derive(Debug, Clone, Default)]
pub struct RegsManager {
    regs: Arc<RwLock<HashMap<EntityId, Regs>>>,
}

impl RegsManager {
    /// Create a new empty RegsManager
    pub fn new() -> Self {
        Self::default()
    }

    /// Get regs for an entity
    pub async fn get_regs(&self, entity_id: EntityId) -> Regs {
        let regs = self.regs.read().await;
        regs.get(&entity_id).cloned().unwrap_or_default()
    }

    /// Set regs for an entity
    pub async fn set_regs(&self, entity_id: EntityId, regs: Regs) {
        let mut regs_map = self.regs.write().await;
        regs_map.insert(entity_id, regs);
        debug!("Set regs for entity {}", entity_id.0);
    }

    /// Set an integer variable for an entity
    pub async fn set_int(
        &self,
        entity_id: EntityId,
        name: &str,
        value: i32,
        scope: RegScope,
        target: RegTarget,
        now: u64,
    ) {
        let mut regs = self.regs.write().await;
        let player_regs = regs.entry(entity_id).or_default();
        let (char_id, account_id) = match target {
            RegTarget::Global => (None, None),
            RegTarget::Account(a) => (None, Some(a)),
            RegTarget::Character(c) => (Some(c), None),
        };
        player_regs.set_int(name, value, scope, char_id, account_id, now);
    }

    /// Get an integer variable for an entity
    pub async fn get_int(
        &self,
        entity_id: EntityId,
        name: &str,
        scope: RegScope,
        char_id: Option<CharId>,
        account_id: Option<AccountId>,
    ) -> i32 {
        let regs = self.regs.read().await;
        regs.get(&entity_id)
            .map(|r| r.get_int(name, scope, char_id, account_id))
            .unwrap_or(0)
    }

    /// Set a string variable for an entity
    pub async fn set_string(
        &self,
        entity_id: EntityId,
        name: &str,
        value: String,
        scope: RegScope,
        target: RegTarget,
        now: u64,
    ) {
        let mut regs = self.regs.write().await;
        let player_regs = regs.entry(entity_id).or_default();
        let (char_id, account_id) = match target {
            RegTarget::Global => (None, None),
            RegTarget::Account(a) => (None, Some(a)),
            RegTarget::Character(c) => (Some(c), None),
        };
        player_regs.set_string(name, value, scope, char_id, account_id, now);
    }

    /// Get a string variable for an entity
    pub async fn get_string(
        &self,
        entity_id: EntityId,
        name: &str,
        scope: RegScope,
        char_id: Option<CharId>,
        account_id: Option<AccountId>,
    ) -> String {
        let regs = self.regs.read().await;
        regs.get(&entity_id)
            .map(|r| r.get_string(name, scope, char_id, account_id))
            .unwrap_or_default()
    }

    /// Delete a variable for an entity
    pub async fn delete_var(
        &self,
        entity_id: EntityId,
        name: &str,
        scope: RegScope,
        char_id: Option<CharId>,
        account_id: Option<AccountId>,
    ) -> bool {
        let mut regs = self.regs.write().await;
        if let Some(player_regs) = regs.get_mut(&entity_id) {
            player_regs.delete_var(name, scope, char_id, account_id)
        } else {
            false
        }
    }

    /// Clear all regs for an entity (e.g., on logout)
    pub async fn clear_entity(&self, entity_id: EntityId) {
        let mut regs = self.regs.write().await;
        regs.remove(&entity_id);
        debug!("Cleared all regs for entity {}", entity_id.0);
    }

    /// Get variable count for an entity
    pub async fn var_count(&self, entity_id: EntityId) -> usize {
        let regs = self.regs.read().await;
        regs.get(&entity_id).map(|r| r.var_count()).unwrap_or(0)
    }

    /// Get total entity count with regs
    pub async fn entity_count(&self) -> usize {
        let regs = self.regs.read().await;
        regs.len()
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
    fn test_reg_value_int() {
        let val = RegValue::Integer(42);
        match val {
            RegValue::Integer(i) => assert_eq!(i, 42),
            RegValue::String(_) => panic!("Expected Integer"),
        }
    }

    #[test]
    fn test_reg_value_string() {
        let val = RegValue::String("hello".to_string());
        match val {
            RegValue::Integer(_) => panic!("Expected String"),
            RegValue::String(s) => assert_eq!(s, "hello"),
        }
    }

    #[test]
    fn test_regs_set_and_get_int() {
        let mut regs = Regs::new();
        regs.set_int("strength", 100, RegScope::Character, Some(CharId(1)), None, 1000);

        assert_eq!(
            regs.get_int("strength", RegScope::Character, Some(CharId(1)), None),
            100
        );
        assert_eq!(regs.get_int("strength", RegScope::Character, Some(CharId(2)), None), 0);
    }

    #[test]
    fn test_regs_set_and_get_string() {
        let mut regs = Regs::new();
        regs.set_string(
            "nickname",
            "Hero".to_string(),
            RegScope::Character,
            Some(CharId(1)),
            None,
            1000,
        );

        assert_eq!(
            regs.get_string("nickname", RegScope::Character, Some(CharId(1)), None),
            "Hero"
        );
        assert_eq!(
            regs.get_string("nickname", RegScope::Character, Some(CharId(2)), None),
            ""
        );
    }

    #[test]
    fn test_regs_scope_isolation() {
        let mut regs = Regs::new();
        regs.set_int("var", 10, RegScope::Character, Some(CharId(1)), None, 1000);
        regs.set_int("var", 20, RegScope::Account, None, Some(AccountId(1)), 1000);
        regs.set_int("var", 30, RegScope::Global, None, None, 1000);

        assert_eq!(regs.get_int("var", RegScope::Character, Some(CharId(1)), None), 10);
        assert_eq!(regs.get_int("var", RegScope::Account, None, Some(AccountId(1))), 20);
        assert_eq!(regs.get_int("var", RegScope::Global, None, None), 30);
    }

    #[test]
    fn test_regs_delete_var() {
        let mut regs = Regs::new();
        regs.set_int("temp", 42, RegScope::Global, None, None, 1000);

        assert_eq!(regs.get_int("temp", RegScope::Global, None, None), 42);

        assert!(regs.delete_var("temp", RegScope::Global, None, None));
        assert_eq!(regs.get_int("temp", RegScope::Global, None, None), 0);
    }

    #[test]
    fn test_regs_get_vars_for_char() {
        let mut regs = Regs::new();
        regs.set_int("a", 1, RegScope::Character, Some(CharId(1)), None, 1000);
        regs.set_int("b", 2, RegScope::Character, Some(CharId(1)), None, 1000);
        regs.set_int("c", 3, RegScope::Character, Some(CharId(2)), None, 1000);

        let char1_vars = regs.get_vars_for_char(CharId(1));
        assert_eq!(char1_vars.len(), 2);

        let char2_vars = regs.get_vars_for_char(CharId(2));
        assert_eq!(char2_vars.len(), 1);
    }

    #[test]
    fn test_regs_get_vars_for_account() {
        let mut regs = Regs::new();
        regs.set_int("a", 1, RegScope::Account, None, Some(AccountId(1)), 1000);
        regs.set_int("b", 2, RegScope::Account, None, Some(AccountId(1)), 1000);
        regs.set_int("c", 3, RegScope::Account, None, Some(AccountId(2)), 1000);

        let acc1_vars = regs.get_vars_for_account(AccountId(1));
        assert_eq!(acc1_vars.len(), 2);

        let acc2_vars = regs.get_vars_for_account(AccountId(2));
        assert_eq!(acc2_vars.len(), 1);
    }

    #[test]
    fn test_regs_clear_char_vars() {
        let mut regs = Regs::new();
        regs.set_int("a", 1, RegScope::Character, Some(CharId(1)), None, 1000);
        regs.set_int("b", 2, RegScope::Global, None, None, 1000);

        assert_eq!(regs.get_int("a", RegScope::Character, Some(CharId(1)), None), 1);
        assert_eq!(regs.get_int("b", RegScope::Global, None, None), 2);

        regs.clear_char_vars(CharId(1));

        assert_eq!(regs.get_int("a", RegScope::Character, Some(CharId(1)), None), 0);
        // Global var should remain
        assert_eq!(regs.get_int("b", RegScope::Global, None, None), 2);
    }

    #[test]
    fn test_regs_var_count() {
        let mut regs = Regs::new();
        assert_eq!(regs.var_count(), 0);

        regs.set_int("a", 1, RegScope::Global, None, None, 1000);
        regs.set_string("b", "x".to_string(), RegScope::Global, None, None, 1000);

        assert_eq!(regs.var_count(), 2);
    }

    #[tokio::test]
    async fn test_regs_manager_set_and_get() {
        let manager = RegsManager::new();
        manager
            .set_int(
                EntityId(1),
                "strength",
                100,
                RegScope::Character,
                RegTarget::Character(CharId(42)),
                1000,
            )
            .await;

        assert_eq!(
            manager
                .get_int(EntityId(1), "strength", RegScope::Character, Some(CharId(42)), None,)
                .await,
            100
        );
    }

    #[tokio::test]
    async fn test_regs_manager_delete() {
        let manager = RegsManager::new();
        manager
            .set_int(EntityId(1), "temp", 42, RegScope::Global, RegTarget::Global, 1000)
            .await;

        assert_eq!(
            manager.get_int(EntityId(1), "temp", RegScope::Global, None, None).await,
            42
        );

        assert!(
            manager
                .delete_var(EntityId(1), "temp", RegScope::Global, None, None)
                .await
        );
        assert_eq!(
            manager.get_int(EntityId(1), "temp", RegScope::Global, None, None).await,
            0
        );
    }

    #[tokio::test]
    async fn test_regs_manager_clear_entity() {
        let manager = RegsManager::new();
        manager
            .set_int(EntityId(1), "a", 1, RegScope::Global, RegTarget::Global, 1000)
            .await;
        manager
            .set_string(
                EntityId(1),
                "b",
                "x".to_string(),
                RegScope::Global,
                RegTarget::Global,
                1000,
            )
            .await;
        assert_eq!(manager.var_count(EntityId(1)).await, 2);

        manager.clear_entity(EntityId(1)).await;
        assert_eq!(manager.var_count(EntityId(1)).await, 0);
    }

    #[tokio::test]
    async fn test_regs_manager_entity_count() {
        let manager = RegsManager::new();
        assert_eq!(manager.entity_count().await, 0);

        manager
            .set_int(EntityId(1), "a", 1, RegScope::Global, RegTarget::Global, 1000)
            .await;
        manager
            .set_int(EntityId(2), "b", 2, RegScope::Global, RegTarget::Global, 1000)
            .await;
        assert_eq!(manager.entity_count().await, 2);

        manager.clear_entity(EntityId(1)).await;
        assert_eq!(manager.entity_count().await, 1);
    }

    #[test]
    fn test_reg_scope_serialization() {
        assert_eq!(serde_json::to_string(&RegScope::Character).unwrap(), "\"Character\"");
        assert_eq!(serde_json::to_string(&RegScope::Account).unwrap(), "\"Account\"");
        assert_eq!(serde_json::to_string(&RegScope::Global).unwrap(), "\"Global\"");
    }

    #[test]
    fn test_reg_value_serialization() {
        let int_val = RegValue::Integer(42);
        let json = serde_json::to_string(&int_val).unwrap();
        assert!(json.contains("42"));

        let str_val = RegValue::String("hello".to_string());
        let json = serde_json::to_string(&str_val).unwrap();
        assert!(json.contains("hello"));

        let deserialized: RegValue = serde_json::from_str(&json).unwrap();
        assert!(matches!(deserialized, RegValue::String(_)));
    }
}
