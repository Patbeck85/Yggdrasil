//! Party Service
//!
//! Implements party management: create, join, leave, disband, exp distribution.
use crate::services::ServiceResult;
use parking_lot::Mutex;
use rathena_db::ResilientPool;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tracing::debug;

/// Maximum party members
pub const MAX_PARTY_MEMBERS: u8 = 12;

/// Party member entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartyMember {
    pub char_id: u32,
    pub account_id: u32,
    pub name: String,
    pub class: u16,
    pub level: u16,
    pub map: String,
    pub x: i32,
    pub y: i32,
    pub hp: u32,
    pub max_hp: u32,
    pub sp: u32,
    pub max_sp: u32,
    pub online: bool,
    pub is_leader: bool,
}

impl PartyMember {
    pub fn new(char_id: u32, account_id: u32, name: &str, class: u16, level: u16, is_leader: bool) -> Self {
        Self {
            char_id,
            account_id,
            name: name.to_string(),
            class,
            level,
            map: "prontera".to_string(),
            x: 153,
            y: 191,
            hp: 50,
            max_hp: 50,
            sp: 10,
            max_sp: 10,
            online: true,
            is_leader,
        }
    }
}

/// Party data
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartyData {
    pub party_id: u32,
    pub name: String,
    pub members: HashMap<u32, PartyMember>, // char_id -> member
    pub item_share: bool,
    pub exp_share: bool,
    pub created_at: i64,
}

impl PartyData {
    pub fn new(party_id: u32, name: &str, leader: PartyMember, created_at: i64) -> Self {
        let mut members = HashMap::new();
        members.insert(leader.char_id, leader);
        Self {
            party_id,
            name: name.to_string(),
            members,
            item_share: true,
            exp_share: true,
            created_at,
        }
    }

    /// Get member count
    pub fn member_count(&self) -> usize {
        self.members.len()
    }

    /// Check if party is full
    pub fn is_full(&self) -> bool {
        self.member_count() >= MAX_PARTY_MEMBERS as usize
    }

    /// Get the leader
    pub fn get_leader(&self) -> Option<&PartyMember> {
        self.members.values().find(|m| m.is_leader)
    }

    /// Get online member count
    pub fn online_count(&self) -> usize {
        self.members.values().filter(|m| m.online).count()
    }
}

/// Party service with Mutex protection
pub struct PartyService {
    pool: ResilientPool,
    // In-memory cache: party_id -> PartyData
    parties: Arc<Mutex<HashMap<u32, PartyData>>>,
    // Index: char_id -> party_id
    char_to_party: Arc<Mutex<HashMap<u32, u32>>>,
    next_party_id: Arc<Mutex<u32>>,
}

impl PartyService {
    /// Create a new PartyService
    pub fn new(pool: ResilientPool) -> Self {
        Self {
            pool,
            parties: Arc::new(Mutex::new(HashMap::new())),
            char_to_party: Arc::new(Mutex::new(HashMap::new())),
            next_party_id: Arc::new(Mutex::new(1)),
        }
    }

    /// Create a new party
    pub async fn create_party(
        &self,
        leader_char_id: u32,
        leader_account_id: u32,
        leader_name: &str,
        leader_class: u16,
        leader_level: u16,
    ) -> ServiceResult<u32> {
        let party_id = {
            let mut next_id = self.next_party_id.lock();
            let id = *next_id;
            *next_id = next_id.saturating_add(1);
            id
        };

        let leader = PartyMember::new(
            leader_char_id,
            leader_account_id,
            leader_name,
            leader_class,
            leader_level,
            true,
        );

        let created_at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| crate::services::ServiceError::Packet(format!("Time error: {}", e)))?
            .as_secs()
            .cast_signed();

        let party = PartyData::new(party_id, leader_name, leader, created_at);

        // Persist to database
        sqlx::query(
            "INSERT INTO `party` (`party_id`, `name`, `created_at`, `item_share`, `exp_share`) \
             VALUES (?, ?, ?, 1, 1)",
        )
        .bind(party_id.cast_signed())
        .bind(party.name.as_str())
        .bind(party.created_at)
        .execute(self.pool.pool())
        .await?;

        // Add leader to party_member table
        sqlx::query(
            "INSERT INTO `party_member` (`party_id`, `char_id`, `account_id`, `name`, `class`, `level`, `is_leader`, `online`) \
             VALUES (?, ?, ?, ?, ?, ?, 1, 1)",
        )
        .bind(party_id.cast_signed())
        .bind(leader_char_id.cast_signed())
        .bind(leader_account_id.cast_signed())
        .bind(leader_name)
        .bind(leader_class.cast_signed())
        .bind(leader_level.cast_signed())
        .execute(self.pool.pool())
        .await?;

        // Cache
        {
            let mut parties = self.parties.lock();
            parties.insert(party_id, party.clone());
        }
        {
            let mut char_map = self.char_to_party.lock();
            char_map.insert(leader_char_id, party_id);
        }

        debug!(
            "Created party: party_id={}, name={}, leader={}",
            party_id, leader_name, leader_char_id
        );
        Ok(party_id)
    }

    /// Add a member to a party
    pub async fn add_member(
        &self,
        party_id: u32,
        char_id: u32,
        account_id: u32,
        name: &str,
        class: u16,
        level: u16,
    ) -> ServiceResult<()> {
        // Lock cache, add member, clone party, then release lock
        let _party_clone = {
            let mut parties = self.parties.lock();
            let party = parties
                .get_mut(&party_id)
                .ok_or_else(|| crate::services::ServiceError::PartyNotFound(party_id))?;

            if party.is_full() {
                return Err(crate::services::ServiceError::InvalidOperation(
                    "Party is full".to_string(),
                ));
            }

            if party.members.contains_key(&char_id) {
                return Err(crate::services::ServiceError::InvalidOperation(
                    "Character already in party".to_string(),
                ));
            }

            let member = PartyMember::new(char_id, account_id, name, class, level, false);
            party.members.insert(char_id, member);

            // Clone before releasing lock
            party.clone()
        }; // cache lock released here

        // Persist to database
        sqlx::query(
            "INSERT INTO `party_member` (`party_id`, `char_id`, `account_id`, `name`, `class`, `level`, `is_leader`, `online`) \
             VALUES (?, ?, ?, ?, ?, ?, 0, 1)",
        )
        .bind(party_id.cast_signed())
        .bind(char_id.cast_signed())
        .bind(account_id.cast_signed())
        .bind(name)
        .bind(class.cast_signed())
        .bind(level.cast_signed())
        .execute(self.pool.pool())
        .await?;

        // Update index
        {
            let mut char_map = self.char_to_party.lock();
            char_map.insert(char_id, party_id);
        }

        debug!("Added member to party: party_id={}, char_id={}", party_id, char_id);
        Ok(())
    }

    /// Remove a member from a party
    pub async fn remove_member(&self, party_id: u32, char_id: u32) -> ServiceResult<()> {
        // Lock cache, remove member, clone party, then release lock
        let (_party_clone, _removed_member_char_id) = {
            let mut parties = self.parties.lock();
            let party = parties
                .get_mut(&party_id)
                .ok_or_else(|| crate::services::ServiceError::PartyNotFound(party_id))?;

            let member = party
                .members
                .remove(&char_id)
                .ok_or_else(|| crate::services::ServiceError::InvalidOperation("Character not in party".to_string()))?;

            // If leader left, transfer leadership
            if member.is_leader && !party.members.is_empty() {
                if let Some(new_leader) = party.members.values_mut().next() {
                    new_leader.is_leader = true;
                }
            }

            // Clone before releasing lock
            let party_clone = party.clone();
            (party_clone, member.char_id)
        }; // cache lock released here

        // Persist to database
        sqlx::query("DELETE FROM `party_member` WHERE `char_id` = ?")
            .bind(char_id.cast_signed())
            .execute(self.pool.pool())
            .await?;

        // If party is empty, delete it
        {
            let should_delete = {
                let parties = self.parties.lock();
                parties.get(&party_id).map(|p| p.members.is_empty()).unwrap_or(false)
            };

            if should_delete {
                sqlx::query("DELETE FROM `party` WHERE `party_id` = ?")
                    .bind(party_id.cast_signed())
                    .execute(self.pool.pool())
                    .await?;

                let mut parties = self.parties.lock();
                parties.remove(&party_id);
            }
        }

        // Update index
        {
            let mut char_map = self.char_to_party.lock();
            char_map.remove(&char_id);
        }

        debug!("Removed member from party: party_id={}, char_id={}", party_id, char_id);
        Ok(())
    }

    /// Get party by ID
    pub fn get_party(&self, party_id: u32) -> ServiceResult<PartyData> {
        let parties = self.parties.lock();
        parties
            .get(&party_id)
            .cloned()
            .ok_or_else(|| crate::services::ServiceError::PartyNotFound(party_id))
    }

    /// Get party ID for a character
    pub fn get_party_id_for_char(&self, char_id: u32) -> ServiceResult<u32> {
        let char_map = self.char_to_party.lock();
        char_map
            .get(&char_id)
            .copied()
            .ok_or_else(|| crate::services::ServiceError::InvalidOperation("Character not in any party".to_string()))
    }

    /// Get members of a party
    pub fn get_members(&self, party_id: u32) -> ServiceResult<Vec<PartyMember>> {
        let parties = self.parties.lock();
        let party = parties
            .get(&party_id)
            .ok_or_else(|| crate::services::ServiceError::PartyNotFound(party_id))?;

        Ok(party.members.values().cloned().collect())
    }

    /// Set member online status
    pub fn set_member_online(&self, char_id: u32, online: bool) -> ServiceResult<()> {
        let party_id = self.get_party_id_for_char(char_id)?;
        let mut parties = self.parties.lock();
        let party = parties
            .get_mut(&party_id)
            .ok_or_else(|| crate::services::ServiceError::PartyNotFound(party_id))?;

        if let Some(member) = party.members.get_mut(&char_id) {
            member.online = online;
        }

        Ok(())
    }

    /// Disband a party
    pub async fn disband_party(&self, party_id: u32) -> ServiceResult<()> {
        let char_ids: Vec<u32> = {
            let parties = self.parties.lock();
            let party = parties
                .get(&party_id)
                .ok_or_else(|| crate::services::ServiceError::PartyNotFound(party_id))?;
            party.members.keys().copied().collect()
        };

        // Remove all members from database
        sqlx::query("DELETE FROM `party_member` WHERE `party_id` = ?")
            .bind(party_id.cast_signed())
            .execute(self.pool.pool())
            .await?;

        // Delete party from database
        sqlx::query("DELETE FROM `party` WHERE `party_id` = ?")
            .bind(party_id.cast_signed())
            .execute(self.pool.pool())
            .await?;

        // Remove from cache
        {
            let mut parties = self.parties.lock();
            parties.remove(&party_id);
        }

        // Update index
        {
            let mut char_map = self.char_to_party.lock();
            for char_id in &char_ids {
                char_map.remove(char_id);
            }
        }

        debug!("Disbanded party: party_id={}", party_id);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_party_data_new() {
        let leader = PartyMember::new(1, 1, "Leader", 1, 1, true);
        let party = PartyData::new(1, "TestParty", leader, 1000);
        assert_eq!(party.party_id, 1);
        assert_eq!(party.name, "TestParty");
        assert_eq!(party.member_count(), 1);
        assert!(!party.is_full());
    }

    #[test]
    fn test_party_is_full() {
        let leader = PartyMember::new(1, 1, "Leader", 1, 1, true);
        let mut party = PartyData::new(1, "TestParty", leader, 1000);

        // Add 11 more members to reach 12
        for i in 2..=12u32 {
            let member = PartyMember::new(i, i, &format!("Member{}", i), 1, 1, false);
            party.members.insert(i, member);
        }
        assert!(party.is_full());
    }

    #[test]
    fn test_party_online_count() {
        let leader = PartyMember::new(1, 1, "Leader", 1, 1, true);
        let mut party = PartyData::new(1, "TestParty", leader, 1000);

        let member2 = PartyMember::new(2, 2, "Member2", 1, 1, false);
        party.members.insert(2, member2);

        assert_eq!(party.online_count(), 2);

        if let Some(m) = party.members.get_mut(&2) {
            m.online = false;
        }
        assert_eq!(party.online_count(), 1);
    }

    #[test]
    fn test_party_get_leader() {
        let leader = PartyMember::new(1, 1, "Leader", 1, 1, true);
        let mut party = PartyData::new(1, "TestParty", leader, 1000);

        let member2 = PartyMember::new(2, 2, "Member2", 1, 1, false);
        party.members.insert(2, member2);

        if let Some(party_leader) = party.get_leader() {
            assert_eq!(party_leader.char_id, 1);
            assert!(party_leader.is_leader);
        }
    }

    #[test]
    fn test_max_party_members() {
        assert_eq!(MAX_PARTY_MEMBERS, 12);
    }
}
