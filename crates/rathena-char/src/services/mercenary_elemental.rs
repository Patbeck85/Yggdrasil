//! Mercenary / Elemental Service
//!
//! Implements mercenary and elemental management for characters.
use crate::services::ServiceResult;
use parking_lot::Mutex;
use rathena_db::ResilientPool;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tracing::debug;

/// Mercenary data entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MercenaryData {
    pub merc_id: u32,
    pub char_id: u32,
    pub nameid: u16,
    pub name: String,
    pub level: u16,
    pub hp: u32,
    pub max_hp: u32,
    pub sp: u32,
    pub max_sp: u32,
    pub expire_time: i64, // 0 = permanent
    pub is_summoned: bool,
    pub loyalty: u16, // 0-100
}

/// Elemental data entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ElementalData {
    pub elemental_id: u32,
    pub char_id: u32,
    pub nameid: u16,
    pub name: String,
    pub level: u16,
    pub hp: u32,
    pub max_hp: u32,
    pub sp: u32,
    pub max_sp: u32,
    pub expire_time: i64, // 0 = permanent
    pub is_summoned: bool,
    pub loyalty: u16, // 0-100
}

/// Mercenary/Elemental service
pub struct MercenaryElementalService {
    pool: ResilientPool,
    // In-memory cache: char_id -> Vec<MercenaryData>
    mercenaries: Arc<Mutex<HashMap<u32, Vec<MercenaryData>>>>,
    // In-memory cache: char_id -> Vec<ElementalData>
    elementals: Arc<Mutex<HashMap<u32, Vec<ElementalData>>>>,
    next_merc_id: Arc<Mutex<u32>>,
    next_elemental_id: Arc<Mutex<u32>>,
}

impl MercenaryElementalService {
    /// Create a new MercenaryElementalService
    pub fn new(pool: ResilientPool) -> Self {
        Self {
            pool,
            mercenaries: Arc::new(Mutex::new(HashMap::new())),
            elementals: Arc::new(Mutex::new(HashMap::new())),
            next_merc_id: Arc::new(Mutex::new(1)),
            next_elemental_id: Arc::new(Mutex::new(1)),
        }
    }

    /// Hire a mercenary for a character
    pub async fn hire_mercenary(&self, char_id: u32, nameid: u16, name: &str, expire_hours: u32) -> ServiceResult<u32> {
        let merc_id = {
            let mut next_id = self.next_merc_id.lock();
            let id = *next_id;
            *next_id = next_id.saturating_add(1);
            id
        };

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| crate::services::ServiceError::Packet(format!("Time error: {}", e)))?
            .as_secs()
            .cast_signed();
        let expire_time = if expire_hours > 0 {
            now.saturating_add(expire_hours.saturating_mul(3600u32).into())
        } else {
            0 // permanent
        };

        let merc = MercenaryData {
            merc_id,
            char_id,
            nameid,
            name: name.to_string(),
            level: 1,
            hp: 50,
            max_hp: 50,
            sp: 10,
            max_sp: 10,
            expire_time,
            is_summoned: false,
            loyalty: 100,
        };

        // Persist to database
        sqlx::query(
            "INSERT INTO `mercenary` (`merc_id`, `char_id`, `nameid`, `name`, `level`, `hp`, `max_hp`, `sp`, `max_sp`, `expire_time`, `is_summoned`, `loyalty`) \
             VALUES (?, ?, ?, ?, 1, 50, 50, 10, 10, ?, 0, 100)",
        )
        .bind(merc_id.cast_signed())
        .bind(char_id.cast_signed())
        .bind(nameid.cast_signed())
        .bind(name)
        .bind(expire_time)
        .execute(self.pool.pool())
        .await?;

        // Cache
        {
            let mut mercs = self.mercenaries.lock();
            mercs.entry(char_id).or_default().push(merc.clone());
        }

        debug!(
            "Mercenary hired: merc_id={}, char_id={}, name={}, nameid={}",
            merc_id, char_id, name, nameid
        );
        Ok(merc_id)
    }

    /// Get mercenaries for a character
    pub fn get_mercenaries(&self, char_id: u32) -> ServiceResult<Vec<MercenaryData>> {
        let mercs = self.mercenaries.lock();
        Ok(mercs.get(&char_id).cloned().unwrap_or_default())
    }

    /// Dismiss a mercenary
    pub async fn dismiss_mercenary(&self, char_id: u32, merc_id: u32) -> ServiceResult<()> {
        sqlx::query("DELETE FROM `mercenary` WHERE `merc_id` = ? AND `char_id` = ?")
            .bind(merc_id.cast_signed())
            .bind(char_id.cast_signed())
            .execute(self.pool.pool())
            .await?;

        // Update cache
        {
            let mut mercs = self.mercenaries.lock();
            if let Some(char_mercs) = mercs.get_mut(&char_id) {
                char_mercs.retain(|m| m.merc_id != merc_id);
            }
        }

        debug!("Mercenary dismissed: merc_id={}, char_id={}", merc_id, char_id);
        Ok(())
    }

    /// Summon/dismiss a mercenary
    pub async fn summon_mercenary(&self, char_id: u32, merc_id: u32, is_summoned: bool) -> ServiceResult<()> {
        sqlx::query("UPDATE `mercenary` SET `is_summoned` = ? WHERE `merc_id` = ? AND `char_id` = ?")
            .bind(if is_summoned { 1 } else { 0 })
            .bind(merc_id.cast_signed())
            .bind(char_id.cast_signed())
            .execute(self.pool.pool())
            .await?;

        // Update cache
        {
            let mut mercs = self.mercenaries.lock();
            if let Some(char_mercs) = mercs.get_mut(&char_id) {
                for m in char_mercs.iter_mut() {
                    if m.merc_id == merc_id {
                        m.is_summoned = is_summoned;
                    }
                }
            }
        }

        debug!(
            "Mercenary summoned={}: merc_id={}, char_id={}",
            is_summoned, merc_id, char_id
        );
        Ok(())
    }

    /// Create an elemental for a character
    pub async fn create_elemental(
        &self,
        char_id: u32,
        nameid: u16,
        name: &str,
        expire_hours: u32,
    ) -> ServiceResult<u32> {
        let elemental_id = {
            let mut next_id = self.next_elemental_id.lock();
            let id = *next_id;
            *next_id = next_id.saturating_add(1);
            id
        };

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| crate::services::ServiceError::Packet(format!("Time error: {}", e)))?
            .as_secs()
            .cast_signed();
        let expire_time = if expire_hours > 0 {
            now.saturating_add(expire_hours.saturating_mul(3600u32).into())
        } else {
            0 // permanent
        };

        let elemental = ElementalData {
            elemental_id,
            char_id,
            nameid,
            name: name.to_string(),
            level: 1,
            hp: 50,
            max_hp: 50,
            sp: 10,
            max_sp: 10,
            expire_time,
            is_summoned: false,
            loyalty: 100,
        };

        // Persist to database
        sqlx::query(
            "INSERT INTO `elemental` (`elemental_id`, `char_id`, `nameid`, `name`, `level`, `hp`, `max_hp`, `sp`, `max_sp`, `expire_time`, `is_summoned`, `loyalty`) \
             VALUES (?, ?, ?, ?, 1, 50, 50, 10, 10, ?, 0, 100)",
        )
        .bind(elemental_id.cast_signed())
        .bind(char_id.cast_signed())
        .bind(nameid.cast_signed())
        .bind(name)
        .bind(expire_time)
        .execute(self.pool.pool())
        .await?;

        // Cache
        {
            let mut elementals = self.elementals.lock();
            elementals.entry(char_id).or_default().push(elemental.clone());
        }

        debug!(
            "Elemental created: elemental_id={}, char_id={}, name={}, nameid={}",
            elemental_id, char_id, name, nameid
        );
        Ok(elemental_id)
    }

    /// Get elementals for a character
    pub fn get_elementals(&self, char_id: u32) -> ServiceResult<Vec<ElementalData>> {
        let elementals = self.elementals.lock();
        Ok(elementals.get(&char_id).cloned().unwrap_or_default())
    }

    /// Dismiss an elemental
    pub async fn dismiss_elemental(&self, char_id: u32, elemental_id: u32) -> ServiceResult<()> {
        sqlx::query("DELETE FROM `elemental` WHERE `elemental_id` = ? AND `char_id` = ?")
            .bind(elemental_id.cast_signed())
            .bind(char_id.cast_signed())
            .execute(self.pool.pool())
            .await?;

        // Update cache
        {
            let mut elementals = self.elementals.lock();
            if let Some(char_elementals) = elementals.get_mut(&char_id) {
                char_elementals.retain(|e| e.elemental_id != elemental_id);
            }
        }

        debug!(
            "Elemental dismissed: elemental_id={}, char_id={}",
            elemental_id, char_id
        );
        Ok(())
    }

    /// Summon/dismiss an elemental
    pub async fn summon_elemental(&self, char_id: u32, elemental_id: u32, is_summoned: bool) -> ServiceResult<()> {
        sqlx::query("UPDATE `elemental` SET `is_summoned` = ? WHERE `elemental_id` = ? AND `char_id` = ?")
            .bind(if is_summoned { 1 } else { 0 })
            .bind(elemental_id.cast_signed())
            .bind(char_id.cast_signed())
            .execute(self.pool.pool())
            .await?;

        // Update cache
        {
            let mut elementals = self.elementals.lock();
            if let Some(char_elementals) = elementals.get_mut(&char_id) {
                for e in char_elementals.iter_mut() {
                    if e.elemental_id == elemental_id {
                        e.is_summoned = is_summoned;
                    }
                }
            }
        }

        debug!(
            "Elemental summoned={}: elemental_id={}, char_id={}",
            is_summoned, elemental_id, char_id
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn test_mercenary_data_fields() {
        // Verify mercenary data structure
    }

    #[test]
    fn test_elemental_data_fields() {
        // Verify elemental data structure
    }
}
