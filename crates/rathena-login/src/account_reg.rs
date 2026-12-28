//! Global Account Registers (##var) Persistence Module
//!
//! Implements account_reg2 persistence for global account variables
//! that are shared across char servers (equivalent to rAthena's `mmo_save_global_accreg`,
//! `mmo_send_global_accreg`, `mmo_load_global_accreg`).

use crate::SqlAccountRepository;
use rathena_db::ResilientPool;
use serde::{Deserialize, Serialize};
use sqlx::Row;
use std::collections::HashMap;

use tracing::{debug, info};

/// Account register entry (account_reg2 table)
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct AccountReg2 {
    pub account_id: u32,
    pub key: String,
    pub value: String,
    pub index: i32,
}

/// Account register type (for distinguishing reg vs reg2)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(i32)]
pub enum RegType {
    /// Normal register (account_reg) - per character
    Normal = 0,
    /// Global register (account_reg2) - account-wide, shared across servers
    Global = 1,
}

/// Configuration for account_reg2 persistence
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountReg2Config {
    /// Table name for global registers (default: account_reg2)
    pub table_name: String,
    /// Whether to cache registers in memory
    pub enable_cache: bool,
    /// Cache TTL in seconds
    pub cache_ttl_secs: u64,
}

impl Default for AccountReg2Config {
    fn default() -> Self {
        Self {
            table_name: "account_reg2".to_string(),
            enable_cache: true,
            cache_ttl_secs: 300, // 5 minutes
        }
    }
}

type AccountRegCache = parking_lot::RwLock<HashMap<u32, HashMap<String, (String, i32)>>>;

/// Account register service for global ##var persistence
pub struct AccountReg2Service {
    pool: ResilientPool,
    config: AccountReg2Config,
    // In-memory cache: account_id -> (key -> (value, index))
    cache: AccountRegCache,
}

impl AccountReg2Service {
    /// Create a new AccountReg2Service
    pub async fn new(pool: ResilientPool, config: AccountReg2Config) -> Result<Self, sqlx::Error> {
        let service = Self {
            pool,
            config,
            cache: parking_lot::RwLock::new(HashMap::new()),
        };

        // Ensure table exists
        service.ensure_table().await?;
        info!("AccountReg2Service initialized");
        Ok(service)
    }

    /// Ensure the account_reg2 table exists
    async fn ensure_table(&self) -> Result<(), sqlx::Error> {
        let sql = format!(
            r#"
            CREATE TABLE IF NOT EXISTS `{}` (
                `account_id` INT UNSIGNED NOT NULL DEFAULT 0,
                `key` VARCHAR(32) NOT NULL DEFAULT '',
                `value` VARCHAR(255) NOT NULL DEFAULT '',
                `index` INT NOT NULL DEFAULT 0,
                PRIMARY KEY (`account_id`, `key`, `index`)
            ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
            "#,
            self.config.table_name
        );

        sqlx::query(&sql).execute(self.pool.pool()).await?;
        debug!("Ensured table {} exists", self.config.table_name);
        Ok(())
    }

    /// Load all global registers for an account
    pub async fn load_global_regs(&self, account_id: u32) -> Result<HashMap<String, (String, i32)>, sqlx::Error> {
        // Check cache first
        if self.config.enable_cache {
            if let Some(cached) = self.cache.read().get(&account_id) {
                debug!("Cache hit for global regs: account_id={}", account_id);
                return Ok(cached.clone());
            }
        }

        let sql = format!(
            "SELECT `key`, `value`, `index` FROM `{}` WHERE `account_id` = ? ORDER BY `index`",
            self.config.table_name
        );

        let rows = sqlx::query(&sql)
            .bind(account_id.cast_signed())
            .fetch_all(self.pool.pool())
            .await?;

        let mut regs = HashMap::new();
        for row in rows {
            let key: String = row.get("key");
            let value: String = row.get("value");
            let index: i32 = row.get("index");
            regs.insert(key, (value, index));
        }

        // Update cache
        if self.config.enable_cache {
            self.cache.write().insert(account_id, regs.clone());
        }

        debug!("Loaded {} global regs for account_id={}", regs.len(), account_id);
        Ok(regs)
    }

    /// Save a global register for an account
    pub async fn save_global_reg(
        &self,
        account_id: u32,
        key: &str,
        value: &str,
        index: i32,
    ) -> Result<(), sqlx::Error> {
        let sql = format!(
            "INSERT INTO `{}` (`account_id`, `key`, `value`, `index`) VALUES (?, ?, ?, ?)
             ON DUPLICATE KEY UPDATE `value` = VALUES(`value`)",
            self.config.table_name
        );

        sqlx::query(&sql)
            .bind(account_id.cast_signed())
            .bind(key)
            .bind(value)
            .bind(index)
            .execute(self.pool.pool())
            .await?;

        // Invalidate cache
        if self.config.enable_cache {
            self.cache.write().remove(&account_id);
        }

        debug!(
            "Saved global reg: account_id={}, key={}, value={}, index={}",
            account_id, key, value, index
        );
        Ok(())
    }

    /// Delete a global register for an account
    pub async fn delete_global_reg(&self, account_id: u32, key: &str, index: i32) -> Result<(), sqlx::Error> {
        let sql = format!(
            "DELETE FROM `{}` WHERE `account_id` = ? AND `key` = ? AND `index` = ?",
            self.config.table_name
        );

        sqlx::query(&sql)
            .bind(account_id.cast_signed())
            .bind(key)
            .bind(index)
            .execute(self.pool.pool())
            .await?;

        // Invalidate cache
        if self.config.enable_cache {
            self.cache.write().remove(&account_id);
        }

        debug!(
            "Deleted global reg: account_id={}, key={}, index={}",
            account_id, key, index
        );
        Ok(())
    }

    /// Delete all global registers for an account
    pub async fn delete_all_global_regs(&self, account_id: u32) -> Result<(), sqlx::Error> {
        let sql = format!("DELETE FROM `{}` WHERE `account_id` = ?", self.config.table_name);

        sqlx::query(&sql)
            .bind(account_id.cast_signed())
            .execute(self.pool.pool())
            .await?;

        // Invalidate cache
        if self.config.enable_cache {
            self.cache.write().remove(&account_id);
        }

        debug!("Deleted all global regs for account_id={}", account_id);
        Ok(())
    }

    /// Send global registers to char server (equivalent to mmo_send_global_accreg)
    /// Returns serialized data for packet 0x2726 (GlobalAccRegAck)
    pub async fn send_global_regs_packet(&self, account_id: u32) -> Result<Vec<u8>, sqlx::Error> {
        let regs = self.load_global_regs(account_id).await?;

        // Build packet: 0x2726 <packet_len>.W <account_id>.L <count>.W { <key>.32B <value>.255B <index>.L }*
        let mut buf = Vec::new();
        use bytes::BufMut;

        // Packet ID (0x2726)
        buf.put_u16_le(0x2726);
        // Packet length: placeholder, filled in after the payload is complete (below)
        let len_pos = buf.len();
        buf.put_u16_le(0);
        // Account ID
        buf.put_u32_le(account_id);
        // Entry count: placeholder, filled in after the payload is complete (below)
        let count_pos = buf.len();
        buf.put_u16_le(0);

        let mut count: u16 = 0;
        for (key, (value, index)) in regs {
            // Key: 32 bytes fixed
            let mut key_bytes = [0u8; 32];
            let key_len = key.len().min(32);
            key_bytes[..key_len].copy_from_slice(key.as_bytes());
            buf.put_slice(&key_bytes);

            // Value: 255 bytes fixed
            let mut value_bytes = [0u8; 255];
            let value_len = value.len().min(255);
            value_bytes[..value_len].copy_from_slice(value.as_bytes());
            buf.put_slice(&value_bytes);

            // Index
            buf.put_i32_le(index);

            count += 1;
        }

        // Fill in length and count from the actual payload (checked, no as-cast)
        let total_len = u16::try_from(buf.len())
            .map_err(|_| sqlx::Error::Protocol("global accreg packet length exceeds u16".into()))?;
        buf[len_pos..len_pos + 2].copy_from_slice(&total_len.to_le_bytes());
        buf[count_pos..count_pos + 2].copy_from_slice(&count.to_le_bytes());

        Ok(buf)
    }

    /// Receive global registers from char server (equivalent to mmo_save_global_accreg)
    /// Parses packet 0x2728 (UpdGlobalAccReg)
    pub async fn receive_global_regs_packet(&self, account_id: u32, data: &[u8]) -> Result<(), sqlx::Error> {
        use bytes::Buf;

        if data.len() < 8 {
            return Err(sqlx::Error::Protocol("Packet too short for global regs".into()));
        }

        let mut cursor = std::io::Cursor::new(data);
        // Skip packet_id (already read by caller)
        cursor.advance(2);
        // Skip length (already validated)
        cursor.advance(2);
        // Account ID (already known)
        cursor.advance(4);

        // Count
        let count = cursor.get_u16_le();

        for _ in 0..count {
            if cursor.remaining() < 32 + 255 + 4 {
                return Err(sqlx::Error::Protocol("Incomplete global reg entry".into()));
            }

            // Key: 32 bytes
            let mut key_bytes = [0u8; 32];
            cursor.copy_to_slice(&mut key_bytes);
            let key = String::from_utf8_lossy(&key_bytes).trim_end_matches('\0').to_string();

            // Value: 255 bytes
            let mut value_bytes = [0u8; 255];
            cursor.copy_to_slice(&mut value_bytes);
            let value = String::from_utf8_lossy(&value_bytes).trim_end_matches('\0').to_string();

            // Index
            let index = cursor.get_i32_le();

            if !key.is_empty() {
                self.save_global_reg(account_id, &key, &value, index).await?;
            } else if index >= 0 {
                // Empty key with valid index = delete
                self.delete_global_reg(account_id, &key, index).await?;
            }
        }

        Ok(())
    }

    /// Request global registers for a specific character (packet 0x272e ReqAccReg2)
    /// This loads global regs and sends them to char server for a specific char
    pub async fn request_global_regs_for_char(&self, account_id: u32, _char_id: u32) -> Result<Vec<u8>, sqlx::Error> {
        // For now, just send all global regs for the account
        // In rAthena, this is used to sync reg2 to char server for a specific character
        self.send_global_regs_packet(account_id).await
    }

    /// Clear cache for an account (call on account save/load)
    pub fn invalidate_cache(&self, account_id: u32) {
        if self.config.enable_cache {
            self.cache.write().remove(&account_id);
        }
    }

    /// Clear all cache
    pub fn clear_cache(&self) {
        if self.config.enable_cache {
            self.cache.write().clear();
        }
    }
}

/// Extension trait for AccountRepository to add global reg2 methods
#[async_trait::async_trait]
pub trait AccountReg2Ext {
    async fn save_global_reg(&self, account_id: u32, key: &str, value: &str, index: i32) -> Result<(), sqlx::Error>;
    async fn delete_global_reg(&self, account_id: u32, key: &str, index: i32) -> Result<(), sqlx::Error>;
    async fn load_global_regs(&self, account_id: u32) -> Result<HashMap<String, (String, i32)>, sqlx::Error>;
}

#[async_trait::async_trait]
impl AccountReg2Ext for SqlAccountRepository {
    async fn save_global_reg(&self, account_id: u32, key: &str, value: &str, index: i32) -> Result<(), sqlx::Error> {
        let sql = "INSERT INTO `account_reg2` (`account_id`, `key`, `value`, `index`) VALUES (?, ?, ?, ?) ON DUPLICATE KEY UPDATE `value` = VALUES(`value`)";

        sqlx::query(sql)
            .bind(account_id.cast_signed())
            .bind(key)
            .bind(value)
            .bind(index)
            .execute(self.pool().pool())
            .await?;

        Ok(())
    }

    async fn delete_global_reg(&self, account_id: u32, key: &str, index: i32) -> Result<(), sqlx::Error> {
        let sql = "DELETE FROM `account_reg2` WHERE `account_id` = ? AND `key` = ? AND `index` = ?";

        sqlx::query(sql)
            .bind(account_id.cast_signed())
            .bind(key)
            .bind(index)
            .execute(self.pool().pool())
            .await?;

        Ok(())
    }

    async fn load_global_regs(&self, account_id: u32) -> Result<HashMap<String, (String, i32)>, sqlx::Error> {
        let rows =
            sqlx::query("SELECT `key`, `value`, `index` FROM `account_reg2` WHERE `account_id` = ? ORDER BY `index`")
                .bind(account_id.cast_signed())
                .fetch_all(self.pool().pool())
                .await?;

        let mut regs = HashMap::new();
        for row in rows {
            let key: String = row.get("key");
            let value: String = row.get("value");
            let index: i32 = row.get("index");
            regs.insert(key, (value, index));
        }

        Ok(regs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bytes::BufMut;

    #[test]
    fn test_account_reg2_packet_serialization() {
        let mut regs = HashMap::new();
        regs.insert("STR#VAR1".to_string(), ("test_value".to_string(), 0));
        regs.insert("INT#VAR2".to_string(), ("42".to_string(), 1));
        let entry_count = regs.len();

        let mut buf = Vec::new();
        buf.put_u16_le(0x2726); // Packet ID
        let len_pos = buf.len();
        buf.put_u16_le(0); // Length TODO
        buf.put_u32_le(12345); // Account ID
        let count_pos = buf.len();
        buf.put_u16_le(0); // Count TODO

        let mut count: u16 = 0;
        for (key, (value, index)) in regs {
            let mut key_bytes = [0u8; 32];
            let key_len = key.len().min(32);
            key_bytes[..key_len].copy_from_slice(key.as_bytes());
            buf.put_slice(&key_bytes);

            let mut value_bytes = [0u8; 255];
            let value_len = value.len().min(255);
            value_bytes[..value_len].copy_from_slice(value.as_bytes());
            buf.put_slice(&value_bytes);

            buf.put_i32_le(index);
            count += 1;
        }

        let total_len = u16::try_from(buf.len()).expect("test packet fits in u16");
        buf[len_pos..len_pos + 2].copy_from_slice(&total_len.to_le_bytes());
        buf[count_pos..count_pos + 2].copy_from_slice(&count.to_le_bytes());

        // Verify packet structure
        assert_eq!(buf[0..2], 0x2726u16.to_le_bytes()); // Packet ID
        assert_eq!(&buf[4..8], &12345u32.to_le_bytes()); // Account ID

        // Length field must equal the actual byte length of the buffer
        let len = u16::from_le_bytes([buf[len_pos], buf[len_pos + 1]]);
        assert_eq!(
            len,
            buf.len() as u16,
            "packet length field must equal buffer byte length"
        );
        assert_eq!(len, total_len);

        // Count field must equal the number of reg entries written
        let cnt = u16::from_le_bytes([buf[count_pos], buf[count_pos + 1]]);
        assert_eq!(
            cnt, entry_count as u16,
            "packet count field must equal number of entries"
        );
        assert_eq!(cnt, count);

        // Verify we can parse it back
        use bytes::Buf;
        let mut cursor = std::io::Cursor::new(&buf);
        assert_eq!(cursor.get_u16_le(), 0x2726);
        let _len = cursor.get_u16_le();
        assert_eq!(cursor.get_u32_le(), 12345);
        assert_eq!(cursor.get_u16_le(), 2);
    }
}
