//! Character repository with full CRUD operations.

use crate::error::{DbError, DbResult};
use crate::pool::ResilientPool;
use chrono::NaiveDateTime;
use sqlx::{query, query_as, MySql, Row};

/// Character entity matching the `chars` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Character {
    pub char_id: u64,
    pub account_id: u32,
    pub char_num: u8,
    pub name: String,
    pub class: u32,
    pub base_level: u16,
    pub job_level: u16,
    pub base_exp: u64,
    pub job_exp: u64,
    pub zeny: u64,
    pub str: u16,
    pub agi: u16,
    pub vit: u16,
    pub int: u16,
    pub dex: u16,
    pub luk: u16,
    pub max_hp: u32,
    pub hp: u32,
    pub max_sp: u32,
    pub sp: u32,
    pub status_point: u16,
    pub skill_point: u16,
    pub option: u32,
    pub karma: i32,
    pub manner: i16,
    pub party_id: u32,
    pub guild_id: u32,
    pub pet_id: u32,
    pub homun_id: u32,
    pub mercenary_id: u32,
    pub elemental_id: u32,
    pub hair: u16,
    pub hair_color: u16,
    pub clothes_color: u16,
    pub weapon: u32,
    pub shield: u32,
    pub head_top: u16,
    pub head_mid: u16,
    pub head_bottom: u16,
    pub robe: u32,
    pub last_map: String,
    pub last_x: u16,
    pub last_y: u16,
    pub save_map: String,
    pub save_x: u16,
    pub save_y: u16,
    pub partner_id: u64,
    pub online: u8,
    pub father: u64,
    pub mother: u64,
    pub child: u64,
    pub fame: i32,
    pub rename: u8,
    pub delete_date: Option<NaiveDateTime>,
    pub font: u8,
    pub uniqueitem_counter: u16,
    pub hotkeys: String,
    pub mercenary_class: u16,
    pub mercenary_kill_count: u32,
    pub mercenary_faith: i32,
    pub mercenary_calls: u32,
    pub evolution_id: u32,
    pub inventory_slots: u8,
    pub cart_slots: u8,
    pub skill_slots: u8,
    pub item_favorite: String,
    pub equip_favorite: String,
    pub costume_head_top: u16,
    pub costume_head_mid: u16,
    pub costume_head_bottom: u16,
    pub costume_robe: u32,
    pub costume_weapon: u32,
    pub costume_shield: u32,
}

/// New character data for insertion.
#[derive(Debug, Clone)]
pub struct NewCharacter {
    pub account_id: u32,
    pub char_num: u8,
    pub name: String,
    pub class: u32,
    pub base_level: u16,
    pub job_level: u16,
    pub base_exp: u64,
    pub job_exp: u64,
    pub zeny: u64,
    pub str: u16,
    pub agi: u16,
    pub vit: u16,
    pub int: u16,
    pub dex: u16,
    pub luk: u16,
    pub max_hp: u32,
    pub hp: u32,
    pub max_sp: u32,
    pub sp: u32,
    pub status_point: u16,
    pub skill_point: u16,
    pub option: u32,
    pub karma: i32,
    pub manner: i16,
    pub party_id: u32,
    pub guild_id: u32,
    pub pet_id: u32,
    pub homun_id: u32,
    pub mercenary_id: u32,
    pub elemental_id: u32,
    pub hair: u16,
    pub hair_color: u16,
    pub clothes_color: u16,
    pub weapon: u32,
    pub shield: u32,
    pub head_top: u16,
    pub head_mid: u16,
    pub head_bottom: u16,
    pub robe: u32,
    pub last_map: String,
    pub last_x: u16,
    pub last_y: u16,
    pub save_map: String,
    pub save_x: u16,
    pub save_y: u16,
    pub partner_id: u64,
    pub online: u8,
    pub father: u64,
    pub mother: u64,
    pub child: u64,
    pub fame: i32,
    pub rename: u8,
    pub delete_date: Option<NaiveDateTime>,
    pub font: u8,
    pub uniqueitem_counter: u16,
    pub hotkeys: String,
    pub mercenary_class: u16,
    pub mercenary_kill_count: u32,
    pub mercenary_faith: i32,
    pub mercenary_calls: u32,
    pub evolution_id: u32,
    pub inventory_slots: u8,
    pub cart_slots: u8,
    pub skill_slots: u8,
    pub item_favorite: String,
    pub equip_favorite: String,
    pub costume_head_top: u16,
    pub costume_head_mid: u16,
    pub costume_head_bottom: u16,
    pub costume_robe: u32,
    pub costume_weapon: u32,
    pub costume_shield: u32,
}

/// Character repository using ResilientPool.
#[derive(Debug, Clone)]
pub struct CharacterRepository {
    pool: ResilientPool,
}

impl CharacterRepository {
    /// Creates a new `CharacterRepository`.
    pub fn new(pool: ResilientPool) -> Self {
        Self { pool }
    }

    /// Returns the inner pool reference.
    pub fn pool(&self) -> &ResilientPool {
        &self.pool
    }

    /// Inserts a new character.
    /// Returns the auto-generated `char_id`.
    pub async fn insert(&self, character: &NewCharacter) -> DbResult<u64> {
        let result = self.pool.query_with_retry(|p| async move {
            query!(
                r#"
                INSERT INTO `chars` (
                    `account_id`, `char_num`, `name`, `class`, `base_level`, `job_level`,
                    `base_exp`, `job_exp`, `zeny`, `str`, `agi`, `vit`, `int`, `dex`, `luk`,
                    `max_hp`, `hp`, `max_sp`, `sp`, `status_point`, `skill_point`, `option`,
                    `karma`, `manner`, `party_id`, `guild_id`, `pet_id`, `homun_id`,
                    `mercenary_id`, `elemental_id`, `hair`, `hair_color`, `clothes_color`,
                    `weapon`, `shield`, `head_top`, `head_mid`, `head_bottom`, `robe`,
                    `last_map`, `last_x`, `last_y`, `save_map`, `save_x`, `save_y`,
                    `partner_id`, `online`, `father`, `mother`, `child`, `fame`, `rename`,
                    `delete_date`, `font`, `uniqueitem_counter`, `hotkeys`, `mercenary_class`,
                    `mercenary_kill_count`, `mercenary_faith`, `mercenary_calls`, `evolution_id`,
                    `inventory_slots`, `cart_slots`, `skill_slots`, `item_favorite`, `equip_favorite`,
                    `costume_head_top`, `costume_head_mid`, `costume_head_bottom`, `costume_robe`,
                    `costume_weapon`, `costume_shield`
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                "#,
                character.account_id as i64,
                character.char_num as i64,
                character.name,
                character.class as i64,
                character.base_level as i64,
                character.job_level as i64,
                character.base_exp as i64,
                character.job_exp as i64,
                character.zeny as i64,
                character.str as i64,
                character.agi as i64,
                character.vit as i64,
                character.int as i64,
                character.dex as i64,
                character.luk as i64,
                character.max_hp as i64,
                character.hp as i64,
                character.max_sp as i64,
                character.sp as i64,
                character.status_point as i64,
                character.skill_point as i64,
                character.option as i64,
                character.karma as i64,
                character.manner as i64,
                character.party_id as i64,
                character.guild_id as i64,
                character.pet_id as i64,
                character.homun_id as i64,
                character.mercenary_id as i64,
                character.elemental_id as i64,
                character.hair as i64,
                character.hair_color as i64,
                character.clothes_color as i64,
                character.weapon as i64,
                character.shield as i64,
                character.head_top as i64,
                character.head_mid as i64,
                character.head_bottom as i64,
                character.robe as i64,
                character.last_map,
                character.last_x as i64,
                character.last_y as i64,
                character.save_map,
                character.save_x as i64,
                character.save_y as i64,
                character.partner_id as i64,
                character.online as i64,
                character.father as i64,
                character.mother as i64,
                character.child as i64,
                character.fame as i64,
                character.rename as i64,
                character.delete_date,
                character.font as i64,
                character.uniqueitem_counter as i64,
                character.hotkeys,
                character.mercenary_class as i64,
                character.mercenary_kill_count as i64,
                character.mercenary_faith as i64,
                character.mercenary_calls as i64,
                character.evolution_id as i64,
                character.inventory_slots as i64,
                character.cart_slots as i64,
                character.skill_slots as i64,
                character.item_favorite,
                character.equip_favorite,
                character.costume_head_top as i64,
                character.costume_head_mid as i64,
                character.costume_head_bottom as i64,
                character.costume_robe as i64,
                character.costume_weapon as i64,
                character.costume_shield as i64,
            )
            .execute(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        Ok(result.last_insert_id())
    }

    /// Finds a character by char_id.
    pub async fn find_by_id(&self, char_id: u64) -> DbResult<Option<Character>> {
        let character = self
            .pool
            .query_with_retry(|p| async move {
                query_as!(
                    Character,
                    r#"
                SELECT `char_id`, `account_id`, `char_num`, `name`, `class`, `base_level`, `job_level`,
                       `base_exp`, `job_exp`, `zeny`, `str`, `agi`, `vit`, `int`, `dex`, `luk`,
                       `max_hp`, `hp`, `max_sp`, `sp`, `status_point`, `skill_point`, `option`,
                       `karma`, `manner`, `party_id`, `guild_id`, `pet_id`, `homun_id`,
                       `mercenary_id`, `elemental_id`, `hair`, `hair_color`, `clothes_color`,
                       `weapon`, `shield`, `head_top`, `head_mid`, `head_bottom`, `robe`,
                       `last_map`, `last_x`, `last_y`, `save_map`, `save_x`, `save_y`,
                       `partner_id`, `online`, `father`, `mother`, `child`, `fame`, `rename`,
                       `delete_date`, `font`, `uniqueitem_counter`, `hotkeys`, `mercenary_class`,
                       `mercenary_kill_count`, `mercenary_faith`, `mercenary_calls`, `evolution_id`,
                       `inventory_slots`, `cart_slots`, `skill_slots`, `item_favorite`, `equip_favorite`,
                       `costume_head_top`, `costume_head_mid`, `costume_head_bottom`, `costume_robe`,
                       `costume_weapon`, `costume_shield`
                FROM `chars`
                WHERE `char_id` = ?
                "#,
                    char_id as i64
                )
                .fetch_optional(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(character)
    }

    /// Finds characters by account_id.
    pub async fn find_by_account(&self, account_id: u32) -> DbResult<Vec<Character>> {
        let characters = self
            .pool
            .query_with_retry(|p| async move {
                query_as!(
                    Character,
                    r#"
                SELECT `char_id`, `account_id`, `char_num`, `name`, `class`, `base_level`, `job_level`,
                       `base_exp`, `job_exp`, `zeny`, `str`, `agi`, `vit`, `int`, `dex`, `luk`,
                       `max_hp`, `hp`, `max_sp`, `sp`, `status_point`, `skill_point`, `option`,
                       `karma`, `manner`, `party_id`, `guild_id`, `pet_id`, `homun_id`,
                       `mercenary_id`, `elemental_id`, `hair`, `hair_color`, `clothes_color`,
                       `weapon`, `shield`, `head_top`, `head_mid`, `head_bottom`, `robe`,
                       `last_map`, `last_x`, `last_y`, `save_map`, `save_x`, `save_y`,
                       `partner_id`, `online`, `father`, `mother`, `child`, `fame`, `rename`,
                       `delete_date`, `font`, `uniqueitem_counter`, `hotkeys`, `mercenary_class`,
                       `mercenary_kill_count`, `mercenary_faith`, `mercenary_calls`, `evolution_id`,
                       `inventory_slots`, `cart_slots`, `skill_slots`, `item_favorite`, `equip_favorite`,
                       `costume_head_top`, `costume_head_mid`, `costume_head_bottom`, `costume_robe`,
                       `costume_weapon`, `costume_shield`
                FROM `chars`
                WHERE `account_id` = ?
                ORDER BY `char_num` ASC
                "#,
                    account_id as i64
                )
                .fetch_all(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(characters)
    }

    /// Finds a character by name (unique).
    pub async fn find_by_name(&self, name: &str) -> DbResult<Option<Character>> {
        let character = self
            .pool
            .query_with_retry(|p| async move {
                query_as!(
                    Character,
                    r#"
                SELECT `char_id`, `account_id`, `char_num`, `name`, `class`, `base_level`, `job_level`,
                       `base_exp`, `job_exp`, `zeny`, `str`, `agi`, `vit`, `int`, `dex`, `luk`,
                       `max_hp`, `hp`, `max_sp`, `sp`, `status_point`, `skill_point`, `option`,
                       `karma`, `manner`, `party_id`, `guild_id`, `pet_id`, `homun_id`,
                       `mercenary_id`, `elemental_id`, `hair`, `hair_color`, `clothes_color`,
                       `weapon`, `shield`, `head_top`, `head_mid`, `head_bottom`, `robe`,
                       `last_map`, `last_x`, `last_y`, `save_map`, `save_x`, `save_y`,
                       `partner_id`, `online`, `father`, `mother`, `child`, `fame`, `rename`,
                       `delete_date`, `font`, `uniqueitem_counter`, `hotkeys`, `mercenary_class`,
                       `mercenary_kill_count`, `mercenary_faith`, `mercenary_calls`, `evolution_id`,
                       `inventory_slots`, `cart_slots`, `skill_slots`, `item_favorite`, `equip_favorite`,
                       `costume_head_top`, `costume_head_mid`, `costume_head_bottom`, `costume_robe`,
                       `costume_weapon`, `costume_shield`
                FROM `chars`
                WHERE `name` = ?
                "#,
                    name
                )
                .fetch_optional(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(character)
    }

    /// Updates a character's basic stats.
    pub async fn update_stats(&self, char_id: u64, stats: &CharacterStats) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    r#"
                UPDATE `chars` SET
                    `base_level` = ?, `job_level` = ?, `base_exp` = ?, `job_exp` = ?,
                    `zeny` = ?, `str` = ?, `agi` = ?, `vit` = ?, `int` = ?, `dex` = ?, `luk` = ?,
                    `max_hp` = ?, `hp` = ?, `max_sp` = ?, `sp` = ?,
                    `status_point` = ?, `skill_point` = ?, `option` = ?,
                    `karma` = ?, `manner` = ?, `party_id` = ?, `guild_id` = ?,
                    `pet_id` = ?, `homun_id` = ?, `mercenary_id` = ?, `elemental_id` = ?,
                    `hair` = ?, `hair_color` = ?, `clothes_color` = ?,
                    `weapon` = ?, `shield` = ?, `head_top` = ?, `head_mid` = ?, `head_bottom` = ?, `robe` = ?,
                    `last_map` = ?, `last_x` = ?, `last_y` = ?, `save_map` = ?, `save_x` = ?, `save_y` = ?,
                    `partner_id` = ?, `online` = ?, `fame` = ?, `rename` = ?, `font` = ?,
                    `uniqueitem_counter` = ?, `hotkeys` = ?, `mercenary_class` = ?,
                    `mercenary_kill_count` = ?, `mercenary_faith` = ?, `mercenary_calls` = ?,
                    `evolution_id` = ?, `inventory_slots` = ?, `cart_slots` = ?, `skill_slots` = ?,
                    `item_favorite` = ?, `equip_favorite` = ?,
                    `costume_head_top` = ?, `costume_head_mid` = ?, `costume_head_bottom` = ?,
                    `costume_robe` = ?, `costume_weapon` = ?, `costume_shield` = ?
                WHERE `char_id` = ?
                "#,
                    stats.base_level as i64,
                    stats.job_level as i64,
                    stats.base_exp as i64,
                    stats.job_exp as i64,
                    stats.zeny as i64,
                    stats.str as i64,
                    stats.agi as i64,
                    stats.vit as i64,
                    stats.int as i64,
                    stats.dex as i64,
                    stats.luk as i64,
                    stats.max_hp as i64,
                    stats.hp as i64,
                    stats.max_sp as i64,
                    stats.sp as i64,
                    stats.status_point as i64,
                    stats.skill_point as i64,
                    stats.option as i64,
                    stats.karma as i64,
                    stats.manner as i64,
                    stats.party_id as i64,
                    stats.guild_id as i64,
                    stats.pet_id as i64,
                    stats.homun_id as i64,
                    stats.mercenary_id as i64,
                    stats.elemental_id as i64,
                    stats.hair as i64,
                    stats.hair_color as i64,
                    stats.clothes_color as i64,
                    stats.weapon as i64,
                    stats.shield as i64,
                    stats.head_top as i64,
                    stats.head_mid as i64,
                    stats.head_bottom as i64,
                    stats.robe as i64,
                    stats.last_map,
                    stats.last_x as i64,
                    stats.last_y as i64,
                    stats.save_map,
                    stats.save_x as i64,
                    stats.save_y as i64,
                    stats.partner_id as i64,
                    stats.online as i64,
                    stats.fame as i64,
                    stats.rename as i64,
                    stats.font as i64,
                    stats.uniqueitem_counter as i64,
                    stats.hotkeys,
                    stats.mercenary_class as i64,
                    stats.mercenary_kill_count as i64,
                    stats.mercenary_faith as i64,
                    stats.mercenary_calls as i64,
                    stats.evolution_id as i64,
                    stats.inventory_slots as i64,
                    stats.cart_slots as i64,
                    stats.skill_slots as i64,
                    stats.item_favorite,
                    stats.equip_favorite,
                    stats.costume_head_top as i64,
                    stats.costume_head_mid as i64,
                    stats.costume_head_bottom as i64,
                    stats.costume_robe as i64,
                    stats.costume_weapon as i64,
                    stats.costume_shield as i64,
                    char_id as i64,
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates only the online status and last map position.
    pub async fn update_position(&self, char_id: u64, map: &str, x: u16, y: u16, online: u8) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "UPDATE `chars` SET `last_map` = ?, `last_x` = ?, `last_y` = ?, `online` = ? WHERE `char_id` = ?",
                    map,
                    x as i64,
                    y as i64,
                    online as i64,
                    char_id as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates save map position.
    pub async fn update_save_position(&self, char_id: u64, map: &str, x: u16, y: u16) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "UPDATE `chars` SET `save_map` = ?, `save_x` = ?, `save_y` = ? WHERE `char_id` = ?",
                    map,
                    x as i64,
                    y as i64,
                    char_id as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates party_id.
    pub async fn update_party(&self, char_id: u64, party_id: u32) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "UPDATE `chars` SET `party_id` = ? WHERE `char_id` = ?",
                    party_id as i64,
                    char_id as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates guild_id.
    pub async fn update_guild(&self, char_id: u64, guild_id: u32) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "UPDATE `chars` SET `guild_id` = ? WHERE `char_id` = ?",
                    guild_id as i64,
                    char_id as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Sets delete_date (soft delete).
    pub async fn set_delete_date(&self, char_id: u64, delete_date: Option<NaiveDateTime>) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "UPDATE `chars` SET `delete_date` = ? WHERE `char_id` = ?",
                    delete_date,
                    char_id as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Deletes a character permanently.
    pub async fn delete(&self, char_id: u64) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!("DELETE FROM `chars` WHERE `char_id` = ?", char_id as i64)
                    .execute(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Lists characters with pagination.
    pub async fn list(&self, limit: u32, offset: u32) -> DbResult<Vec<Character>> {
        let characters = self
            .pool
            .query_with_retry(|p| async move {
                query_as!(
                    Character,
                    r#"
                SELECT `char_id`, `account_id`, `char_num`, `name`, `class`, `base_level`, `job_level`,
                       `base_exp`, `job_exp`, `zeny`, `str`, `agi`, `vit`, `int`, `dex`, `luk`,
                       `max_hp`, `hp`, `max_sp`, `sp`, `status_point`, `skill_point`, `option`,
                       `karma`, `manner`, `party_id`, `guild_id`, `pet_id`, `homun_id`,
                       `mercenary_id`, `elemental_id`, `hair`, `hair_color`, `clothes_color`,
                       `weapon`, `shield`, `head_top`, `head_mid`, `head_bottom`, `robe`,
                       `last_map`, `last_x`, `last_y`, `save_map`, `save_x`, `save_y`,
                       `partner_id`, `online`, `father`, `mother`, `child`, `fame`, `rename`,
                       `delete_date`, `font`, `uniqueitem_counter`, `hotkeys`, `mercenary_class`,
                       `mercenary_kill_count`, `mercenary_faith`, `mercenary_calls`, `evolution_id`,
                       `inventory_slots`, `cart_slots`, `skill_slots`, `item_favorite`, `equip_favorite`,
                       `costume_head_top`, `costume_head_mid`, `costume_head_bottom`, `costume_robe`,
                       `costume_weapon`, `costume_shield`
                FROM `chars`
                ORDER BY `char_id` DESC
                LIMIT ? OFFSET ?
                "#,
                    limit as i64,
                    offset as i64
                )
                .fetch_all(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(characters)
    }

    /// Counts total characters.
    pub async fn count(&self) -> DbResult<u64> {
        let row = self
            .pool
            .query_with_retry(|p| async move {
                query!("SELECT COUNT(*) as count FROM `chars`")
                    .fetch_one(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        let count = row.get::<i64, _>("count");
        Ok(count as u64)
    }

    /// Gets online characters.
    pub async fn get_online(&self, limit: u32, offset: u32) -> DbResult<Vec<Character>> {
        let characters = self
            .pool
            .query_with_retry(|p| async move {
                query_as!(
                    Character,
                    r#"
                SELECT `char_id`, `account_id`, `char_num`, `name`, `class`, `base_level`, `job_level`,
                       `base_exp`, `job_exp`, `zeny`, `str`, `agi`, `vit`, `int`, `dex`, `luk`,
                       `max_hp`, `hp`, `max_sp`, `sp`, `status_point`, `skill_point`, `option`,
                       `karma`, `manner`, `party_id`, `guild_id`, `pet_id`, `homun_id`,
                       `mercenary_id`, `elemental_id`, `hair`, `hair_color`, `clothes_color`,
                       `weapon`, `shield`, `head_top`, `head_mid`, `head_bottom`, `robe`,
                       `last_map`, `last_x`, `last_y`, `save_map`, `save_x`, `save_y`,
                       `partner_id`, `online`, `father`, `mother`, `child`, `fame`, `rename`,
                       `delete_date`, `font`, `uniqueitem_counter`, `hotkeys`, `mercenary_class`,
                       `mercenary_kill_count`, `mercenary_faith`, `mercenary_calls`, `evolution_id`,
                       `inventory_slots`, `cart_slots`, `skill_slots`, `item_favorite`, `equip_favorite`,
                       `costume_head_top`, `costume_head_mid`, `costume_head_bottom`, `costume_robe`,
                       `costume_weapon`, `costume_shield`
                FROM `chars`
                WHERE `online` = 1
                ORDER BY `char_id` DESC
                LIMIT ? OFFSET ?
                "#,
                    limit as i64,
                    offset as i64
                )
                .fetch_all(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(characters)
    }
}

/// Character stats for bulk update.
#[derive(Debug, Clone, Default)]
pub struct CharacterStats {
    pub base_level: u16,
    pub job_level: u16,
    pub base_exp: u64,
    pub job_exp: u64,
    pub zeny: u64,
    pub str: u16,
    pub agi: u16,
    pub vit: u16,
    pub int: u16,
    pub dex: u16,
    pub luk: u16,
    pub max_hp: u32,
    pub hp: u32,
    pub max_sp: u32,
    pub sp: u32,
    pub status_point: u16,
    pub skill_point: u16,
    pub option: u32,
    pub karma: i32,
    pub manner: i16,
    pub party_id: u32,
    pub guild_id: u32,
    pub pet_id: u32,
    pub homun_id: u32,
    pub mercenary_id: u32,
    pub elemental_id: u32,
    pub hair: u16,
    pub hair_color: u16,
    pub clothes_color: u16,
    pub weapon: u32,
    pub shield: u32,
    pub head_top: u16,
    pub head_mid: u16,
    pub head_bottom: u16,
    pub robe: u32,
    pub last_map: String,
    pub last_x: u16,
    pub last_y: u16,
    pub save_map: String,
    pub save_x: u16,
    pub save_y: u16,
    pub partner_id: u64,
    pub online: u8,
    pub fame: i32,
    pub rename: u8,
    pub font: u8,
    pub uniqueitem_counter: u16,
    pub hotkeys: String,
    pub mercenary_class: u16,
    pub mercenary_kill_count: u32,
    pub mercenary_faith: i32,
    pub mercenary_calls: u32,
    pub evolution_id: u32,
    pub inventory_slots: u8,
    pub cart_slots: u8,
    pub skill_slots: u8,
    pub item_favorite: String,
    pub equip_favorite: String,
    pub costume_head_top: u16,
    pub costume_head_mid: u16,
    pub costume_head_bottom: u16,
    pub costume_robe: u32,
    pub costume_weapon: u32,
    pub costume_shield: u32,
}
