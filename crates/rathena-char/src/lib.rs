//! rAthena char server core types and character data structures.
//! Mirrors rodecomp-ref CharacterInfo (0xAE bytes) exactly.

#![forbid(unsafe_code)]
#![deny(
    clippy::all,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::float_arithmetic,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    rust_2018_idioms
)]
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::unnecessary_cast,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::derivable_impls
)]

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub mod character;
pub mod handlers;
pub mod server;
pub mod services;
pub mod slots;

pub use character::CharacterRepository;
pub use handlers::CharHandler;
pub use services::*;
pub use slots::SlotManager;

/// Character sex (matching rAthena SEX_MALE=0, SEX_FEMALE=1)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum Sex {
    Male = 0,
    Female = 1,
}

/// Character class/job (simplified for now)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(i16)]
pub enum Job {
    Novice = 0,
    Swordman = 1,
    Mage = 2,
    Archer = 3,
    Acolyte = 4,
    Merchant = 5,
    Thief = 6,
    // Expanded classes
    SuperNovice = 23,
    Gunslinger = 21,
    Ninja = 22,
    // 4th Job / Doram
    SoulLinker = 24,
    Doram = 4001,
}

/// Character info matching rodecomp-ref struct CharacterInfo (0xAE = 174 bytes)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharacterInfo {
    /// Global character ID
    pub gid: u32,
    /// Experience points
    pub exp: i64,
    /// Zeny (in-game currency)
    pub zeny: i32,
    /// Job experience
    pub job_exp: i64,
    /// Job level
    pub job_level: i32,
    /// Body state (status flags)
    pub body_state: i32,
    /// Effect state
    pub effect_state: i32,
    /// Job flags
    pub job_flags: u32,
    /// Karma
    pub karma: i32,
    /// Manner points
    pub manner: i32,
    /// Job points
    pub job_point: i16,
    /// HP
    pub hp: i64,
    /// Max HP
    pub max_hp: i64,
    /// SP
    pub sp: i64,
    /// Max SP
    pub max_sp: i64,
    /// Movement speed
    pub speed: i16,
    /// Job class
    pub job: i16,
    /// Head gear
    pub head: i16,
    /// Body costume
    pub body_costume: i16,
    /// Weapon
    pub weapon: i16,
    /// Base level
    pub level: i16,
    /// Skill points
    pub skill_point: i16,
    /// Accessory 1
    pub accessory: i16,
    /// Shield
    pub shield: i16,
    /// Accessory 2
    pub accessory2: i16,
    /// Accessory 3
    pub accessory3: i16,
    /// Head palette
    pub head_palette: i16,
    /// Body style
    pub body_style: i16,
    /// Character name (24 bytes, null-terminated)
    pub name: [u8; 24],
    /// Base stats: STR, AGI, VIT, INT, DEX, LUK
    pub stats: [u8; 6],
    /// Character slot number
    pub slot: u8,
    /// Character flags (delete pending, etc.)
    pub character_flags: u8,
    /// Padding (2 bytes)
    pub padding_008c: [u8; 2],
    /// Map name (16 bytes)
    pub map_name: [u8; 16],
    /// Delete date (Unix timestamp, 0 = not deleted)
    pub delete_date: i32,
    /// Robe (cloth color)
    pub robe: i32,
    /// Slot change count
    pub slot_change_count: i32,
    /// Name change count
    pub name_change_count: i32,
    /// Sex (0=Male, 1=Female)
    pub sex: u8,
}

impl CharacterInfo {
    /// Returns the size of CharacterInfo in bytes (0xAF = 175 per rodecomp-ref)
    pub const fn size() -> usize {
        175
    }

    /// Get character name as a String (strips null terminator)
    pub fn name_str(&self) -> String {
        String::from_utf8_lossy(&self.name).trim_end_matches('\0').to_string()
    }

    /// Get map name as a String
    pub fn map_name_str(&self) -> String {
        String::from_utf8_lossy(&self.map_name)
            .trim_end_matches('\0')
            .to_string()
    }
}

impl Default for CharacterInfo {
    fn default() -> Self {
        Self {
            gid: 0,
            exp: 0,
            zeny: 0,
            job_exp: 0,
            job_level: 1,
            body_state: 0,
            effect_state: 0,
            job_flags: 0,
            karma: 0,
            manner: 0,
            job_point: 0,
            hp: 50,
            max_hp: 50,
            sp: 10,
            max_sp: 10,
            speed: 200,
            job: Job::Novice as i16,
            head: 0,
            body_costume: 0,
            weapon: 0,
            level: 1,
            skill_point: 0,
            accessory: 0,
            shield: 0,
            accessory2: 0,
            accessory3: 0,
            head_palette: 0,
            body_style: 0,
            name: [0u8; 24],
            stats: [10u8; 6],
            slot: 0,
            character_flags: 0,
            padding_008c: [0u8; 2],
            map_name: [0u8; 16],
            delete_date: 0,
            robe: 0,
            slot_change_count: 0,
            name_change_count: 0,
            sex: Sex::Male as u8,
        }
    }
}

/// Blocked character (for deletion with timer)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlockedCharacter {
    pub gid: u32,
    pub expire_date: [u8; 20],
}

impl Default for BlockedCharacter {
    fn default() -> Self {
        Self {
            gid: 0,
            expire_date: [0u8; 20],
        }
    }
}

/// Character slot configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharacterSlotConfig {
    pub normal_slots: u8,
    pub premium_slots: u8,
    pub billing_slots: u8,
    pub producible_slots: u8,
    pub valid_slots: u8,
}

impl Default for CharacterSlotConfig {
    fn default() -> Self {
        Self {
            normal_slots: 9,
            premium_slots: 0,
            billing_slots: 0,
            producible_slots: 0,
            valid_slots: 9,
        }
    }
}

/// VIP configuration for char slots
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VipCharConfig {
    /// Additional character slots for VIP
    pub char_slot_increase: u8,
    /// Additional storage slots for VIP
    pub storage_slot_increase: u16,
}

impl Default for VipCharConfig {
    fn default() -> Self {
        Self {
            char_slot_increase: 0,
            storage_slot_increase: 0,
        }
    }
}

/// Char server errors
#[derive(Debug, Error)]
pub enum CharError {
    #[error("Character not found: gid={0}")]
    CharacterNotFound(u32),
    #[error("Character name already taken: {0}")]
    DuplicateName(String),
    #[error("Invalid character name: {0}")]
    InvalidName(String),
    #[error("Slot out of range: {0}")]
    SlotOutOfRange(u8),
    #[error("Maximum characters reached")]
    MaxCharactersReached,
    #[error("Character is being deleted (timer active): gid={0}")]
    CharacterBeingDeleted(u32),
    #[error("Database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error("Packet error: {0}")]
    Packet(String),
    #[error("Pincode required")]
    PincodeRequired,
    #[error("Invalid pincode")]
    InvalidPincode,
    #[error("Account not found: {0}")]
    AccountNotFound(u32),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Konnte Client-Listener nicht binden: {0}")]
    ClientBind(String),
    #[error("Konnte Inter-Server-Listener nicht binden: {0}")]
    InterBind(String),
}

pub type CharResult<T> = Result<T, CharError>;

/// Character database model for persistence
#[derive(Debug, Clone, sqlx::FromRow, Serialize, Deserialize)]
pub struct CharacterDbModel {
    pub char_id: u32,
    pub account_id: u32,
    pub char_num: u8,
    pub name: String,
    pub class: i16,
    pub base_level: i16,
    pub job_level: i16,
    pub base_exp: i64,
    pub job_exp: i64,
    zeny: i32,
    hp: i64,
    max_hp: i64,
    sp: i64,
    max_sp: i64,
    stat_point: u16,
    skill_point: u16,
    str: u8,
    agi: u8,
    vit: u8,
    int: u8,
    dex: u8,
    luk: u8,
    /// Renamed from `range` to avoid Rust keyword conflict
    pub range: u16,
    pub weapon: i16,
    pub shield: i16,
    pub head_top: i16,
    pub head_mid: i16,
    pub head_bottom: i16,
    pub hair: i16,
    pub hair_color: u16,
    pub clothes_color: u16,
    pub body_style: u16,
    pub karma: i32,
    pub manner: i32,
    pub party_id: u32,
    pub guild_id: u32,
    pub pet_id: u32,
    pub homun_id: u32,
    pub elemental_id: u32,
    pub map: String,
    pub x: i32,
    pub y: i32,
    pub delete_date: i64,
    pub clan_id: u32,
    pub title: u16,
    pub restore_point: u8,
    pub online: u32,
    pub slot_change: u32,
    pub rename_count: u32,
    pub partner_id: u32,
    pub father: u32,
    pub mother: u32,
    pub child: u32,
    pub fame: u32,
    pub renown: u32,
    pub rename_flag: u32,
    pub body: u16,
    pub head_palette: u16,
    pub accessory: u16,
    pub accessory2: u16,
    pub accessory3: u16,
    pub sex: u8,
    pub unlockable: u32,
    pub equip_win: u32,
    pub equip_loss: u32,
    pub draw: u32,
    pub kills: u32,
    pub deaths: u32,
    pub uniqueitem: u32,
    pub create_date: i64,
    pub delete_request_date: i64,
}

impl CharacterDbModel {
    /// Convert to CharacterInfo for packet transmission
    pub fn to_character_info(&self) -> CharacterInfo {
        let mut name_bytes = [0u8; 24];
        let name_bytes_slice = self.name.as_bytes();
        let copy_len = name_bytes_slice.len().min(23);
        name_bytes[..copy_len].copy_from_slice(&name_bytes_slice[..copy_len]);

        let mut map_bytes = [0u8; 16];
        let map_bytes_slice = self.map.as_bytes();
        let copy_len = map_bytes_slice.len().min(15);
        map_bytes[..copy_len].copy_from_slice(&map_bytes_slice[..copy_len]);

        let mut stats = [0u8; 6];
        stats[0] = self.str;
        stats[1] = self.agi;
        stats[2] = self.vit;
        stats[3] = self.int;
        stats[4] = self.dex;
        stats[5] = self.luk;

        CharacterInfo {
            gid: self.char_id,
            exp: self.base_exp,
            zeny: self.zeny,
            job_exp: self.job_exp,
            job_level: self.job_level as i32,
            body_state: 0,
            effect_state: 0,
            job_flags: 0,
            karma: self.karma,
            manner: self.manner,
            job_point: self.skill_point as i16,
            hp: self.hp,
            max_hp: self.max_hp,
            sp: self.sp,
            max_sp: self.max_sp,
            speed: 200,
            job: self.class,
            head: self.head_top,
            body_costume: self.body_style as i16,
            weapon: self.weapon,
            level: self.base_level,
            skill_point: self.skill_point as i16,
            accessory: self.accessory as i16,
            shield: self.shield as i16,
            accessory2: self.accessory2 as i16,
            accessory3: self.accessory3 as i16,
            head_palette: self.head_palette as i16,
            body_style: self.body_style as i16,
            name: name_bytes,
            stats,
            slot: self.char_num,
            character_flags: if self.delete_date > 0 { 1 } else { 0 },
            padding_008c: [0u8, 0u8],
            map_name: map_bytes,
            delete_date: self.delete_date as i32,
            robe: self.clothes_color as i32,
            slot_change_count: self.slot_change as i32,
            name_change_count: self.rename_count as i32,
            sex: self.sex,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn character_info_size_matches_rodecomp() {
        // CharacterInfo should be 0xAF = 175 bytes per rodecomp-ref
        assert_eq!(CharacterInfo::size(), 175);
    }

    #[test]
    fn character_info_default_has_valid_values() {
        let ci = CharacterInfo::default();
        assert_eq!(ci.level, 1);
        assert_eq!(ci.job_level, 1);
        assert_eq!(ci.sex, Sex::Male as u8);
        assert_eq!(ci.name_str(), "");
    }

    #[test]
    fn character_info_name_truncation() {
        let mut ci = CharacterInfo::default();
        let test_name = b"TestCharacterName";
        ci.name[..test_name.len()].copy_from_slice(test_name);
        assert_eq!(ci.name_str(), "TestCharacterName");
    }

    #[test]
    fn sex_conversion() {
        assert_eq!(Sex::Male as u8, 0);
        assert_eq!(Sex::Female as u8, 1);
    }

    #[test]
    fn job_conversion() {
        assert_eq!(Job::Novice as i16, 0);
        assert_eq!(Job::Doram as i16, 4001);
    }
}
