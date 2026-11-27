//! Character database operations (CRUD) for char server.
//! Handles char select, create, delete, rename operations.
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
        let rows = sqlx::query("SELECT * FROM `char` WHERE `account_id` = ? ORDER BY `char_num` ASC")
            .bind(account_id)
            .fetch_all(self.pool.pool())
            .await?;

        let mut characters = Vec::new();
        for row in rows {
            characters.push(CharacterDbModel {
                char_id: row.try_get("char_id")?,
                account_id: row.try_get("account_id")?,
                char_num: row.try_get("char_num")?,
                name: row.try_get("name")?,
                class: i16::try_from(row.try_get::<i32, _>("class")?).unwrap_or(0),
                base_level: i16::try_from(row.try_get::<i32, _>("base_level")?).unwrap_or(0),
                job_level: i16::try_from(row.try_get::<i32, _>("job_level")?).unwrap_or(0),
                base_exp: row.try_get("base_exp")?,
                job_exp: row.try_get("job_exp")?,
                zeny: i32::try_from(row.try_get::<i64, _>("zeny")?).unwrap_or(0),
                hp: row.try_get::<i64, _>("hp")?,
                max_hp: row.try_get::<i64, _>("max_hp")?,
                sp: row.try_get::<i64, _>("sp")?,
                max_sp: row.try_get::<i64, _>("max_sp")?,
                stat_point: u16::try_from(row.try_get::<i32, _>("status_point").unwrap_or(0)).unwrap_or(0),
                skill_point: u16::try_from(row.try_get::<i32, _>("skill_point").unwrap_or(0)).unwrap_or(0),
                str: u8::try_from(row.try_get::<i32, _>("str")?).unwrap_or(0),
                agi: u8::try_from(row.try_get::<i32, _>("agi")?).unwrap_or(0),
                vit: u8::try_from(row.try_get::<i32, _>("vit")?).unwrap_or(0),
                int: u8::try_from(row.try_get::<i32, _>("int")?).unwrap_or(0),
                dex: u8::try_from(row.try_get::<i32, _>("dex")?).unwrap_or(0),
                luk: u8::try_from(row.try_get::<i32, _>("luk")?).unwrap_or(0),
                range: u16::try_from(row.try_get::<i32, _>("range").unwrap_or(0)).unwrap_or(0),
                weapon: i16::try_from(row.try_get::<i32, _>("weapon")?).unwrap_or(0),
                shield: i16::try_from(row.try_get::<i32, _>("shield")?).unwrap_or(0),
                head_top: i16::try_from(row.try_get::<i32, _>("head_top")?).unwrap_or(0),
                head_mid: i16::try_from(row.try_get::<i32, _>("head_mid")?).unwrap_or(0),
                head_bottom: i16::try_from(row.try_get::<i32, _>("head_bottom")?).unwrap_or(0),
                hair: i16::try_from(row.try_get::<i32, _>("hair")?).unwrap_or(0),
                hair_color: u16::try_from(row.try_get::<i32, _>("hair_color").unwrap_or(0)).unwrap_or(0),
                clothes_color: u16::try_from(row.try_get::<i32, _>("clothes_color").unwrap_or(0)).unwrap_or(0),
                body_style: u16::try_from(row.try_get::<i32, _>("body_style").unwrap_or(0)).unwrap_or(0),
                karma: row.try_get("karma")?,
                manner: row.try_get("manner")?,
                party_id: u32::try_from(row.try_get::<i32, _>("party_id")?).unwrap_or(0),
                guild_id: u32::try_from(row.try_get::<i32, _>("guild_id")?).unwrap_or(0),
                pet_id: u32::try_from(row.try_get::<i32, _>("pet_id")?).unwrap_or(0),
                homun_id: u32::try_from(row.try_get::<i32, _>("homun_id")?).unwrap_or(0),
                elemental_id: u32::try_from(row.try_get::<i32, _>("elemental_id")?).unwrap_or(0),
                map: row.try_get("last_map")?,
                x: row.try_get::<i32, _>("last_x")?,
                y: row.try_get::<i32, _>("last_y")?,
                delete_date: row.try_get::<Option<i64>, _>("delete_date")?.unwrap_or(0),
                clan_id: u32::try_from(row.try_get::<i32, _>("clan_id")?).unwrap_or(0),
                title: u16::try_from(row.try_get::<i32, _>("title").unwrap_or(0)).unwrap_or(0),
                restore_point: u8::try_from(row.try_get::<i32, _>("restore_point")?).unwrap_or(0),
                online: u32::try_from(row.try_get::<i32, _>("online")?).unwrap_or(0),
                slot_change: u32::try_from(row.try_get::<i32, _>("slot_change")?).unwrap_or(0),
                rename_count: u32::try_from(row.try_get::<i32, _>("rename")?).unwrap_or(0),
                partner_id: u32::try_from(row.try_get::<i64, _>("partner_id")?).unwrap_or(0),
                father: u32::try_from(row.try_get::<i64, _>("father")?).unwrap_or(0),
                mother: u32::try_from(row.try_get::<i64, _>("mother")?).unwrap_or(0),
                child: u32::try_from(row.try_get::<i64, _>("child")?).unwrap_or(0),
                fame: row.try_get("fame")?,
                renown: u32::try_from(row.try_get::<i32, _>("renown")?).unwrap_or(0),
                rename_flag: u32::try_from(row.try_get::<i32, _>("rename_flag")?).unwrap_or(0),
                body: u16::try_from(row.try_get::<i32, _>("body").unwrap_or(0)).unwrap_or(0),
                head_palette: u16::try_from(row.try_get::<i32, _>("head_palette").unwrap_or(0)).unwrap_or(0),
                accessory: u16::try_from(row.try_get::<i32, _>("accessory").unwrap_or(0)).unwrap_or(0),
                accessory2: u16::try_from(row.try_get::<i32, _>("accessory2").unwrap_or(0)).unwrap_or(0),
                accessory3: u16::try_from(row.try_get::<i32, _>("accessory3").unwrap_or(0)).unwrap_or(0),
                sex: u8::try_from(row.try_get::<i32, _>("sex")?).unwrap_or(0),
                unlockable: u32::try_from(row.try_get::<i32, _>("unlockable")?).unwrap_or(0),
                equip_win: u32::try_from(row.try_get::<i32, _>("equip_win")?).unwrap_or(0),
                equip_loss: u32::try_from(row.try_get::<i32, _>("equip_loss")?).unwrap_or(0),
                draw: u32::try_from(row.try_get::<i32, _>("draw")?).unwrap_or(0),
                kills: u32::try_from(row.try_get::<i32, _>("kills")?).unwrap_or(0),
                deaths: u32::try_from(row.try_get::<i32, _>("deaths")?).unwrap_or(0),
                uniqueitem: u32::try_from(row.try_get::<i32, _>("uniqueitem")?).unwrap_or(0),
                create_date: row.try_get::<Option<i64>, _>("create_date")?.unwrap_or(0),
                delete_request_date: row.try_get::<Option<i64>, _>("delete_request_date")?.unwrap_or(0),
            });
        }

        debug!("Loaded {} characters for account_id={}", characters.len(), account_id);
        Ok(characters)
    }

    /// Load a single character by gid
    pub async fn select_character(&self, char_id: u32) -> CharResult<Option<CharacterDbModel>> {
        let row = sqlx::query("SELECT * FROM `char` WHERE `char_id` = ?")
            .bind(char_id)
            .fetch_optional(self.pool.pool())
            .await?;

        match row {
            Some(row) => Ok(Some(self.row_to_character(&row)?)),
            None => Ok(None),
        }
    }

    /// Check if a character name already exists
    pub async fn name_exists(&self, name: &str) -> CharResult<bool> {
        let count: Option<(i32,)> = sqlx::query_as("SELECT COUNT(*) as count FROM `char` WHERE `name` = ?")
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
            "INSERT INTO `char` (`account_id`, `char_num`, `name`, `class`, `base_level`, `job_level`, \
             `str`, `agi`, `vit`, `int`, `dex`, `luk`, `hp`, `max_hp`, `sp`, `max_sp`, `map`, `last_map`, \
             `save_map`, `last_x`, `last_y`, `save_x`, `save_y`, `sex`, `hair`, `hair_color`, `clothes_color`, \
             `weapon`, `shield`, `head_top`, `head_mid`, `head_bottom`, `online`, `delete_date`, `create_date`) \
             VALUES (?, ?, ?, ?, 1, 1, 10, 10, 10, 10, 10, 10, 50, 50, 10, 10, 'prontera', 'prontera', 'prontera', \
             153, 191, 153, 191, ?, 0, 0, 0, 0, 0, 0, 0, 0, 0, NOW())",
        )
        .bind(account_id)
        .bind(char_num)
        .bind(name)
        .bind(class)
        .bind(sex)
        .execute(self.pool.pool())
        .await?;

        let char_id = u32::try_from(result.last_insert_id()).unwrap_or(0);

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
        let delete_date = now
            .as_secs()
            .checked_add(7 * 24 * 60 * 60)
            .ok_or_else(|| crate::CharError::Packet("Timestamp overflow".to_string()))?
            .cast_signed();

        sqlx::query("UPDATE `char` SET `delete_date` = ? WHERE `char_id` = ?")
            .bind(delete_date)
            .bind(char_id)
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
        sqlx::query("UPDATE `char` SET `delete_date` = 0 WHERE `char_id` = ?")
            .bind(char_id)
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
        sqlx::query("UPDATE `char` SET `name` = ?, `rename` = `rename` + 1 WHERE `char_id` = ?")
            .bind(new_name)
            .bind(char_id)
            .execute(self.pool.pool())
            .await?;

        info!("Character renamed: gid={} -> {}", char_id, new_name);
        Ok(())
    }

    /// Count characters for an account
    pub async fn count_characters(&self, account_id: u32) -> CharResult<u32> {
        let count: Option<(i32,)> =
            sqlx::query_as("SELECT COUNT(*) as count FROM `char` WHERE `account_id` = ? AND `delete_date` = 0")
                .bind(account_id)
                .fetch_optional(self.pool.pool())
                .await?;

        Ok(count.map_or(0, |c| u32::try_from(c.0).unwrap_or(0)))
    }

    /// Get available character slots considering VIP
    pub async fn available_slots(&self, account_id: u32, vip_slots: u8) -> CharResult<u8> {
        let count = self.count_characters(account_id).await?;
        let total_slots = vip_slots;
        if count >= u32::from(total_slots) {
            Ok(0)
        } else {
            Ok(total_slots.saturating_sub(u8::try_from(count).unwrap_or(0)))
        }
    }

    /// Convert a database row to CharacterDbModel
    fn row_to_character(&self, row: &sqlx::mysql::MySqlRow) -> CharResult<CharacterDbModel> {
        Ok(CharacterDbModel {
            char_id: row.try_get("char_id")?,
            account_id: u32::try_from(row.try_get::<i32, _>("account_id")?).unwrap_or(0),
            char_num: row.try_get("char_num")?,
            name: row.try_get("name")?,
            class: i16::try_from(row.try_get::<i32, _>("class")?).unwrap_or(0),
            base_level: i16::try_from(row.try_get::<i32, _>("base_level")?).unwrap_or(0),
            job_level: i16::try_from(row.try_get::<i32, _>("job_level")?).unwrap_or(0),
            base_exp: row.try_get("base_exp")?,
            job_exp: row.try_get("job_exp")?,
            zeny: i32::try_from(row.try_get::<i64, _>("zeny")?).unwrap_or(0),
            hp: row.try_get::<i64, _>("hp")?,
            max_hp: row.try_get::<i64, _>("max_hp")?,
            sp: row.try_get::<i64, _>("sp")?,
            max_sp: row.try_get::<i64, _>("max_sp")?,
            stat_point: u16::try_from(row.try_get::<i32, _>("status_point").unwrap_or(0)).unwrap_or(0),
            skill_point: u16::try_from(row.try_get::<i32, _>("skill_point").unwrap_or(0)).unwrap_or(0),
            str: u8::try_from(row.try_get::<i32, _>("str")?).unwrap_or(0),
            agi: u8::try_from(row.try_get::<i32, _>("agi")?).unwrap_or(0),
            vit: u8::try_from(row.try_get::<i32, _>("vit")?).unwrap_or(0),
            int: u8::try_from(row.try_get::<i32, _>("int")?).unwrap_or(0),
            dex: u8::try_from(row.try_get::<i32, _>("dex")?).unwrap_or(0),
            luk: u8::try_from(row.try_get::<i32, _>("luk")?).unwrap_or(0),
            range: u16::try_from(row.try_get::<i32, _>("range").unwrap_or(0)).unwrap_or(0),
            weapon: i16::try_from(row.try_get::<i32, _>("weapon")?).unwrap_or(0),
            shield: i16::try_from(row.try_get::<i32, _>("shield")?).unwrap_or(0),
            head_top: i16::try_from(row.try_get::<i32, _>("head_top")?).unwrap_or(0),
            head_mid: i16::try_from(row.try_get::<i32, _>("head_mid")?).unwrap_or(0),
            head_bottom: i16::try_from(row.try_get::<i32, _>("head_bottom")?).unwrap_or(0),
            hair: i16::try_from(row.try_get::<i32, _>("hair")?).unwrap_or(0),
            hair_color: u16::try_from(row.try_get::<i32, _>("hair_color").unwrap_or(0)).unwrap_or(0),
            clothes_color: u16::try_from(row.try_get::<i32, _>("clothes_color").unwrap_or(0)).unwrap_or(0),
            body_style: u16::try_from(row.try_get::<i32, _>("body_style").unwrap_or(0)).unwrap_or(0),
            karma: row.try_get("karma")?,
            manner: row.try_get("manner")?,
            party_id: u32::try_from(row.try_get::<i32, _>("party_id")?).unwrap_or(0),
            guild_id: u32::try_from(row.try_get::<i32, _>("guild_id")?).unwrap_or(0),
            pet_id: u32::try_from(row.try_get::<i32, _>("pet_id")?).unwrap_or(0),
            homun_id: u32::try_from(row.try_get::<i32, _>("homun_id")?).unwrap_or(0),
            elemental_id: u32::try_from(row.try_get::<i32, _>("elemental_id")?).unwrap_or(0),
            map: row.try_get("last_map")?,
            x: row.try_get::<i32, _>("last_x")?,
            y: row.try_get::<i32, _>("last_y")?,
            delete_date: row.try_get::<Option<i64>, _>("delete_date")?.unwrap_or(0),
            clan_id: u32::try_from(row.try_get::<i32, _>("clan_id")?).unwrap_or(0),
            title: u16::try_from(row.try_get::<i32, _>("title").unwrap_or(0)).unwrap_or(0),
            restore_point: u8::try_from(row.try_get::<i32, _>("restore_point")?).unwrap_or(0),
            online: u32::try_from(row.try_get::<i32, _>("online")?).unwrap_or(0),
            slot_change: u32::try_from(row.try_get::<i32, _>("slot_change")?).unwrap_or(0),
            rename_count: u32::try_from(row.try_get::<i32, _>("rename")?).unwrap_or(0),
            partner_id: u32::try_from(row.try_get::<i64, _>("partner_id")?).unwrap_or(0),
            father: u32::try_from(row.try_get::<i64, _>("father")?).unwrap_or(0),
            mother: u32::try_from(row.try_get::<i64, _>("mother")?).unwrap_or(0),
            child: u32::try_from(row.try_get::<i64, _>("child")?).unwrap_or(0),
            fame: row.try_get("fame")?,
            renown: u32::try_from(row.try_get::<i32, _>("renown")?).unwrap_or(0),
            rename_flag: u32::try_from(row.try_get::<i32, _>("rename_flag")?).unwrap_or(0),
            body: u16::try_from(row.try_get::<i32, _>("body").unwrap_or(0)).unwrap_or(0),
            head_palette: u16::try_from(row.try_get::<i32, _>("head_palette").unwrap_or(0)).unwrap_or(0),
            accessory: u16::try_from(row.try_get::<i32, _>("accessory").unwrap_or(0)).unwrap_or(0),
            accessory2: u16::try_from(row.try_get::<i32, _>("accessory2").unwrap_or(0)).unwrap_or(0),
            accessory3: u16::try_from(row.try_get::<i32, _>("accessory3").unwrap_or(0)).unwrap_or(0),
            sex: u8::try_from(row.try_get::<i32, _>("sex")?).unwrap_or(0),
            unlockable: u32::try_from(row.try_get::<i32, _>("unlockable")?).unwrap_or(0),
            equip_win: u32::try_from(row.try_get::<i32, _>("equip_win")?).unwrap_or(0),
            equip_loss: u32::try_from(row.try_get::<i32, _>("equip_loss")?).unwrap_or(0),
            draw: u32::try_from(row.try_get::<i32, _>("draw")?).unwrap_or(0),
            kills: u32::try_from(row.try_get::<i32, _>("kills")?).unwrap_or(0),
            deaths: u32::try_from(row.try_get::<i32, _>("deaths")?).unwrap_or(0),
            uniqueitem: u32::try_from(row.try_get::<i32, _>("uniqueitem")?).unwrap_or(0),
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
