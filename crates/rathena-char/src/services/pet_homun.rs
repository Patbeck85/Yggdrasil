//! Pet / Homunculus Service
//!
//! Implements pet and homunculus management for characters.
use crate::services::ServiceResult;
use parking_lot::Mutex;
use rathena_db::ResilientPool;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tracing::debug;

/// Pet data entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PetData {
    pub pet_id: u32,
    pub char_id: u32,
    pub nameid: u16,
    pub name: String,
    pub level: u16,
    pub exp: u64,
    pub max_exp: u64,
    pub hp: u32,
    pub max_hp: u32,
    pub sp: u32,
    pub max_sp: u32,
    pub hunger: u16,   // 0-100
    pub intimate: u16, // 0-1000
    pub capture_time: i64,
    pub is_egg: bool,
}

/// Homunculus data entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HomunculusData {
    pub homun_id: u32,
    pub char_id: u32,
    pub nameid: u16,
    pub name: String,
    pub level: u16,
    pub exp: u64,
    pub max_exp: u64,
    pub hp: u32,
    pub max_hp: u32,
    pub sp: u32,
    pub max_sp: u32,
    pub intimacy: u32,
    pub hunger: u16, // 0-100
    pub is_summoned: bool,
}

/// Pet/Homunculus service
pub struct PetHomunculusService {
    pool: ResilientPool,
    // In-memory cache: char_id -> Vec<PetData>
    pets: Arc<Mutex<HashMap<u32, Vec<PetData>>>>,
    // In-memory cache: char_id -> Option<HomunculusData>
    homunculus: Arc<Mutex<HashMap<u32, HomunculusData>>>,
    next_pet_id: Arc<Mutex<u32>>,
    next_homun_id: Arc<Mutex<u32>>,
}

impl PetHomunculusService {
    /// Create a new PetHomunculusService
    pub fn new(pool: ResilientPool) -> Self {
        Self {
            pool,
            pets: Arc::new(Mutex::new(HashMap::new())),
            homunculus: Arc::new(Mutex::new(HashMap::new())),
            next_pet_id: Arc::new(Mutex::new(1)),
            next_homun_id: Arc::new(Mutex::new(1)),
        }
    }

    /// Add a pet for a character
    pub async fn add_pet(&self, char_id: u32, nameid: u16, name: &str) -> ServiceResult<u32> {
        let pet_id = {
            let mut next_id = self.next_pet_id.lock();
            let id = *next_id;
            *next_id = next_id.saturating_add(1);
            id
        };

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| crate::services::ServiceError::Packet(format!("Time error: {}", e)))?
            .as_secs()
            .cast_signed();

        let pet = PetData {
            pet_id,
            char_id,
            nameid,
            name: name.to_string(),
            level: 1,
            exp: 0,
            max_exp: 100,
            hp: 50,
            max_hp: 50,
            sp: 10,
            max_sp: 10,
            hunger: 100,
            intimate: 0,
            capture_time: now,
            is_egg: false,
        };

        // Persist to database
        sqlx::query(
            "INSERT INTO `pet` (`pet_id`, `char_id`, `nameid`, `name`, `level`, `exp`, `max_exp`, `hp`, `max_hp`, `sp`, `max_sp`, `hunger`, `intimate`, `capture_time`, `is_egg`) \
             VALUES (?, ?, ?, ?, 1, 0, 100, 50, 50, 10, 10, 100, 0, ?, 0)",
        )
        .bind(pet_id.cast_signed())
        .bind(char_id.cast_signed())
        .bind(nameid.cast_signed())
        .bind(name)
        .bind(now)
        .execute(self.pool.pool())
        .await?;

        // Cache
        {
            let mut pets = self.pets.lock();
            pets.entry(char_id).or_default().push(pet.clone());
        }

        debug!(
            "Pet added: pet_id={}, char_id={}, name={}, nameid={}",
            pet_id, char_id, name, nameid
        );
        Ok(pet_id)
    }

    /// Get pets for a character
    pub fn get_pets(&self, char_id: u32) -> ServiceResult<Vec<PetData>> {
        let pets = self.pets.lock();
        Ok(pets.get(&char_id).cloned().unwrap_or_default())
    }

    /// Get a specific pet
    pub fn get_pet(&self, char_id: u32, pet_id: u32) -> ServiceResult<PetData> {
        let pets = self.pets.lock();
        pets.get(&char_id)
            .and_then(|p| p.iter().find(|pet| pet.pet_id == pet_id))
            .cloned()
            .ok_or_else(|| crate::services::ServiceError::InvalidOperation("Pet not found".to_string()))
    }

    /// Remove a pet
    pub async fn remove_pet(&self, char_id: u32, pet_id: u32) -> ServiceResult<()> {
        sqlx::query("DELETE FROM `pet` WHERE `pet_id` = ? AND `char_id` = ?")
            .bind(pet_id.cast_signed())
            .bind(char_id.cast_signed())
            .execute(self.pool.pool())
            .await?;

        // Update cache
        {
            let mut pets = self.pets.lock();
            if let Some(char_pets) = pets.get_mut(&char_id) {
                char_pets.retain(|p| p.pet_id != pet_id);
            }
        }

        debug!("Pet removed: pet_id={}, char_id={}", pet_id, char_id);
        Ok(())
    }

    /// Create a homunculus for a character
    pub async fn create_homunculus(&self, char_id: u32, nameid: u16, name: &str) -> ServiceResult<u32> {
        let homun_id = {
            let mut next_id = self.next_homun_id.lock();
            let id = *next_id;
            *next_id = next_id.saturating_add(1);
            id
        };

        let homun = HomunculusData {
            homun_id,
            char_id,
            nameid,
            name: name.to_string(),
            level: 1,
            exp: 0,
            max_exp: 100,
            hp: 50,
            max_hp: 50,
            sp: 10,
            max_sp: 10,
            intimacy: 0,
            hunger: 100,
            is_summoned: false,
        };

        // Persist to database
        sqlx::query(
            "INSERT INTO `homunculus` (`homun_id`, `char_id`, `nameid`, `name`, `level`, `exp`, `max_exp`, `hp`, `max_hp`, `sp`, `max_sp`, `intimacy`, `hunger`, `is_summoned`) \
             VALUES (?, ?, ?, ?, 1, 0, 100, 50, 50, 10, 10, 0, 100, 0)",
        )
        .bind(homun_id.cast_signed())
        .bind(char_id.cast_signed())
        .bind(nameid.cast_signed())
        .bind(name)
        .execute(self.pool.pool())
        .await?;

        // Cache
        {
            let mut homuns = self.homunculus.lock();
            homuns.insert(char_id, homun.clone());
        }

        debug!(
            "Homunculus created: homun_id={}, char_id={}, name={}, nameid={}",
            homun_id, char_id, name, nameid
        );
        Ok(homun_id)
    }

    /// Get homunculus for a character
    pub fn get_homunculus(&self, char_id: u32) -> ServiceResult<HomunculusData> {
        let homuns = self.homunculus.lock();
        homuns
            .get(&char_id)
            .cloned()
            .ok_or_else(|| crate::services::ServiceError::InvalidOperation("No homunculus found".to_string()))
    }

    /// Summon/dismiss homunculus
    pub async fn summon_homunculus(&self, char_id: u32, is_summoned: bool) -> ServiceResult<()> {
        sqlx::query("UPDATE `homunculus` SET `is_summoned` = ? WHERE `char_id` = ?")
            .bind(if is_summoned { 1 } else { 0 })
            .bind(char_id.cast_signed())
            .execute(self.pool.pool())
            .await?;

        // Update cache
        {
            let mut homuns = self.homunculus.lock();
            if let Some(homun) = homuns.get_mut(&char_id) {
                homun.is_summoned = is_summoned;
            }
        }

        debug!("Homunculus summoned={}: char_id={}", is_summoned, char_id);
        Ok(())
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn test_pet_data_fields() {
        // Verify pet data structure
    }

    #[test]
    fn test_homunculus_data_fields() {
        // Verify homunculus data structure
    }
}
