//! RODEX (Mail) repository for the mail system.

use crate::error::{DbError, DbResult};
use crate::pool::ResilientPool;
use sqlx::{query, query_as};

/// Mail entity matching the `mail` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Mail {
    pub id: u64,
    pub send_name: String,
    pub send_id: u32,
    pub dest_name: String,
    pub dest_id: u32,
    pub title: String,
    pub message: String,
    pub time: u32,
    pub status: i8,
    pub zeny: u32,
    pub r#type: i16,
}

/// New mail data for insertion.
#[derive(Debug, Clone)]
pub struct NewMail {
    pub send_name: String,
    pub dest_name: String,
    pub title: String,
    pub message: String,
    pub send_id: u32,
    pub dest_id: u32,
    pub time: u32,
    pub status: i8,
    pub zeny: u32,
    pub r#type: i16,
}

/// Mail attachment entity matching the `mail_attachments` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct MailAttachment {
    pub id: u64,
    pub attachment_index: u16,
    pub nameid: u32,
    pub amount: u32,
    pub refine: u8,
    pub attribute: u8,
    pub identify: i16,
    pub card0: u32,
    pub card1: u32,
    pub card2: u32,
    pub card3: u32,
    pub option_id0: i16,
    pub option_val0: i16,
    pub option_parm0: i8,
    pub option_id1: i16,
    pub option_val1: i16,
    pub option_parm1: i8,
    pub option_id2: i16,
    pub option_val2: i16,
    pub option_parm2: i8,
    pub option_id3: i16,
    pub option_val3: i16,
    pub option_parm3: i8,
    pub option_id4: i16,
    pub option_val4: i16,
    pub option_parm4: i8,
    pub unique_id: u64,
    pub bound: u8,
    pub enchantgrade: u8,
}

/// New mail attachment for insertion.
#[derive(Debug, Clone)]
pub struct NewMailAttachment {
    pub id: u64,
    pub attachment_index: u16,
    pub nameid: u32,
    pub amount: u32,
    pub refine: u8,
    pub attribute: u8,
    pub identify: i16,
    pub card0: u32,
    pub card1: u32,
    pub card2: u32,
    pub card3: u32,
    pub option_id0: i16,
    pub option_val0: i16,
    pub option_parm0: i8,
    pub option_id1: i16,
    pub option_val1: i16,
    pub option_parm1: i8,
    pub option_id2: i16,
    pub option_val2: i16,
    pub option_parm2: i8,
    pub option_id3: i16,
    pub option_val3: i16,
    pub option_parm3: i8,
    pub option_id4: i16,
    pub option_val4: i16,
    pub option_parm4: i8,
    pub unique_id: u64,
    pub bound: u8,
    pub enchantgrade: u8,
}

/// Count helper for aggregate queries.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct CountRow {
    pub count: i64,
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
        let mail = mail.clone();
        let result = self
            .pool
            .query_with_retry(|| {
                let p = self.pool.pool();
                let mail = mail.clone();
                async move {
                    query(
                        r#"
                INSERT INTO `mail` (
                    `send_name`, `dest_name`, `title`, `message`, `send_id`, `dest_id`,
                    `time`, `status`, `zeny`, `type`
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                "#,
                    )
                    .bind(&mail.send_name)
                    .bind(&mail.dest_name)
                    .bind(&mail.title)
                    .bind(&mail.message)
                    .bind(mail.send_id)
                    .bind(mail.dest_id)
                    .bind(mail.time)
                    .bind(mail.status)
                    .bind(mail.zeny)
                    .bind(mail.r#type)
                    .execute(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
                }
            })
            .await?;

        Ok(result.last_insert_id())
    }

    /// Inserts a new mail attachment.
    pub async fn insert_attachment(&self, attachment: &NewMailAttachment) -> DbResult<u64> {
        let attachment = attachment.clone();
        let result = self
            .pool
            .query_with_retry(|| {
                let p = self.pool.pool();
                async move {
                    query(
                        r#"
                INSERT INTO `mail_attachments` (
                    `id`, `index`, `nameid`, `amount`, `refine`, `attribute`, `identify`,
                    `card0`, `card1`, `card2`, `card3`,
                    `option_id0`, `option_val0`, `option_parm0`,
                    `option_id1`, `option_val1`, `option_parm1`,
                    `option_id2`, `option_val2`, `option_parm2`,
                    `option_id3`, `option_val3`, `option_parm3`,
                    `option_id4`, `option_val4`, `option_parm4`,
                    `unique_id`, `bound`, `enchantgrade`
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                "#,
                    )
                    .bind(attachment.id.cast_signed())
                    .bind(attachment.attachment_index)
                    .bind(attachment.nameid)
                    .bind(attachment.amount)
                    .bind(attachment.refine)
                    .bind(attachment.attribute)
                    .bind(attachment.identify)
                    .bind(attachment.card0)
                    .bind(attachment.card1)
                    .bind(attachment.card2)
                    .bind(attachment.card3)
                    .bind(attachment.option_id0)
                    .bind(attachment.option_val0)
                    .bind(attachment.option_parm0)
                    .bind(attachment.option_id1)
                    .bind(attachment.option_val1)
                    .bind(attachment.option_parm1)
                    .bind(attachment.option_id2)
                    .bind(attachment.option_val2)
                    .bind(attachment.option_parm2)
                    .bind(attachment.option_id3)
                    .bind(attachment.option_val3)
                    .bind(attachment.option_parm3)
                    .bind(attachment.option_id4)
                    .bind(attachment.option_val4)
                    .bind(attachment.option_parm4)
                    .bind(attachment.unique_id)
                    .bind(attachment.bound)
                    .bind(attachment.enchantgrade)
                    .execute(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
                }
            })
            .await?;

        Ok(result.last_insert_id())
    }

    /// Finds a mail by ID.
    pub async fn find_by_id(&self, id: u64) -> DbResult<Option<Mail>> {
        let mail = self
            .pool
            .query_with_retry(|| {
                let p = self.pool.pool();
                async move {
                    query_as::<_, Mail>(
                        "SELECT `id`, `send_name`, `send_id`, `dest_name`, `dest_id`, `title`, `message`, `time`, `status`, `zeny`, `type` FROM `mail` WHERE `id` = ?",
                    )
                    .bind(id)
                    .fetch_optional(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
                }
            })
            .await?;

        Ok(mail)
    }

    /// Finds attachments for a mail by mail ID.
    pub async fn find_attachments_by_mail(&self, mail_id: u64) -> DbResult<Vec<MailAttachment>> {
        let attachments = self
            .pool
            .query_with_retry(|| {
                let p = self.pool.pool();
                async move {
                    query_as::<_, MailAttachment>(
                        "SELECT `id`, `index` as `attachment_index`, `nameid`, `amount`, `refine`, `attribute`, `identify`, `card0`, `card1`, `card2`, `card3`, `option_id0`, `option_val0`, `option_parm0`, `option_id1`, `option_val1`, `option_parm1`, `option_id2`, `option_val2`, `option_parm2`, `option_id3`, `option_val3`, `option_parm3`, `option_id4`, `option_val4`, `option_parm4`, `unique_id`, `bound`, `enchantgrade` FROM `mail_attachments` WHERE `id` = ? ORDER BY `index` ASC",
                    )
                    .bind(mail_id)
                    .fetch_all(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
                }
            })
            .await?;

        Ok(attachments)
    }

    /// Finds mail by destination name (inbox).
    pub async fn find_by_dest(&self, dest_name: &str, limit: u32, offset: u32) -> DbResult<Vec<Mail>> {
        let dest_name = dest_name.to_string();
        let mails = self
            .pool
            .query_with_retry(|| {
                let p = self.pool.pool();
                let dest_name = dest_name.clone();
                async move {
                    query_as::<_, Mail>(
                        "SELECT `id`, `send_name`, `send_id`, `dest_name`, `dest_id`, `title`, `message`, `time`, `status`, `zeny`, `type` FROM `mail` WHERE `dest_name` = ? ORDER BY `time` DESC LIMIT ? OFFSET ?",
                    )
                    .bind(dest_name)
                    .bind(limit)
                    .bind(offset)
                    .fetch_all(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
                }
            })
            .await?;

        Ok(mails)
    }

    /// Finds mail by sender name (sent items).
    pub async fn find_by_sender(&self, send_name: &str, limit: u32, offset: u32) -> DbResult<Vec<Mail>> {
        let send_name = send_name.to_string();
        let mails = self
            .pool
            .query_with_retry(|| {
                let p = self.pool.pool();
                let send_name = send_name.clone();
                async move {
                    query_as::<_, Mail>(
                        "SELECT `id`, `send_name`, `send_id`, `dest_name`, `dest_id`, `title`, `message`, `time`, `status`, `zeny`, `type` FROM `mail` WHERE `send_name` = ? ORDER BY `time` DESC LIMIT ? OFFSET ?",
                    )
                    .bind(send_name)
                    .bind(limit)
                    .bind(offset)
                    .fetch_all(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
                }
            })
            .await?;

        Ok(mails)
    }

    /// Updates mail status (read/unread/deleted).
    pub async fn update_status(&self, id: u64, status: u8) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|| {
                let p = self.pool.pool();
                async move {
                    query("UPDATE `mail` SET `status` = ? WHERE `id` = ?")
                        .bind(status)
                        .bind(id)
                        .execute(p)
                        .await
                        .map_err(|e| DbError::Query(e.to_string()))
                }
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
            .query_with_retry(|| {
                let p = self.pool.pool();
                async move {
                    query("DELETE FROM `mail` WHERE `id` = ?")
                        .bind(id)
                        .execute(p)
                        .await
                        .map_err(|e| DbError::Query(e.to_string()))
                }
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Deletes all mail for a character (by dest_name).
    pub async fn delete_by_dest(&self, dest_name: &str) -> DbResult<u64> {
        let dest_name = dest_name.to_string();
        let result = self
            .pool
            .query_with_retry(|| {
                let p = self.pool.pool();
                let dest_name = dest_name.clone();
                async move {
                    query("DELETE FROM `mail` WHERE `dest_name` = ?")
                        .bind(dest_name)
                        .execute(p)
                        .await
                        .map_err(|e| DbError::Query(e.to_string()))
                }
            })
            .await?;

        Ok(result.rows_affected())
    }

    /// Deletes expired mail.
    pub async fn delete_expired(&self, current_time: u64) -> DbResult<u64> {
        let result = self
            .pool
            .query_with_retry(|| {
                let p = self.pool.pool();
                async move {
                    query("DELETE FROM `mail` WHERE `expire_time` > 0 AND `expire_time` < ?")
                        .bind(current_time)
                        .execute(p)
                        .await
                        .map_err(|e| DbError::Query(e.to_string()))
                }
            })
            .await?;

        Ok(result.rows_affected())
    }

    /// Counts mail for a destination.
    pub async fn count_by_dest(&self, dest_name: &str) -> DbResult<u64> {
        let dest_name = dest_name.to_string();
        let row = self
            .pool
            .query_with_retry(|| {
                let p = self.pool.pool();
                let dest_name = dest_name.clone();
                async move {
                    query_as::<_, CountRow>("SELECT COUNT(*) as count FROM `mail` WHERE `dest_name` = ?")
                        .bind(dest_name)
                        .fetch_one(p)
                        .await
                        .map_err(|e| DbError::Query(e.to_string()))
                }
            })
            .await?;

        u64::try_from(row.count).map_err(|e| DbError::Query(format!("Count conversion failed: {e}")))
    }

    /// Counts unread mail for a destination.
    pub async fn count_unread(&self, dest_name: &str) -> DbResult<u64> {
        let dest_name = dest_name.to_string();
        let row = self
            .pool
            .query_with_retry(|| {
                let p = self.pool.pool();
                let dest_name = dest_name.clone();
                async move {
                    query_as::<_, CountRow>(
                        "SELECT COUNT(*) as count FROM `mail` WHERE `dest_name` = ? AND `status` = 0",
                    )
                    .bind(dest_name)
                    .fetch_one(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
                }
            })
            .await?;

        u64::try_from(row.count).map_err(|e| DbError::Query(format!("Count conversion failed: {e}")))
    }
}
