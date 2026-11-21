//! RODEX (Mail) repository for the mail system.

use crate::error::{DbError, DbResult};
use crate::pool::ResilientPool;
use chrono::NaiveDateTime;
use sqlx::{query, query_as};

/// Mail entity matching the `mail` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Mail {
    pub id: u64,
    pub send_name: String,
    pub dest_name: String,
    pub title: String,
    pub message: String,
    pub nameid: u32,
    pub amount: i32,
    pub identify: u8,
    pub refine: u8,
    pub attribute: u8,
    pub card0: i16,
    pub card1: i16,
    pub card2: i16,
    pub card3: i16,
    pub expire_time: u64,
    pub zeny: u64,
    pub time: u64,
    pub status: u8,
}

/// New mail data for insertion.
#[derive(Debug, Clone)]
pub struct NewMail {
    pub send_name: String,
    pub dest_name: String,
    pub title: String,
    pub message: String,
    pub nameid: u32,
    pub amount: i32,
    pub identify: u8,
    pub refine: u8,
    pub attribute: u8,
    pub card0: i16,
    pub card1: i16,
    pub card2: i16,
    pub card3: i16,
    pub expire_time: u64,
    pub zeny: u64,
    pub time: u64,
    pub status: u8,
}

/// Mail repository using ResilientPool.
#[derive(Debug, Clone)]
pub struct MailRepository {
    pool: ResilientPool,
}

impl MailRepository {
    /// Creates a new `MailRepository`.
    pub fn new(pool: ResilientPool) -> Self {
        Self { pool }
    }

    /// Returns the inner pool reference.
    pub fn pool(&self) -> &ResilientPool {
        &self.pool
    }

    /// Inserts a new mail.
    pub async fn insert(&self, mail: &NewMail) -> DbResult<u64> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    r#"
                INSERT INTO `mail` (
                    `send_name`, `dest_name`, `title`, `message`, `nameid`, `amount`,
                    `identify`, `refine`, `attribute`, `card0`, `card1`, `card2`, `card3`,
                    `expire_time`, `zeny`, `time`, `status`
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                "#,
                    mail.send_name,
                    mail.dest_name,
                    mail.title,
                    mail.message,
                    mail.nameid as i64,
                    mail.amount as i64,
                    mail.identify as i64,
                    mail.refine as i64,
                    mail.attribute as i64,
                    mail.card0 as i64,
                    mail.card1 as i64,
                    mail.card2 as i64,
                    mail.card3 as i64,
                    mail.expire_time as i64,
                    mail.zeny as i64,
                    mail.time as i64,
                    mail.status as i64,
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.last_insert_id())
    }

    /// Finds a mail by ID.
    pub async fn find_by_id(&self, id: u64) -> DbResult<Option<Mail>> {
        let mail = self
            .pool
            .query_with_retry(|p| async move {
                query_as!(
                    Mail,
                    r#"
                SELECT `id`, `send_name`, `dest_name`, `title`, `message`, `nameid`, `amount`,
                       `identify`, `refine`, `attribute`, `card0`, `card1`, `card2`, `card3`,
                       `expire_time`, `zeny`, `time`, `status`
                FROM `mail`
                WHERE `id` = ?
                "#,
                    id as i64
                )
                .fetch_optional(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(mail)
    }

    /// Finds mail by destination name (inbox).
    pub async fn find_by_dest(&self, dest_name: &str, limit: u32, offset: u32) -> DbResult<Vec<Mail>> {
        let mails = self
            .pool
            .query_with_retry(|p| async move {
                query_as!(
                    Mail,
                    r#"
                SELECT `id`, `send_name`, `dest_name`, `title`, `message`, `nameid`, `amount`,
                       `identify`, `refine`, `attribute`, `card0`, `card1`, `card2`, `card3`,
                       `expire_time`, `zeny`, `time`, `status`
                FROM `mail`
                WHERE `dest_name` = ?
                ORDER BY `time` DESC
                LIMIT ? OFFSET ?
                "#,
                    dest_name,
                    limit as i64,
                    offset as i64
                )
                .fetch_all(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(mails)
    }

    /// Finds mail by sender name (sent items).
    pub async fn find_by_sender(&self, send_name: &str, limit: u32, offset: u32) -> DbResult<Vec<Mail>> {
        let mails = self
            .pool
            .query_with_retry(|p| async move {
                query_as!(
                    Mail,
                    r#"
                SELECT `id`, `send_name`, `dest_name`, `title`, `message`, `nameid`, `amount`,
                       `identify`, `refine`, `attribute`, `card0`, `card1`, `card2`, `card3`,
                       `expire_time`, `zeny`, `time`, `status`
                FROM `mail`
                WHERE `send_name` = ?
                ORDER BY `time` DESC
                LIMIT ? OFFSET ?
                "#,
                    send_name,
                    limit as i64,
                    offset as i64
                )
                .fetch_all(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(mails)
    }

    /// Updates mail status (read/unread/deleted).
    pub async fn update_status(&self, id: u64, status: u8) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "UPDATE `mail` SET `status` = ? WHERE `id` = ?",
                    status as i64,
                    id as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Marks mail as read.
    pub async fn mark_read(&self, id: u64) -> DbResult<bool> {
        self.update_status(id, 1).await
    }

    /// Marks mail as deleted.
    pub async fn mark_deleted(&self, id: u64) -> DbResult<bool> {
        self.update_status(id, 2).await
    }

    /// Deletes a mail.
    pub async fn delete(&self, id: u64) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!("DELETE FROM `mail` WHERE `id` = ?", id as i64)
                    .execute(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Deletes all mail for a character (by dest_name).
    pub async fn delete_by_dest(&self, dest_name: &str) -> DbResult<u64> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!("DELETE FROM `mail` WHERE `dest_name` = ?", dest_name)
                    .execute(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected())
    }

    /// Deletes expired mail.
    pub async fn delete_expired(&self, current_time: u64) -> DbResult<u64> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "DELETE FROM `mail` WHERE `expire_time` > 0 AND `expire_time` < ?",
                    current_time as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected())
    }

    /// Counts mail for a destination.
    pub async fn count_by_dest(&self, dest_name: &str) -> DbResult<u64> {
        let row = self
            .pool
            .query_with_retry(|p| async move {
                query!("SELECT COUNT(*) as count FROM `mail` WHERE `dest_name` = ?", dest_name)
                    .fetch_one(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        let count = row.get::<i64, _>("count");
        Ok(count as u64)
    }

    /// Counts unread mail for a destination.
    pub async fn count_unread(&self, dest_name: &str) -> DbResult<u64> {
        let row = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "SELECT COUNT(*) as count FROM `mail` WHERE `dest_name` = ? AND `status` = 0",
                    dest_name
                )
                .fetch_one(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        let count = row.get::<i64, _>("count");
        Ok(count as u64)
    }
}
