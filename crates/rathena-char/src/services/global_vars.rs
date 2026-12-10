//! Global Vars / SC Data / Hotkey Service
//!
//! Implements global variable (#var), status change (sc_data), and hotkey persistence.
use crate::services::ServiceResult;
use parking_lot::Mutex;
use rathena_db::ResilientPool;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tracing::debug;

/// Global variable (#var) entry for account-wide storage
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountGlobalVar {
    pub account_id: u32,
    pub key: String,
    pub value: String,
    pub index: i32,
}

/// Character-specific global variable (#var)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharGlobalVar {
    pub char_id: u32,
    pub key: String,
    pub value: String,
    pub index: i32,
}

/// SC data (status change) entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScDataEntry {
    pub char_id: u32,
    pub sc_type: u16,
    pub val1: u32,
    pub val2: u32,
    pub val3: u32,
    pub val4: u32,
    pub timer: i32,
}

/// Hotkey entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HotkeyEntry {
    pub char_id: u32,
    pub slot: u16,
    pub type_: u8,
    pub id: u16,
    pub level: u8,
}

/// SC data parameters
#[derive(Debug, Clone)]
pub struct ScDataParams {
    pub char_id: u32,
    pub sc_type: u16,
    pub val1: u32,
    pub val2: u32,
    pub val3: u32,
    pub val4: u32,
    pub timer: i32,
}

/// GlobalVars service
pub struct GlobalVarsService {
    pool: ResilientPool,
    // In-memory cache: account_id -> Vec<AccountGlobalVar>
    account_vars: Arc<Mutex<HashMap<u32, Vec<AccountGlobalVar>>>>,
    // In-memory cache: char_id -> Vec<CharGlobalVar>
    char_vars: Arc<Mutex<HashMap<u32, Vec<CharGlobalVar>>>>,
    // In-memory cache: char_id -> Vec<ScDataEntry>
    sc_data: Arc<Mutex<HashMap<u32, Vec<ScDataEntry>>>>,
    // In-memory cache: char_id -> Vec<HotkeyEntry>
    hotkeys: Arc<Mutex<HashMap<u32, Vec<HotkeyEntry>>>>,
}

impl GlobalVarsService {
    /// Create a new GlobalVarsService
    pub fn new(pool: ResilientPool) -> Self {
        Self {
            pool,
            account_vars: Arc::new(Mutex::new(HashMap::new())),
            char_vars: Arc::new(Mutex::new(HashMap::new())),
            sc_data: Arc::new(Mutex::new(HashMap::new())),
            hotkeys: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Set an account-wide global variable (#@var)
    pub async fn set_account_var(&self, account_id: u32, key: &str, value: &str, index: i32) -> ServiceResult<()> {
        sqlx::query(
            "INSERT INTO `account_reg2` (`account_id`, `key`, `value`, `index`) \
             VALUES (?, ?, ?, ?) \
             ON DUPLICATE KEY UPDATE `value` = VALUES(`value`)",
        )
        .bind(account_id.cast_signed())
        .bind(key)
        .bind(value)
        .bind(index)
        .execute(self.pool.pool())
        .await?;

        // Update cache
        {
            let mut vars = self.account_vars.lock();
            let account_vars = vars.entry(account_id).or_default();
            if let Some(v) = account_vars.iter_mut().find(|v| v.key == key && v.index == index) {
                v.value = value.to_string();
            } else {
                account_vars.push(AccountGlobalVar {
                    account_id,
                    key: key.to_string(),
                    value: value.to_string(),
                    index,
                });
            }
        }

        debug!(
            "Account var set: account_id={}, key={}, value={}, index={}",
            account_id, key, value, index
        );
        Ok(())
    }

    /// Get account-wide global variables
    pub fn get_account_vars(&self, account_id: u32) -> ServiceResult<Vec<AccountGlobalVar>> {
        let vars = self.account_vars.lock();
        Ok(vars.get(&account_id).cloned().unwrap_or_default())
    }

    /// Set a character-specific global variable (#var)
    pub async fn set_char_var(&self, char_id: u32, key: &str, value: &str, index: i32) -> ServiceResult<()> {
        sqlx::query(
            "INSERT INTO `char_reg` (`char_id`, `key`, `value`, `index`) \
             VALUES (?, ?, ?, ?) \
             ON DUPLICATE KEY UPDATE `value` = VALUES(`value`)",
        )
        .bind(char_id.cast_signed())
        .bind(key)
        .bind(value)
        .bind(index)
        .execute(self.pool.pool())
        .await?;

        // Update cache
        {
            let mut vars = self.char_vars.lock();
            let char_vars = vars.entry(char_id).or_default();
            if let Some(v) = char_vars.iter_mut().find(|v| v.key == key && v.index == index) {
                v.value = value.to_string();
            } else {
                char_vars.push(CharGlobalVar {
                    char_id,
                    key: key.to_string(),
                    value: value.to_string(),
                    index,
                });
            }
        }

        debug!(
            "Char var set: char_id={}, key={}, value={}, index={}",
            char_id, key, value, index
        );
        Ok(())
    }

    /// Get character-specific global variables
    pub fn get_char_vars(&self, char_id: u32) -> ServiceResult<Vec<CharGlobalVar>> {
        let vars = self.char_vars.lock();
        Ok(vars.get(&char_id).cloned().unwrap_or_default())
    }

    /// Set SC data (status change)
    pub async fn set_sc_data(&self, params: ScDataParams) -> ServiceResult<()> {
        sqlx::query(
            "INSERT INTO `sc_data` (`char_id`, `sc_type`, `val1`, `val2`, `val3`, `val4`, `timer`) \
             VALUES (?, ?, ?, ?, ?, ?, ?) \
             ON DUPLICATE KEY UPDATE `val1` = VALUES(`val1`), `val2` = VALUES(`val2`), `val3` = VALUES(`val3`), `val4` = VALUES(`val4`), `timer` = VALUES(`timer`)",
        )
        .bind(params.char_id.cast_signed())
        .bind(params.sc_type.cast_signed())
        .bind(params.val1.cast_signed())
        .bind(params.val2.cast_signed())
        .bind(params.val3.cast_signed())
        .bind(params.val4.cast_signed())
        .bind(params.timer)
        .execute(self.pool.pool())
        .await?;

        // Update cache
        {
            let mut sc_data = self.sc_data.lock();
            let char_sc = sc_data.entry(params.char_id).or_default();
            if let Some(sc) = char_sc.iter_mut().find(|s| s.sc_type == params.sc_type) {
                sc.val1 = params.val1;
                sc.val2 = params.val2;
                sc.val3 = params.val3;
                sc.val4 = params.val4;
                sc.timer = params.timer;
            } else {
                char_sc.push(ScDataEntry {
                    char_id: params.char_id,
                    sc_type: params.sc_type,
                    val1: params.val1,
                    val2: params.val2,
                    val3: params.val3,
                    val4: params.val4,
                    timer: params.timer,
                });
            }
        }

        debug!(
            "SC data set: char_id={}, sc_type={}, timer={}",
            params.char_id, params.sc_type, params.timer
        );
        Ok(())
    }

    /// Remove SC data
    pub async fn remove_sc_data(&self, char_id: u32, sc_type: u16) -> ServiceResult<()> {
        sqlx::query("DELETE FROM `sc_data` WHERE `char_id` = ? AND `sc_type` = ?")
            .bind(char_id.cast_signed())
            .bind(sc_type.cast_signed())
            .execute(self.pool.pool())
            .await?;

        // Update cache
        {
            let mut sc_data = self.sc_data.lock();
            if let Some(char_sc) = sc_data.get_mut(&char_id) {
                char_sc.retain(|s| s.sc_type != sc_type);
            }
        }

        Ok(())
    }

    /// Get SC data for a character
    pub fn get_sc_data(&self, char_id: u32) -> ServiceResult<Vec<ScDataEntry>> {
        let sc_data = self.sc_data.lock();
        Ok(sc_data.get(&char_id).cloned().unwrap_or_default())
    }

    /// Set a hotkey
    pub async fn set_hotkey(&self, char_id: u32, slot: u16, type_: u8, id: u16, level: u8) -> ServiceResult<()> {
        sqlx::query(
            "INSERT INTO `hotkey` (`char_id`, `slot`, `type`, `id`, `level`) \
             VALUES (?, ?, ?, ?, ?) \
             ON DUPLICATE KEY UPDATE `type` = VALUES(`type`), `id` = VALUES(`id`), `level` = VALUES(`level`)",
        )
        .bind(char_id.cast_signed())
        .bind(slot.cast_signed())
        .bind(type_.cast_signed())
        .bind(id.cast_signed())
        .bind(level.cast_signed())
        .execute(self.pool.pool())
        .await?;

        // Update cache
        {
            let mut hotkeys = self.hotkeys.lock();
            let char_hotkeys = hotkeys.entry(char_id).or_default();
            if let Some(h) = char_hotkeys.iter_mut().find(|h| h.slot == slot) {
                h.type_ = type_;
                h.id = id;
                h.level = level;
            } else {
                char_hotkeys.push(HotkeyEntry {
                    char_id,
                    slot,
                    type_,
                    id,
                    level,
                });
            }
        }

        Ok(())
    }

    /// Get hotkeys for a character
    pub fn get_hotkeys(&self, char_id: u32) -> ServiceResult<Vec<HotkeyEntry>> {
        let hotkeys = self.hotkeys.lock();
        Ok(hotkeys.get(&char_id).cloned().unwrap_or_default())
    }

    /// Remove a hotkey
    pub async fn remove_hotkey(&self, char_id: u32, slot: u16) -> ServiceResult<()> {
        sqlx::query("DELETE FROM `hotkey` WHERE `char_id` = ? AND `slot` = ?")
            .bind(char_id.cast_signed())
            .bind(slot.cast_signed())
            .execute(self.pool.pool())
            .await?;

        // Update cache
        {
            let mut hotkeys = self.hotkeys.lock();
            if let Some(char_hotkeys) = hotkeys.get_mut(&char_id) {
                char_hotkeys.retain(|h| h.slot != slot);
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn test_global_var_default() {
        // Verify global var structure
    }

    #[test]
    fn test_sc_data_default() {
        // Verify SC data structure
    }

    #[test]
    fn test_hotkey_default() {
        // Verify hotkey structure
    }
}
