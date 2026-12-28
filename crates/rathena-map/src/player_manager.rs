//! PlayerManager — manages all player entities on the map server.
//! Provides registration, lookup, and lifecycle management for PlayerEntity instances.

use crate::player_entity::PlayerEntity;
use rathena_common::{CharId, EntityId, MapId};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::debug;

/// Player session state — tracks connection-related info
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerSession {
    pub entity_id: EntityId,
    pub char_id: CharId,
    pub map_id: MapId,
    pub connected_at: u64,
    pub last_activity: u64,
    pub is_afk: bool,
    /// TRUE, sobald sich persistenzrelevante Charakterdaten (Stats, Zeny, Inventar, …)
    /// seit dem letzten erfolgreichen Save geändert haben. Der gestaffelte Save-Worker
    /// schreibt nur `dirty == true`-Sessions -> AFK-/Vending-Chars ohne Änderung erzeugen 0 DB-Writes.
    pub dirty: bool,
    /// Unix-Millis, wann `mark_dirty` das letzte Mal aufgerufen wurde (None = nicht dirty).
    /// Wird für save_worker_oldest_dirty_age_seconds verwendet.
    pub dirty_since: Option<u64>,
}

impl Default for PlayerSession {
    fn default() -> Self {
        Self {
            entity_id: EntityId(0),
            char_id: CharId(0),
            map_id: MapId(0),
            connected_at: 0,
            last_activity: 0,
            is_afk: false,
            dirty: false,
            dirty_since: None,
        }
    }
}

/// Player manager — manages all player entities and their sessions
#[derive(Debug, Clone, Default)]
pub struct PlayerManager {
    players: Arc<RwLock<HashMap<EntityId, PlayerEntity>>>,
    sessions: Arc<RwLock<HashMap<EntityId, PlayerSession>>>,
    char_to_entity: Arc<RwLock<HashMap<CharId, EntityId>>>,
    next_id: Arc<RwLock<u32>>,
}

impl PlayerManager {
    /// Create a new empty PlayerManager
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a new player and return its EntityId
    pub async fn register_player(&self, player: PlayerEntity, now: u64) -> EntityId {
        let mut next_id = self.next_id.write().await;
        let id = EntityId(*next_id);
        *next_id = id.0.wrapping_add(1);

        let mut players = self.players.write().await;
        players.insert(id, player);

        let mut sessions = self.sessions.write().await;
        sessions.insert(
            id,
            PlayerSession {
                entity_id: id,
                char_id: players.get(&id).map(|p| p.char_id).unwrap_or(CharId(0)),
                map_id: players.get(&id).map(|p| p.map_id).unwrap_or(MapId(0)),
                connected_at: now,
                last_activity: now,
                is_afk: false,
                dirty: false,
                dirty_since: None,
            },
        );

        let mut char_map = self.char_to_entity.write().await;
        if let Some(p) = players.get(&id) {
            char_map.insert(p.char_id, id);
        }

        debug!(
            "Registered player {} (char_id={})",
            id.0,
            players.get(&id).map(|p| p.char_id.0).unwrap_or(0)
        );
        id
    }

    /// Remove a player by EntityId
    pub async fn remove_player(&self, entity_id: EntityId) -> Option<PlayerEntity> {
        let mut players = self.players.write().await;
        let removed = players.remove(&entity_id);

        if let Some(ref p) = removed {
            let mut sessions = self.sessions.write().await;
            sessions.remove(&entity_id);

            let mut char_map = self.char_to_entity.write().await;
            char_map.remove(&p.char_id);

            debug!("Removed player {} (char_id={})", entity_id.0, p.char_id.0);
        }

        removed
    }

    /// Get a player by EntityId
    pub async fn get_player(&self, entity_id: EntityId) -> Option<PlayerEntity> {
        let players = self.players.read().await;
        players.get(&entity_id).cloned()
    }

    /// Get a player by CharId
    pub async fn get_player_by_char(&self, char_id: CharId) -> Option<PlayerEntity> {
        let char_map = self.char_to_entity.read().await;
        let entity_id = char_map.get(&char_id)?;

        let players = self.players.read().await;
        players.get(entity_id).cloned()
    }

    /// Update a player entity
    pub async fn update_player(&self, entity_id: EntityId, player: PlayerEntity) -> bool {
        let mut players = self.players.write().await;
        if let std::collections::hash_map::Entry::Occupied(mut e) = players.entry(entity_id) {
            e.insert(player);
            debug!("Updated player {}", entity_id.0);
            true
        } else {
            false
        }
    }

    /// Get player session
    pub async fn get_session(&self, entity_id: EntityId) -> Option<PlayerSession> {
        let sessions = self.sessions.read().await;
        sessions.get(&entity_id).cloned()
    }

    /// Update player session activity
    pub async fn update_activity(&self, entity_id: EntityId, now: u64) -> bool {
        let mut sessions = self.sessions.write().await;
        if let Some(session) = sessions.get_mut(&entity_id) {
            session.is_afk = now.saturating_sub(session.last_activity) > 300; // 5 min AFK
            session.last_activity = now;
            true
        } else {
            false
        }
    }

    /// Set player AFK status
    pub async fn set_afk(&self, entity_id: EntityId, afk: bool) -> bool {
        let mut sessions = self.sessions.write().await;
        if let Some(session) = sessions.get_mut(&entity_id) {
            session.is_afk = afk;
            true
        } else {
            false
        }
    }

    /// Markiert eine Session als schmutzig (persistenzrelevante Änderung).
    /// Gibt false zurück, wenn die Session nicht existiert.
    pub async fn mark_dirty(&self, entity_id: EntityId) -> bool {
        let mut sessions = self.sessions.write().await;
        if let Some(session) = sessions.get_mut(&entity_id) {
            session.dirty = true;
            session.dirty_since = Some(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis() as u64,
            );
            true
        } else {
            false
        }
    }

    /// Markiert eine Session als gespeichert (dirty-Flag zurücksetzen).
    pub async fn clear_dirty(&self, entity_id: EntityId) -> bool {
        let mut sessions = self.sessions.write().await;
        if let Some(session) = sessions.get_mut(&entity_id) {
            session.dirty = false;
            session.dirty_since = None;
            true
        } else {
            false
        }
    }

    /// Gibt true zurück, wenn die Session existiert und als schmutzig markiert ist.
    pub async fn is_dirty(&self, entity_id: EntityId) -> Option<bool> {
        let sessions = self.sessions.read().await;
        sessions.get(&entity_id).map(|s| s.dirty)
    }

    /// Liefert alle Entity-IDs, die schmutzig sind UND nicht AFK -> nur diese
    /// werden vom gestaffelten Save-Worker in die DB geschrieben.
    pub async fn dirty_non_afk_ids(&self) -> Vec<EntityId> {
        let sessions = self.sessions.read().await;
        sessions
            .iter()
            .filter(|(_, s)| s.dirty && !s.is_afk)
            .map(|(id, _)| *id)
            .collect()
    }

    /// Liefert das Alter (in Sekunden) des ältesten dirty Eintrags oder 0,
    /// wenn keine dirty Sessions vorhanden sind. Wird für
    /// save_worker_oldest_dirty_age_seconds verwendet.
    pub async fn oldest_dirty_age_seconds(&self) -> u64 {
        let sessions = self.sessions.read().await;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        sessions
            .values()
            .filter_map(|s| s.dirty_since.map(|ds| now.saturating_sub(ds) / 1000))
            .max()
            .unwrap_or(0)
    }

    /// Get player count
    pub async fn player_count(&self) -> usize {
        let players = self.players.read().await;
        players.len()
    }

    /// Check if a char_id is already logged in
    pub async fn is_char_logged_in(&self, char_id: CharId) -> bool {
        let char_map = self.char_to_entity.read().await;
        char_map.contains_key(&char_id)
    }

    /// Get all player entity IDs
    pub async fn get_all_entity_ids(&self) -> Vec<EntityId> {
        let players = self.players.read().await;
        players.keys().copied().collect()
    }

    /// Iterate over all players
    pub async fn iter_players<F>(&self, mut f: F)
    where
        F: FnMut(EntityId, &PlayerEntity),
    {
        let players = self.players.read().await;
        for (id, player) in players.iter() {
            f(*id, player);
        }
    }

    /// Get players on a specific map
    pub async fn get_players_on_map(&self, map_id: MapId) -> Vec<PlayerEntity> {
        let players = self.players.read().await;
        players.values().filter(|p| p.map_id == map_id).cloned().collect()
    }

    /// Set player map
    pub async fn set_player_map(&self, entity_id: EntityId, map_id: MapId) -> bool {
        let mut players = self.players.write().await;
        if let Some(player) = players.get_mut(&entity_id) {
            player.map_id = map_id;
            player.touch();

            // Update session
            let mut sessions = self.sessions.write().await;
            if let Some(session) = sessions.get_mut(&entity_id) {
                session.map_id = map_id;
            }

            debug!("Player {} moved to map {}", entity_id.0, map_id.0);
            true
        } else {
            false
        }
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
    use rathena_common::MapId;

    #[tokio::test]
    async fn test_register_and_get_player() {
        let manager = PlayerManager::new();
        let player = PlayerEntity::new(EntityId(0), CharId(42), 100, "TestHero".to_string(), MapId(5));
        let id = manager.register_player(player, 1000).await;
        assert_eq!(id, EntityId(0));

        let retrieved = manager.get_player(id).await;
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().name, "TestHero");
    }

    #[tokio::test]
    async fn test_get_player_by_char() {
        let manager = PlayerManager::new();
        let player = PlayerEntity::new(EntityId(0), CharId(42), 100, "Hero".to_string(), MapId(5));
        manager.register_player(player, 1000).await;

        let found = manager.get_player_by_char(CharId(42)).await;
        assert!(found.is_some());
        assert_eq!(found.unwrap().name, "Hero");

        let not_found = manager.get_player_by_char(CharId(999)).await;
        assert!(not_found.is_none());
    }

    #[tokio::test]
    async fn test_remove_player() {
        let manager = PlayerManager::new();
        let player = PlayerEntity::new(EntityId(0), CharId(42), 100, "Temp".to_string(), MapId(1));
        let id = manager.register_player(player, 1000).await;

        assert!(manager.get_player(id).await.is_some());
        let removed = manager.remove_player(id).await;
        assert!(removed.is_some());
        assert!(manager.get_player(id).await.is_none());
    }

    #[tokio::test]
    async fn test_is_char_logged_in() {
        let manager = PlayerManager::new();
        let player = PlayerEntity::new(EntityId(0), CharId(42), 100, "Hero".to_string(), MapId(1));
        manager.register_player(player, 1000).await;

        assert!(manager.is_char_logged_in(CharId(42)).await);
        assert!(!manager.is_char_logged_in(CharId(999)).await);
    }

    #[tokio::test]
    async fn test_player_count() {
        let manager = PlayerManager::new();
        assert_eq!(manager.player_count().await, 0);

        let p1 = PlayerEntity::new(EntityId(0), CharId(1), 1, "A".to_string(), MapId(1));
        let p2 = PlayerEntity::new(EntityId(0), CharId(2), 2, "B".to_string(), MapId(1));
        manager.register_player(p1, 1000).await;
        manager.register_player(p2, 1000).await;

        assert_eq!(manager.player_count().await, 2);
    }

    #[tokio::test]
    async fn test_update_activity() {
        let manager = PlayerManager::new();
        let player = PlayerEntity::new(EntityId(0), CharId(42), 100, "Hero".to_string(), MapId(1));
        manager.register_player(player, 1000).await;

        assert!(manager.update_activity(EntityId(0), 2000).await);
        let session = manager.get_session(EntityId(0)).await.unwrap();
        assert_eq!(session.last_activity, 2000);
        assert!(session.is_afk); // 1000 seconds since registration > 300

        // Advance time past AFK threshold
        assert!(manager.update_activity(EntityId(0), 5000).await);
        let session = manager.get_session(EntityId(0)).await.unwrap();
        assert!(session.is_afk); // 3000 seconds since last activity > 300
    }

    #[tokio::test]
    async fn test_set_afk() {
        let manager = PlayerManager::new();
        let player = PlayerEntity::new(EntityId(0), CharId(42), 100, "Hero".to_string(), MapId(1));
        manager.register_player(player, 1000).await;

        assert!(manager.set_afk(EntityId(0), true).await);
        let session = manager.get_session(EntityId(0)).await.unwrap();
        assert!(session.is_afk);

        assert!(manager.set_afk(EntityId(0), false).await);
        let session = manager.get_session(EntityId(0)).await.unwrap();
        assert!(!session.is_afk);
    }

    #[tokio::test]
    async fn test_set_player_map() {
        let manager = PlayerManager::new();
        let player = PlayerEntity::new(EntityId(0), CharId(42), 100, "Hero".to_string(), MapId(1));
        manager.register_player(player, 1000).await;

        assert!(manager.set_player_map(EntityId(0), MapId(5)).await);
        let player = manager.get_player(EntityId(0)).await.unwrap();
        assert_eq!(player.map_id, MapId(5));

        let session = manager.get_session(EntityId(0)).await.unwrap();
        assert_eq!(session.map_id, MapId(5));
    }

    #[tokio::test]
    async fn test_get_players_on_map() {
        let manager = PlayerManager::new();
        let p1 = PlayerEntity::new(EntityId(0), CharId(1), 1, "A".to_string(), MapId(1));
        let p2 = PlayerEntity::new(EntityId(0), CharId(2), 2, "B".to_string(), MapId(1));
        let p3 = PlayerEntity::new(EntityId(0), CharId(3), 3, "C".to_string(), MapId(2));
        manager.register_player(p1, 1000).await;
        manager.register_player(p2, 1000).await;
        manager.register_player(p3, 1000).await;

        let map1_players = manager.get_players_on_map(MapId(1)).await;
        assert_eq!(map1_players.len(), 2);

        let map2_players = manager.get_players_on_map(MapId(2)).await;
        assert_eq!(map2_players.len(), 1);
    }

    #[tokio::test]
    async fn test_iter_players() {
        let manager = PlayerManager::new();
        let p1 = PlayerEntity::new(EntityId(0), CharId(1), 1, "A".to_string(), MapId(1));
        let p2 = PlayerEntity::new(EntityId(0), CharId(2), 2, "B".to_string(), MapId(1));
        manager.register_player(p1, 1000).await;
        manager.register_player(p2, 1000).await;

        let mut count = 0;
        manager
            .iter_players(|id, player| {
                count += 1;
                assert!(!player.name.is_empty());
                let _ = id;
            })
            .await;
        assert_eq!(count, 2);
    }

    #[tokio::test]
    async fn test_update_player() {
        let manager = PlayerManager::new();
        let player = PlayerEntity::new(EntityId(0), CharId(42), 100, "Original".to_string(), MapId(1));
        manager.register_player(player, 1000).await;

        let updated = PlayerEntity::new(EntityId(0), CharId(42), 100, "Updated".to_string(), MapId(5));
        assert!(manager.update_player(EntityId(0), updated).await);

        let retrieved = manager.get_player(EntityId(0)).await.unwrap();
        assert_eq!(retrieved.name, "Updated");
        assert_eq!(retrieved.map_id, MapId(5));
    }

    #[tokio::test]
    async fn test_update_nonexistent_player() {
        let manager = PlayerManager::new();
        let player = PlayerEntity::new(EntityId(999), CharId(42), 100, "Ghost".to_string(), MapId(1));
        assert!(!manager.update_player(EntityId(999), player).await);
    }

    #[test]
    fn test_player_session_default() {
        let session = PlayerSession::default();
        assert_eq!(session.entity_id, EntityId(0));
        assert_eq!(session.char_id, CharId(0));
        assert!(!session.is_afk);
    }
}
