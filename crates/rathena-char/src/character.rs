//! Character database operations (CRUD) for char server.
//! Handles char select, create, delete, rename operations.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::unnecessary_cast,
    clippy::arithmetic_side_effects
)]

use crate::{CharResult, CharacterDbModel};
use rathena_db::ResilientPool;
use sqlx::Row;
use tracing::{debug, info};

/// Character repository for database operations
pub struct CharacterRepository {
    pool: ResilientPool,
}

impl CharacterRepository {
    /// Create a new CharacterRepository
    pub fn new(pool: ResilientPool) -> Self {
        Self { pool }
    }

    /// Load all characters for an account (char select)
    pub async fn select_characters(&self, account_id: u32) -> CharResult<Vec<CharacterDbModel>> {
        let rows = sqlx::query("SELECT * FROM `chars` WHERE `account_id` = ? ORDER BY `char_num` ASC")
            .bind(account_id as i32)
            .fetch_all(self.pool.pool())
            .await?;

        let mut characters = Vec::new();
        for row in rows {
            characters.push(CharacterDbModel {
                char_id: row.try_get("char_id")?,
                account_id: row.try_get("account_id")?,
                char_num: row.try_get("char_num")?,
                name: row.try_get("name")?,
                class: row.try_get::<i32, _>("class")? as i16,
                base_level: row.try_get::<i32, _>("base_level")? as i16,
                job_level: row.try_get::<i32, _>("job_level")? as i16,
                base_exp: row.try_get("base_exp")?,
                job_exp: row.try_get("job_exp")?,
                zeny: row.try_get::<i64, _>("zeny")? as i32,
                hp: row.try_get::<i64, _>("hp")?,
                max_hp: row.try_get::<i64, _>("max_hp")?,
                sp: row.try_get::<i64, _>("sp")?,
                max_sp: row.try_get::<i64, _>("max_sp")?,
                stat_point: row.try_get::<i32, _>("status_point")? as u16,
                skill_point: row.try_get::<i32, _>("skill_point")? as u16,
                str: row.try_get::<i32, _>("str")? as u8,
                agi: row.try_get::<i32, _>("agi")? as u8,
                vit: row.try_get::<i32, _>("vit")? as u8,
                int: row.try_get::<i32, _>("int")? as u8,
                dex: row.try_get::<i32, _>("dex")? as u8,
                luk: row.try_get::<i32, _>("luk")? as u8,
                range: row.try_get::<i32, _>("range")? as u16,
                weapon: row.try_get::<i32, _>("weapon")? as i16,
                shield: row.try_get::<i32, _>("shield")? as i16,
                head_top: row.try_get::<i32, _>("head_top")? as i16,
                head_mid: row.try_get::<i32, _>("head_mid")? as i16,
                head_bottom: row.try_get::<i32, _>("head_bottom")? as i16,
                hair: row.try_get::<i32, _>("hair")? as i16,
                hair_color: row.try_get::<i32, _>("hair_color")? as u16,
                clothes_color: row.try_get::<i32, _>("clothes_color")? as u16,
                body_style: row.try_get::<i32, _>("body_style")? as u16,
                karma: row.try_get("karma")?,
                manner: row.try_get("manner")?,
                party_id: row.try_get::<i32, _>("party_id")? as u32,
                guild_id: row.try_get::<i32, _>("guild_id")? as u32,
                pet_id: row.try_get::<i32, _>("pet_id")? as u32,
                homun_id: row.try_get::<i32, _>("homun_id")? as u32,
                elemental_id: row.try_get::<i32, _>("elemental_id")? as u32,
                map: row.try_get("last_map")?,
                x: row.try_get::<i32, _>("last_x")?,
                y: row.try_get::<i32, _>("last_y")?,
                delete_date: row.try_get::<Option<i64>, _>("delete_date")?.unwrap_or(0),
                clan_id: row.try_get::<i32, _>("clan_id")? as u32,
                title: row.try_get::<i32, _>("title")? as u16,
                restore_point: row.try_get::<i32, _>("restore_point")? as u8,
                online: row.try_get::<i32, _>("online")? as u32,
                slot_change: row.try_get::<i32, _>("slot_change")? as u32,
                rename_count: row.try_get::<i32, _>("rename")? as u32,
                partner_id: row.try_get::<i64, _>("partner_id")? as u32,
                father: row.try_get::<i64, _>("father")? as u32,
                mother: row.try_get::<i64, _>("mother")? as u32,
                child: row.try_get::<i64, _>("child")? as u32,
                fame: row.try_get("fame")?,
                renown: row.try_get::<i32, _>("renown")? as u32,
                rename_flag: row.try_get::<i32, _>("rename_flag")? as u32,
                body: row.try_get::<i32, _>("body")? as u16,
                head_palette: row.try_get::<i32, _>("head_palette")? as u16,
                accessory: row.try_get::<i32, _>("accessory")? as u16,
                accessory2: row.try_get::<i32, _>("accessory2")? as u16,
                accessory3: row.try_get::<i32, _>("accessory3")? as u16,
                sex: row.try_get::<i32, _>("sex")? as u8,
                unlockable: row.try_get::<i32, _>("unlockable")? as u32,
                equip_win: row.try_get::<i32, _>("equip_win")? as u32,
                equip_loss: row.try_get::<i32, _>("equip_loss")? as u32,
                draw: row.try_get::<i32, _>("draw")? as u32,
                kills: row.try_get::<i32, _>("kills")? as u32,
                deaths: row.try_get::<i32, _>("deaths")? as u32,
                uniqueitem: row.try_get::<i32, _>("uniqueitem")? as u32,
                create_date: row.try_get::<Option<i64>, _>("create_date")?.unwrap_or(0),
                delete_request_date: row.try_get::<Option<i64>, _>("delete_request_date")?.unwrap_or(0),
            });
        }

        debug!("Loaded {} characters for account_id={}", characters.len(), account_id);
        Ok(characters)
    }

    /// Load a single character by gid
    pub async fn select_character(&self, char_id: u32) -> CharResult<Option<CharacterDbModel>> {
        let row = sqlx::query("SELECT * FROM `chars` WHERE `char_id` = ?")
            .bind(char_id as i64)
            .fetch_optional(self.pool.pool())
            .await?;

        match row {
            Some(row) => Ok(Some(self.row_to_character(&row)?)),
            None => Ok(None),
        }
    }

    /// Check if a character name already exists
    pub async fn name_exists(&self, name: &str) -> CharResult<bool> {
        let count: Option<(i32,)> = sqlx::query_as("SELECT COUNT(*) as count FROM `chars` WHERE `name` = ?")
            .bind(name)
            .fetch_optional(self.pool.pool())
            .await?;

        Ok(count.is_some_and(|c| c.0 > 0))
    }

    /// Create a new character
    pub async fn create_character(
        &self,
        account_id: u32,
        char_num: u8,
        name: &str,
        class: i16,
        sex: u8,
    ) -> CharResult<CharacterDbModel> {
        // Validate name doesn't exist
        if self.name_exists(name).await? {
            return Err(crate::CharError::DuplicateName(name.to_string()));
        }

        let result = sqlx::query(
            "INSERT INTO `chars` (`account_id`, `char_num`, `name`, `class`, `base_level`, `job_level`, \
             `str`, `agi`, `vit`, `int`, `dex`, `luk`, `hp`, `max_hp`, `sp`, `max_sp`, `map`, `last_map`, \
             `save_map`, `last_x`, `last_y`, `save_x`, `save_y`, `sex`, `hair`, `hair_color`, `clothes_color`, \
             `weapon`, `shield`, `head_top`, `head_mid`, `head_bottom`, `online`, `delete_date`, `create_date`) \
             VALUES (?, ?, ?, ?, 1, 1, 10, 10, 10, 10, 10, 10, 50, 50, 10, 10, 'prontera', 'prontera', 'prontera', \
             153, 191, 153, 191, ?, 0, 0, 0, 0, 0, 0, 0, 0, 0, NOW())",
        )
        .bind(account_id as i32)
        .bind(char_num as i32)
        .bind(name)
        .bind(class as i32)
        .bind(sex as i32)
        .execute(self.pool.pool())
        .await?;

        let char_id = result.last_insert_id() as u32;

        info!(
            "Created character: gid={}, name={}, class={}, sex={}, account_id={}",
            char_id, name, class, sex, account_id
        );

        self.select_character(char_id)
            .await?
            .ok_or_else(|| crate::CharError::CharacterNotFound(char_id))
    }

    /// Delete a character (set delete_date timer)
    pub async fn delete_character(&self, char_id: u32) -> CharResult<()> {
        let character = self
            .select_character(char_id)
            .await?
            .ok_or_else(|| crate::CharError::CharacterNotFound(char_id))?;

        if character.delete_date > 0 {
            return Err(crate::CharError::CharacterBeingDeleted(char_id));
        }

        // Set delete_date to 7 days from now (rAthena default)
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| crate::CharError::Packet(format!("Time error: {}", e)))?;
        let delete_date =
            now.as_secs()
                .checked_add(7 * 24 * 60 * 60)
                .ok_or_else(|| crate::CharError::Packet("Timestamp overflow".to_string()))? as i64;

        sqlx::query("UPDATE `chars` SET `delete_date` = ? WHERE `char_id` = ?")
            .bind(delete_date)
            .bind(char_id as i64)
            .execute(self.pool.pool())
            .await?;

        info!(
            "Character marked for deletion: gid={}, delete_date={}",
            char_id, delete_date
        );
        Ok(())
    }

    /// Cancel character deletion (restore)
    pub async fn restore_character(&self, char_id: u32) -> CharResult<()> {
        sqlx::query("UPDATE `chars` SET `delete_date` = 0 WHERE `char_id` = ?")
            .bind(char_id as i64)
            .execute(self.pool.pool())
            .await?;

        info!("Character deletion cancelled: gid={}", char_id);
        Ok(())
    }

    /// Rename a character
    pub async fn rename_character(&self, char_id: u32, new_name: &str) -> CharResult<()> {
        // Check new name doesn't exist
        if self.name_exists(new_name).await? {
            return Err(crate::CharError::DuplicateName(new_name.to_string()));
        }

        // Increment rename count
        sqlx::query("UPDATE `chars` SET `name` = ?, `rename` = `rename` + 1 WHERE `char_id` = ?")
            .bind(new_name)
            .bind(char_id as i64)
            .execute(self.pool.pool())
            .await?;

        info!("Character renamed: gid={} -> {}", char_id, new_name);
        Ok(())
    }

    /// Count characters for an account
    pub async fn count_characters(&self, account_id: u32) -> CharResult<u32> {
        let count: Option<(i32,)> =
            sqlx::query_as("SELECT COUNT(*) as count FROM `chars` WHERE `account_id` = ? AND `delete_date` = 0")
                .bind(account_id as i32)
                .fetch_optional(self.pool.pool())
                .await?;

        Ok(count.map_or(0, |c| c.0 as u32))
    }

    /// Get available character slots considering VIP
    pub async fn available_slots(&self, account_id: u32, vip_slots: u8) -> CharResult<u8> {
        let count = self.count_characters(account_id).await?;
        let total_slots = vip_slots;
        if count >= total_slots as u32 {
            Ok(0)
        } else {
            Ok(total_slots.saturating_sub(count as u8))
        }
    }

    /// Convert a database row to CharacterDbModel
    fn row_to_character(&self, row: &sqlx::mysql::MySqlRow) -> CharResult<CharacterDbModel> {
        Ok(CharacterDbModel {
            char_id: row.try_get("char_id")?,
            account_id: row.try_get::<i32, _>("account_id")? as u32,
            char_num: row.try_get("char_num")?,
            name: row.try_get("name")?,
            class: row.try_get::<i32, _>("class")? as i16,
            base_level: row.try_get::<i32, _>("base_level")? as i16,
            job_level: row.try_get::<i32, _>("job_level")? as i16,
            base_exp: row.try_get("base_exp")?,
            job_exp: row.try_get("job_exp")?,
            zeny: row.try_get::<i64, _>("zeny")? as i32,
            hp: row.try_get::<i64, _>("hp")?,
            max_hp: row.try_get::<i64, _>("max_hp")?,
            sp: row.try_get::<i64, _>("sp")?,
            max_sp: row.try_get::<i64, _>("max_sp")?,
            stat_point: row.try_get::<i32, _>("status_point")? as u16,
            skill_point: row.try_get::<i32, _>("skill_point")? as u16,
            str: row.try_get::<i32, _>("str")? as u8,
            agi: row.try_get::<i32, _>("agi")? as u8,
            vit: row.try_get::<i32, _>("vit")? as u8,
            int: row.try_get::<i32, _>("int")? as u8,
            dex: row.try_get::<i32, _>("dex")? as u8,
            luk: row.try_get::<i32, _>("luk")? as u8,
            range: row.try_get::<i32, _>("range")? as u16,
            weapon: row.try_get::<i32, _>("weapon")? as i16,
            shield: row.try_get::<i32, _>("shield")? as i16,
            head_top: row.try_get::<i32, _>("head_top")? as i16,
            head_mid: row.try_get::<i32, _>("head_mid")? as i16,
            head_bottom: row.try_get::<i32, _>("head_bottom")? as i16,
            hair: row.try_get::<i32, _>("hair")? as i16,
            hair_color: row.try_get::<i32, _>("hair_color")? as u16,
            clothes_color: row.try_get::<i32, _>("clothes_color")? as u16,
            body_style: row.try_get::<i32, _>("body_style")? as u16,
            karma: row.try_get("karma")?,
            manner: row.try_get("manner")?,
            party_id: row.try_get::<i32, _>("party_id")? as u32,
            guild_id: row.try_get::<i32, _>("guild_id")? as u32,
            pet_id: row.try_get::<i32, _>("pet_id")? as u32,
            homun_id: row.try_get::<i32, _>("homun_id")? as u32,
            elemental_id: row.try_get::<i32, _>("elemental_id")? as u32,
            map: row.try_get("last_map")?,
            x: row.try_get::<i32, _>("last_x")? as i32,
            y: row.try_get::<i32, _>("last_y")? as i32,
            delete_date: row.try_get::<Option<i64>, _>("delete_date")?.unwrap_or(0),
            clan_id: row.try_get::<i32, _>("clan_id")? as u32,
            title: row.try_get::<i32, _>("title")? as u16,
            restore_point: row.try_get::<i32, _>("restore_point")? as u8,
            online: row.try_get::<i32, _>("online")? as u32,
            slot_change: row.try_get::<i32, _>("slot_change")? as u32,
            rename_count: row.try_get::<i32, _>("rename")? as u32,
            partner_id: row.try_get::<i64, _>("partner_id")? as u32,
            father: row.try_get::<i64, _>("father")? as u32,
            mother: row.try_get::<i64, _>("mother")? as u32,
            child: row.try_get::<i64, _>("child")? as u32,
            fame: row.try_get("fame")?,
            renown: row.try_get::<i32, _>("renown")? as u32,
            rename_flag: row.try_get::<i32, _>("rename_flag")? as u32,
            body: row.try_get::<i32, _>("body")? as u16,
            head_palette: row.try_get::<i32, _>("head_palette")? as u16,
            accessory: row.try_get::<i32, _>("accessory")? as u16,
            accessory2: row.try_get::<i32, _>("accessory2")? as u16,
            accessory3: row.try_get::<i32, _>("accessory3")? as u16,
            sex: row.try_get::<i32, _>("sex")? as u8,
            unlockable: row.try_get::<i32, _>("unlockable")? as u32,
            equip_win: row.try_get::<i32, _>("equip_win")? as u32,
            equip_loss: row.try_get::<i32, _>("equip_loss")? as u32,
            draw: row.try_get::<i32, _>("draw")? as u32,
            kills: row.try_get::<i32, _>("kills")? as u32,
            deaths: row.try_get::<i32, _>("deaths")? as u32,
            uniqueitem: row.try_get::<i32, _>("uniqueitem")? as u32,
            create_date: row.try_get::<Option<i64>, _>("create_date")?.unwrap_or(0),
            delete_request_date: row.try_get::<Option<i64>, _>("delete_request_date")?.unwrap_or(0),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_character_repository_is_send() {
        fn assert_send<T: Send>() {}
        assert_send::<CharacterRepository>();
    }
}
