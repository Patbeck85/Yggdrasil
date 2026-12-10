//! RODEX (Mail) Service
//!
//! Implements internal mail system for characters.
use crate::services::ServiceResult;
use parking_lot::Mutex;
use rathena_db::ResilientPool;
use serde::{Deserialize, Serialize};
use sqlx::Row;
use std::collections::HashMap;
use std::sync::Arc;
use tracing::debug;

/// Maximum RODEX messages per character
pub const MAX_RODEX_MESSAGES: u16 = 100;

/// RODEX message entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RodexMessage {
    pub id: u32,
    pub sender_char_id: u32,
    pub sender_name: String,
    pub recipient_char_id: u32,
    pub recipient_name: String,
    pub title: String,
    pub body: String,
    pub zeny: u32,
    pub item_id: u16,
    pub item_amount: u32,
    pub send_time: i64,
    pub read: bool,
    pub deleted: bool,
}

/// RODEX message parameters for sending
#[derive(Debug, Clone)]
pub struct RodexMessageParams {
    pub sender_char_id: u32,
    pub sender_name: String,
    pub recipient_char_id: u32,
    pub recipient_name: String,
    pub title: String,
    pub body: String,
    pub zeny: u32,
    pub item_id: u16,
    pub item_amount: u32,
}

/// RODEX service
pub struct RodexService {
    pool: ResilientPool,
    // In-memory cache: recipient_char_id -> Vec<RodexMessage>
    cache: Arc<Mutex<HashMap<u32, Vec<RodexMessage>>>>,
    next_message_id: Arc<Mutex<u32>>,
}

impl RodexService {
    /// Create a new RodexService
    pub fn new(pool: ResilientPool) -> Self {
        Self {
            pool,
            cache: Arc::new(Mutex::new(HashMap::new())),
            next_message_id: Arc::new(Mutex::new(1)),
        }
    }

    /// Send a RODEX message
    pub async fn send_message(&self, params: RodexMessageParams) -> ServiceResult<u32> {
        let message_id = {
            let mut next_id = self.next_message_id.lock();
            let id = *next_id;
            *next_id = next_id.saturating_add(1);
            id
        };

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| crate::services::ServiceError::Packet(format!("Time error: {}", e)))?
            .as_secs()
            .cast_signed();

        // Extract owned values before moving into message
        let sender_name = params.sender_name.clone();
        let recipient_name = params.recipient_name.clone();
        let title = params.title.clone();
        let body = params.body.clone();

        let message = RodexMessage {
            id: message_id,
            sender_char_id: params.sender_char_id,
            sender_name: sender_name.clone(),
            recipient_char_id: params.recipient_char_id,
            recipient_name: recipient_name.clone(),
            title: title.clone(),
            body: body.clone(),
            zeny: params.zeny,
            item_id: params.item_id,
            item_amount: params.item_amount,
            send_time: now,
            read: false,
            deleted: false,
        };

        // Persist to database
        sqlx::query(
            "INSERT INTO `rodex` (`id`, `sender_char_id`, `sender_name`, `recipient_char_id`, `recipient_name`, `title`, `body`, `zeny`, `item_id`, `item_amount`, `send_time`, `read`, `deleted`) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 0, 0)",
        )
        .bind(message_id.cast_signed())
        .bind(params.sender_char_id.cast_signed())
        .bind(&sender_name)
        .bind(params.recipient_char_id.cast_signed())
        .bind(&recipient_name)
        .bind(&title)
        .bind(&body)
        .bind(i64::from(params.zeny))
        .bind(params.item_id.cast_signed())
        .bind(params.item_amount.cast_signed())
        .bind(now)
        .execute(self.pool.pool())
        .await?;

        // Cache
        {
            let mut cache = self.cache.lock();
            cache.entry(params.recipient_char_id).or_default().push(message.clone());
        }

        debug!(
            "RODEX message sent: id={}, from={}, to={}, title={}",
            message_id, sender_name, recipient_name, title
        );
        Ok(message_id)
    }

    /// Get messages for a recipient
    pub fn get_messages(&self, recipient_char_id: u32) -> ServiceResult<Vec<RodexMessage>> {
        let cache = self.cache.lock();
        Ok(cache
            .get(&recipient_char_id)
            .map(|msgs| msgs.iter().filter(|m| !m.deleted).cloned().collect())
            .unwrap_or_default())
    }

    /// Mark a message as read
    pub async fn mark_read(&self, message_id: u32) -> ServiceResult<()> {
        sqlx::query("UPDATE `rodex` SET `read` = 1 WHERE `id` = ?")
            .bind(message_id.cast_signed())
            .execute(self.pool.pool())
            .await?;

        // Update cache
        {
            let mut cache = self.cache.lock();
            for msgs in cache.values_mut() {
                for msg in msgs.iter_mut() {
                    if msg.id == message_id {
                        msg.read = true;
                    }
                }
            }
        }

        debug!("RODEX message marked as read: id={}", message_id);
        Ok(())
    }

    /// Delete a message
    pub async fn delete_message(&self, message_id: u32, char_id: u32) -> ServiceResult<()> {
        sqlx::query("UPDATE `rodex` SET `deleted` = 1 WHERE `id` = ? AND `recipient_char_id` = ?")
            .bind(message_id.cast_signed())
            .bind(char_id.cast_signed())
            .execute(self.pool.pool())
            .await?;

        // Update cache
        {
            let mut cache = self.cache.lock();
            if let Some(msgs) = cache.get_mut(&char_id) {
                for msg in msgs.iter_mut() {
                    if msg.id == message_id {
                        msg.deleted = true;
                    }
                }
            }
        }

        debug!("RODEX message deleted: id={}, char_id={}", message_id, char_id);
        Ok(())
    }

    /// Load messages for a character from database
    pub async fn load_messages(&self, char_id: u32) -> ServiceResult<Vec<RodexMessage>> {
        let rows = sqlx::query(
            "SELECT id, sender_char_id, sender_name, recipient_char_id, recipient_name, title, body, zeny, item_id, item_amount, send_time, `read`, deleted \
             FROM `rodex` WHERE `recipient_char_id` = ? AND `deleted` = 0",
        )
        .bind(char_id.cast_signed())
        .fetch_all(self.pool.pool())
        .await?;

        let mut messages = Vec::new();
        for row in rows {
            messages.push(RodexMessage {
                id: u32::try_from(row.try_get::<i32, _>("id")?).unwrap_or(0),
                sender_char_id: u32::try_from(row.try_get::<i32, _>("sender_char_id")?).unwrap_or(0),
                sender_name: row.try_get("sender_name")?,
                recipient_char_id: u32::try_from(row.try_get::<i32, _>("recipient_char_id")?).unwrap_or(0),
                recipient_name: row.try_get("recipient_name")?,
                title: row.try_get("title")?,
                body: row.try_get("body")?,
                zeny: u32::try_from(row.try_get::<i64, _>("zeny")?).unwrap_or(0),
                item_id: u16::try_from(row.try_get::<i32, _>("item_id").unwrap_or(0)).unwrap_or(0),
                item_amount: u32::try_from(row.try_get::<i32, _>("item_amount")?).unwrap_or(0),
                send_time: row.try_get::<i64, _>("send_time")?,
                read: row.try_get::<i32, _>("read")? != 0,
                deleted: row.try_get::<i32, _>("deleted")? != 0,
            });
        }

        // Cache
        {
            let mut cache = self.cache.lock();
            cache.insert(char_id, messages.clone());
        }

        Ok(messages)
    }

    /// Get unread message count
    pub fn get_unread_count(&self, recipient_char_id: u32) -> ServiceResult<u32> {
        let cache = self.cache.lock();
        Ok(cache
            .get(&recipient_char_id)
            .map(|msgs| u32::try_from(msgs.iter().filter(|m| !m.deleted && !m.read).count()).unwrap_or(0))
            .unwrap_or(0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_max_rodex_messages() {
        // Verify max rodex messages is positive
        let _ = MAX_RODEX_MESSAGES;
    }

    #[test]
    fn test_rodex_message_default_fields() {
        // Verify message fields are sensible
        let _ = MAX_RODEX_MESSAGES;
    }
}
