//! Channels module — chat/map channel system.
//! Manages chat channels (global, guild, party, map, etc.) and player
//! membership within them.

use rathena_common::EntityId;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{debug, info};

/// Channel type — what kind of channel this is
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChannelType {
    /// Global server-wide chat
    Global,
    /// Map-only chat (players on same map)
    Map,
    /// Guild chat
    Guild,
    /// Party chat
    Party,
    /// Whisper/private message
    Whisper,
    /// System/GM announcements
    System,
    /// Trade channel
    Trade,
    /// Looking for group channel
    Lfg,
}

/// Channel configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChannelConfig {
    /// Channel type
    pub channel_type: ChannelType,
    /// Channel name (for named channels like guild/party)
    pub name: String,
    /// Maximum number of members (None = unlimited)
    pub max_members: Option<u32>,
    /// Whether the channel is moderated (only certain users can speak)
    pub moderated: bool,
    /// Whether the channel is muted (no one can speak)
    pub muted: bool,
}

impl Default for ChannelConfig {
    fn default() -> Self {
        Self {
            channel_type: ChannelType::Global,
            name: "Global".to_string(),
            max_members: None,
            moderated: false,
            muted: false,
        }
    }
}

/// A chat channel
#[derive(Debug, Clone)]
pub struct Channel {
    /// Unique channel ID
    pub channel_id: u32,
    /// Channel configuration
    pub config: ChannelConfig,
    /// Member entity IDs
    pub members: Vec<EntityId>,
    /// Whether the channel is active
    pub active: bool,
}

impl Channel {
    /// Check if a member is in the channel
    pub fn has_member(&self, entity_id: EntityId) -> bool {
        self.members.contains(&entity_id)
    }

    /// Get the member count
    pub fn member_count(&self) -> usize {
        self.members.len()
    }

    /// Check if the channel is full
    pub fn is_full(&self) -> bool {
        match self.config.max_members {
            Some(max) => self.members.len() >= max as usize,
            None => false,
        }
    }

    /// Add a member to the channel
    pub fn add_member(&mut self, entity_id: EntityId) -> bool {
        if self.is_full() {
            return false;
        }
        if self.has_member(entity_id) {
            return true;
        }
        self.members.push(entity_id);
        true
    }

    /// Remove a member from the channel
    pub fn remove_member(&mut self, entity_id: EntityId) -> bool {
        let before = self.members.len();
        self.members.retain(|e| *e != entity_id);
        self.members.len() != before
    }

    /// Check if the channel can accept messages (not muted)
    pub fn can_speak(&self) -> bool {
        self.active && !self.config.muted
    }
}

/// Channel manager — manages all chat channels
#[derive(Debug, Clone, Default)]
pub struct ChannelManager {
    channels: Arc<RwLock<HashMap<u32, Channel>>>,
    /// Member-to-channel mapping for quick lookup
    member_channels: Arc<RwLock<HashMap<EntityId, Vec<u32>>>>,
    /// Next available channel ID
    next_id: Arc<RwLock<u32>>,
}

impl ChannelManager {
    /// Create a new empty ChannelManager
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a new channel and return its ID
    pub async fn create_channel(&self, config: ChannelConfig) -> u32 {
        let mut next_id = self.next_id.write().await;
        let id = *next_id;
        *next_id = id.wrapping_add(1);

        let channel_type = config.channel_type;
        let channel = Channel {
            channel_id: id,
            config,
            members: Vec::new(),
            active: true,
        };

        let mut channels = self.channels.write().await;
        channels.insert(id, channel);

        info!("Created channel {} ({:?})", id, channel_type);
        id
    }

    /// Destroy a channel by ID
    pub async fn destroy_channel(&self, channel_id: u32) -> Option<Channel> {
        let mut channels = self.channels.write().await;
        if let Some(channel) = channels.remove(&channel_id) {
            // Remove channel from all members' mappings
            let mut member_channels = self.member_channels.write().await;
            for member_id in &channel.members {
                if let Some(channels_list) = member_channels.get_mut(member_id) {
                    channels_list.retain(|c| *c != channel_id);
                    if channels_list.is_empty() {
                        member_channels.remove(member_id);
                    }
                }
            }
            debug!("Destroyed channel {}", channel_id);
            return Some(channel);
        }
        None
    }

    /// Get a channel by ID
    pub async fn get_channel(&self, channel_id: u32) -> Option<Channel> {
        let channels = self.channels.read().await;
        channels.get(&channel_id).cloned()
    }

    /// Add a member to a channel
    pub async fn add_member(&self, channel_id: u32, entity_id: EntityId) -> bool {
        let mut channels = self.channels.write().await;
        if let Some(channel) = channels.get_mut(&channel_id) {
            if channel.add_member(entity_id) {
                // Update member mapping
                let mut member_channels = self.member_channels.write().await;
                member_channels.entry(entity_id).or_default().push(channel_id);
                debug!("Added member {} to channel {}", entity_id.0, channel_id);
                return true;
            }
        }
        false
    }

    /// Remove a member from a channel
    pub async fn remove_member(&self, channel_id: u32, entity_id: EntityId) -> bool {
        let mut channels = self.channels.write().await;
        if let Some(channel) = channels.get_mut(&channel_id) {
            let removed = channel.remove_member(entity_id);
            if removed {
                let mut member_channels = self.member_channels.write().await;
                if let Some(channels_list) = member_channels.get_mut(&entity_id) {
                    channels_list.retain(|c| *c != channel_id);
                    if channels_list.is_empty() {
                        member_channels.remove(&entity_id);
                    }
                }
                debug!("Removed member {} from channel {}", entity_id.0, channel_id);
                return true;
            }
        }
        false
    }

    /// Remove a member from ALL channels (e.g., on logout)
    pub async fn remove_member_from_all(&self, entity_id: EntityId) {
        let channel_ids = {
            let member_channels = self.member_channels.read().await;
            member_channels.get(&entity_id).cloned().unwrap_or_default()
        };

        for channel_id in channel_ids {
            self.remove_member(channel_id, entity_id).await;
        }
    }

    /// Get all channels a member belongs to
    pub async fn get_member_channels(&self, entity_id: EntityId) -> Vec<Channel> {
        let channel_ids = {
            let member_channels = self.member_channels.read().await;
            member_channels.get(&entity_id).cloned().unwrap_or_default()
        };

        let channels = self.channels.read().await;
        channel_ids.iter().filter_map(|id| channels.get(id).cloned()).collect()
    }

    /// Get all channels of a given type
    pub async fn get_channels_by_type(&self, channel_type: ChannelType) -> Vec<Channel> {
        let channels = self.channels.read().await;
        channels
            .values()
            .filter(|c| c.config.channel_type == channel_type)
            .cloned()
            .collect()
    }

    /// Get all active channels
    pub async fn get_active_channels(&self) -> Vec<Channel> {
        let channels = self.channels.read().await;
        channels.values().filter(|c| c.active).cloned().collect()
    }

    /// Get channel count
    pub async fn channel_count(&self) -> usize {
        let channels = self.channels.read().await;
        channels.len()
    }

    /// Set channel active state
    pub async fn set_channel_active(&self, channel_id: u32, active: bool) -> bool {
        let mut channels = self.channels.write().await;
        if let Some(channel) = channels.get_mut(&channel_id) {
            channel.active = active;
            debug!("Channel {} active set to {}", channel_id, active);
            true
        } else {
            false
        }
    }

    /// Mute/unmute a channel
    pub async fn set_channel_muted(&self, channel_id: u32, muted: bool) -> bool {
        let mut channels = self.channels.write().await;
        if let Some(channel) = channels.get_mut(&channel_id) {
            channel.config.muted = muted;
            debug!("Channel {} muted set to {}", channel_id, muted);
            true
        } else {
            false
        }
    }

    /// Check if a channel can accept messages
    pub async fn can_speak_in(&self, channel_id: u32) -> bool {
        let channels = self.channels.read().await;
        channels.get(&channel_id).map(|c| c.can_speak()).unwrap_or(false)
    }

    /// Iterate over all channels
    pub async fn iter_channels<F>(&self, mut f: F)
    where
        F: FnMut(u32, &Channel),
    {
        let channels = self.channels.read().await;
        for (id, channel) in channels.iter() {
            f(*id, channel);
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

    #[test]
    fn test_channel_config_default() {
        let config = ChannelConfig::default();
        assert_eq!(config.channel_type, ChannelType::Global);
        assert_eq!(config.name, "Global");
        assert_eq!(config.max_members, None);
        assert!(!config.moderated);
        assert!(!config.muted);
    }

    #[test]
    fn test_channel_has_member() {
        let channel = Channel {
            channel_id: 1,
            config: ChannelConfig::default(),
            members: vec![EntityId(1), EntityId(2)],
            active: true,
        };
        assert!(channel.has_member(EntityId(1)));
        assert!(channel.has_member(EntityId(2)));
        assert!(!channel.has_member(EntityId(3)));
    }

    #[test]
    fn test_channel_is_full() {
        let channel = Channel {
            channel_id: 1,
            config: ChannelConfig {
                max_members: Some(2),
                ..Default::default()
            },
            members: vec![EntityId(1), EntityId(2)],
            active: true,
        };
        assert!(channel.is_full());

        let unlimited = Channel {
            channel_id: 2,
            config: ChannelConfig::default(),
            members: vec![EntityId(1); 100],
            active: true,
        };
        assert!(!unlimited.is_full());
    }

    #[test]
    fn test_channel_add_remove_member() {
        let mut channel = Channel {
            channel_id: 1,
            config: ChannelConfig::default(),
            members: vec![EntityId(1), EntityId(2)],
            active: true,
        };

        assert!(channel.add_member(EntityId(1)));
        assert!(channel.add_member(EntityId(2)));
        assert!(channel.add_member(EntityId(1))); // Already member, returns true

        assert!(channel.remove_member(EntityId(1)));
        assert!(!channel.has_member(EntityId(1)));
        assert!(!channel.remove_member(EntityId(1))); // Already removed
    }

    #[test]
    fn test_channel_can_speak() {
        let active = Channel {
            channel_id: 1,
            config: ChannelConfig::default(),
            members: vec![],
            active: true,
        };
        assert!(active.can_speak());

        let muted = Channel {
            channel_id: 2,
            config: ChannelConfig {
                muted: true,
                ..Default::default()
            },
            members: vec![],
            active: true,
        };
        assert!(!muted.can_speak());

        let inactive = Channel {
            channel_id: 3,
            config: ChannelConfig::default(),
            members: vec![],
            active: false,
        };
        assert!(!inactive.can_speak());
    }

    #[tokio::test]
    async fn test_create_and_get_channel() {
        let manager = ChannelManager::new();
        let config = ChannelConfig {
            channel_type: ChannelType::Guild,
            name: "GuildChat".to_string(),
            ..Default::default()
        };
        let id = manager.create_channel(config).await;
        assert_eq!(id, 0);

        let channel = manager.get_channel(id).await;
        assert!(channel.is_some());
        assert_eq!(channel.unwrap().config.name, "GuildChat");
    }

    #[tokio::test]
    async fn test_add_member_to_channel() {
        let manager = ChannelManager::new();
        let config = ChannelConfig::default();
        let id = manager.create_channel(config).await;

        assert!(manager.add_member(id, EntityId(1)).await);
        assert!(manager.add_member(id, EntityId(2)).await);

        let channel = manager.get_channel(id).await.unwrap();
        assert_eq!(channel.member_count(), 2);
        assert!(channel.has_member(EntityId(1)));
    }

    #[tokio::test]
    async fn test_remove_member_from_channel() {
        let manager = ChannelManager::new();
        let config = ChannelConfig::default();
        let id = manager.create_channel(config).await;

        manager.add_member(id, EntityId(1)).await;
        manager.add_member(id, EntityId(2)).await;

        assert!(manager.remove_member(id, EntityId(1)).await);
        let channel = manager.get_channel(id).await.unwrap();
        assert!(!channel.has_member(EntityId(1)));
        assert!(channel.has_member(EntityId(2)));
    }

    #[tokio::test]
    async fn test_remove_member_from_all() {
        let manager = ChannelManager::new();
        let config1 = ChannelConfig::default();
        let config2 = ChannelConfig {
            channel_type: ChannelType::Guild,
            name: "Guild".to_string(),
            ..Default::default()
        };

        let id1 = manager.create_channel(config1).await;
        let id2 = manager.create_channel(config2).await;

        manager.add_member(id1, EntityId(1)).await;
        manager.add_member(id2, EntityId(1)).await;

        manager.remove_member_from_all(EntityId(1)).await;

        let ch1 = manager.get_channel(id1).await.unwrap();
        let ch2 = manager.get_channel(id2).await.unwrap();
        assert!(!ch1.has_member(EntityId(1)));
        assert!(!ch2.has_member(EntityId(1)));
    }

    #[tokio::test]
    async fn test_get_member_channels() {
        let manager = ChannelManager::new();
        let config1 = ChannelConfig::default();
        let config2 = ChannelConfig {
            channel_type: ChannelType::Party,
            name: "Party".to_string(),
            ..Default::default()
        };

        let id1 = manager.create_channel(config1).await;
        let id2 = manager.create_channel(config2).await;

        manager.add_member(id1, EntityId(1)).await;
        manager.add_member(id2, EntityId(1)).await;
        manager.add_member(id1, EntityId(2)).await;

        let channels = manager.get_member_channels(EntityId(1)).await;
        assert_eq!(channels.len(), 2);

        let channels = manager.get_member_channels(EntityId(2)).await;
        assert_eq!(channels.len(), 1);
    }

    #[tokio::test]
    async fn test_get_channels_by_type() {
        let manager = ChannelManager::new();

        manager
            .create_channel(ChannelConfig {
                channel_type: ChannelType::Global,
                name: "Global1".to_string(),
                ..Default::default()
            })
            .await;
        manager
            .create_channel(ChannelConfig {
                channel_type: ChannelType::Guild,
                name: "Guild1".to_string(),
                ..Default::default()
            })
            .await;
        manager
            .create_channel(ChannelConfig {
                channel_type: ChannelType::Global,
                name: "Global2".to_string(),
                ..Default::default()
            })
            .await;

        let globals = manager.get_channels_by_type(ChannelType::Global).await;
        assert_eq!(globals.len(), 2);

        let guilds = manager.get_channels_by_type(ChannelType::Guild).await;
        assert_eq!(guilds.len(), 1);
    }

    #[tokio::test]
    async fn test_destroy_channel() {
        let manager = ChannelManager::new();
        let config = ChannelConfig::default();
        let id = manager.create_channel(config).await;

        manager.add_member(id, EntityId(1)).await;

        assert!(manager.get_channel(id).await.is_some());
        let removed = manager.destroy_channel(id).await;
        assert!(removed.is_some());
        assert!(manager.get_channel(id).await.is_none());

        // Member should be removed from mapping
        let channels = manager.get_member_channels(EntityId(1)).await;
        assert!(channels.is_empty());
    }

    #[tokio::test]
    async fn test_channel_count() {
        let manager = ChannelManager::new();
        assert_eq!(manager.channel_count().await, 0);

        manager.create_channel(ChannelConfig::default()).await;
        manager.create_channel(ChannelConfig::default()).await;

        assert_eq!(manager.channel_count().await, 2);
    }

    #[tokio::test]
    async fn test_set_channel_muted() {
        let manager = ChannelManager::new();
        let config = ChannelConfig::default();
        let id = manager.create_channel(config).await;

        assert!(manager.can_speak_in(id).await);

        manager.set_channel_muted(id, true).await;
        assert!(!manager.can_speak_in(id).await);

        manager.set_channel_muted(id, false).await;
        assert!(manager.can_speak_in(id).await);
    }

    #[tokio::test]
    async fn test_channel_type_serialization() {
        assert_eq!(serde_json::to_string(&ChannelType::Global).unwrap(), "\"Global\"");
        assert_eq!(serde_json::to_string(&ChannelType::Guild).unwrap(), "\"Guild\"");
        assert_eq!(serde_json::to_string(&ChannelType::Party).unwrap(), "\"Party\"");
        assert_eq!(serde_json::to_string(&ChannelType::Whisper).unwrap(), "\"Whisper\"");
    }
}
