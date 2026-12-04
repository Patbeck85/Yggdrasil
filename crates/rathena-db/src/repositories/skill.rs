//! Skill repository for character skills.
//! Backed by the real rAthena schema: `skill` table.

use crate::error::{DbError, DbResult};
use crate::pool::ResilientPool;
use sqlx::{query, query_as};

/// Character skill entity matching the `skill` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Skill {
    pub char_id: u32,
    pub id: u16,
    pub lv: u8,
    pub flag: u8,
}

/// New skill data for insertion.
#[derive(Debug, Clone)]
pub struct NewSkill {
    pub char_id: u32,
    pub id: u16,
    pub lv: u8,
    pub flag: u8,
}

/// Skill repository using ResilientPool.
#[derive(Debug, Clone)]
pub struct SkillRepository {
    pool: ResilientPool,
}

impl SkillRepository {
    /// Creates a new `SkillRepository`.
    pub fn new(pool: ResilientPool) -> Self {
        Self { pool }
    }

    /// Returns the inner pool reference.
    pub fn pool(&self) -> &ResilientPool {
        &self.pool
    }

    /// Inserts or updates a skill for a character.
    pub async fn upsert(&self, skill: &NewSkill) -> DbResult<bool> {
        let result = query(
            r#"
            INSERT INTO `skill` (`char_id`, `id`, `lv`, `flag`)
            VALUES (?, ?, ?, ?)
            ON DUPLICATE KEY UPDATE `lv` = VALUES(`lv`), `flag` = VALUES(`flag`)
            "#,
        )
        .bind(skill.char_id)
        .bind(skill.id)
        .bind(skill.lv)
        .bind(skill.flag)
        .execute(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Gets a specific skill for a character.
    pub async fn get(&self, char_id: u64, skill_id: u16) -> DbResult<Option<Skill>> {
        let skill =
            query_as::<_, Skill>("SELECT `char_id`, `id`, `lv`, `flag` FROM `skill` WHERE `char_id` = ? AND `id` = ?")
                .bind(char_id)
                .bind(skill_id)
                .fetch_optional(&self.pool.inner)
                .await
                .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(skill)
    }

    /// Gets all skills for a character.
    pub async fn get_all(&self, char_id: u64) -> DbResult<Vec<Skill>> {
        let skills = query_as::<_, Skill>(
            "SELECT `char_id`, `id`, `lv`, `flag` FROM `skill` WHERE `char_id` = ? ORDER BY `id` ASC",
        )
        .bind(char_id)
        .fetch_all(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(skills)
    }

    /// Deletes a specific skill for a character.
    pub async fn delete(&self, char_id: u64, skill_id: u16) -> DbResult<bool> {
        let result = query("DELETE FROM `skill` WHERE `char_id` = ? AND `id` = ?")
            .bind(char_id)
            .bind(skill_id)
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Deletes all skills for a character.
    pub async fn delete_all(&self, char_id: u64) -> DbResult<u64> {
        let result = query("DELETE FROM `skill` WHERE `char_id` = ?")
            .bind(char_id)
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected())
    }
}
