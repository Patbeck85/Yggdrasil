//! Party repository for party and party member data.

use crate::error::{DbError, DbResult};
use crate::pool::ResilientPool;
use sqlx::{query, query_as};

/// Party entity matching the `party` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Party {
    pub party_id: u32,
    pub name: String,
    pub leader_id: u64,
    pub item_share: u8,
    pub item_split: u8,
    pub take_turn: u8,
}

/// Party member entity matching the `party_member` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PartyMember {
    pub party_id: u32,
    pub char_id: u64,
    pub position: u8,
}

/// New party data for insertion.
#[derive(Debug, Clone)]
pub struct NewParty {
    pub name: String,
    pub leader_id: u64,
    pub item_share: u8,
    pub item_split: u8,
    pub take_turn: u8,
}

/// Party repository using ResilientPool.
#[derive(Debug, Clone)]
pub struct PartyRepository {
    pool: ResilientPool,
}

impl PartyRepository {
    /// Creates a new `PartyRepository`.
    pub fn new(pool: ResilientPool) -> Self {
        Self { pool }
    }

    /// Returns the inner pool reference.
    pub fn pool(&self) -> &ResilientPool {
        &self.pool
    }

    /// Inserts a new party.
    pub async fn insert(&self, party: &NewParty) -> DbResult<u32> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    r#"
                INSERT INTO `party` (`name`, `leader_id`, `item_share`, `item_split`, `take_turn`)
                VALUES (?, ?, ?, ?, ?)
                "#,
                    party.name,
                    party.leader_id as i64,
                    party.item_share as i64,
                    party.item_split as i64,
                    party.take_turn as i64,
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.last_insert_id())
    }

    /// Finds a party by ID.
    pub async fn find_by_id(&self, party_id: u32) -> DbResult<Option<Party>> {
        let party = self.pool.query_with_retry(|p| async move {
            query_as!(
                Party,
                "SELECT `party_id`, `name`, `leader_id`, `item_share`, `item_split`, `take_turn` FROM `party` WHERE `party_id` = ?",
                party_id as i64
            )
            .fetch_optional(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        Ok(party)
    }

    /// Finds a party by name (unique).
    pub async fn find_by_name(&self, name: &str) -> DbResult<Option<Party>> {
        let party = self.pool.query_with_retry(|p| async move {
            query_as!(
                Party,
                "SELECT `party_id`, `name`, `leader_id`, `item_share`, `item_split`, `take_turn` FROM `party` WHERE `name` = ?",
                name
            )
            .fetch_optional(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        Ok(party)
    }

    /// Finds a party by leader_id.
    pub async fn find_by_leader(&self, leader_id: u64) -> DbResult<Option<Party>> {
        let party = self.pool.query_with_retry(|p| async move {
            query_as!(
                Party,
                "SELECT `party_id`, `name`, `leader_id`, `item_share`, `item_split`, `take_turn` FROM `party` WHERE `leader_id` = ?",
                leader_id as i64
            )
            .fetch_optional(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        Ok(party)
    }

    /// Updates party settings.
    pub async fn update_settings(
        &self,
        party_id: u32,
        item_share: u8,
        item_split: u8,
        take_turn: u8,
    ) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "UPDATE `party` SET `item_share` = ?, `item_split` = ?, `take_turn` = ? WHERE `party_id` = ?",
                    item_share as i64,
                    item_split as i64,
                    take_turn as i64,
                    party_id as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates party leader.
    pub async fn update_leader(&self, party_id: u32, leader_id: u64) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "UPDATE `party` SET `leader_id` = ? WHERE `party_id` = ?",
                    leader_id as i64,
                    party_id as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Gets party members.
    pub async fn get_members(&self, party_id: u32) -> DbResult<Vec<PartyMember>> {
        let members = self
            .pool
            .query_with_retry(|p| async move {
                query_as!(
                    PartyMember,
                    "SELECT `party_id`, `char_id`, `position` FROM `party_member` WHERE `party_id` = ?",
                    party_id as i64
                )
                .fetch_all(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(members)
    }

    /// Adds a member to party.
    pub async fn add_member(&self, party_id: u32, char_id: u64, position: u8) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "INSERT INTO `party_member` (`party_id`, `char_id`, `position`) VALUES (?, ?, ?)",
                    party_id as i64,
                    char_id as i64,
                    position as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Removes a member from party.
    pub async fn remove_member(&self, party_id: u32, char_id: u64) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "DELETE FROM `party_member` WHERE `party_id` = ? AND `char_id` = ?",
                    party_id as i64,
                    char_id as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates member position.
    pub async fn update_member_position(&self, party_id: u32, char_id: u64, position: u8) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "UPDATE `party_member` SET `position` = ? WHERE `party_id` = ? AND `char_id` = ?",
                    position as i64,
                    party_id as i64,
                    char_id as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Deletes a party and all members.
    pub async fn delete(&self, party_id: u32) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!("DELETE FROM `party` WHERE `party_id` = ?", party_id as i64)
                    .execute(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Lists parties with pagination.
    pub async fn list(&self, limit: u32, offset: u32) -> DbResult<Vec<Party>> {
        let parties = self.pool.query_with_retry(|p| async move {
            query_as!(
                Party,
                "SELECT `party_id`, `name`, `leader_id`, `item_share`, `item_split`, `take_turn` FROM `party` ORDER BY `party_id` DESC LIMIT ? OFFSET ?",
                limit as i64,
                offset as i64
            )
            .fetch_all(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        Ok(parties)
    }
}
