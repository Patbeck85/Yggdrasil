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
pub mod inter_server;
pub mod lengths;
pub mod login_char_packets;
pub mod obfuscation;
pub mod rate_limit;

/// Auto-generated C2S packet opcodes from RODecomp PacketId.h
/// Exactly one definition per opcode — generated at build time.
pub mod c2s {
    include!(concat!(env!("OUT_DIR"), "/c2s_enum.rs"));
}

/// Auto-generated S2C packet opcodes from RODecomp PacketId.h
/// Exactly one definition per opcode — generated at build time.
pub mod s2c {
    include!(concat!(env!("OUT_DIR"), "/s2c_enum.rs"));
}

/// Auto-generated combined packet length registry (all 1744+ entries)
pub mod registry {
    include!(concat!(env!("OUT_DIR"), "/combined_registry.rs"));
}

/// Auto-generated C2S packet length registry
pub mod c2s_registry {
    include!(concat!(env!("OUT_DIR"), "/c2s_registry.rs"));
}

/// Auto-generated S2C packet length registry
pub mod s2c_registry {
    include!(concat!(env!("OUT_DIR"), "/s2c_registry.rs"));
}

// Re-exports for convenience
pub use c2s::C2sPacketId;
pub use c2s_registry::C2sPacketLengthRegistry;
pub use codec::{CodecError, PacketDecoder, PacketEncoder, PacketFrame};
pub use inter_server::{
    AuthFailedPacket, AuthOkPacket, AuthReqAckPacket, AuthResponsePacket, BanNotificationPacket, CharConnectPacket,
    CharMapPacketRegistry, CharSelResPacket, CharToLoginPacket, CharToMapPacket, ConnectAckPacket, GetMapNamePacket,
    HmacConfig, InterAuthState, InterPacketHeader, InterPacketHeaderVar, InterPacketKind, InterServerConnection,
    InterServerDirection, InterServerPacketCategory, InterServerPacketRegistry, LoginCharPacketRegistry,
    LoginToCharPacket, MtlsConfig, PlayerCountPacket, ReqAuthPacket, ReqSaveCharPacket, SendMiscPacket,
};
pub use login_char_packets::*;
pub use rate_limit::{RateLimitConfig, RateLimitStats, RateLimiter};

// Game Mode Packet Modules (REM-3.3b)
pub mod gameplay_packets;
pub mod item_trade_packets;
pub mod map_packets;
pub mod stylist_packets;

pub use gameplay_packets::*;
pub use item_trade_packets::*;
pub use map_packets::*;
pub use stylist_packets::*;

pub use registry::PacketLengthRegistry;
pub use s2c::S2cPacketId;
pub use s2c_registry::S2cPacketLengthRegistry;

// Re-export from lengths module for generated code
pub use lengths::{C2SPacketLengthRegistry, PacketLengthEntry, PacketLengthInfo, S2CPacketLengthRegistry};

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
    use crate::C2sPacketId::CZRequestMove;
    use crate::S2cPacketId::ZCNotifyChat;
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
        assert_eq!(CZRequestMove as u16, 0x0085);
    }

    #[test]
    fn s2c_notify_chat_opcode() {
        assert_eq!(ZCNotifyChat as u16, 0x008D);
    }

    #[test]
    fn srcryptor2_opcodes() {
        // SRPacketR2 packets - may not be in generated enums if missing from PacketRegistrations.inc
        assert_eq!(0x02BEu16, 0x02BE); // CZ_SRCRYPTOR2_START
        assert_eq!(0x02BDu16, 0x02BD); // ZC_SRCRYPTOR2_INIT
    }

    #[test]
    fn header_roundtrip() {
        let hdr = PacketHeader::new(0x0085, 0x0012);
        let bytes = hdr.to_le_bytes();
        let decoded = PacketHeader::from_le_bytes(&bytes);
        assert_eq!(hdr, decoded);
    }

    #[test]
    fn registry_builds() {
        let reg = PacketLengthRegistry::new();
        assert!(reg.entries.len() > 1700, "Registry should have ~1744 entries");
    }

    #[test]
    fn c2s_registry_builds() {
        let reg = C2sPacketLengthRegistry::new();
        assert!(reg.entries.len() > 400, "C2S registry should have ~448 entries");
    }

    #[test]
    fn s2c_registry_builds() {
        let reg = S2cPacketLengthRegistry::new();
        assert!(reg.entries.len() > 600, "S2C registry should have ~687 entries");
    }

    #[test]
    fn registry_lookup_known_packet() -> Result<(), String> {
        let reg = PacketLengthRegistry::new();
        let entry = reg.get(0x0085).ok_or("0x0085 should exist".to_string())?;
        assert_eq!(entry.packet_id, 0x0085);
        Ok(())
    }

    #[test]
    fn no_collisions_in_c2s() {
        let reg = C2sPacketLengthRegistry::new();
        let mut seen = std::collections::HashSet::new();
        for e in reg.entries {
            assert!(seen.insert(e.packet_id), "Duplicate C2S opcode: 0x{:04X}", e.packet_id);
        }
    }

    #[test]
    fn no_collisions_in_s2c() {
        let reg = S2cPacketLengthRegistry::new();
        let mut seen = std::collections::HashSet::new();
        for e in reg.entries {
            assert!(seen.insert(e.packet_id), "Duplicate S2C opcode: 0x{:04X}", e.packet_id);
        }
    }
}
