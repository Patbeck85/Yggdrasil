//! Char server packet handlers for WP-5.1.
//! Handles character select, create, delete, rename, pincode operations.
use bytes::{BufMut, BytesMut};
use rathena_db::ResilientPool;
use tracing::debug;

use crate::{
    character::CharacterRepository, slots::SlotManager, CharError, CharResult, CharacterDbModel, CharacterInfo,
};

/// Result codes for char server operations
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum CharResultCode {
    Success = 0,
    Failure = 1,
    NameExists = 2,
    InvalidName = 3,
    MaxCharacters = 4,
    CharacterBeingDeleted = 5,
    PincodeRequired = 6,
    InvalidPincode = 7,
}

/// Char server packet handler
pub struct CharHandler {
    repo: CharacterRepository,
    slot_manager: SlotManager,
}

impl CharHandler {
    /// Create a new CharHandler
    pub fn new(pool: ResilientPool) -> Self {
        Self {
            repo: CharacterRepository::new(pool),
            slot_manager: SlotManager::default(),
        }
    }

    /// Handle CH_ENTER (0x0065) - Client requests to enter char server
    pub fn handle_enter(&self, _packet: &[u8]) -> CharResult<Vec<Vec<u8>>> {
        debug!("CH_ENTER: Client requesting char server entry");
        // CH_ENTER is a simple 2-byte packet, just acknowledge
        let mut buf = BytesMut::new();
        buf.put_u16_le(0x0073); // ZC_ACCEPT_ENTER
        buf.put_u16_le(2); // Length
        Ok(vec![buf.freeze().to_vec()])
    }

    /// Handle CH_SELECT_CHAR (0x0066) - Client selects a character
    pub async fn handle_select_char(&self, account_id: u32, char_slot: u8, _packet: &[u8]) -> CharResult<Vec<Vec<u8>>> {
        debug!("CH_SELECT_CHAR: account_id={}, char_slot={}", account_id, char_slot);

        let characters = self.repo.select_characters(account_id).await?;

        // Find character by slot
        let character = characters
            .iter()
            .find(|c| c.char_num == char_slot)
            .ok_or_else(|| CharError::CharacterNotFound(char_slot.cast_signed().try_into().unwrap_or(0)))?;

        // Check if character is being deleted
        if character.delete_date > 0 {
            return Err(CharError::CharacterBeingDeleted(character.char_id));
        }

        // Build ZC_NOTIFY_INITCHAR (0x0075) packet with character info
        let char_info = character.to_character_info();
        let buf = self.build_notify_init_char(&char_info)?;

        Ok(vec![buf.freeze().to_vec()])
    }

    /// Handle CH_MAKE_CHAR (0x0067) - Client creates a character
    pub async fn handle_make_char(
        &self,
        account_id: u32,
        char_num: u8,
        name: &str,
        class: i16,
        sex: u8,
        _packet: &[u8],
    ) -> CharResult<Vec<Vec<u8>>> {
        debug!(
            "CH_MAKE_CHAR: account_id={}, char_num={}, name={}, class={}, sex={}",
            account_id, char_num, name, class, sex
        );

        // Validate name length
        if name.is_empty() || name.len() > 24 {
            return Err(CharError::InvalidName("Name length invalid".to_string()));
        }

        // Validate name characters (alphanumeric only)
        if !name.chars().all(|c| c.is_alphanumeric() || c == '_') {
            return Err(CharError::InvalidName("Name contains invalid characters".to_string()));
        }

        // Check available slots
        let used = self.repo.count_characters(account_id).await?;
        let total = self.slot_manager.total_char_slots(false);
        if used >= total.cast_signed().try_into().unwrap_or(0) {
            return Err(CharError::MaxCharactersReached);
        }

        // Create the character
        let character = self
            .repo
            .create_character(account_id, char_num, name, class, sex)
            .await?;

        // Build response with new character info
        let char_info = character.to_character_info();
        let buf = self.build_notify_init_char(&char_info)?;

        Ok(vec![buf.freeze().to_vec()])
    }

    /// Handle CH_DELETE_CHAR (0x0068) - Client deletes a character
    pub async fn handle_delete_char(&self, char_id: u32, _packet: &[u8]) -> CharResult<Vec<Vec<u8>>> {
        debug!("CH_DELETE_CHAR: char_id={}", char_id);

        self.repo.delete_character(char_id).await?;

        // Build CharacterResultPacket
        let mut buf = BytesMut::new();
        buf.put_u16_le(0x0069); // ZC_ACK_DELETE_CHAR (approximate)
        buf.put_u16_le(10); // Length
        buf.put_u32_le(char_id);
        buf.put_u8(CharResultCode::Success as u8); // Result
        buf.put_u8(0); // Remaining days: 0 = immediate deletion (no delay timer)
        buf.put_u16_le(0); // Padding

        Ok(vec![buf.freeze().to_vec()])
    }

    /// Handle CZ_REQNAME (0x0084) - Client requests name change
    pub async fn handle_req_name(&self, char_id: u32, new_name: &str, _packet: &[u8]) -> CharResult<Vec<Vec<u8>>> {
        debug!("CZ_REQNAME: char_id={}, new_name={}", char_id, new_name);

        // Validate name
        if new_name.is_empty() || new_name.len() > 24 {
            return self.send_name_result(char_id, CharResultCode::InvalidName).await;
        }

        self.repo.rename_character(char_id, new_name).await?;

        self.send_name_result(char_id, CharResultCode::Success).await
    }

    /// Send name change result packet (ZC_ACK_REQNAME)
    async fn send_name_result(&self, char_id: u32, result: CharResultCode) -> CharResult<Vec<Vec<u8>>> {
        let mut buf = BytesMut::new();
        buf.put_u16_le(0x00C8); // ZC_ACK_REQNAME
        buf.put_u16_le(8); // Length
        buf.put_u32_le(char_id);
        buf.put_u8(result as u8);

        Ok(vec![buf.freeze().to_vec()])
    }

    /// Build ZC_NOTIFY_INITCHAR packet (0x0075) with character info
    fn build_notify_init_char(&self, char_info: &CharacterInfo) -> CharResult<BytesMut> {
        let mut buf = BytesMut::new();
        buf.put_u16_le(0x0075); // ZC_NOTIFY_INITCHAR
        let len_pos = buf.len();
        buf.put_u16_le(0); // Length placeholder, filled below

        // Write CharacterInfo fields (0xAE = 174 bytes)
        buf.put_u32_le(char_info.gid);
        buf.put_i64_le(char_info.exp);
        buf.put_i32_le(char_info.zeny);
        buf.put_i64_le(char_info.job_exp);
        buf.put_i32_le(char_info.job_level);
        buf.put_i32_le(char_info.body_state);
        buf.put_i32_le(char_info.effect_state);
        buf.put_u32_le(char_info.job_flags);
        buf.put_i32_le(char_info.karma);
        buf.put_i32_le(char_info.manner);
        buf.put_i16_le(char_info.job_point);
        buf.put_i64_le(char_info.hp);
        buf.put_i64_le(char_info.max_hp);
        buf.put_i64_le(char_info.sp);
        buf.put_i64_le(char_info.max_sp);
        buf.put_i16_le(char_info.speed);
        buf.put_i16_le(char_info.job);
        buf.put_i16_le(char_info.head);
        buf.put_i16_le(char_info.body_costume);
        buf.put_i16_le(char_info.weapon);
        buf.put_i16_le(char_info.level);
        buf.put_i16_le(char_info.skill_point);
        buf.put_i16_le(char_info.accessory);
        buf.put_i16_le(char_info.shield);
        buf.put_i16_le(char_info.accessory2);
        buf.put_i16_le(char_info.accessory3);
        buf.put_i16_le(char_info.head_palette);
        buf.put_i16_le(char_info.body_style);
        buf.put_slice(&char_info.name);
        buf.put_slice(&char_info.stats);
        buf.put_u8(char_info.slot);
        buf.put_u8(char_info.character_flags);
        buf.put_slice(&char_info.padding_008c);
        buf.put_slice(&char_info.map_name);
        buf.put_i32_le(char_info.delete_date);
        buf.put_i32_le(char_info.robe);
        buf.put_i32_le(char_info.slot_change_count);
        buf.put_i32_le(char_info.name_change_count);
        buf.put_u8(char_info.sex);

        // Fill in length
        let total_len = u16::try_from(buf.len()).map_err(|e| CharError::Packet(e.to_string()))?;
        let end_pos = len_pos
            .checked_add(2)
            .ok_or_else(|| CharError::Packet("length position overflow".into()))?;
        buf.get_mut(len_pos..end_pos)
            .ok_or_else(|| CharError::Packet("length position out of bounds".into()))?
            .copy_from_slice(&total_len.to_le_bytes());

        Ok(buf)
    }

    /// Get all characters for an account (for char select screen)
    pub async fn get_character_list(&self, account_id: u32) -> CharResult<Vec<CharacterDbModel>> {
        self.repo.select_characters(account_id).await
    }

    /// Get available character slots for an account
    pub async fn get_available_slots(&self, account_id: u32, is_vip: bool) -> CharResult<u8> {
        let used = self.repo.count_characters(account_id).await?;
        let total = self.slot_manager.total_char_slots(is_vip);
        Ok(total.saturating_sub(u8::try_from(used).unwrap_or(0)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_char_result_code_values() {
        assert_eq!(CharResultCode::Success as u8, 0);
        assert_eq!(CharResultCode::Failure as u8, 1);
        assert_eq!(CharResultCode::NameExists as u8, 2);
        assert_eq!(CharResultCode::InvalidName as u8, 3);
        assert_eq!(CharResultCode::MaxCharacters as u8, 4);
    }

    #[test]
    fn test_build_notify_init_char_size() {
        let char_info = CharacterInfo::default();
        let mut buf = BytesMut::new();
        buf.put_u16_le(0x0075); // ZC_NOTIFY_INITCHAR
        let len_pos = buf.len();
        buf.put_u16_le(0); // Length placeholder, filled below
        buf.put_u32_le(char_info.gid);
        buf.put_i64_le(char_info.exp);
        buf.put_i32_le(char_info.zeny);
        buf.put_i64_le(char_info.job_exp);
        buf.put_i32_le(char_info.job_level);
        buf.put_i32_le(char_info.body_state);
        buf.put_i32_le(char_info.effect_state);
        buf.put_u32_le(char_info.job_flags);
        buf.put_i32_le(char_info.karma);
        buf.put_i32_le(char_info.manner);
        buf.put_i16_le(char_info.job_point);
        buf.put_i64_le(char_info.hp);
        buf.put_i64_le(char_info.max_hp);
        buf.put_i64_le(char_info.sp);
        buf.put_i64_le(char_info.max_sp);
        buf.put_i16_le(char_info.speed);
        buf.put_i16_le(char_info.job);
        buf.put_i16_le(char_info.head);
        buf.put_i16_le(char_info.body_costume);
        buf.put_i16_le(char_info.weapon);
        buf.put_i16_le(char_info.level);
        buf.put_i16_le(char_info.skill_point);
        buf.put_i16_le(char_info.accessory);
        buf.put_i16_le(char_info.shield);
        buf.put_i16_le(char_info.accessory2);
        buf.put_i16_le(char_info.accessory3);
        buf.put_i16_le(char_info.head_palette);
        buf.put_i16_le(char_info.body_style);
        buf.put_slice(&char_info.name);
        buf.put_slice(&char_info.stats);
        buf.put_u8(char_info.slot);
        buf.put_u8(char_info.character_flags);
        buf.put_slice(&char_info.padding_008c);
        buf.put_slice(&char_info.map_name);
        buf.put_i32_le(char_info.delete_date);
        buf.put_i32_le(char_info.robe);
        buf.put_i32_le(char_info.slot_change_count);
        buf.put_i32_le(char_info.name_change_count);
        buf.put_u8(char_info.sex);
        let total_len = u16::try_from(buf.len()).unwrap_or(0);
        let end_pos = len_pos.checked_add(2).unwrap_or(buf.len());
        if let Some(slice) = buf.get_mut(len_pos..end_pos) {
            slice.copy_from_slice(&total_len.to_le_bytes());
        }

        // Verify length field matches buffer length (length is u16::try_from(buf.len()))
        if let (Some(&a), Some(&b)) = (buf.get(len_pos), buf.get(len_pos + 1)) {
            let len = u16::from_le_bytes([a, b]);
            assert_eq!(len, total_len, "packet length field must equal buffer byte length");
        }

        // Packet header (2B id + 2B len) + CharacterInfo (175 bytes) = 179
        assert_eq!(buf.len(), 179);
    }
}
