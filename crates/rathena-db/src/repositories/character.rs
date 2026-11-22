//! Character repository with full CRUD operations.

use crate::error::{DbError, DbResult};
use crate::pool::ResilientPool;
use chrono::NaiveDateTime;
use sqlx::{query, query_as, Row};

/// Character entity matching the `char` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Character {
    pub char_id: u64,
    pub account_id: u32,
    pub char_num: u8,
    pub name: String,
    pub class: u16,
    pub base_level: u16,
    pub job_level: u16,
    pub base_exp: u64,
    pub job_exp: u64,
    pub zeny: u32,
    pub str: u16,
    pub agi: u16,
    pub vit: u16,
    pub int: u16,
    pub dex: u16,
    pub luk: u16,
    pub pow: u16,
    pub sta: u16,
    pub wis: u16,
    pub spl: u16,
    pub con: u16,
    pub crt: u16,
    pub max_hp: u32,
    pub hp: u32,
    pub max_sp: u32,
    pub sp: u32,
    pub max_ap: u32,
    pub ap: u32,
    pub status_point: u32,
    pub skill_point: u32,
    pub trait_point: u32,
    pub option: i32,
    pub karma: i8,
    pub manner: i16,
    pub party_id: u32,
    pub guild_id: u32,
    pub pet_id: u32,
    pub homun_id: u32,
    pub elemental_id: u32,
    pub hair: u16,
    pub hair_color: u16,
    pub clothes_color: u16,
    pub body: u16,
    pub weapon: u16,
    pub shield: u16,
    pub head_top: u16,
    pub head_mid: u16,
    pub head_bottom: u16,
    pub robe: u16,
    pub last_map: String,
    pub last_x: u16,
    pub last_y: u16,
    pub last_instanceid: u32,
    pub save_map: String,
    pub save_x: u16,
    pub save_y: u16,
    pub partner_id: u32,
    pub online: i8,
    pub father: u32,
    pub mother: u32,
    pub child: u32,
    pub fame: u32,
    pub rename: u16,
    pub delete_date: u32,
    pub moves: u32,
    pub unban_time: u32,
    pub font: u16,
    pub uniqueitem_counter: u32,
    pub sex: String,
    pub hotkey_rowshift: u16,
    pub hotkey_rowshift2: u16,
    pub clan_id: u32,
    pub last_login: Option<NaiveDateTime>,
    pub title_id: u32,
    pub show_equip: u16,
    pub inventory_slots: i16,
    pub body_direction: u8,
    pub disable_call: u16,
    pub disable_partyinvite: u8,
    pub disable_showcostumes: u8,
}

/// New character data for insertion.
#[derive(Debug, Clone)]
pub struct NewCharacter {
    pub account_id: u32,
    pub char_num: u8,
    pub name: String,
    pub class: u16,
    pub base_level: u16,
    pub job_level: u16,
    pub base_exp: u64,
    pub job_exp: u64,
    pub zeny: u32,
    pub str: u16,
    pub agi: u16,
    pub vit: u16,
    pub int: u16,
    pub dex: u16,
    pub luk: u16,
    pub pow: u16,
    pub sta: u16,
    pub wis: u16,
    pub spl: u16,
    pub con: u16,
    pub crt: u16,
    pub max_hp: u32,
    pub hp: u32,
    pub max_sp: u32,
    pub sp: u32,
    pub max_ap: u32,
    pub ap: u32,
    pub status_point: u32,
    pub skill_point: u32,
    pub trait_point: u32,
    pub option: i32,
    pub karma: i8,
    pub manner: i16,
    pub party_id: u32,
    pub guild_id: u32,
    pub pet_id: u32,
    pub homun_id: u32,
    pub elemental_id: u32,
    pub hair: u16,
    pub hair_color: u16,
    pub clothes_color: u16,
    pub body: u16,
    pub weapon: u16,
    pub shield: u16,
    pub head_top: u16,
    pub head_mid: u16,
    pub head_bottom: u16,
    pub robe: u16,
    pub last_map: String,
    pub last_x: u16,
    pub last_y: u16,
    pub last_instanceid: u32,
    pub save_map: String,
    pub save_x: u16,
    pub save_y: u16,
    pub partner_id: u32,
    pub online: i8,
    pub father: u32,
    pub mother: u32,
    pub child: u32,
    pub fame: u32,
    pub rename: u16,
    pub delete_date: u32,
    pub moves: u32,
    pub unban_time: u32,
    pub font: u16,
    pub uniqueitem_counter: u32,
    pub sex: String,
    pub hotkey_rowshift: u16,
    pub hotkey_rowshift2: u16,
    pub clan_id: u32,
    pub last_login: Option<NaiveDateTime>,
    pub title_id: u32,
    pub show_equip: u16,
    pub inventory_slots: i16,
    pub body_direction: u8,
    pub disable_call: u16,
    pub disable_partyinvite: u8,
    pub disable_showcostumes: u8,
}

/// Character repository using ResilientPool.
#[derive(Debug, Clone)]
pub struct CharacterRepository {
    pool: ResilientPool,
}

impl CharacterRepository {
    pub fn new(pool: ResilientPool) -> Self {
        Self { pool }
    }

    pub fn pool(&self) -> &ResilientPool {
        &self.pool
    }

    pub async fn insert(&self, character: &NewCharacter) -> DbResult<u64> {
        let result = query(
            r#"
            INSERT INTO `char` (
                `account_id`, `char_num`, `name`, `class`, `base_level`, `job_level`,
                `base_exp`, `job_exp`, `zeny`, `str`, `agi`, `vit`, `int`, `dex`, `luk`,
                `pow`, `sta`, `wis`, `spl`, `con`, `crt`,
                `max_hp`, `hp`, `max_sp`, `sp`, `max_ap`, `ap`,
                `status_point`, `skill_point`, `trait_point`, `option`,
                `karma`, `manner`, `party_id`, `guild_id`, `pet_id`, `homun_id`,
                `elemental_id`, `hair`, `hair_color`, `clothes_color`, `body`,
                `weapon`, `shield`, `head_top`, `head_mid`, `head_bottom`, `robe`,
                `last_map`, `last_x`, `last_y`, `last_instanceid`,
                `save_map`, `save_x`, `save_y`,
                `partner_id`, `online`, `father`, `mother`, `child`, `fame`,
                `rename`, `delete_date`, `moves`, `unban_time`, `font`, `uniqueitem_counter`,
                `sex`, `hotkey_rowshift`, `hotkey_rowshift2`, `clan_id`,
                `last_login`, `title_id`, `show_equip`,
                `inventory_slots`, `body_direction`, `disable_call`, `disable_partyinvite`, `disable_showcostumes`
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(character.account_id.cast_signed())
        .bind(character.char_num as i64)
        .bind(&character.name)
        .bind(character.class as i64)
        .bind(character.base_level as i64)
        .bind(character.job_level as i64)
        .bind(character.base_exp.cast_signed())
        .bind(character.job_exp.cast_signed())
        .bind(character.zeny.cast_signed())
        .bind(character.str as i64)
        .bind(character.agi as i64)
        .bind(character.vit as i64)
        .bind(character.int as i64)
        .bind(character.dex as i64)
        .bind(character.luk as i64)
        .bind(character.pow as i64)
        .bind(character.sta as i64)
        .bind(character.wis as i64)
        .bind(character.spl as i64)
        .bind(character.con as i64)
        .bind(character.crt as i64)
        .bind(character.max_hp as i64)
        .bind(character.hp as i64)
        .bind(character.max_sp as i64)
        .bind(character.sp as i64)
        .bind(character.max_ap as i64)
        .bind(character.ap as i64)
        .bind(character.status_point.cast_signed())
        .bind(character.skill_point.cast_signed())
        .bind(character.trait_point.cast_signed())
        .bind(character.option as i64)
        .bind(character.karma as i64)
        .bind(character.manner as i64)
        .bind(character.party_id.cast_signed())
        .bind(character.guild_id.cast_signed())
        .bind(character.pet_id.cast_signed())
        .bind(character.homun_id.cast_signed())
        .bind(character.elemental_id.cast_signed())
        .bind(character.hair as i64)
        .bind(character.hair_color as i64)
        .bind(character.clothes_color as i64)
        .bind(character.body as i64)
        .bind(character.weapon as i64)
        .bind(character.shield as i64)
        .bind(character.head_top as i64)
        .bind(character.head_mid as i64)
        .bind(character.head_bottom as i64)
        .bind(character.robe as i64)
        .bind(&character.last_map)
        .bind(character.last_x as i64)
        .bind(character.last_y as i64)
        .bind(character.last_instanceid.cast_signed())
        .bind(&character.save_map)
        .bind(character.save_x as i64)
        .bind(character.save_y as i64)
        .bind(character.partner_id.cast_signed())
        .bind(character.online as i64)
        .bind(character.father.cast_signed())
        .bind(character.mother.cast_signed())
        .bind(character.child.cast_signed())
        .bind(character.fame.cast_signed())
        .bind(character.rename as i64)
        .bind(character.delete_date.cast_signed())
        .bind(character.moves.cast_signed())
        .bind(character.unban_time.cast_signed())
        .bind(character.font as i64)
        .bind(character.uniqueitem_counter.cast_signed())
        .bind(&character.sex)
        .bind(character.hotkey_rowshift as i64)
        .bind(character.hotkey_rowshift2 as i64)
        .bind(character.clan_id.cast_signed())
        .bind(character.last_login)
        .bind(character.title_id.cast_signed())
        .bind(character.show_equip as i64)
        .bind(character.inventory_slots as i64)
        .bind(character.body_direction as i64)
        .bind(character.disable_call as i64)
        .bind(character.disable_partyinvite as i64)
        .bind(character.disable_showcostumes as i64)
        .execute(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.last_insert_id() as u64)
    }

    pub async fn find_by_id(&self, char_id: u64) -> DbResult<Option<Character>> {
        let character = query_as::<_, Character>(
            r#"
            SELECT `char_id`, `account_id`, CAST(`char_num` AS UNSIGNED) AS `char_num`, `name`, `class`, `base_level`, `job_level`,
                   `base_exp`, `job_exp`, `zeny`, `str`, `agi`, `vit`, `int`, `dex`, `luk`,
                   `pow`, `sta`, `wis`, `spl`, `con`, `crt`,
                   `max_hp`, `hp`, `max_sp`, `sp`, `max_ap`, `ap`,
                   `status_point`, `skill_point`, `trait_point`, `option`,
                   `karma`, `manner`, `party_id`, `guild_id`, `pet_id`, `homun_id`,
                   `elemental_id`, `hair`, `hair_color`, `clothes_color`, `body`,
                   `weapon`, `shield`, `head_top`, `head_mid`, `head_bottom`, `robe`,
                   `last_map`, `last_x`, `last_y`, `last_instanceid`,
                   `save_map`, `save_x`, `save_y`,
                   `partner_id`, `online`, `father`, `mother`, `child`, `fame`,
                   `rename`, `delete_date`, `moves`, `unban_time`, `font`, `uniqueitem_counter`,
                   `sex`, `hotkey_rowshift`, `hotkey_rowshift2`, `clan_id`,
                   `last_login`, `title_id`, `show_equip`,
                   `inventory_slots`, CAST(`body_direction` AS UNSIGNED) AS `body_direction`, `disable_call`, CAST(`disable_partyinvite` AS UNSIGNED) AS `disable_partyinvite`, CAST(`disable_showcostumes` AS UNSIGNED) AS `disable_showcostumes`
            FROM `char`
            WHERE `char_id` = ?
            "#,
        )
        .bind(char_id.cast_signed())
        .fetch_optional(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(character)
    }

    pub async fn find_by_account(&self, account_id: u32) -> DbResult<Vec<Character>> {
        let characters = query_as::<_, Character>(
            r#"
            SELECT `char_id`, `account_id`, CAST(`char_num` AS UNSIGNED) AS `char_num`, `name`, `class`, `base_level`, `job_level`,
                   `base_exp`, `job_exp`, `zeny`, `str`, `agi`, `vit`, `int`, `dex`, `luk`,
                   `pow`, `sta`, `wis`, `spl`, `con`, `crt`,
                   `max_hp`, `hp`, `max_sp`, `sp`, `max_ap`, `ap`,
                   `status_point`, `skill_point`, `trait_point`, `option`,
                   `karma`, `manner`, `party_id`, `guild_id`, `pet_id`, `homun_id`,
                   `elemental_id`, `hair`, `hair_color`, `clothes_color`, `body`,
                   `weapon`, `shield`, `head_top`, `head_mid`, `head_bottom`, `robe`,
                   `last_map`, `last_x`, `last_y`, `last_instanceid`,
                   `save_map`, `save_x`, `save_y`,
                   `partner_id`, `online`, `father`, `mother`, `child`, `fame`,
                   `rename`, `delete_date`, `moves`, `unban_time`, `font`, `uniqueitem_counter`,
                   `sex`, `hotkey_rowshift`, `hotkey_rowshift2`, `clan_id`,
                   `last_login`, `title_id`, `show_equip`,
                   `inventory_slots`, CAST(`body_direction` AS UNSIGNED) AS `body_direction`, `disable_call`, CAST(`disable_partyinvite` AS UNSIGNED) AS `disable_partyinvite`, CAST(`disable_showcostumes` AS UNSIGNED) AS `disable_showcostumes`
            FROM `char`
            WHERE `account_id` = ?
            ORDER BY `char_num` ASC
            "#,
        )
        .bind(account_id.cast_signed())
        .fetch_all(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(characters)
    }

    pub async fn find_by_name(&self, name: &str) -> DbResult<Option<Character>> {
        let character = query_as::<_, Character>(
            r#"
            SELECT `char_id`, `account_id`, CAST(`char_num` AS UNSIGNED) AS `char_num`, `name`, `class`, `base_level`, `job_level`,
                   `base_exp`, `job_exp`, `zeny`, `str`, `agi`, `vit`, `int`, `dex`, `luk`,
                   `pow`, `sta`, `wis`, `spl`, `con`, `crt`,
                   `max_hp`, `hp`, `max_sp`, `sp`, `max_ap`, `ap`,
                   `status_point`, `skill_point`, `trait_point`, `option`,
                   `karma`, `manner`, `party_id`, `guild_id`, `pet_id`, `homun_id`,
                   `elemental_id`, `hair`, `hair_color`, `clothes_color`, `body`,
                   `weapon`, `shield`, `head_top`, `head_mid`, `head_bottom`, `robe`,
                   `last_map`, `last_x`, `last_y`, `last_instanceid`,
                   `save_map`, `save_x`, `save_y`,
                   `partner_id`, `online`, `father`, `mother`, `child`, `fame`,
                   `rename`, `delete_date`, `moves`, `unban_time`, `font`, `uniqueitem_counter`,
                   `sex`, `hotkey_rowshift`, `hotkey_rowshift2`, `clan_id`,
                   `last_login`, `title_id`, `show_equip`,
                   `inventory_slots`, CAST(`body_direction` AS UNSIGNED) AS `body_direction`, `disable_call`, CAST(`disable_partyinvite` AS UNSIGNED) AS `disable_partyinvite`, CAST(`disable_showcostumes` AS UNSIGNED) AS `disable_showcostumes`
            FROM `char`
            WHERE `name` = ?
            "#,
        )
        .bind(name)
        .fetch_optional(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(character)
    }

    pub async fn update_stats(&self, char_id: u64, stats: &CharacterStats) -> DbResult<bool> {
        let result = query(
            r#"
            UPDATE `char` SET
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
        )
        .bind(stats.base_level as i64)
        .bind(stats.job_level as i64)
        .bind(stats.base_exp.cast_signed())
        .bind(stats.job_exp.cast_signed())
        .bind(stats.zeny.cast_signed())
        .bind(stats.str as i64)
        .bind(stats.agi as i64)
        .bind(stats.vit as i64)
        .bind(stats.int as i64)
        .bind(stats.dex as i64)
        .bind(stats.luk as i64)
        .bind(stats.max_hp as i64)
        .bind(stats.hp as i64)
        .bind(stats.max_sp as i64)
        .bind(stats.sp as i64)
        .bind(stats.status_point as i64)
        .bind(stats.skill_point as i64)
        .bind(stats.option as i64)
        .bind(stats.karma as i64)
        .bind(stats.manner as i64)
        .bind(stats.party_id.cast_signed())
        .bind(stats.guild_id.cast_signed())
        .bind(stats.pet_id.cast_signed())
        .bind(stats.homun_id.cast_signed())
        .bind(stats.mercenary_id.cast_signed())
        .bind(stats.elemental_id.cast_signed())
        .bind(stats.hair as i64)
        .bind(stats.hair_color as i64)
        .bind(stats.clothes_color as i64)
        .bind(stats.weapon as i64)
        .bind(stats.shield as i64)
        .bind(stats.head_top as i64)
        .bind(stats.head_mid.cast_signed())
        .bind(stats.head_bottom as i64)
        .bind(stats.robe as i64)
        .bind(&stats.last_map)
        .bind(stats.last_x as i64)
        .bind(stats.last_y as i64)
        .bind(&stats.save_map)
        .bind(stats.save_x as i64)
        .bind(stats.save_y as i64)
        .bind(stats.partner_id.cast_signed())
        .bind(stats.online as i64)
        .bind(stats.fame as i64)
        .bind(stats.rename as i64)
        .bind(stats.font as i64)
        .bind(stats.uniqueitem_counter as i64)
        .bind(&stats.hotkeys)
        .bind(stats.mercenary_class as i64)
        .bind(stats.mercenary_kill_count as i64)
        .bind(stats.mercenary_faith as i64)
        .bind(stats.mercenary_calls as i64)
        .bind(stats.evolution_id.cast_signed())
        .bind(stats.inventory_slots as i64)
        .bind(stats.cart_slots as i64)
        .bind(stats.skill_slots as i64)
        .bind(&stats.item_favorite)
        .bind(&stats.equip_favorite)
        .bind(stats.costume_head_top as i64)
        .bind(stats.costume_head_mid.cast_signed())
        .bind(stats.costume_head_bottom as i64)
        .bind(stats.costume_robe as i64)
        .bind(stats.costume_weapon as i64)
        .bind(stats.costume_shield as i64)
        .bind(char_id.cast_signed())
        .execute(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    pub async fn update_position(&self, char_id: u64, map: &str, x: u16, y: u16, online: u8) -> DbResult<bool> {
        let result =
            query("UPDATE `char` SET `last_map` = ?, `last_x` = ?, `last_y` = ?, `online` = ? WHERE `char_id` = ?")
                .bind(map)
                .bind(x as i64)
                .bind(y as i64)
                .bind(online as i64)
                .bind(char_id.cast_signed())
                .execute(&self.pool.inner)
                .await
                .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    pub async fn update_save_position(&self, char_id: u64, map: &str, x: u16, y: u16) -> DbResult<bool> {
        let result = query("UPDATE `char` SET `save_map` = ?, `save_x` = ?, `save_y` = ? WHERE `char_id` = ?")
            .bind(map)
            .bind(x as i64)
            .bind(y as i64)
            .bind(char_id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    pub async fn update_party(&self, char_id: u64, party_id: u32) -> DbResult<bool> {
        let result = query("UPDATE `char` SET `party_id` = ? WHERE `char_id` = ?")
            .bind(party_id.cast_signed())
            .bind(char_id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    pub async fn update_guild(&self, char_id: u64, guild_id: u32) -> DbResult<bool> {
        let result = query("UPDATE `char` SET `guild_id` = ? WHERE `char_id` = ?")
            .bind(guild_id.cast_signed())
            .bind(char_id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    pub async fn set_delete_date(&self, char_id: u64, delete_date: Option<NaiveDateTime>) -> DbResult<bool> {
        let result = query("UPDATE `char` SET `delete_date` = ? WHERE `char_id` = ?")
            .bind(delete_date)
            .bind(char_id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    pub async fn delete(&self, char_id: u64) -> DbResult<bool> {
        let result = query("DELETE FROM `char` WHERE `char_id` = ?")
            .bind(char_id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    pub async fn list(&self, limit: u32, offset: u32) -> DbResult<Vec<Character>> {
        let characters = query_as::<_, Character>(
            r#"
            SELECT `char_id`, `account_id`, CAST(`char_num` AS UNSIGNED) AS `char_num`, `name`, `class`, `base_level`, `job_level`,
                   `base_exp`, `job_exp`, `zeny`, `str`, `agi`, `vit`, `int`, `dex`, `luk`,
                   `pow`, `sta`, `wis`, `spl`, `con`, `crt`,
                   `max_hp`, `hp`, `max_sp`, `sp`, `max_ap`, `ap`,
                   `status_point`, `skill_point`, `trait_point`, `option`,
                   `karma`, `manner`, `party_id`, `guild_id`, `pet_id`, `homun_id`,
                   `elemental_id`, `hair`, `hair_color`, `clothes_color`, `body`,
                   `weapon`, `shield`, `head_top`, `head_mid`, `head_bottom`, `robe`,
                   `last_map`, `last_x`, `last_y`, `last_instanceid`,
                   `save_map`, `save_x`, `save_y`,
                   `partner_id`, `online`, `father`, `mother`, `child`, `fame`,
                   `rename`, `delete_date`, `moves`, `unban_time`, `font`, `uniqueitem_counter`,
                   `sex`, `hotkey_rowshift`, `hotkey_rowshift2`, `clan_id`,
                   `last_login`, `title_id`, `show_equip`,
                   `inventory_slots`, CAST(`body_direction` AS UNSIGNED) AS `body_direction`, `disable_call`, CAST(`disable_partyinvite` AS UNSIGNED) AS `disable_partyinvite`, CAST(`disable_showcostumes` AS UNSIGNED) AS `disable_showcostumes`
            FROM `char`
            ORDER BY `char_id` DESC
            LIMIT ? OFFSET ?
            "#,
        )
        .bind(limit as i64)
        .bind(offset as i64)
        .fetch_all(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(characters)
    }

    pub async fn count(&self) -> DbResult<u64> {
        let row = query("SELECT COUNT(*) as count FROM `char`")
            .fetch_one(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        let count: i64 = row.get::<i64, _>("count");
        Ok(count.cast_unsigned())
    }

    pub async fn get_online(&self, limit: u32, offset: u32) -> DbResult<Vec<Character>> {
        let characters = query_as::<_, Character>(
            r#"
            SELECT `char_id`, `account_id`, CAST(`char_num` AS UNSIGNED) AS `char_num`, `name`, `class`, `base_level`, `job_level`,
                   `base_exp`, `job_exp`, `zeny`, `str`, `agi`, `vit`, `int`, `dex`, `luk`,
                   `pow`, `sta`, `wis`, `spl`, `con`, `crt`,
                   `max_hp`, `hp`, `max_sp`, `sp`, `max_ap`, `ap`,
                   `status_point`, `skill_point`, `trait_point`, `option`,
                   `karma`, `manner`, `party_id`, `guild_id`, `pet_id`, `homun_id`,
                   `elemental_id`, `hair`, `hair_color`, `clothes_color`, `body`,
                   `weapon`, `shield`, `head_top`, `head_mid`, `head_bottom`, `robe`,
                   `last_map`, `last_x`, `last_y`, `last_instanceid`,
                   `save_map`, `save_x`, `save_y`,
                   `partner_id`, `online`, `father`, `mother`, `child`, `fame`,
                   `rename`, `delete_date`, `moves`, `unban_time`, `font`, `uniqueitem_counter`,
                   `sex`, `hotkey_rowshift`, `hotkey_rowshift2`, `clan_id`,
                   `last_login`, `title_id`, `show_equip`,
                   `inventory_slots`, CAST(`body_direction` AS UNSIGNED) AS `body_direction`, `disable_call`, CAST(`disable_partyinvite` AS UNSIGNED) AS `disable_partyinvite`, CAST(`disable_showcostumes` AS UNSIGNED) AS `disable_showcostumes`
            FROM `char`
            WHERE `online` = 1
            ORDER BY `char_id` DESC
            LIMIT ? OFFSET ?
            "#,
        )
        .bind(limit as i64)
        .bind(offset as i64)
        .fetch_all(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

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
    pub online: i8,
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
