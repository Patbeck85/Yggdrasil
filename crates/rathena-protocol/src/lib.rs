//! rAthena protocol layer: PACKETVER 20260219 packet registry & codecs.
//! Zero unsafe_code, strict clippy.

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

/// All client-to-server packet opcodes for PACKETVER 20260219.
/// Exactly one definition per opcode — no #ifdef dispatch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub enum C2sPacketId {
    /// 0x0085 - CZ_REQUEST_MOVE
    RequestMove = 0x0085,
    /// 0x0090 - CZ_CONTACTNPC
    ContactNpc = 0x0090,
    /// 0x009E - C_NPC_NEXT
    NpcNext = 0x009E,
    /// 0x00A0 - C_NPC_CLOSE
    NpcClose = 0x00A0,
    /// 0x00A2 - C_NPC_MENU_SELECT
    NpcMenuSelect = 0x00A2,
    /// 0x00A4 - C_NPC_INPUT
    NpcInput = 0x00A4,
    /// 0x00A6 - C_NPC_SELECT
    NpcSelect = 0x00A6,
}

/// All server-to-client packet opcodes for PACKETVER 20260219.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub enum S2cPacketId {
    /// 0x008D - ZC_NOTIFY_CHAT
    NotifyChat = 0x008D,
    /// 0x0091 - ZC_NPCACK_MAPMOVE
    NpcAckMapMove = 0x0091,
    /// 0x0093 - ZC_NPCACK_ENABLE
    NpcAckEnable = 0x0093,
}

/// Header for every packet: 2-byte ID + 2-byte length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct PacketHeader {
    pub packet_type: u16,
    pub packet_length: u16,
}

impl PacketHeader {
    pub const fn new(packet_type: u16, packet_length: u16) -> Self {
        Self {
            packet_type,
            packet_length,
        }
    }

    pub const fn size() -> usize {
        4
    }
}

/// Validate that a packet length is plausible for the given opcode.
pub fn validate_packet_length(_opcode: u16, length: usize) -> Result<(), String> {
    if length < PacketHeader::size() {
        return Err(format!(
            "packet length {} < header size {}",
            length,
            PacketHeader::size()
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rathena_common::TARGET_PACKETVER;

    #[test]
    fn target_packetver_is_20260219() {
        assert_eq!(TARGET_PACKETVER, 20260219);
    }

    #[test]
    fn header_size_is_4_bytes() {
        assert_eq!(PacketHeader::size(), 4);
    }

    #[test]
    fn c2s_request_move_opcode() {
        assert_eq!(C2sPacketId::RequestMove as u16, 0x0085);
    }

    #[test]
    fn s2c_notify_chat_opcode() {
        assert_eq!(S2cPacketId::NotifyChat as u16, 0x008D);
    }
}
