//! Mapreg module — map-specific variable registry.
//! Manages per-map variables (#map variables) and account variables (#@variables)
//! that persist across map sessions.

use rathena_common::{AccountId, CharId, MapId};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::debug;

/// Map variable value type
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum MapVarValue {
    Integer(i64),
    String(String),
}

impl MapVarValue {
    /// Try to get the value as an integer
    pub fn as_int(&self) -> Option<i64> {
        match self {
            MapVarValue::Integer(v) => Some(*v),
            _ => None,
        }
    }

    /// Try to get the value as a string
    pub fn as_str(&self) -> Option<&str> {
        match self {
            MapVarValue::String(v) => Some(v),
            _ => None,
        }
    }

    /// Check if the value is an integer
    pub fn is_int(&self) -> bool {
        matches!(self, MapVarValue::Integer(_))
    }

    /// Check if the value is a string
    pub fn is_string(&self) -> bool {
        matches!(self, MapVarValue::String(_))
    }
}

impl Default for MapVarValue {
    fn default() -> Self {
        MapVarValue::Integer(0)
    }
}

/// Scope of a map variable
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VarScope {
    /// Global variable (available across all maps)
    Global,
    /// Map-specific variable (only on this map)
    Map,
    /// Account-specific variable (#@var)
    Account,
    /// Character-specific variable (#var)
    Character,
}

/// Target scope identifier for a map variable (replaces separate map_id/account_id/char_id Options)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VarTarget {
    /// Global variable
    Global,
    /// Map-specific variable
    Map(MapId),
    /// Account-specific variable
    Account(AccountId),
    /// Character-specific variable
    Character(CharId),
}

/// A single variable entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MapVarEntry {
    /// Variable name
    pub name: String,
    /// Variable value
    pub value: MapVarValue,
    /// Variable scope
    pub scope: VarScope,
    /// Map ID (for Map scope)
    pub map_id: Option<MapId>,
    /// Account ID (for Account scope)
    pub account_id: Option<AccountId>,
    /// Character ID (for Character scope)
    pub char_id: Option<CharId>,
    /// Last modification timestamp (Unix epoch seconds)
    pub modified_at: u64,
}

/// Map variable registry — manages all variables
#[derive(Debug, Clone, Default)]
pub struct MapVarRegistry {
    /// Variables indexed by (scope, map_id, account_id, char_id, name)
    vars: Arc<RwLock<HashMap<String, MapVarEntry>>>,
}

impl MapVarRegistry {
    /// Create a new empty MapVarRegistry
    pub fn new() -> Self {
        Self::default()
    }

    /// Set a variable
    pub async fn set_var(&self, name: &str, value: MapVarValue, scope: VarScope, target: VarTarget, now: u64) {
        let value_debug = format!("{:?}", value);
        let (map_id, account_id, char_id) = match target {
            VarTarget::Global => (None, None, None),
            VarTarget::Map(m) => (Some(m), None, None),
            VarTarget::Account(a) => (None, Some(a), None),
            VarTarget::Character(c) => (None, None, Some(c)),
        };
        let entry = MapVarEntry {
            name: name.to_string(),
            value,
            scope,
            map_id,
            account_id,
            char_id,
            modified_at: now,
        };

        let key = Self::make_key(scope, map_id, account_id, char_id, name);
        let mut vars = self.vars.write().await;
        vars.insert(key, entry);

        debug!("Set var {} = {} (scope={:?})", name, value_debug, scope);
    }

    /// Get a variable
    pub async fn get_var(
        &self,
        name: &str,
        scope: VarScope,
        map_id: Option<MapId>,
        account_id: Option<AccountId>,
        char_id: Option<CharId>,
    ) -> Option<MapVarValue> {
        let key = Self::make_key(scope, map_id, account_id, char_id, name);
        let vars = self.vars.read().await;
        vars.get(&key).map(|e| e.value.clone())
    }

    /// Remove a variable
    pub async fn remove_var(
        &self,
        name: &str,
        scope: VarScope,
        map_id: Option<MapId>,
        account_id: Option<AccountId>,
        char_id: Option<CharId>,
    ) -> Option<MapVarValue> {
        let key = Self::make_key(scope, map_id, account_id, char_id, name);
        let mut vars = self.vars.write().await;
        vars.remove(&key).map(|e| e.value)
    }

    /// Set an integer variable
    pub async fn set_int(&self, name: &str, value: i64, scope: VarScope, target: VarTarget, now: u64) {
        self.set_var(name, MapVarValue::Integer(value), scope, target, now)
            .await;
    }

    /// Get an integer variable (defaults to 0 if not found or wrong type)
    pub async fn get_int(
        &self,
        name: &str,
        scope: VarScope,
        map_id: Option<MapId>,
        account_id: Option<AccountId>,
        char_id: Option<CharId>,
    ) -> i64 {
        self.get_var(name, scope, map_id, account_id, char_id)
            .await
            .and_then(|v| v.as_int())
            .unwrap_or(0)
    }

    /// Set a string variable
    pub async fn set_string(&self, name: &str, value: String, scope: VarScope, target: VarTarget, now: u64) {
        self.set_var(name, MapVarValue::String(value), scope, target, now).await;
    }

    /// Get a string variable (defaults to empty string if not found or wrong type)
    pub async fn get_string(
        &self,
        name: &str,
        scope: VarScope,
        map_id: Option<MapId>,
        account_id: Option<AccountId>,
        char_id: Option<CharId>,
    ) -> String {
        self.get_var(name, scope, map_id, account_id, char_id)
            .await
            .and_then(|v| v.as_str().map(|s| s.to_string()))
            .unwrap_or_default()
    }

    /// Delete a variable
    pub async fn delete_var(
        &self,
        name: &str,
        scope: VarScope,
        map_id: Option<MapId>,
        account_id: Option<AccountId>,
        char_id: Option<CharId>,
    ) -> bool {
        self.remove_var(name, scope, map_id, account_id, char_id)
            .await
            .is_some()
    }

    /// Get all variables for a given scope and map
    pub async fn get_vars_for_map(&self, map_id: MapId) -> Vec<MapVarEntry> {
        let vars = self.vars.read().await;
        vars.values()
            .filter(|e| e.scope == VarScope::Map && e.map_id == Some(map_id))
            .cloned()
            .collect()
    }

    /// Get all variables for an account
    pub async fn get_vars_for_account(&self, account_id: AccountId) -> Vec<MapVarEntry> {
        let vars = self.vars.read().await;
        vars.values()
            .filter(|e| e.account_id == Some(account_id))
            .cloned()
            .collect()
    }

    /// Get all variables for a character
    pub async fn get_vars_for_char(&self, char_id: CharId) -> Vec<MapVarEntry> {
        let vars = self.vars.read().await;
        vars.values().filter(|e| e.char_id == Some(char_id)).cloned().collect()
    }

    /// Get all global variables
    pub async fn get_global_vars(&self) -> Vec<MapVarEntry> {
        let vars = self.vars.read().await;
        vars.values().filter(|e| e.scope == VarScope::Global).cloned().collect()
    }

    /// Get the total variable count
    pub async fn var_count(&self) -> usize {
        let vars = self.vars.read().await;
        vars.len()
    }

    /// Clear all variables for a map (when map is unloaded)
    pub async fn clear_map_vars(&self, map_id: MapId) {
        let mut vars = self.vars.write().await;
        let to_remove: Vec<String> = vars
            .iter()
            .filter(|(_, e)| e.scope == VarScope::Map && e.map_id == Some(map_id))
            .map(|(k, _)| k.clone())
            .collect();

        for key in to_remove {
            vars.remove(&key);
        }
        debug!("Cleared all vars for map {}", map_id.0);
    }

    /// Make a unique key for variable lookup
    fn make_key(
        scope: VarScope,
        map_id: Option<MapId>,
        account_id: Option<AccountId>,
        char_id: Option<CharId>,
        name: &str,
    ) -> String {
        format!("{:?}|{:?}|{:?}|{:?}|{}", scope, map_id, account_id, char_id, name)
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
    use rathena_common::{AccountId, CharId, MapId};

    #[test]
    fn test_map_var_value_int() {
        let val = MapVarValue::Integer(42);
        assert!(val.is_int());
        assert!(!val.is_string());
        assert_eq!(val.as_int(), Some(42));
        assert_eq!(val.as_str(), None);
    }

    #[test]
    fn test_map_var_value_string() {
        let val = MapVarValue::String("hello".to_string());
        assert!(!val.is_int());
        assert!(val.is_string());
        assert_eq!(val.as_int(), None);
        assert_eq!(val.as_str(), Some("hello"));
    }

    #[test]
    fn test_map_var_value_default() {
        let val = MapVarValue::default();
        assert!(val.is_int());
        assert_eq!(val.as_int(), Some(0));
    }

    #[tokio::test]
    async fn test_set_and_get_int() {
        let registry = MapVarRegistry::new();
        registry
            .set_int(
                "strength",
                100,
                VarScope::Account,
                VarTarget::Account(AccountId(42)),
                1000,
            )
            .await;

        let val = registry
            .get_int("strength", VarScope::Account, None, Some(AccountId(42)), None)
            .await;
        assert_eq!(val, 100);
    }

    #[tokio::test]
    async fn test_set_and_get_string() {
        let registry = MapVarRegistry::new();
        registry
            .set_string(
                "nickname",
                "Hero".to_string(),
                VarScope::Character,
                VarTarget::Character(CharId(7)),
                1000,
            )
            .await;

        let val = registry
            .get_string("nickname", VarScope::Character, None, None, Some(CharId(7)))
            .await;
        assert_eq!(val, "Hero");
    }

    #[tokio::test]
    async fn test_get_int_default_zero() {
        let registry = MapVarRegistry::new();
        let val = registry
            .get_int("nonexistent", VarScope::Global, None, None, None)
            .await;
        assert_eq!(val, 0);
    }

    #[tokio::test]
    async fn test_get_string_default_empty() {
        let registry = MapVarRegistry::new();
        let val = registry
            .get_string("nonexistent", VarScope::Global, None, None, None)
            .await;
        assert_eq!(val, "");
    }

    #[tokio::test]
    async fn test_map_scope() {
        let registry = MapVarRegistry::new();
        registry
            .set_int("mob_count", 50, VarScope::Map, VarTarget::Map(MapId(1)), 1000)
            .await;

        // Should be visible on map 1
        let val = registry
            .get_int("mob_count", VarScope::Map, Some(MapId(1)), None, None)
            .await;
        assert_eq!(val, 50);

        // Should NOT be visible on map 2 (different map)
        let val = registry
            .get_int("mob_count", VarScope::Map, Some(MapId(2)), None, None)
            .await;
        assert_eq!(val, 0);
    }

    #[tokio::test]
    async fn test_delete_var() {
        let registry = MapVarRegistry::new();
        registry
            .set_int("temp", 42, VarScope::Global, VarTarget::Global, 1000)
            .await;

        assert_eq!(registry.get_int("temp", VarScope::Global, None, None, None).await, 42);

        assert!(registry.delete_var("temp", VarScope::Global, None, None, None).await);

        assert_eq!(registry.get_int("temp", VarScope::Global, None, None, None).await, 0);
    }

    #[tokio::test]
    async fn test_scope_isolation() {
        let registry = MapVarRegistry::new();

        // Same name, different scopes
        registry
            .set_int("var", 10, VarScope::Global, VarTarget::Global, 1000)
            .await;
        registry
            .set_int("var", 20, VarScope::Account, VarTarget::Account(AccountId(1)), 1000)
            .await;
        registry
            .set_int("var", 30, VarScope::Character, VarTarget::Character(CharId(1)), 1000)
            .await;

        assert_eq!(registry.get_int("var", VarScope::Global, None, None, None).await, 10);
        assert_eq!(
            registry
                .get_int("var", VarScope::Account, None, Some(AccountId(1)), None)
                .await,
            20
        );
        assert_eq!(
            registry
                .get_int("var", VarScope::Character, None, None, Some(CharId(1)))
                .await,
            30
        );
    }

    #[tokio::test]
    async fn test_get_vars_for_map() {
        let registry = MapVarRegistry::new();
        registry
            .set_int("a", 1, VarScope::Map, VarTarget::Map(MapId(1)), 1000)
            .await;
        registry
            .set_int("b", 2, VarScope::Map, VarTarget::Map(MapId(1)), 1000)
            .await;
        registry
            .set_int("c", 3, VarScope::Map, VarTarget::Map(MapId(2)), 1000)
            .await;

        let map1_vars = registry.get_vars_for_map(MapId(1)).await;
        assert_eq!(map1_vars.len(), 2);

        let map2_vars = registry.get_vars_for_map(MapId(2)).await;
        assert_eq!(map2_vars.len(), 1);
    }

    #[tokio::test]
    async fn test_get_vars_for_account() {
        let registry = MapVarRegistry::new();
        registry
            .set_int("a", 1, VarScope::Account, VarTarget::Account(AccountId(1)), 1000)
            .await;
        registry
            .set_int("b", 2, VarScope::Account, VarTarget::Account(AccountId(1)), 1000)
            .await;
        registry
            .set_int("c", 3, VarScope::Account, VarTarget::Account(AccountId(2)), 1000)
            .await;

        let acc1_vars = registry.get_vars_for_account(AccountId(1)).await;
        assert_eq!(acc1_vars.len(), 2);

        let acc2_vars = registry.get_vars_for_account(AccountId(2)).await;
        assert_eq!(acc2_vars.len(), 1);
    }

    #[tokio::test]
    async fn test_clear_map_vars() {
        let registry = MapVarRegistry::new();
        registry
            .set_int("a", 1, VarScope::Map, VarTarget::Map(MapId(1)), 1000)
            .await;
        registry
            .set_int("b", 2, VarScope::Global, VarTarget::Global, 1000)
            .await;

        assert_eq!(
            registry.get_int("a", VarScope::Map, Some(MapId(1)), None, None).await,
            1
        );
        assert_eq!(registry.get_int("b", VarScope::Global, None, None, None).await, 2);

        registry.clear_map_vars(MapId(1)).await;

        assert_eq!(
            registry.get_int("a", VarScope::Map, Some(MapId(1)), None, None).await,
            0
        );
        // Global var should remain
        assert_eq!(registry.get_int("b", VarScope::Global, None, None, None).await, 2);
    }

    #[tokio::test]
    async fn test_var_count() {
        let registry = MapVarRegistry::new();
        assert_eq!(registry.var_count().await, 0);

        registry
            .set_int("a", 1, VarScope::Global, VarTarget::Global, 1000)
            .await;
        registry
            .set_string("b", "x".to_string(), VarScope::Global, VarTarget::Global, 1000)
            .await;

        assert_eq!(registry.var_count().await, 2);
    }

    #[test]
    fn test_var_scope_serialization() {
        assert_eq!(serde_json::to_string(&VarScope::Global).unwrap(), "\"Global\"");
        assert_eq!(serde_json::to_string(&VarScope::Account).unwrap(), "\"Account\"");
        assert_eq!(serde_json::to_string(&VarScope::Character).unwrap(), "\"Character\"");
        assert_eq!(serde_json::to_string(&VarScope::Map).unwrap(), "\"Map\"");
    }

    #[test]
    fn test_map_var_value_serialization() {
        let int_val = MapVarValue::Integer(42);
        let json = serde_json::to_string(&int_val).unwrap();
        assert!(json.contains("42"));

        let str_val = MapVarValue::String("hello".to_string());
        let json = serde_json::to_string(&str_val).unwrap();
        assert!(json.contains("hello"));

        let deserialized: MapVarValue = serde_json::from_str(&json).unwrap();
        assert!(deserialized.is_string());
        assert_eq!(deserialized.as_str(), Some("hello"));
    }
}
