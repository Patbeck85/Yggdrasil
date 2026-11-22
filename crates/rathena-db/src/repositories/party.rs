//! Party repository for party data.

use crate::error::{DbError, DbResult};
use crate::pool::ResilientPool;
use sqlx::{query, query_as};

/// Party entity matching the `party` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Party {
    pub party_id: u32,
    pub name: String,
    pub exp: u8,
    pub item: u8,
    pub leader_id: u64,
    pub leader_char: u64,
}

/// New party data for insertion.
#[derive(Debug, Clone)]
pub struct NewParty {
    pub name: String,
    pub leader_id: u64,
    pub leader_char: u64,
    pub exp: u8,
    pub item: u8,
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
        let result = query(
            r#"
            INSERT INTO `party` (`name`, `leader_id`, `leader_char`, `exp`, `item`)
            VALUES (?, ?, ?, ?, ?)
            "#,
        )
        .bind(&party.name)
        .bind(party.leader_id)
        .bind(party.leader_char)
        .bind(party.exp.cast_signed())
        .bind(party.item as i64)
        .execute(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        let id =
            u32::try_from(result.last_insert_id()).map_err(|e| DbError::Query(format!("party_id overflow: {e}")))?;
        Ok(id)
    }

    /// Finds a party by ID.
    pub async fn find_by_id(&self, party_id: u32) -> DbResult<Option<Party>> {
        let party = query_as::<_, Party>(
            "SELECT `party_id`, `name`, `exp`, `item`, `leader_id`, `leader_char` FROM `party` WHERE `party_id` = ?",
        )
        .bind(party_id.cast_signed())
        .fetch_optional(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(party)
    }

    /// Finds a party by name (unique).
    pub async fn find_by_name(&self, name: &str) -> DbResult<Option<Party>> {
        let party = query_as::<_, Party>(
            "SELECT `party_id`, `name`, `exp`, `item`, `leader_id`, `leader_char` FROM `party` WHERE `name` = ?",
        )
        .bind(name)
        .fetch_optional(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(party)
    }

    /// Finds a party by leader_id.
    pub async fn find_by_leader(&self, leader_id: u64) -> DbResult<Option<Party>> {
        let party = query_as::<_, Party>(
            "SELECT `party_id`, `name`, `exp`, `item`, `leader_id`, `leader_char` FROM `party` WHERE `leader_id` = ?",
        )
        .bind({
            let val_2 = i64::try_from(leader_id).map_err(|e| DbError::Query(format!("leader_id overflow: {e}")))?;
            val_2
        })
        .fetch_optional(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(party)
    }

    /// Updates party exp and item flags.
    pub async fn update_exp_item(&self, party_id: u32, exp: u8, item: u8) -> DbResult<bool> {
        let result = query("UPDATE `party` SET `exp` = ?, `item` = ? WHERE `party_id` = ?")
            .bind(exp.cast_signed())
            .bind(item as i64)
            .bind(party_id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates party leader.
    pub async fn update_leader(&self, party_id: u32, leader_id: u64) -> DbResult<bool> {
        let result = query("UPDATE `party` SET `leader_id` = ? WHERE `party_id` = ?")
            .bind({
                let val_3 = i64::try_from(leader_id).map_err(|e| DbError::Query(format!("leader_id overflow: {e}")))?;
                val_3
            })
            .bind(party_id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Deletes a party.
    pub async fn delete(&self, party_id: u32) -> DbResult<bool> {
        let result = query("DELETE FROM `party` WHERE `party_id` = ?")
            .bind(party_id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Lists parties with pagination.
    pub async fn list(&self, limit: u32, offset: u32) -> DbResult<Vec<Party>> {
        let parties = query_as::<_, Party>(
            "SELECT `party_id`, `name`, `exp`, `item`, `leader_id`, `leader_char` FROM `party` ORDER BY `party_id` DESC LIMIT ? OFFSET ?",
        )
        .bind(limit as i64)
        .bind(offset as i64)
        .fetch_all(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(parties)
    }
}
