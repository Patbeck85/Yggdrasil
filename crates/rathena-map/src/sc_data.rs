//! SC Data module — status change data management.
//! Tracks persistent status changes (SC_*) on player entities such as
//! buffs, debuffs, and status effects.

use rathena_common::EntityId;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::debug;

/// Status change type — mirrors rAthena `sc_type` enum (vendor/rathena-ref/src/map/status.hpp).
/// Only the core SCs used by WP-8.3 are enumerated; rare/event SCs use `Custom(u16)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ScType {
    /// Stats up
    StrUp,
    AgiUp,
    VitUp,
    IntUp,
    DexUp,
    LukUp,
    /// Stats down
    StrDown,
    AgiDown,
    VitDown,
    IntDown,
    DexDown,
    LukDown,
    /// Combat
    Berserk,
    Sight,
    Blessing,
    AgiUp2,
    /// Defensive
    Impositio,
    Suffragium,
    Aspersio,
    /// Healing/regeneration
    AutoBerserk,
    AutoCounter,
    AutoReflect,
    Regeneration,
    /// Movement
    SpeedUp,
    SpeedDown,
    /// Elemental
    FireElement,
    WaterElement,
    WindElement,
    EarthElement,
    PoisonElement,
    HolyElement,
    UndeadElement,
    /// Special
    Hide,
    Cloaking,
    SightTracker,
    Autoguard,
    SoulLink,
    /// Kyrie — Hit-Barriere, absorbiert Schaden bis Limit
    Kyrie,
    /// Lex Aeterna — nächster Hit wird verdoppelt, dann verbraucht
    Aeterna,
    /// EDP — Enchant Deadly Poison, starker ATK-Bonus + Gift-Element
    Edp,
    /// Steel Body — reduziert eingehenden Schaden massiv
    SteelBody,
    /// Millennium Shield — Schadensbarriere (Rune Knight, RK_MILLENNIUMSHIELD)
    MillenniumShield,
    /// Rolling Cutter — Treffer-Counter, maximal 10 Stapel (GC_ROLLINGCUTTER)
    RollingCutter,
    /// Max Pain — reflektiert magischen Schaden zurück auf den Angreifer (NPC_MAXPAIN)
    MaxPain,
    /// Stone Skin — physische Schadensreduktion (NPC_STONESKIN)
    Stoneskin,
    /// Anti Magic — magische Schadensreduktion (NPC_ANTIMAGIC)
    Antimagic,
    /// Invincible — vollständige Schadensimmunität für eine Zeit (NPC_INVINCIBLE)
    Invincible,
    /// Hallucination Walk — Verwirrung, die bei Treffern ausgelöst werden kann (NPC_HALLUCINATIONWALK)
    HallucinationWalk,
    /// Assumptio — erhöht DEF (Pre-RE) / erhält Schaden (RE)
    Assumptio,
    /// Twohand Quicken — ASPD-Bonus für Zweihand-Waffen
    TwohandQuicken,
    /// Adrenaline — ASPD + Krit-Bonus
    Adrenaline,
    /// Quagmire — verlangsamt und senkt HIT/FLEE im Bereich
    Quagmire,
    /// Burning — DoT, Feuer-Element-Schaden pro Tick
    Burning,
    /// Confusion — verwirrt, zufällige Aktionen
    Confusion,
    /// Common ailments (from C++ sc_type SC_COMMON_MIN..SC_COMMON_MAX)
    Stone,
    Freeze,
    Stun,
    Sleep,
    Poison,
    Curse,
    Silence,
    Blind,
    Bleeding,
    DPoison,
    /// Stat modifiers (bonus* / SC_INC*)
    IncStr,
    IncAgi,
    IncVit,
    IncInt,
    IncDex,
    IncLuk,
    IncHit,
    IncFlee,
    IncAtkRate,
    IncMatkRate,
    IncDefRate,
    IncMdefRate,
    /// ASPD / movement speed
    AspdPotion,
    WalkSpeed,
    /// Max HP / SP modifiers
    IncMaxHp,
    IncMaxSp,
    /// Item bonus / autoscript trigger
    ItemScript,
    /// Custom (for SCs not explicitly enumerated above)
    Custom(u16),
    /// Skill cooldown tracking
    Cooldown,
}

impl Default for ScType {
    fn default() -> Self {
        ScType::Custom(0)
    }
}

/// A single status change entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScEntry {
    pub sc_type: ScType,
    pub level: u16,
    pub tick_interval_ms: u32,
    pub remaining_ms: u32,
    pub value: i32,                         // Effect value (heal amount, stat bonus, etc.)
    pub source_entity_id: Option<EntityId>, // Who applied this SC
}

impl ScEntry {
    /// Create a new SC entry
    pub fn new(sc_type: ScType, level: u16, duration_ms: u32, value: i32) -> Self {
        Self {
            sc_type,
            level,
            tick_interval_ms: 1000, // Default 1 second ticks
            remaining_ms: duration_ms,
            value,
            source_entity_id: None,
        }
    }

    /// Check if the SC has expired
    pub fn is_expired(&self, now_ms: u64, start_ms: u64) -> bool {
        now_ms.saturating_sub(start_ms) >= self.remaining_ms as u64
    }

    /// Get remaining time in seconds
    pub fn remaining_secs(&self) -> u32 {
        self.remaining_ms / 1000
    }
}

/// Player's SC data collection
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ScData {
    /// Active status changes
    pub sc_entries: HashMap<ScType, ScEntry>,
}

impl ScData {
    /// Create empty SC data
    pub fn new() -> Self {
        Self::default()
    }

    /// Add or update an SC entry
    pub fn add_sc(&mut self, sc_type: ScType, entry: ScEntry) {
        self.sc_entries.insert(sc_type, entry);
    }

    /// Remove an SC entry
    pub fn remove_sc(&mut self, sc_type: ScType) -> Option<ScEntry> {
        self.sc_entries.remove(&sc_type)
    }

    /// Get an SC entry
    pub fn get_sc(&self, sc_type: ScType) -> Option<&ScEntry> {
        self.sc_entries.get(&sc_type)
    }

    /// Check if player has an active SC
    pub fn has_sc(&self, sc_type: ScType) -> bool {
        self.sc_entries.contains_key(&sc_type)
    }

    /// Get all active SCs
    pub fn active_scs(&self) -> Vec<ScType> {
        self.sc_entries.keys().copied().collect()
    }

    /// Clear all SCs
    pub fn clear_all(&mut self) {
        self.sc_entries.clear();
    }

    /// Count active SCs
    pub fn sc_count(&self) -> usize {
        self.sc_entries.len()
    }

    /// Tick all SCs (reduce remaining time)
    pub fn tick(&mut self, delta_ms: u32) {
        let expired: Vec<ScType> = self
            .sc_entries
            .iter_mut()
            .filter_map(|(sc_type, entry)| {
                if entry.remaining_ms <= delta_ms {
                    Some(*sc_type)
                } else {
                    entry.remaining_ms = entry.remaining_ms.saturating_sub(delta_ms);
                    None
                }
            })
            .collect();

        for sc_type in expired {
            self.sc_entries.remove(&sc_type);
        }
    }
}

/// SC Data manager — manages SC data for all player entities
#[derive(Debug, Clone, Default)]
pub struct ScDataManager {
    sc_data: Arc<RwLock<HashMap<EntityId, ScData>>>,
}

impl ScDataManager {
    /// Create a new empty ScDataManager
    pub fn new() -> Self {
        Self::default()
    }

    /// Get SC data for an entity
    pub async fn get_sc_data(&self, entity_id: EntityId) -> ScData {
        let sc_data = self.sc_data.read().await;
        sc_data.get(&entity_id).cloned().unwrap_or_default()
    }

    /// Set SC data for an entity
    pub async fn set_sc_data(&self, entity_id: EntityId, data: ScData) {
        let mut sc_data = self.sc_data.write().await;
        sc_data.insert(entity_id, data);
        debug!("Set SC data for entity {}", entity_id.0);
    }

    /// Add an SC to an entity
    pub async fn add_sc(&self, entity_id: EntityId, sc_type: ScType, entry: ScEntry) {
        let entry_level = entry.level;
        let mut sc_data = self.sc_data.write().await;
        let data = sc_data.entry(entity_id).or_default();
        data.add_sc(sc_type, entry);
        debug!(
            "Added SC {:?} (level {}) to entity {}",
            sc_type, entry_level, entity_id.0
        );
    }

    /// Remove an SC from an entity
    pub async fn remove_sc(&self, entity_id: EntityId, sc_type: ScType) -> Option<ScEntry> {
        let mut sc_data = self.sc_data.write().await;
        if let Some(data) = sc_data.get_mut(&entity_id) {
            let removed = data.remove_sc(sc_type);
            if removed.is_some() {
                debug!("Removed SC {:?} from entity {}", sc_type, entity_id.0);
            }
            removed
        } else {
            None
        }
    }

    /// Check if entity has an SC
    pub async fn has_sc(&self, entity_id: EntityId, sc_type: ScType) -> bool {
        let sc_data = self.sc_data.read().await;
        sc_data.get(&entity_id).map(|d| d.has_sc(sc_type)).unwrap_or(false)
    }

    /// Tick all SCs for all entities
    pub async fn tick_all(&self, delta_ms: u32) {
        let mut sc_data = self.sc_data.write().await;
        for data in sc_data.values_mut() {
            data.tick(delta_ms);
        }
    }

    /// Clear all SCs for an entity (e.g., on logout)
    pub async fn clear_entity(&self, entity_id: EntityId) {
        let mut sc_data = self.sc_data.write().await;
        sc_data.remove(&entity_id);
        debug!("Cleared all SCs for entity {}", entity_id.0);
    }

    /// Get SC count for an entity
    pub async fn sc_count(&self, entity_id: EntityId) -> usize {
        let sc_data = self.sc_data.read().await;
        sc_data.get(&entity_id).map(|d| d.sc_count()).unwrap_or(0)
    }

    /// Get total entity count with SCs
    pub async fn entity_count(&self) -> usize {
        let sc_data = self.sc_data.read().await;
        sc_data.len()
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
    fn test_sc_entry_new() {
        let entry = ScEntry::new(ScType::Blessing, 5, 60000, 10);
        assert_eq!(entry.sc_type, ScType::Blessing);
        assert_eq!(entry.level, 5);
        assert_eq!(entry.remaining_ms, 60000);
        assert_eq!(entry.value, 10);
        assert_eq!(entry.remaining_secs(), 60);
    }

    #[test]
    fn test_sc_entry_is_expired() {
        let entry = ScEntry::new(ScType::SpeedUp, 1, 5000, 0);
        assert!(!entry.is_expired(1000, 0));
        assert!(!entry.is_expired(4000, 0));
        assert!(entry.is_expired(5000, 0));
        assert!(entry.is_expired(10000, 0));
    }

    #[test]
    fn test_sc_data_add_remove() {
        let mut data = ScData::new();
        assert!(!data.has_sc(ScType::Blessing));

        data.add_sc(ScType::Blessing, ScEntry::new(ScType::Blessing, 3, 30000, 5));
        assert!(data.has_sc(ScType::Blessing));
        assert_eq!(data.sc_count(), 1);

        let removed = data.remove_sc(ScType::Blessing);
        assert!(removed.is_some());
        assert!(!data.has_sc(ScType::Blessing));
        assert_eq!(data.sc_count(), 0);
    }

    #[test]
    fn test_sc_data_active_scs() {
        let mut data = ScData::new();
        data.add_sc(ScType::StrUp, ScEntry::new(ScType::StrUp, 2, 10000, 0));
        data.add_sc(ScType::AgiUp, ScEntry::new(ScType::AgiUp, 2, 10000, 0));
        data.add_sc(ScType::Blessing, ScEntry::new(ScType::Blessing, 1, 10000, 0));

        let active = data.active_scs();
        assert_eq!(active.len(), 3);
        assert!(active.contains(&ScType::StrUp));
        assert!(active.contains(&ScType::AgiUp));
        assert!(active.contains(&ScType::Blessing));
    }

    #[test]
    fn test_sc_data_tick() {
        let mut data = ScData::new();
        data.add_sc(ScType::StrUp, ScEntry::new(ScType::StrUp, 1, 5000, 0));

        data.tick(2000);
        assert!(data.has_sc(ScType::StrUp));
        assert_eq!(data.get_sc(ScType::StrUp).unwrap().remaining_ms, 3000);

        data.tick(3000);
        assert!(!data.has_sc(ScType::StrUp));
    }

    #[test]
    fn test_sc_data_clear_all() {
        let mut data = ScData::new();
        data.add_sc(ScType::StrUp, ScEntry::new(ScType::StrUp, 1, 10000, 0));
        data.add_sc(ScType::AgiUp, ScEntry::new(ScType::AgiUp, 1, 10000, 0));
        assert_eq!(data.sc_count(), 2);

        data.clear_all();
        assert_eq!(data.sc_count(), 0);
    }

    #[tokio::test]
    async fn test_sc_manager_add_and_has() {
        let manager = ScDataManager::new();
        let entry = ScEntry::new(ScType::Blessing, 5, 30000, 10);

        manager.add_sc(EntityId(1), ScType::Blessing, entry).await;
        assert!(manager.has_sc(EntityId(1), ScType::Blessing).await);
        assert!(!manager.has_sc(EntityId(1), ScType::StrUp).await);
        assert!(!manager.has_sc(EntityId(2), ScType::Blessing).await);
    }

    #[tokio::test]
    async fn test_sc_manager_remove() {
        let manager = ScDataManager::new();
        manager
            .add_sc(
                EntityId(1),
                ScType::Blessing,
                ScEntry::new(ScType::Blessing, 1, 10000, 0),
            )
            .await;

        let removed = manager.remove_sc(EntityId(1), ScType::Blessing).await;
        assert!(removed.is_some());
        assert!(!manager.has_sc(EntityId(1), ScType::Blessing).await);
    }

    #[tokio::test]
    async fn test_sc_manager_clear_entity() {
        let manager = ScDataManager::new();
        manager
            .add_sc(EntityId(1), ScType::StrUp, ScEntry::new(ScType::StrUp, 1, 10000, 0))
            .await;
        manager
            .add_sc(EntityId(1), ScType::AgiUp, ScEntry::new(ScType::AgiUp, 1, 10000, 0))
            .await;
        assert_eq!(manager.sc_count(EntityId(1)).await, 2);

        manager.clear_entity(EntityId(1)).await;
        assert_eq!(manager.sc_count(EntityId(1)).await, 0);
    }

    #[tokio::test]
    async fn test_sc_manager_tick_all() {
        let manager = ScDataManager::new();
        manager
            .add_sc(EntityId(1), ScType::StrUp, ScEntry::new(ScType::StrUp, 1, 5000, 0))
            .await;
        manager
            .add_sc(EntityId(2), ScType::AgiUp, ScEntry::new(ScType::AgiUp, 1, 10000, 0))
            .await;

        manager.tick_all(3000).await;

        // Entity 1 SC should have 2000ms remaining
        assert!(manager.has_sc(EntityId(1), ScType::StrUp).await);
        let data = manager.get_sc_data(EntityId(1)).await;
        assert_eq!(data.get_sc(ScType::StrUp).unwrap().remaining_ms, 2000);

        // Entity 2 SC should have 7000ms remaining
        assert!(manager.has_sc(EntityId(2), ScType::AgiUp).await);
        let data = manager.get_sc_data(EntityId(2)).await;
        assert_eq!(data.get_sc(ScType::AgiUp).unwrap().remaining_ms, 7000);
    }

    #[tokio::test]
    async fn test_sc_manager_entity_count() {
        let manager = ScDataManager::new();
        assert_eq!(manager.entity_count().await, 0);

        manager
            .add_sc(EntityId(1), ScType::StrUp, ScEntry::new(ScType::StrUp, 1, 10000, 0))
            .await;
        manager
            .add_sc(EntityId(2), ScType::AgiUp, ScEntry::new(ScType::AgiUp, 1, 10000, 0))
            .await;
        assert_eq!(manager.entity_count().await, 2);

        manager.clear_entity(EntityId(1)).await;
        assert_eq!(manager.entity_count().await, 1);
    }

    #[test]
    fn test_sc_type_serialization() {
        assert_eq!(serde_json::to_string(&ScType::StrUp).unwrap(), "\"StrUp\"");
        assert_eq!(serde_json::to_string(&ScType::Custom(42)).unwrap(), "{\"Custom\":42}");

        let deserialized: ScType = serde_json::from_str("\"Blessing\"").unwrap();
        assert_eq!(deserialized, ScType::Blessing);
    }

    #[test]
    fn test_sc_data_serialization() {
        let mut data = ScData::new();
        data.add_sc(ScType::Blessing, ScEntry::new(ScType::Blessing, 3, 30000, 5));

        let json = serde_json::to_string(&data).unwrap();
        assert!(json.contains("Blessing"));
        assert!(json.contains("30000"));

        let deserialized: ScData = serde_json::from_str(&json).unwrap();
        assert!(deserialized.has_sc(ScType::Blessing));
    }
}
