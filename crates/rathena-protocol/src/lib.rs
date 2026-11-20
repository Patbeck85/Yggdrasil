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

pub mod codec;
pub mod lengths;
pub mod obfuscation;
pub mod rate_limit;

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
    /// 0x02BE - CZ_SRCRYPTOR2_START (SRPacketR2 handshake)
    Srcryptor2Start = 0x02BE,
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
    /// 0x02BD - ZC_SRCRYPTOR2_INIT (SRPacketR2 handshake)
    Srcryptor2Init = 0x02BD,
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

    /// Encode to little-endian bytes.
    pub fn to_le_bytes(self) -> [u8; 4] {
        let mut buf = [0u8; 4];
        buf[0..2].copy_from_slice(&self.packet_type.to_le_bytes());
        buf[2..4].copy_from_slice(&self.packet_length.to_le_bytes());
        buf
    }

    /// Decode from little-endian bytes.
    pub fn from_le_bytes(buf: &[u8; 4]) -> Self {
        Self {
            packet_type: u16::from_le_bytes([buf[0], buf[1]]),
            packet_length: u16::from_le_bytes([buf[2], buf[3]]),
        }
    }
}

/// Packet length kind for framing logic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PacketLengthKind {
    /// Fixed length packet (length known from registry).
    Fixed(u16),
    /// Variable length packet (length encoded in header bytes 2-3).
    Variable,
    /// Unknown packet (default to 4-byte header minimum).
    Unknown,
}

impl PacketLengthKind {
    /// Returns the fixed length if known, otherwise None.
    pub const fn fixed_length(&self) -> Option<u16> {
        match self {
            Self::Fixed(len) => Some(*len),
            _ => None,
        }
    }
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

    #[test]
    fn srcryptor2_opcodes() {
        assert_eq!(C2sPacketId::Srcryptor2Start as u16, 0x02BE);
        assert_eq!(S2cPacketId::Srcryptor2Init as u16, 0x02BD);
    }

    #[test]
    fn header_roundtrip() {
        let hdr = PacketHeader::new(0x0085, 0x0012);
        let bytes = hdr.to_le_bytes();
        let decoded = PacketHeader::from_le_bytes(&bytes);
        assert_eq!(hdr, decoded);
    }
}
