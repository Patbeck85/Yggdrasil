//! Character repository with full CRUD operations.

use crate::error::{DbError, DbResult};
use crate::pool::ResilientPool;
use chrono::NaiveDateTime;
use sqlx::{query, query_as, Row};

/// Character entity matching the `char` table.
#[derive(Debug, Clone, Default, sqlx::FromRow)]
pub struct Character {
    pub char_id: u32,
    pub account_id: u32,
    pub char_num: u8,
    pub name: String,
    pub class: u32,
    pub base_level: u32,
    pub job_level: u32,
    pub base_exp: u64,
    pub job_exp: u64,
    pub zeny: u32,
    pub str: u8,
    pub agi: u8,
    pub vit: u8,
    pub int: u8,
    pub dex: u8,
    pub luk: u8,
    pub pow: u8,
    pub sta: u8,
    pub wis: u8,
    pub spl: u8,
    pub con: u16,
    pub crt: u16,
    pub max_hp: u32,
    pub hp: u32,
    pub max_sp: u32,
    pub sp: u32,
    pub max_ap: u32,
    pub ap: u32,
    pub status_point: u16,
    pub skill_point: u16,
    pub trait_point: u16,
    pub option: i32,
    pub karma: i16,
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
    pub delete_date: i64,
    pub moves: u32,
    pub unban_time: i64,
    pub font: u16,
    pub uniqueitem_counter: u32,
    pub sex: String,
    pub hotkey_rowshift: u16,
    pub hotkey_rowshift2: u16,
    pub clan_id: u32,
    pub last_login: Option<i64>,
    pub title_id: u32,
    pub show_equip: u16,
    pub inventory_slots: i16,
    pub body_direction: u8,
    pub disable_call: u16,
    pub disable_partyinvite: u8,
    pub disable_showcostumes: u8,
    /// Maximales Gewicht des Charakters (in 10-Einheiten, wie in rAthena).
    /// None bedeutet: Standardwert wird verwendet.
    pub max_weight: Option<u32>,
}

/// New character data for insertion.
#[derive(Debug, Clone)]
pub struct NewCharacter {
    pub account_id: u32,
    pub char_num: u8,
    pub name: String,
    pub class: u32,
    pub base_level: u32,
    pub job_level: u32,
    pub base_exp: u64,
    pub job_exp: u64,
    pub zeny: u32,
    pub str: u8,
    pub agi: u8,
    pub vit: u8,
    pub int: u8,
    pub dex: u8,
    pub luk: u8,
    pub pow: u8,
    pub sta: u8,
    pub wis: u8,
    pub spl: u8,
    pub con: u16,
    pub crt: u16,
    pub max_hp: u32,
    pub hp: u32,
    pub max_sp: u32,
    pub sp: u32,
    pub max_ap: u32,
    pub ap: u32,
    pub status_point: u16,
    pub skill_point: u16,
    pub trait_point: u16,
    pub option: i32,
    pub karma: i16,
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
    pub delete_date: i64,
    pub moves: u32,
    pub unban_time: i64,
    pub font: u16,
    pub uniqueitem_counter: u32,
    pub sex: String,
    pub hotkey_rowshift: u16,
    pub hotkey_rowshift2: u16,
    pub clan_id: u32,
    pub last_login: Option<i64>,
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
        .bind(i64::from(character.char_num))
        .bind(&character.name)
        .bind(i64::from(character.class))
        .bind(i64::from(character.base_level))
        .bind(i64::from(character.job_level))
        .bind(character.base_exp.cast_signed())
        .bind(character.job_exp.cast_signed())
        .bind(character.zeny.cast_signed())
        .bind(i64::from(character.str))
        .bind(i64::from(character.agi))
        .bind(i64::from(character.vit))
        .bind(i64::from(character.int))
        .bind(i64::from(character.dex))
        .bind(i64::from(character.luk))
        .bind(i64::from(character.pow))
        .bind(i64::from(character.sta))
        .bind(i64::from(character.wis))
        .bind(i64::from(character.spl))
        .bind(i64::from(character.con))
        .bind(i64::from(character.crt))
        .bind(i64::from(character.max_hp))
        .bind(i64::from(character.hp))
        .bind(i64::from(character.max_sp))
        .bind(i64::from(character.sp))
        .bind(i64::from(character.max_ap))
        .bind(i64::from(character.ap))
        .bind(i64::from(character.status_point))
        .bind(i64::from(character.skill_point))
        .bind(i64::from(character.trait_point))
        .bind(i64::from(character.option))
        .bind(i64::from(character.karma))
        .bind(i64::from(character.manner))
        .bind(i64::from(character.party_id))
        .bind(i64::from(character.guild_id))
        .bind(i64::from(character.pet_id))
        .bind(i64::from(character.homun_id))
        .bind(i64::from(character.elemental_id))
        .bind(i64::from(character.hair))
        .bind(i64::from(character.hair_color))
        .bind(i64::from(character.clothes_color))
        .bind(i64::from(character.body))
        .bind(i64::from(character.weapon))
        .bind(i64::from(character.shield))
        .bind(i64::from(character.head_top))
        .bind(i64::from(character.head_mid))
        .bind(i64::from(character.head_bottom))
        .bind(i64::from(character.robe))
        .bind(&character.last_map)
        .bind(i64::from(character.last_x))
        .bind(i64::from(character.last_y))
        .bind(i64::from(character.last_instanceid))
        .bind(&character.save_map)
        .bind(i64::from(character.save_x))
        .bind(i64::from(character.save_y))
        .bind(i64::from(character.partner_id))
        .bind(i64::from(character.online))
        .bind(i64::from(character.father))
        .bind(i64::from(character.mother))
        .bind(i64::from(character.child))
        .bind(i64::from(character.fame))
        .bind(i64::from(character.rename))
        .bind(character.delete_date)
        .bind(i64::from(character.moves))
        .bind(character.unban_time)
        .bind(i64::from(character.font))
        .bind(i64::from(character.uniqueitem_counter))
        .bind(&character.sex)
        .bind(i64::from(character.hotkey_rowshift))
        .bind(i64::from(character.hotkey_rowshift2))
        .bind(i64::from(character.clan_id))
        .bind(character.last_login)
        .bind(i64::from(character.title_id))
        .bind(i64::from(character.show_equip))
        .bind(i64::from(character.inventory_slots))
        .bind(i64::from(character.body_direction))
        .bind(i64::from(character.disable_call))
        .bind(i64::from(character.disable_partyinvite))
        .bind(i64::from(character.disable_showcostumes))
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
                   `inventory_slots`, CAST(`body_direction` AS UNSIGNED) AS `body_direction`, `disable_call`, CAST(`disable_partyinvite` AS UNSIGNED) AS `disable_partyinvite`, CAST(`disable_showcostumes` AS UNSIGNED) AS `disable_showcostumes`,
                   NULL AS `max_weight`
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
                   `inventory_slots`, CAST(`body_direction` AS UNSIGNED) AS `body_direction`, `disable_call`, CAST(`disable_partyinvite` AS UNSIGNED) AS `disable_partyinvite`, CAST(`disable_showcostumes` AS UNSIGNED) AS `disable_showcostumes`,
                   NULL AS `max_weight`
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
                   `inventory_slots`, CAST(`body_direction` AS UNSIGNED) AS `body_direction`, `disable_call`, CAST(`disable_partyinvite` AS UNSIGNED) AS `disable_partyinvite`, CAST(`disable_showcostumes` AS UNSIGNED) AS `disable_showcostumes`,
                   NULL AS `max_weight`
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
        .bind(i64::from(stats.base_level))
        .bind(i64::from(stats.job_level))
        .bind(stats.base_exp.cast_signed())
        .bind(stats.job_exp.cast_signed())
        .bind(stats.zeny.cast_signed())
        .bind(i64::from(stats.str))
        .bind(i64::from(stats.agi))
        .bind(i64::from(stats.vit))
        .bind(i64::from(stats.int))
        .bind(i64::from(stats.dex))
        .bind(i64::from(stats.luk))
        .bind(i64::from(stats.max_hp))
        .bind(i64::from(stats.hp))
        .bind(i64::from(stats.max_sp))
        .bind(i64::from(stats.sp))
        .bind(i64::from(stats.status_point))
        .bind(i64::from(stats.skill_point))
        .bind(i64::from(stats.option))
        .bind(i64::from(stats.karma))
        .bind(i64::from(stats.manner))
        .bind(i64::from(stats.party_id))
        .bind(i64::from(stats.guild_id))
        .bind(i64::from(stats.pet_id))
        .bind(i64::from(stats.homun_id))
        .bind(i64::from(stats.mercenary_id))
        .bind(i64::from(stats.elemental_id))
        .bind(i64::from(stats.hair))
        .bind(i64::from(stats.hair_color))
        .bind(i64::from(stats.clothes_color))
        .bind(i64::from(stats.weapon))
        .bind(i64::from(stats.shield))
        .bind(i64::from(stats.head_top))
        .bind(i64::from(stats.head_mid))
        .bind(i64::from(stats.head_bottom))
        .bind(i64::from(stats.robe))
        .bind(&stats.last_map)
        .bind(i64::from(stats.last_x))
        .bind(i64::from(stats.last_y))
        .bind(&stats.save_map)
        .bind(i64::from(stats.save_x))
        .bind(i64::from(stats.save_y))
        .bind(i64::from(stats.partner_id))
        .bind(i64::from(stats.online))
        .bind(i64::from(stats.fame))
        .bind(i64::from(stats.rename))
        .bind(i64::from(stats.font))
        .bind(i64::from(stats.uniqueitem_counter))
        .bind(&stats.hotkeys)
        .bind(i64::from(stats.mercenary_class))
        .bind(i64::from(stats.mercenary_kill_count))
        .bind(i64::from(stats.mercenary_faith))
        .bind(i64::from(stats.mercenary_calls))
        .bind(i64::from(stats.evolution_id))
        .bind(i64::from(stats.inventory_slots))
        .bind(i64::from(stats.cart_slots))
        .bind(i64::from(stats.skill_slots))
        .bind(&stats.item_favorite)
        .bind(&stats.equip_favorite)
        .bind(i64::from(stats.costume_head_top))
        .bind(stats.costume_head_mid.cast_signed())
        .bind(i64::from(stats.costume_head_bottom))
        .bind(i64::from(stats.costume_robe))
        .bind(i64::from(stats.costume_weapon))
        .bind(i64::from(stats.costume_shield))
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
                .bind(i64::from(x))
                .bind(i64::from(y))
                .bind(i64::from(online))
                .bind(char_id.cast_signed())
                .execute(&self.pool.inner)
                .await
                .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Vollspeichert alle spielrelevanten Charakterdaten (Auto-Save / Logout-Save)
    /// echt in die MariaDB `char`-Tabelle.
    pub async fn update_full(&self, char_id: u64, c: &Character) -> DbResult<bool> {
        let result = query(
            r#"
            UPDATE `char` SET
                `base_level` = ?, `job_level` = ?, `base_exp` = ?, `job_exp` = ?,
                `zeny` = ?, `str` = ?, `agi` = ?, `vit` = ?, `int` = ?, `dex` = ?, `luk` = ?,
                `pow` = ?, `sta` = ?, `wis` = ?, `spl` = ?, `con` = ?, `crt` = ?,
                `max_hp` = ?, `hp` = ?, `max_sp` = ?, `sp` = ?, `max_ap` = ?, `ap` = ?,
                `status_point` = ?, `skill_point` = ?, `trait_point` = ?,
                `last_map` = ?, `last_x` = ?, `last_y` = ?
            WHERE `char_id` = ?
            "#,
        )
        .bind(i64::from(c.base_level))
        .bind(i64::from(c.job_level))
        .bind(c.base_exp.cast_signed())
        .bind(c.job_exp.cast_signed())
        .bind(i64::from(c.zeny))
        .bind(i64::from(c.str))
        .bind(i64::from(c.agi))
        .bind(i64::from(c.vit))
        .bind(i64::from(c.int))
        .bind(i64::from(c.dex))
        .bind(i64::from(c.luk))
        .bind(i64::from(c.pow))
        .bind(i64::from(c.sta))
        .bind(i64::from(c.wis))
        .bind(i64::from(c.spl))
        .bind(i64::from(c.con))
        .bind(i64::from(c.crt))
        .bind(i64::from(c.max_hp))
        .bind(i64::from(c.hp))
        .bind(i64::from(c.max_sp))
        .bind(i64::from(c.sp))
        .bind(i64::from(c.max_ap))
        .bind(i64::from(c.ap))
        .bind(i64::from(c.status_point))
        .bind(i64::from(c.skill_point))
        .bind(i64::from(c.trait_point))
        .bind(&c.last_map)
        .bind(i64::from(c.last_x))
        .bind(i64::from(c.last_y))
        .bind(char_id.cast_signed())
        .execute(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Wie [`update_full`], führt das UPDATE aber innerhalb einer übergebenen
    /// MariaDB-Transaktion aus (ein Commit für mehrere Charaktere = ein Batch).
    pub async fn update_full_in_tx(
        &self,
        conn: &mut sqlx::mysql::MySqlConnection,
        char_id: u64,
        c: &Character,
    ) -> DbResult<bool> {
        let result = query(
            r#"
            UPDATE `char` SET
                `base_level` = ?, `job_level` = ?, `base_exp` = ?, `job_exp` = ?,
                `zeny` = ?, `str` = ?, `agi` = ?, `vit` = ?, `int` = ?, `dex` = ?, `luk` = ?,
                `pow` = ?, `sta` = ?, `wis` = ?, `spl` = ?, `con` = ?, `crt` = ?,
                `max_hp` = ?, `hp` = ?, `max_sp` = ?, `sp` = ?, `max_ap` = ?, `ap` = ?,
                `status_point` = ?, `skill_point` = ?, `trait_point` = ?,
                `last_map` = ?, `last_x` = ?, `last_y` = ?
            WHERE `char_id` = ?
            "#,
        )
        .bind(i64::from(c.base_level))
        .bind(i64::from(c.job_level))
        .bind(c.base_exp.cast_signed())
        .bind(c.job_exp.cast_signed())
        .bind(i64::from(c.zeny))
        .bind(i64::from(c.str))
        .bind(i64::from(c.agi))
        .bind(i64::from(c.vit))
        .bind(i64::from(c.int))
        .bind(i64::from(c.dex))
        .bind(i64::from(c.luk))
        .bind(i64::from(c.pow))
        .bind(i64::from(c.sta))
        .bind(i64::from(c.wis))
        .bind(i64::from(c.spl))
        .bind(i64::from(c.con))
        .bind(i64::from(c.crt))
        .bind(i64::from(c.max_hp))
        .bind(i64::from(c.hp))
        .bind(i64::from(c.max_sp))
        .bind(i64::from(c.sp))
        .bind(i64::from(c.max_ap))
        .bind(i64::from(c.ap))
        .bind(i64::from(c.status_point))
        .bind(i64::from(c.skill_point))
        .bind(i64::from(c.trait_point))
        .bind(&c.last_map)
        .bind(i64::from(c.last_x))
        .bind(i64::from(c.last_y))
        .bind(char_id.cast_signed())
        .execute(conn)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    pub async fn update_save_position(&self, char_id: u64, map: &str, x: u16, y: u16) -> DbResult<bool> {
        let result = query("UPDATE `char` SET `save_map` = ?, `save_x` = ?, `save_y` = ? WHERE `char_id` = ?")
            .bind(map)
            .bind(i64::from(x))
            .bind(i64::from(y))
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
                   `inventory_slots`, CAST(`body_direction` AS UNSIGNED) AS `body_direction`, `disable_call`, CAST(`disable_partyinvite` AS UNSIGNED) AS `disable_partyinvite`, CAST(`disable_showcostumes` AS UNSIGNED) AS `disable_showcostumes`,
                   NULL AS `max_weight`
            FROM `char`
            ORDER BY `char_id` DESC
            LIMIT ? OFFSET ?
            "#,
        )
        .bind(i64::from(limit))
        .bind(i64::from(offset))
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
        Ok(u64::try_from(count).unwrap_or(0))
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
                   `inventory_slots`, CAST(`body_direction` AS UNSIGNED) AS `body_direction`, `disable_call`, CAST(`disable_partyinvite` AS UNSIGNED) AS `disable_partyinvite`, CAST(`disable_showcostumes` AS UNSIGNED) AS `disable_showcostumes`,
                   NULL AS `max_weight`
            FROM `char`
            WHERE `online` = 1
            ORDER BY `char_id` DESC
            LIMIT ? OFFSET ?
            "#,
        )
        .bind(i64::from(limit))
        .bind(i64::from(offset))
        .fetch_all(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(characters)
    }
}

/// Character stats for bulk update.
#[derive(Debug, Clone, Default)]
pub struct CharacterStats {
    pub base_level: u32,
    pub job_level: u32,
    pub base_exp: u64,
    pub job_exp: u64,
    pub zeny: u64,
    pub str: u8,
    pub agi: u8,
    pub vit: u8,
    pub int: u8,
    pub dex: u8,
    pub luk: u8,
    pub max_hp: u32,
    pub hp: u32,
    pub max_sp: u32,
    pub sp: u32,
    pub status_point: u16,
    pub skill_point: u16,
    pub option: i32,
    pub karma: i16,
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
    pub weapon: u16,
    pub shield: u16,
    pub head_top: u16,
    pub head_mid: u16,
    pub head_bottom: u16,
    pub robe: u16,
    pub last_map: String,
    pub last_x: u16,
    pub last_y: u16,
    pub save_map: String,
    pub save_x: u16,
    pub save_y: u16,
    pub partner_id: u32,
    pub online: i8,
    pub fame: u32,
    pub rename: u16,
    pub font: u16,
    pub uniqueitem_counter: u32,
    pub hotkeys: String,
    pub mercenary_class: u16,
    pub mercenary_kill_count: u32,
    pub mercenary_faith: i32,
    pub mercenary_calls: u32,
    pub evolution_id: u32,
    pub inventory_slots: u16,
    pub cart_slots: u16,
    pub skill_slots: u16,
    pub item_favorite: String,
    pub equip_favorite: String,
    pub costume_head_top: u16,
    pub costume_head_mid: u16,
    pub costume_head_bottom: u16,
    pub costume_robe: u16,
    pub costume_weapon: u16,
    pub costume_shield: u16,
}
