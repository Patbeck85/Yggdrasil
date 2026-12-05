//! Packet Length Registry for PACKETVER 20260219.
//! Generated from vendor/rodecomp-ref/Source/Network/Packets/PacketRegistrations.inc
//! Format: { record, variable, length, id } where length > 0 = fixed, length == -1 = variable.
//! Direction determined by PacketId.h prefix: CA_/CH_/CZ_ = C2S, AC_/HC_/ZC_/SC_ = S2C
//!
//! # Clippy Allowances
//!
//! - `indexing_slicing`: Array access in binary search and initialization is bounds-checked by loop conditions.
//! - `arithmetic_side_effects`: Loop counters and mid-point calculations are bounded by array length.
//! - `non_snake_case`: Packet ID constants follow hex convention.

use crate::PacketLengthKind;

/// Packet length registry entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PacketLengthEntry {
    pub packet_id: u16,
    pub kind: PacketLengthKind,
    pub recorded: bool,
}

/// Lookup result for packet length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PacketLengthInfo {
    pub kind: PacketLengthKind,
    pub recorded: bool,
}

/// C2S (Client to Server) packet length registry for PACKETVER 20260219.
/// Contains 695 packet IDs from PacketRegistrations.inc + PacketId.h (C2S prefixes).
#[derive(Debug)]
pub struct C2SPacketLengthRegistry {
    entries: &'static [PacketLengthEntry],
}

impl C2SPacketLengthRegistry {
    /// Creates the registry with all known C2S packet lengths.
    /// Data sourced from RODecomp PacketRegistrations.inc + PacketId.h (CA_/CH_/CZ_ prefixes).
    pub fn new() -> Self {
        const ENTRIES: &[PacketLengthEntry] = &[
            PacketLengthEntry {
                packet_id: 0x0064,
                kind: PacketLengthKind::Fixed(55),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0065,
                kind: PacketLengthKind::Fixed(17),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0066,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0067,
                kind: PacketLengthKind::Fixed(37),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0068,
                kind: PacketLengthKind::Fixed(46),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0072,
                kind: PacketLengthKind::Fixed(22),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x007D,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x007E,
                kind: PacketLengthKind::Fixed(46),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0082,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0085,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0089,
                kind: PacketLengthKind::Fixed(11),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x008C,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0090,
                kind: PacketLengthKind::Fixed(7),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0094,
                kind: PacketLengthKind::Fixed(19),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0096,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0099,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x009B,
                kind: PacketLengthKind::Fixed(34),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x009F,
                kind: PacketLengthKind::Fixed(20),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00A2,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00A7,
                kind: PacketLengthKind::Fixed(9),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00A9,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00AB,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00B2,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00B8,
                kind: PacketLengthKind::Fixed(7),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00B9,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00BA,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00BB,
                kind: PacketLengthKind::Fixed(5),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00BF,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00C1,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00C5,
                kind: PacketLengthKind::Fixed(7),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00C8,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00C9,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00CC,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00CE,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00CF,
                kind: PacketLengthKind::Fixed(27),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00D0,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00D3,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00D5,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00D9,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00DE,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00E0,
                kind: PacketLengthKind::Fixed(30),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00E2,
                kind: PacketLengthKind::Fixed(26),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00E3,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00E4,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00E6,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00E8,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00EB,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00ED,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00EF,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00F3,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00F5,
                kind: PacketLengthKind::Fixed(11),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00F7,
                kind: PacketLengthKind::Fixed(17),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00F9,
                kind: PacketLengthKind::Fixed(26),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00FC,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00FF,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0100,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0102,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0103,
                kind: PacketLengthKind::Fixed(30),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0108,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0112,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0113,
                kind: PacketLengthKind::Fixed(25),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0116,
                kind: PacketLengthKind::Fixed(17),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0118,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x011B,
                kind: PacketLengthKind::Fixed(20),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x011D,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0126,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0127,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0128,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0129,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x012A,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x012E,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x012F,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0130,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0134,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0138,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x013F,
                kind: PacketLengthKind::Fixed(26),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0140,
                kind: PacketLengthKind::Fixed(22),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0143,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0146,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0149,
                kind: PacketLengthKind::Fixed(9),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x014D,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x014F,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0151,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0153,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0155,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0157,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0159,
                kind: PacketLengthKind::Fixed(54),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x015B,
                kind: PacketLengthKind::Fixed(54),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x015D,
                kind: PacketLengthKind::Fixed(42),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0161,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0165,
                kind: PacketLengthKind::Fixed(30),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0168,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x016B,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x016E,
                kind: PacketLengthKind::Fixed(186),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0170,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0172,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0175,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0178,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x017A,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x017C,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x017E,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0180,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0183,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0187,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x018A,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x018E,
                kind: PacketLengthKind::Fixed(18),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0190,
                kind: PacketLengthKind::Fixed(23),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0193,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0197,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0198,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x019C,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x019D,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x019F,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01A1,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01A5,
                kind: PacketLengthKind::Fixed(26),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01A7,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01A8,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01A9,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01AE,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01AF,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01B2,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01B7,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01BA,
                kind: PacketLengthKind::Fixed(26),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01BB,
                kind: PacketLengthKind::Fixed(26),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01BC,
                kind: PacketLengthKind::Fixed(26),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01BD,
                kind: PacketLengthKind::Fixed(26),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01BF,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01C0,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01CA,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01CB,
                kind: PacketLengthKind::Fixed(9),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01CE,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01D5,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01DB,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01DD,
                kind: PacketLengthKind::Fixed(47),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01DF,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01E3,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01E5,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01E7,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01E8,
                kind: PacketLengthKind::Fixed(28),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01ED,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01F7,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01F9,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01FA,
                kind: PacketLengthKind::Fixed(48),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01FB,
                kind: PacketLengthKind::Fixed(56),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01FD,
                kind: PacketLengthKind::Fixed(25),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0200,
                kind: PacketLengthKind::Fixed(26),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0202,
                kind: PacketLengthKind::Fixed(26),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0203,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0204,
                kind: PacketLengthKind::Fixed(18),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0208,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0212,
                kind: PacketLengthKind::Fixed(26),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0213,
                kind: PacketLengthKind::Fixed(26),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0217,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0218,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x021D,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0222,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0225,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0228,
                kind: PacketLengthKind::Fixed(18),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x022D,
                kind: PacketLengthKind::Fixed(5),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0231,
                kind: PacketLengthKind::Fixed(26),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0232,
                kind: PacketLengthKind::Fixed(9),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0233,
                kind: PacketLengthKind::Fixed(11),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0234,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0237,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x023B,
                kind: PacketLengthKind::Fixed(36),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x023F,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0241,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0243,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0244,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0246,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0247,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0248,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x024B,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x024C,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x024D,
                kind: PacketLengthKind::Fixed(12),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x024E,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x024F,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0251,
                kind: PacketLengthKind::Fixed(34),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0254,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0258,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x025B,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x025C,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x025D,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0264,
                kind: PacketLengthKind::Fixed(20),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0265,
                kind: PacketLengthKind::Fixed(20),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0266,
                kind: PacketLengthKind::Fixed(30),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0271,
                kind: PacketLengthKind::Fixed(40),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0273,
                kind: PacketLengthKind::Fixed(30),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0275,
                kind: PacketLengthKind::Fixed(37),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0277,
                kind: PacketLengthKind::Fixed(84),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0279,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x027C,
                kind: PacketLengthKind::Fixed(60),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x027F,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0281,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0286,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0288,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x028C,
                kind: PacketLengthKind::Fixed(46),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x028D,
                kind: PacketLengthKind::Fixed(34),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x028F,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0292,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x029F,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02A5,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02A7,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02AB,
                kind: PacketLengthKind::Fixed(36),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02B0,
                kind: PacketLengthKind::Fixed(85),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02B6,
                kind: PacketLengthKind::Fixed(7),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02BA,
                kind: PacketLengthKind::Fixed(11),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02BE,
                kind: PacketLengthKind::Fixed(2),
                recorded: false,
            },
            PacketLengthEntry {
                packet_id: 0x02C0,
                kind: PacketLengthKind::Fixed(4),
                recorded: false,
            },
            PacketLengthEntry {
                packet_id: 0x02C4,
                kind: PacketLengthKind::Fixed(26),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02C7,
                kind: PacketLengthKind::Fixed(7),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02C8,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02CF,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02D6,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02D8,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02DB,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02E2,
                kind: PacketLengthKind::Fixed(20),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02E3,
                kind: PacketLengthKind::Fixed(22),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02E4,
                kind: PacketLengthKind::Fixed(11),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02E5,
                kind: PacketLengthKind::Fixed(9),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02E6,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02F1,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02F3,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02F6,
                kind: PacketLengthKind::Fixed(7),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02FA,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x035C,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x035E,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x035F,
                kind: PacketLengthKind::Fixed(5),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0360,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0361,
                kind: PacketLengthKind::Fixed(5),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0362,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0363,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0364,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0365,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0366,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0367,
                kind: PacketLengthKind::Fixed(31),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0368,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0369,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x03DE,
                kind: PacketLengthKind::Fixed(18),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0436,
                kind: PacketLengthKind::Fixed(23),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0437,
                kind: PacketLengthKind::Fixed(7),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0438,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0439,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0443,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0445,
                kind: PacketLengthKind::Fixed(12),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0447,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x044A,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x044B,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x07D7,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x07DA,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x07DC,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x07DE,
                kind: PacketLengthKind::Fixed(30),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x07E4,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x07E5,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x07E7,
                kind: PacketLengthKind::Fixed(32),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x07EA,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x07EC,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x07EE,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x07F0,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x07F5,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0801,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0802,
                kind: PacketLengthKind::Fixed(18),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0804,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0806,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0808,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x080C,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0811,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0815,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0817,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0819,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0822,
                kind: PacketLengthKind::Fixed(9),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0825,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0827,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0829,
                kind: PacketLengthKind::Fixed(12),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x082B,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0835,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0838,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x083B,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x083C,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0841,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0842,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0843,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0844,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0846,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0848,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x084A,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x084C,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x084D,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x084E,
                kind: PacketLengthKind::Fixed(5),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x084F,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0850,
                kind: PacketLengthKind::Fixed(7),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0852,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0854,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0884,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0885,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0886,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0887,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0888,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0889,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x088A,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x088B,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x088C,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x088D,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x088E,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x088F,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0890,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0891,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0892,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0893,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0894,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0895,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0896,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0897,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0898,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0899,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x089A,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x089B,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x089C,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x089D,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x089E,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x089F,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08A0,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08A1,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08A2,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08A3,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08A4,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08A5,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08A6,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08A7,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08A8,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08A9,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08AA,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08AB,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08AC,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08AD,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08B0,
                kind: PacketLengthKind::Fixed(17),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08B5,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08B8,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08BA,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08BC,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08BE,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08C1,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08C2,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08C3,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08C5,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08C9,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08CC,
                kind: PacketLengthKind::Fixed(109),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08D4,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08D7,
                kind: PacketLengthKind::Fixed(28),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08DA,
                kind: PacketLengthKind::Fixed(26),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08DD,
                kind: PacketLengthKind::Fixed(27),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08E0,
                kind: PacketLengthKind::Fixed(51),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08FC,
                kind: PacketLengthKind::Fixed(30),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08FD,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0907,
                kind: PacketLengthKind::Fixed(5),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x090A,
                kind: PacketLengthKind::Fixed(26),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0910,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0912,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0916,
                kind: PacketLengthKind::Fixed(26),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0941,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0942,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0943,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0944,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0945,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0946,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0947,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0948,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0949,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x094A,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x094B,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x094C,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x094D,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x094E,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x094F,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0950,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0951,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0952,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0953,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0954,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0955,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0956,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0957,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0958,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0959,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x095A,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x095B,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x095C,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x095D,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x095E,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x095F,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0960,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0961,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0962,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0963,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0964,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0965,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0966,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0967,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0968,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0969,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x096A,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x096E,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0970,
                kind: PacketLengthKind::Fixed(31),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0974,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0978,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x097C,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0980,
                kind: PacketLengthKind::Fixed(7),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0987,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x098C,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x098D,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x098F,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0998,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x099C,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09A1,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09A3,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09A7,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09A9,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09AB,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09AC,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09AE,
                kind: PacketLengthKind::Fixed(19),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09B0,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09B4,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09B6,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09B8,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09BA,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09BC,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09BE,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09C3,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09C8,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09CE,
                kind: PacketLengthKind::Fixed(102),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09D0,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09D4,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09D6,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09D8,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09D9,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09E1,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09E2,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09E3,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09E4,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09E8,
                kind: PacketLengthKind::Fixed(11),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09E9,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09EA,
                kind: PacketLengthKind::Fixed(11),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09EC,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09EE,
                kind: PacketLengthKind::Fixed(11),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09EF,
                kind: PacketLengthKind::Fixed(11),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09F1,
                kind: PacketLengthKind::Fixed(11),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09F3,
                kind: PacketLengthKind::Fixed(11),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09F5,
                kind: PacketLengthKind::Fixed(11),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09FB,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A01,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A03,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A04,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A06,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A08,
                kind: PacketLengthKind::Fixed(26),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A13,
                kind: PacketLengthKind::Fixed(26),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A16,
                kind: PacketLengthKind::Fixed(26),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A19,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A1B,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A1D,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A1F,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A21,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A25,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A2A,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A2E,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A35,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A39,
                kind: PacketLengthKind::Fixed(36),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A3D,
                kind: PacketLengthKind::Fixed(20),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A42,
                kind: PacketLengthKind::Fixed(43),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A46,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A48,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A49,
                kind: PacketLengthKind::Fixed(22),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A4F,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A52,
                kind: PacketLengthKind::Fixed(20),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A54,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A56,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A5A,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A5C,
                kind: PacketLengthKind::Fixed(18),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A5E,
                kind: PacketLengthKind::Fixed(26),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A5F,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A68,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A69,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A6C,
                kind: PacketLengthKind::Fixed(7),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A6E,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A70,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A72,
                kind: PacketLengthKind::Fixed(61),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A74,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A76,
                kind: PacketLengthKind::Fixed(80),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A77,
                kind: PacketLengthKind::Fixed(15),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A7C,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A7F,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A80,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A88,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A8B,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A8C,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A8E,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A8F,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A92,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A94,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A97,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A99,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A9C,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AA1,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AA3,
                kind: PacketLengthKind::Fixed(9),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AA4,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AAA,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AAC,
                kind: PacketLengthKind::Fixed(69),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AAE,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AAF,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AB5,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AB6,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0ABA,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AC0,
                kind: PacketLengthKind::Fixed(26),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AC1,
                kind: PacketLengthKind::Fixed(26),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0ACE,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0ACF,
                kind: PacketLengthKind::Fixed(68),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AD0,
                kind: PacketLengthKind::Fixed(11),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AD5,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AD7,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AD8,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AE6,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AE8,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AEC,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AED,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AEE,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AEF,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AF4,
                kind: PacketLengthKind::Fixed(11),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AF8,
                kind: PacketLengthKind::Fixed(11),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AF9,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AFC,
                kind: PacketLengthKind::Fixed(16),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B01,
                kind: PacketLengthKind::Fixed(56),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B04,
                kind: PacketLengthKind::Fixed(190),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B0F,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B10,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B11,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B12,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B14,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B16,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B19,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B1C,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B1E,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B21,
                kind: PacketLengthKind::Fixed(13),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B22,
                kind: PacketLengthKind::Fixed(5),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B23,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B24,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B28,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B2C,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B34,
                kind: PacketLengthKind::Fixed(50),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B35,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B46,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B48,
                kind: PacketLengthKind::Fixed(18),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B4A,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B4C,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B4F,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B51,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B53,
                kind: PacketLengthKind::Fixed(52),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B57,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B58,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B59,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B5B,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B5C,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B66,
                kind: PacketLengthKind::Fixed(26),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B6D,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B75,
                kind: PacketLengthKind::Fixed(1026),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B80,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B90,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B91,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B93,
                kind: PacketLengthKind::Fixed(12),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B97,
                kind: PacketLengthKind::Fixed(27),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B98,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B9B,
                kind: PacketLengthKind::Fixed(12),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B9C,
                kind: PacketLengthKind::Fixed(16),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B9D,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B9E,
                kind: PacketLengthKind::Fixed(12),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BA0,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BA8,
                kind: PacketLengthKind::Fixed(7),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BAC,
                kind: PacketLengthKind::Fixed(22),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BAD,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BAF,
                kind: PacketLengthKind::Fixed(16),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BB0,
                kind: PacketLengthKind::Fixed(9),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BB1,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BB2,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BB9,
                kind: PacketLengthKind::Fixed(27),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BBD,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BC1,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BC4,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BC6,
                kind: PacketLengthKind::Fixed(9),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BCB,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BCC,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BCD,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BCE,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BCF,
                kind: PacketLengthKind::Fixed(9),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BD0,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BD1,
                kind: PacketLengthKind::Fixed(13),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BD2,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BD3,
                kind: PacketLengthKind::Fixed(13),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BD4,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BD5,
                kind: PacketLengthKind::Fixed(9),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BD6,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BD7,
                kind: PacketLengthKind::Fixed(9),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BD8,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BD9,
                kind: PacketLengthKind::Fixed(51),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BDA,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BDB,
                kind: PacketLengthKind::Fixed(19),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BDC,
                kind: PacketLengthKind::Fixed(18),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BDD,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BDF,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BE0,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BE1,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BE2,
                kind: PacketLengthKind::Fixed(137),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BE3,
                kind: PacketLengthKind::Fixed(34),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BE4,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BE5,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BE6,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BE7,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BE8,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BE9,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BEA,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BEB,
                kind: PacketLengthKind::Fixed(7),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BEC,
                kind: PacketLengthKind::Fixed(7),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BED,
                kind: PacketLengthKind::Fixed(9),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BEE,
                kind: PacketLengthKind::Fixed(5),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BEF,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BF0,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BF1,
                kind: PacketLengthKind::Fixed(18),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BF2,
                kind: PacketLengthKind::Fixed(13),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BF3,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BF4,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BF5,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BF6,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BF7,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BF8,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BF9,
                kind: PacketLengthKind::Fixed(11),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BFA,
                kind: PacketLengthKind::Fixed(9),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BFB,
                kind: PacketLengthKind::Fixed(35),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BFC,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BFD,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BFE,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C00,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C01,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C02,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C03,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C04,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C05,
                kind: PacketLengthKind::Fixed(30),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C06,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C07,
                kind: PacketLengthKind::Fixed(12),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C08,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C09,
                kind: PacketLengthKind::Fixed(116),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C0A,
                kind: PacketLengthKind::Fixed(30),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C0B,
                kind: PacketLengthKind::Fixed(18),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C0D,
                kind: PacketLengthKind::Fixed(167),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C0E,
                kind: PacketLengthKind::Fixed(689),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C0F,
                kind: PacketLengthKind::Fixed(610),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C10,
                kind: PacketLengthKind::Fixed(15),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C11,
                kind: PacketLengthKind::Fixed(11),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C12,
                kind: PacketLengthKind::Fixed(7),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C13,
                kind: PacketLengthKind::Fixed(11),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C14,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C16,
                kind: PacketLengthKind::Fixed(9),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C18,
                kind: PacketLengthKind::Fixed(20),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C19,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C1A,
                kind: PacketLengthKind::Fixed(20),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C1B,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C1E,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C1F,
                kind: PacketLengthKind::Fixed(1000),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C20,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C21,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C22,
                kind: PacketLengthKind::Fixed(12),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C23,
                kind: PacketLengthKind::Fixed(9),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C24,
                kind: PacketLengthKind::Fixed(979),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C25,
                kind: PacketLengthKind::Fixed(12),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C26,
                kind: PacketLengthKind::Fixed(94),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C27,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C28,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C29,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C2A,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C2B,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C2C,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C2D,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C2E,
                kind: PacketLengthKind::Fixed(15),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C2F,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C30,
                kind: PacketLengthKind::Fixed(15),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C31,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C32,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C33,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C34,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C35,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C3D,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C3E,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C3F,
                kind: PacketLengthKind::Fixed(7),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C40,
                kind: PacketLengthKind::Fixed(19),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C41,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C42,
                kind: PacketLengthKind::Fixed(19),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C43,
                kind: PacketLengthKind::Fixed(18),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C44,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x26AC,
                kind: PacketLengthKind::Fixed(23),
                recorded: true,
            },
        ];

        // Verify entries are sorted by packet_id
        let mut i: usize = 1;
        while i < ENTRIES.len() {
            if let (Some(a), Some(b)) = (ENTRIES.get(i.saturating_sub(1)), ENTRIES.get(i)) {
                assert!(a.packet_id < b.packet_id);
            }
            i = i.saturating_add(1);
        }

        Self { entries: ENTRIES }
    }

    /// Looks up packet length info by packet ID.
    pub fn lookup(&self, packet_id: u16) -> PacketLengthInfo {
        let mut left: usize = 0;
        let mut right = self.entries.len();

        while left < right {
            let mid = left.saturating_add(right) / 2;
            let mid_id = self.entries.get(mid).map_or(0, |e| e.packet_id);

            if mid_id < packet_id {
                left = mid.saturating_add(1);
            } else if mid_id > packet_id {
                right = mid;
            } else {
                return PacketLengthInfo {
                    kind: self.entries.get(mid).map_or(PacketLengthKind::Fixed(0), |e| e.kind),
                    recorded: self.entries.get(mid).is_some_and(|e| e.recorded),
                };
            }
        }

        // Not found: return Unknown with default 4-byte minimum
        PacketLengthInfo {
            kind: PacketLengthKind::Unknown,
            recorded: false,
        }
    }

    pub fn fixed_length(&self, packet_id: u16) -> Option<u16> {
        self.lookup(packet_id).kind.fixed_length()
    }

    pub fn is_variable(&self, packet_id: u16) -> bool {
        matches!(self.lookup(packet_id).kind, PacketLengthKind::Variable)
    }

    pub fn is_recorded(&self, packet_id: u16) -> bool {
        self.lookup(packet_id).recorded
    }

    /// Returns all entries in the registry (for testing/inspection).
    pub fn entries(&self) -> &[PacketLengthEntry] {
        self.entries
    }
}

impl Default for C2SPacketLengthRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// S2C (Server to Client) packet length registry for PACKETVER 20260219.
/// Contains 1052 packet IDs from PacketRegistrations.inc + PacketId.h (S2C prefixes).
#[derive(Debug)]
pub struct S2CPacketLengthRegistry {
    entries: &'static [PacketLengthEntry],
}

impl S2CPacketLengthRegistry {
    /// Creates the registry with all known S2C packet lengths.
    /// Data sourced from RODecomp PacketRegistrations.inc + PacketId.h (AC_/HC_/ZC_/SC_ prefixes).
    pub fn new() -> Self {
        const ENTRIES: &[PacketLengthEntry] = &[
            PacketLengthEntry {
                packet_id: 0x0069,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x006A,
                kind: PacketLengthKind::Fixed(23),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x006B,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x006C,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x006D,
                kind: PacketLengthKind::Fixed(157),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x006E,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x006F,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0070,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0071,
                kind: PacketLengthKind::Fixed(28),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0073,
                kind: PacketLengthKind::Fixed(11),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0074,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0075,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0076,
                kind: PacketLengthKind::Fixed(9),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0077,
                kind: PacketLengthKind::Fixed(5),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0078,
                kind: PacketLengthKind::Fixed(55),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0079,
                kind: PacketLengthKind::Fixed(53),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x007A,
                kind: PacketLengthKind::Fixed(58),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x007B,
                kind: PacketLengthKind::Fixed(60),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x007C,
                kind: PacketLengthKind::Fixed(44),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x007F,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0080,
                kind: PacketLengthKind::Fixed(7),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0081,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0083,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0084,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0086,
                kind: PacketLengthKind::Fixed(16),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0087,
                kind: PacketLengthKind::Fixed(12),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0088,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x008A,
                kind: PacketLengthKind::Fixed(29),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x008B,
                kind: PacketLengthKind::Fixed(23),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x008D,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x008E,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0091,
                kind: PacketLengthKind::Fixed(22),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0092,
                kind: PacketLengthKind::Fixed(28),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0093,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0095,
                kind: PacketLengthKind::Fixed(30),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0097,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0098,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x009A,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x009C,
                kind: PacketLengthKind::Fixed(9),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x009D,
                kind: PacketLengthKind::Fixed(19),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x009E,
                kind: PacketLengthKind::Fixed(19),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00A0,
                kind: PacketLengthKind::Fixed(33),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00A1,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00A3,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00A4,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00A5,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00A6,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00A8,
                kind: PacketLengthKind::Fixed(7),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00AA,
                kind: PacketLengthKind::Fixed(9),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00AC,
                kind: PacketLengthKind::Fixed(7),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00AE,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00AF,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00B0,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00B1,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00B3,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00B4,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00B5,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00B6,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00B7,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00BC,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00BD,
                kind: PacketLengthKind::Fixed(44),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00BE,
                kind: PacketLengthKind::Fixed(5),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00C0,
                kind: PacketLengthKind::Fixed(7),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00C2,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00C3,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00C4,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00C6,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00C7,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00CA,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00CB,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00CD,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00D1,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00D2,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00D4,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00D6,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00D7,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00D8,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00DA,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00DB,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00DC,
                kind: PacketLengthKind::Fixed(28),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00DD,
                kind: PacketLengthKind::Fixed(29),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00DF,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00E1,
                kind: PacketLengthKind::Fixed(30),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00E5,
                kind: PacketLengthKind::Fixed(26),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00E7,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00E9,
                kind: PacketLengthKind::Fixed(29),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00EA,
                kind: PacketLengthKind::Fixed(5),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00EC,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00EE,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00F0,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00F1,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00F2,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00F4,
                kind: PacketLengthKind::Fixed(31),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00F6,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00F8,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00FA,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00FB,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00FD,
                kind: PacketLengthKind::Fixed(27),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x00FE,
                kind: PacketLengthKind::Fixed(30),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0101,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0104,
                kind: PacketLengthKind::Fixed(79),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0105,
                kind: PacketLengthKind::Fixed(31),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0106,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0107,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0109,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x010A,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x010B,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x010C,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x010D,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x010E,
                kind: PacketLengthKind::Fixed(11),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x010F,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0110,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0111,
                kind: PacketLengthKind::Fixed(39),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0114,
                kind: PacketLengthKind::Fixed(31),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0115,
                kind: PacketLengthKind::Fixed(35),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0117,
                kind: PacketLengthKind::Fixed(18),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0119,
                kind: PacketLengthKind::Fixed(13),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x011A,
                kind: PacketLengthKind::Fixed(15),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x011C,
                kind: PacketLengthKind::Fixed(68),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x011E,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x011F,
                kind: PacketLengthKind::Fixed(16),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0120,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0121,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0122,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0123,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0124,
                kind: PacketLengthKind::Fixed(31),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0125,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x012B,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x012C,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x012D,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0131,
                kind: PacketLengthKind::Fixed(86),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0132,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0133,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0135,
                kind: PacketLengthKind::Fixed(7),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0136,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0137,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0139,
                kind: PacketLengthKind::Fixed(16),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x013A,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x013B,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x013C,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x013D,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x013E,
                kind: PacketLengthKind::Fixed(24),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0141,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0142,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0144,
                kind: PacketLengthKind::Fixed(23),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0145,
                kind: PacketLengthKind::Fixed(19),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0147,
                kind: PacketLengthKind::Fixed(39),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0148,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x014A,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x014B,
                kind: PacketLengthKind::Fixed(27),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x014C,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x014E,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0150,
                kind: PacketLengthKind::Fixed(110),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0152,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0154,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0156,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x015A,
                kind: PacketLengthKind::Fixed(66),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x015C,
                kind: PacketLengthKind::Fixed(90),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x015E,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x015F,
                kind: PacketLengthKind::Fixed(42),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0160,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0162,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0163,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0164,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0166,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0167,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0169,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x016A,
                kind: PacketLengthKind::Fixed(30),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x016C,
                kind: PacketLengthKind::Fixed(43),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x016D,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x016F,
                kind: PacketLengthKind::Fixed(182),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0171,
                kind: PacketLengthKind::Fixed(30),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0173,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0174,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0176,
                kind: PacketLengthKind::Fixed(106),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0177,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0179,
                kind: PacketLengthKind::Fixed(5),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x017B,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x017D,
                kind: PacketLengthKind::Fixed(7),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x017F,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0181,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0182,
                kind: PacketLengthKind::Fixed(106),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0184,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0185,
                kind: PacketLengthKind::Fixed(34),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0188,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0189,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x018B,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x018C,
                kind: PacketLengthKind::Fixed(29),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x018D,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x018F,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0191,
                kind: PacketLengthKind::Fixed(27),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0192,
                kind: PacketLengthKind::Fixed(24),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0194,
                kind: PacketLengthKind::Fixed(30),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0195,
                kind: PacketLengthKind::Fixed(102),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0196,
                kind: PacketLengthKind::Fixed(9),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0199,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x019A,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x019B,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x019E,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01A0,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01A2,
                kind: PacketLengthKind::Fixed(37),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01A3,
                kind: PacketLengthKind::Fixed(7),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01A4,
                kind: PacketLengthKind::Fixed(11),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01A6,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01AA,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01AB,
                kind: PacketLengthKind::Fixed(12),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01AC,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01AD,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01B0,
                kind: PacketLengthKind::Fixed(11),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01B1,
                kind: PacketLengthKind::Fixed(7),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01B3,
                kind: PacketLengthKind::Fixed(67),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01B4,
                kind: PacketLengthKind::Fixed(12),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01B5,
                kind: PacketLengthKind::Fixed(18),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01B6,
                kind: PacketLengthKind::Fixed(114),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01B8,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01B9,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01BE,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01C1,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01C2,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01C3,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01C4,
                kind: PacketLengthKind::Fixed(32),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01C5,
                kind: PacketLengthKind::Fixed(32),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01C6,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01C7,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01C8,
                kind: PacketLengthKind::Fixed(15),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01C9,
                kind: PacketLengthKind::Fixed(97),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01CC,
                kind: PacketLengthKind::Fixed(9),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01CD,
                kind: PacketLengthKind::Fixed(30),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01CF,
                kind: PacketLengthKind::Fixed(28),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01D0,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01D1,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01D2,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01D3,
                kind: PacketLengthKind::Fixed(35),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01D4,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01D6,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01D7,
                kind: PacketLengthKind::Fixed(15),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01D8,
                kind: PacketLengthKind::Fixed(58),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01D9,
                kind: PacketLengthKind::Fixed(57),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01DA,
                kind: PacketLengthKind::Fixed(64),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01DC,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01DE,
                kind: PacketLengthKind::Fixed(33),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01E0,
                kind: PacketLengthKind::Fixed(30),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01E1,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01E2,
                kind: PacketLengthKind::Fixed(34),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01E4,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01E6,
                kind: PacketLengthKind::Fixed(26),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01E9,
                kind: PacketLengthKind::Fixed(81),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01EA,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01EB,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01EC,
                kind: PacketLengthKind::Fixed(26),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01EE,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01EF,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01F0,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01F1,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01F2,
                kind: PacketLengthKind::Fixed(20),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01F3,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01F4,
                kind: PacketLengthKind::Fixed(32),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01F5,
                kind: PacketLengthKind::Fixed(9),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01F6,
                kind: PacketLengthKind::Fixed(34),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01F8,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01FC,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01FE,
                kind: PacketLengthKind::Fixed(5),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x01FF,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0201,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0205,
                kind: PacketLengthKind::Fixed(26),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0206,
                kind: PacketLengthKind::Fixed(35),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0207,
                kind: PacketLengthKind::Fixed(34),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0209,
                kind: PacketLengthKind::Fixed(36),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x020A,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x020D,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x020E,
                kind: PacketLengthKind::Fixed(32),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0214,
                kind: PacketLengthKind::Fixed(42),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0215,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0216,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0219,
                kind: PacketLengthKind::Fixed(282),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x021A,
                kind: PacketLengthKind::Fixed(282),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x021B,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x021C,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x021E,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x021F,
                kind: PacketLengthKind::Fixed(66),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0220,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0221,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0223,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0224,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0226,
                kind: PacketLengthKind::Fixed(282),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0227,
                kind: PacketLengthKind::Fixed(18),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0229,
                kind: PacketLengthKind::Fixed(15),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x022A,
                kind: PacketLengthKind::Fixed(62),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x022B,
                kind: PacketLengthKind::Fixed(61),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x022C,
                kind: PacketLengthKind::Fixed(69),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x022E,
                kind: PacketLengthKind::Fixed(73),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x022F,
                kind: PacketLengthKind::Fixed(7),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0230,
                kind: PacketLengthKind::Fixed(12),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0235,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0236,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0238,
                kind: PacketLengthKind::Fixed(282),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0239,
                kind: PacketLengthKind::Fixed(11),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x023A,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x023C,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x023D,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x023E,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0240,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0242,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0245,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0249,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x024A,
                kind: PacketLengthKind::Fixed(70),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0250,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0252,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0253,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0255,
                kind: PacketLengthKind::Fixed(5),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0256,
                kind: PacketLengthKind::Fixed(5),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0257,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0259,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x025A,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x025E,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x025F,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0260,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0261,
                kind: PacketLengthKind::Fixed(11),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0262,
                kind: PacketLengthKind::Fixed(11),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0263,
                kind: PacketLengthKind::Fixed(11),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0267,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0268,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0269,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x026A,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x026B,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x026C,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x026D,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x026F,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0270,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0272,
                kind: PacketLengthKind::Fixed(44),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0274,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0276,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0278,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x027A,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x027B,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x027D,
                kind: PacketLengthKind::Fixed(62),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x027E,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0280,
                kind: PacketLengthKind::Fixed(12),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0282,
                kind: PacketLengthKind::Fixed(284),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0283,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0284,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0285,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0287,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0289,
                kind: PacketLengthKind::Fixed(12),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x028A,
                kind: PacketLengthKind::Fixed(18),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x028B,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x028E,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0290,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0291,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0293,
                kind: PacketLengthKind::Fixed(70),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0294,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0295,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0296,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0297,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0298,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0299,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x029A,
                kind: PacketLengthKind::Fixed(37),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x029B,
                kind: PacketLengthKind::Fixed(80),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x029C,
                kind: PacketLengthKind::Fixed(66),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x029D,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x029E,
                kind: PacketLengthKind::Fixed(11),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02A2,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02A6,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02AA,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02AC,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02AD,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02B1,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02B2,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02B3,
                kind: PacketLengthKind::Fixed(107),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02B4,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02B5,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02B7,
                kind: PacketLengthKind::Fixed(7),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02B8,
                kind: PacketLengthKind::Fixed(32),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02B9,
                kind: PacketLengthKind::Fixed(191),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02BB,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02BC,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02BD,
                kind: PacketLengthKind::Fixed(8),
                recorded: false,
            },
            PacketLengthEntry {
                packet_id: 0x02BF,
                kind: PacketLengthKind::Fixed(12),
                recorded: false,
            },
            PacketLengthEntry {
                packet_id: 0x02C1,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02C2,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02C5,
                kind: PacketLengthKind::Fixed(30),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02C6,
                kind: PacketLengthKind::Fixed(30),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02C9,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02CA,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02CB,
                kind: PacketLengthKind::Fixed(65),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02CC,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02CD,
                kind: PacketLengthKind::Fixed(71),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02CE,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02D0,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02D1,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02D2,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02D3,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02D4,
                kind: PacketLengthKind::Fixed(39),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02D5,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02D7,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02D9,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02DA,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02DC,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02DD,
                kind: PacketLengthKind::Fixed(32),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02DE,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02DF,
                kind: PacketLengthKind::Fixed(36),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02E0,
                kind: PacketLengthKind::Fixed(34),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02E1,
                kind: PacketLengthKind::Fixed(33),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02E7,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02E8,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02E9,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02EA,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02EB,
                kind: PacketLengthKind::Fixed(13),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02EC,
                kind: PacketLengthKind::Fixed(71),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02ED,
                kind: PacketLengthKind::Fixed(63),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02EE,
                kind: PacketLengthKind::Fixed(64),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02EF,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02F0,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02F2,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02F4,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02F5,
                kind: PacketLengthKind::Fixed(7),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02F7,
                kind: PacketLengthKind::Fixed(47),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02F8,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02F9,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02FB,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x02FC,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x035D,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x03DD,
                kind: PacketLengthKind::Fixed(18),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x043D,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x043E,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x043F,
                kind: PacketLengthKind::Fixed(25),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0440,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0441,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0442,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0444,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0446,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0448,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0449,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x07D8,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x07D9,
                kind: PacketLengthKind::Fixed(268),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x07DB,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x07DD,
                kind: PacketLengthKind::Fixed(54),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x07DF,
                kind: PacketLengthKind::Fixed(54),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x07E0,
                kind: PacketLengthKind::Fixed(58),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x07E1,
                kind: PacketLengthKind::Fixed(15),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x07E2,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x07E3,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x07E6,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x07E8,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x07E9,
                kind: PacketLengthKind::Fixed(5),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x07EB,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x07ED,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x07EF,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x07F1,
                kind: PacketLengthKind::Fixed(18),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x07F2,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x07F3,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x07F4,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x07F6,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x07F7,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x07F8,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x07F9,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x07FA,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x07FB,
                kind: PacketLengthKind::Fixed(25),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x07FC,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x07FD,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x07FE,
                kind: PacketLengthKind::Fixed(26),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0800,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0803,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0805,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0807,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0809,
                kind: PacketLengthKind::Fixed(50),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x080A,
                kind: PacketLengthKind::Fixed(18),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x080B,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x080D,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x080E,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x080F,
                kind: PacketLengthKind::Fixed(30),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0810,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0812,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0813,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0814,
                kind: PacketLengthKind::Fixed(86),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0816,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0818,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x081A,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x081B,
                kind: PacketLengthKind::Fixed(12),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x081C,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x081D,
                kind: PacketLengthKind::Fixed(22),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x081E,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x081F,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0820,
                kind: PacketLengthKind::Fixed(11),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0821,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0823,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0824,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0828,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x082A,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x082C,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x082D,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0836,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0837,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0839,
                kind: PacketLengthKind::Fixed(66),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x083A,
                kind: PacketLengthKind::Fixed(5),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x083D,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x083E,
                kind: PacketLengthKind::Fixed(26),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0840,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0845,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0847,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0849,
                kind: PacketLengthKind::Fixed(16),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x084B,
                kind: PacketLengthKind::Fixed(21),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0851,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0853,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0855,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0856,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0857,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0858,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0859,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x085A,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x085B,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x085C,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x085D,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x085E,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x085F,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0860,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0861,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0862,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0863,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0864,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0865,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0866,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0867,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0868,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0869,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x086A,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x086B,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x086C,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x086D,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x086E,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x086F,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0870,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0871,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0872,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0873,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0874,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0875,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0876,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0877,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0878,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0879,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x087A,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x087B,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x087C,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x087D,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x087E,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x087F,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0880,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0881,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0882,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0883,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08AF,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08B1,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08B2,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08B3,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08B4,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08B6,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08B9,
                kind: PacketLengthKind::Fixed(12),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08BB,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08BD,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08BF,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08C0,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08C4,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08C6,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08C7,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08C8,
                kind: PacketLengthKind::Fixed(34),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08CA,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08CB,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08CD,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08CE,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08CF,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08D0,
                kind: PacketLengthKind::Fixed(9),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08D1,
                kind: PacketLengthKind::Fixed(7),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08D2,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08D3,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08D5,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08D6,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08D8,
                kind: PacketLengthKind::Fixed(27),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08D9,
                kind: PacketLengthKind::Fixed(30),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08DB,
                kind: PacketLengthKind::Fixed(27),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08DC,
                kind: PacketLengthKind::Fixed(26),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08DE,
                kind: PacketLengthKind::Fixed(27),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08DF,
                kind: PacketLengthKind::Fixed(50),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08E1,
                kind: PacketLengthKind::Fixed(51),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08E2,
                kind: PacketLengthKind::Fixed(27),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08E3,
                kind: PacketLengthKind::Fixed(157),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08E4,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08FE,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x08FF,
                kind: PacketLengthKind::Fixed(24),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0900,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0901,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0902,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0903,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0904,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0905,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0906,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0908,
                kind: PacketLengthKind::Fixed(5),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x090D,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x090E,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x090F,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0911,
                kind: PacketLengthKind::Fixed(30),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0913,
                kind: PacketLengthKind::Fixed(30),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0914,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0915,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0917,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0918,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0919,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x091A,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x091B,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x091C,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x091D,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x091E,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x091F,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0920,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0921,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0922,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0923,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0924,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0925,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0926,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0927,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0928,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0929,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x092A,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x092B,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x092C,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x092D,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x092E,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x092F,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0930,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0931,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0932,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0933,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0934,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0935,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0936,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0937,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0938,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0939,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x093A,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x093B,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x093C,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x093D,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x093E,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x093F,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0940,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x096B,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x096C,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x096D,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x096F,
                kind: PacketLengthKind::Fixed(7),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0971,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0972,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0973,
                kind: PacketLengthKind::Fixed(7),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0975,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0976,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0977,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0979,
                kind: PacketLengthKind::Fixed(50),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x097A,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x097B,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x097D,
                kind: PacketLengthKind::Fixed(288),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x097E,
                kind: PacketLengthKind::Fixed(12),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x097F,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0981,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0982,
                kind: PacketLengthKind::Fixed(7),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0983,
                kind: PacketLengthKind::Fixed(29),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0984,
                kind: PacketLengthKind::Fixed(28),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0985,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0986,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0988,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0989,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x098A,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x098B,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x098E,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0990,
                kind: PacketLengthKind::Fixed(41),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0991,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0992,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0993,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0994,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0995,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0996,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0997,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0999,
                kind: PacketLengthKind::Fixed(11),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x099A,
                kind: PacketLengthKind::Fixed(9),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x099B,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x099D,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x099E,
                kind: PacketLengthKind::Fixed(12),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x099F,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09A0,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09A2,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09A4,
                kind: PacketLengthKind::Fixed(18),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09A5,
                kind: PacketLengthKind::Fixed(7),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09A6,
                kind: PacketLengthKind::Fixed(12),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09A8,
                kind: PacketLengthKind::Fixed(16),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09AA,
                kind: PacketLengthKind::Fixed(16),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09AD,
                kind: PacketLengthKind::Fixed(12),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09AF,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09B1,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09B2,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09B3,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09B5,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09B7,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09B9,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09BB,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09BD,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09BF,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09C1,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09C2,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09C4,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09C5,
                kind: PacketLengthKind::Fixed(1042),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09C6,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09C7,
                kind: PacketLengthKind::Fixed(18),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09C9,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09CA,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09CB,
                kind: PacketLengthKind::Fixed(17),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09CC,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09CD,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09CF,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09D1,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09D2,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09D3,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09D5,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09D7,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09DA,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09DB,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09DC,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09DD,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09DE,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09DF,
                kind: PacketLengthKind::Fixed(7),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09E0,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09E5,
                kind: PacketLengthKind::Fixed(18),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09E6,
                kind: PacketLengthKind::Fixed(24),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09E7,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09EB,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09ED,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09F0,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09F2,
                kind: PacketLengthKind::Fixed(12),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09F4,
                kind: PacketLengthKind::Fixed(12),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09F6,
                kind: PacketLengthKind::Fixed(11),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09F7,
                kind: PacketLengthKind::Fixed(77),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09F8,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09F9,
                kind: PacketLengthKind::Fixed(143),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09FA,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09FC,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09FD,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09FE,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x09FF,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A00,
                kind: PacketLengthKind::Fixed(269),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A02,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A05,
                kind: PacketLengthKind::Fixed(63),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A07,
                kind: PacketLengthKind::Fixed(9),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A09,
                kind: PacketLengthKind::Fixed(55),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A0A,
                kind: PacketLengthKind::Fixed(57),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A0B,
                kind: PacketLengthKind::Fixed(57),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A0C,
                kind: PacketLengthKind::Fixed(66),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A0D,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A0E,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A0F,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A10,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A11,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A12,
                kind: PacketLengthKind::Fixed(27),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A14,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A15,
                kind: PacketLengthKind::Fixed(12),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A17,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A18,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A1A,
                kind: PacketLengthKind::Fixed(25),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A1C,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A1E,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A20,
                kind: PacketLengthKind::Fixed(23),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A22,
                kind: PacketLengthKind::Fixed(7),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A23,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A24,
                kind: PacketLengthKind::Fixed(66),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A26,
                kind: PacketLengthKind::Fixed(7),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A27,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A28,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A29,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A2B,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A2C,
                kind: PacketLengthKind::Fixed(12),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A2D,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A2F,
                kind: PacketLengthKind::Fixed(7),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A30,
                kind: PacketLengthKind::Fixed(106),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A31,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A32,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A33,
                kind: PacketLengthKind::Fixed(7),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A34,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A36,
                kind: PacketLengthKind::Fixed(7),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A37,
                kind: PacketLengthKind::Fixed(69),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A38,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A3A,
                kind: PacketLengthKind::Fixed(12),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A3B,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A3C,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A3E,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A3F,
                kind: PacketLengthKind::Fixed(11),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A40,
                kind: PacketLengthKind::Fixed(11),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A41,
                kind: PacketLengthKind::Fixed(18),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A43,
                kind: PacketLengthKind::Fixed(85),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A44,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A47,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A4A,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A4B,
                kind: PacketLengthKind::Fixed(22),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A4C,
                kind: PacketLengthKind::Fixed(28),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A4D,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A4E,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A50,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A51,
                kind: PacketLengthKind::Fixed(34),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A53,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A55,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A57,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A58,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A59,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A5B,
                kind: PacketLengthKind::Fixed(7),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A5D,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A60,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A6A,
                kind: PacketLengthKind::Fixed(12),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A6B,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A6D,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A6F,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A71,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A73,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A78,
                kind: PacketLengthKind::Fixed(15),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A79,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A7B,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A7D,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A7E,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A81,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A82,
                kind: PacketLengthKind::Fixed(46),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A83,
                kind: PacketLengthKind::Fixed(46),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A84,
                kind: PacketLengthKind::Fixed(94),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A85,
                kind: PacketLengthKind::Fixed(82),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A86,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A87,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A89,
                kind: PacketLengthKind::Fixed(61),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A8A,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A8D,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A90,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A91,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A93,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A95,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A96,
                kind: PacketLengthKind::Fixed(61),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A98,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A9A,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A9B,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A9D,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A9E,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0A9F,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AA0,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AA2,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AA5,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AA6,
                kind: PacketLengthKind::Fixed(36),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AA7,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AA8,
                kind: PacketLengthKind::Fixed(5),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AA9,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AAB,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AAD,
                kind: PacketLengthKind::Fixed(51),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AB0,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AB1,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AB2,
                kind: PacketLengthKind::Fixed(7),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AB3,
                kind: PacketLengthKind::Fixed(19),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AB4,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AB7,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AB8,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AB9,
                kind: PacketLengthKind::Fixed(47),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0ABB,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0ABC,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0ABD,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0ABE,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0ABF,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AC2,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AC3,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AC4,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AC5,
                kind: PacketLengthKind::Fixed(156),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AC6,
                kind: PacketLengthKind::Fixed(156),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AC7,
                kind: PacketLengthKind::Fixed(156),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AC8,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AC9,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0ACA,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0ACB,
                kind: PacketLengthKind::Fixed(12),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0ACC,
                kind: PacketLengthKind::Fixed(18),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0ACD,
                kind: PacketLengthKind::Fixed(23),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AD1,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AD2,
                kind: PacketLengthKind::Fixed(30),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AD3,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AD4,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AD6,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AD9,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0ADA,
                kind: PacketLengthKind::Fixed(32),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0ADB,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0ADC,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0ADD,
                kind: PacketLengthKind::Fixed(24),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0ADE,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0ADF,
                kind: PacketLengthKind::Fixed(58),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AE0,
                kind: PacketLengthKind::Fixed(30),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AE1,
                kind: PacketLengthKind::Fixed(28),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AE2,
                kind: PacketLengthKind::Fixed(7),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AE3,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AE4,
                kind: PacketLengthKind::Fixed(89),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AE5,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AE7,
                kind: PacketLengthKind::Fixed(38),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AE9,
                kind: PacketLengthKind::Fixed(13),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AF0,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AF1,
                kind: PacketLengthKind::Fixed(102),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AF2,
                kind: PacketLengthKind::Fixed(40),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AF3,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AF5,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AF6,
                kind: PacketLengthKind::Fixed(88),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AF7,
                kind: PacketLengthKind::Fixed(32),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AFA,
                kind: PacketLengthKind::Fixed(58),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AFB,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AFD,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AFE,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0AFF,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B00,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B02,
                kind: PacketLengthKind::Fixed(26),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B03,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B05,
                kind: PacketLengthKind::Fixed(63),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B07,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B08,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B09,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B0A,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B0B,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B0C,
                kind: PacketLengthKind::Fixed(155),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B0D,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B0E,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B13,
                kind: PacketLengthKind::Fixed(48),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B15,
                kind: PacketLengthKind::Fixed(7),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B17,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B18,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B1A,
                kind: PacketLengthKind::Fixed(29),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B1B,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B1D,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B1F,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B20,
                kind: PacketLengthKind::Fixed(271),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B25,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B27,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B2B,
                kind: PacketLengthKind::Fixed(11),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B2D,
                kind: PacketLengthKind::Fixed(11),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B2E,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B2F,
                kind: PacketLengthKind::Fixed(73),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B30,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B31,
                kind: PacketLengthKind::Fixed(17),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B32,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B33,
                kind: PacketLengthKind::Fixed(17),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B36,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B37,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B39,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B3C,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B3D,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B3E,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B3F,
                kind: PacketLengthKind::Fixed(64),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B40,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B41,
                kind: PacketLengthKind::Fixed(70),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B42,
                kind: PacketLengthKind::Fixed(62),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B43,
                kind: PacketLengthKind::Fixed(48),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B44,
                kind: PacketLengthKind::Fixed(58),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B45,
                kind: PacketLengthKind::Fixed(58),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B47,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B49,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B4B,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B4D,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B4E,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B50,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B52,
                kind: PacketLengthKind::Fixed(2),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B54,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B55,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B56,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B5A,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B5D,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B5E,
                kind: PacketLengthKind::Fixed(33),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B5F,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B60,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B61,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B62,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B63,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B64,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B65,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B67,
                kind: PacketLengthKind::Fixed(33),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B68,
                kind: PacketLengthKind::Fixed(12),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B69,
                kind: PacketLengthKind::Fixed(18),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B6A,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B6B,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B6C,
                kind: PacketLengthKind::Fixed(12),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B6E,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B6F,
                kind: PacketLengthKind::Fixed(177),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B70,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B71,
                kind: PacketLengthKind::Fixed(177),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B72,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B73,
                kind: PacketLengthKind::Fixed(8),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B74,
                kind: PacketLengthKind::Fixed(1026),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B76,
                kind: PacketLengthKind::Fixed(77),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B77,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B78,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B79,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B7A,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B7B,
                kind: PacketLengthKind::Fixed(118),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B7C,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B7D,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B7E,
                kind: PacketLengthKind::Fixed(60),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B7F,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B8C,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B8D,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B8E,
                kind: PacketLengthKind::Fixed(18),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B8F,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B92,
                kind: PacketLengthKind::Fixed(5),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B94,
                kind: PacketLengthKind::Fixed(14),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B95,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B96,
                kind: PacketLengthKind::Fixed(26),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B99,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B9A,
                kind: PacketLengthKind::Fixed(11),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0B9F,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BA1,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BA2,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BA3,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BA4,
                kind: PacketLengthKind::Fixed(85),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BA5,
                kind: PacketLengthKind::Fixed(12),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BA6,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BA7,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BA9,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BAA,
                kind: PacketLengthKind::Fixed(22),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BAB,
                kind: PacketLengthKind::Fixed(22),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BAE,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BB3,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BB4,
                kind: PacketLengthKind::Fixed(31),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BB5,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BB6,
                kind: PacketLengthKind::Fixed(18),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BB7,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BB8,
                kind: PacketLengthKind::Fixed(16),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BBA,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BBB,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BBC,
                kind: PacketLengthKind::Fixed(22),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BBE,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BBF,
                kind: PacketLengthKind::Fixed(12),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BC0,
                kind: PacketLengthKind::Fixed(3),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BC2,
                kind: PacketLengthKind::Fixed(5),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BC3,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BC5,
                kind: PacketLengthKind::Fixed(7),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BC7,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BC8,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BC9,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BCA,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BDE,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0BFF,
                kind: PacketLengthKind::Fixed(24),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C0C,
                kind: PacketLengthKind::Fixed(4),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C15,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C17,
                kind: PacketLengthKind::Fixed(10),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C1C,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C1D,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C36,
                kind: PacketLengthKind::Fixed(12),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C37,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C38,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C39,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C3A,
                kind: PacketLengthKind::Variable,
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C3B,
                kind: PacketLengthKind::Fixed(33),
                recorded: true,
            },
            PacketLengthEntry {
                packet_id: 0x0C3C,
                kind: PacketLengthKind::Fixed(6),
                recorded: true,
            },
        ];

        // Verify entries are sorted by packet_id
        let mut i: usize = 1;
        while i < ENTRIES.len() {
            if let (Some(a), Some(b)) = (ENTRIES.get(i.saturating_sub(1)), ENTRIES.get(i)) {
                assert!(a.packet_id < b.packet_id);
            }
            i = i.saturating_add(1);
        }

        Self { entries: ENTRIES }
    }

    /// Looks up packet length info by packet ID.
    pub fn lookup(&self, packet_id: u16) -> PacketLengthInfo {
        let mut left: usize = 0;
        let mut right = self.entries.len();

        while left < right {
            let mid = left.saturating_add(right) / 2;
            let mid_id = self.entries.get(mid).map_or(0, |e| e.packet_id);

            if mid_id < packet_id {
                left = mid.saturating_add(1);
            } else if mid_id > packet_id {
                right = mid;
            } else {
                return PacketLengthInfo {
                    kind: self.entries.get(mid).map_or(PacketLengthKind::Fixed(0), |e| e.kind),
                    recorded: self.entries.get(mid).is_some_and(|e| e.recorded),
                };
            }
        }

        // Not found: return Unknown with default 4-byte minimum
        PacketLengthInfo {
            kind: PacketLengthKind::Unknown,
            recorded: false,
        }
    }

    pub fn fixed_length(&self, packet_id: u16) -> Option<u16> {
        self.lookup(packet_id).kind.fixed_length()
    }

    pub fn is_variable(&self, packet_id: u16) -> bool {
        matches!(self.lookup(packet_id).kind, PacketLengthKind::Variable)
    }

    pub fn is_recorded(&self, packet_id: u16) -> bool {
        self.lookup(packet_id).recorded
    }

    /// Returns all entries in the registry (for testing/inspection).
    pub fn entries(&self) -> &[PacketLengthEntry] {
        self.entries
    }
}

impl Default for S2CPacketLengthRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// Trait for packet length lookup to allow generic decode/encode over both registries.
pub trait PacketLengthLookup {
    fn lookup(&self, packet_id: u16) -> PacketLengthInfo;
}

impl PacketLengthLookup for C2SPacketLengthRegistry {
    fn lookup(&self, packet_id: u16) -> PacketLengthInfo {
        self.lookup(packet_id)
    }
}

impl PacketLengthLookup for S2CPacketLengthRegistry {
    fn lookup(&self, packet_id: u16) -> PacketLengthInfo {
        self.lookup(packet_id)
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation
)]
mod tests {
    use super::*;

    #[test]
    fn c2s_registry_creation() {
        let reg = C2SPacketLengthRegistry::new();
        assert_eq!(reg.entries.len(), 695);
        // Test a few known C2S packets - values from PacketRegistrations.inc
        assert_eq!(reg.fixed_length(0x0064), Some(55)); // CA_LOGIN: {0, 55, 55, 100}
        assert_eq!(reg.fixed_length(0x0085), Some(10)); // CZ_REQUEST_MOVE: {0, 10, 10, 133}
        assert_eq!(reg.fixed_length(0x0067), Some(37)); // CH_MAKE_CHAR: {0, 37, 37, 103}
        assert!(reg.is_recorded(0x0064)); // CA_LOGIN
    }

    #[test]
    fn s2c_registry_creation() {
        let reg = S2CPacketLengthRegistry::new();
        assert_eq!(reg.entries.len(), 1052);
        // Test a few known S2C packets - values from PacketRegistrations.inc
        assert!(reg.is_variable(0x0069)); // AC_ACCEPT_LOGIN: {0, 47, -1, 105} -> variable length
        assert_eq!(reg.fixed_length(0x0086), Some(16)); // ZC_NOTIFY_MOVE: {1, 16, 16, 134}
        assert_eq!(reg.fixed_length(0x0077), Some(5)); // ZC_NOTIFY_INITCHAR: {1, 5, 5, 119}
    }

    #[test]
    fn c2s_srcryptor2_packets() {
        let reg = C2SPacketLengthRegistry::new();
        // CZ_SRCRYPTOR2_START (0x02BE): fixed 2 bytes — manual addition, not in .inc
        assert_eq!(reg.fixed_length(0x02BE), Some(2));
        assert!(!reg.is_recorded(0x02BE)); // not from PacketRegistrations.inc
                                           // CZ_SRPACKETR2_START (0x02C0): fixed 4 bytes — manual addition, not in .inc
        assert_eq!(reg.fixed_length(0x02C0), Some(4));
        assert!(!reg.is_recorded(0x02C0));
    }

    #[test]
    fn s2c_srcryptor2_packets() {
        let reg = S2CPacketLengthRegistry::new();
        // ZC_SRCRYPTOR2_INIT (0x02BD): fixed 8 bytes — manual addition, not in .inc
        assert_eq!(reg.fixed_length(0x02BD), Some(8));
        assert!(!reg.is_recorded(0x02BD));
        // ZC_SRPACKETR2_INIT (0x02BF): fixed 12 bytes — manual addition, not in .inc
        assert_eq!(reg.fixed_length(0x02BF), Some(12));
        assert!(!reg.is_recorded(0x02BF));
    }

    #[test]
    fn c2s_s2c_disjoint_packet_ids() {
        let c2s = C2SPacketLengthRegistry::new();
        let s2c = S2CPacketLengthRegistry::new();
        let c2s_ids: std::collections::HashSet<u16> = c2s.entries.iter().map(|e| e.packet_id).collect();
        let s2c_ids: std::collections::HashSet<u16> = s2c.entries.iter().map(|e| e.packet_id).collect();
        // No overlapping IDs between C2S and S2C
        let intersection: Vec<_> = c2s_ids.intersection(&s2c_ids).collect();
        assert!(
            intersection.is_empty(),
            "C2S and S2C share packet IDs: {:?}",
            intersection
        );
    }

    #[test]
    fn c2s_unique_packet_ids() {
        let reg = C2SPacketLengthRegistry::new();
        let ids: Vec<u16> = reg.entries.iter().map(|e| e.packet_id).collect();
        let mut unique_ids = ids.clone();
        unique_ids.sort_unstable();
        unique_ids.dedup();
        assert_eq!(ids.len(), unique_ids.len(), "C2S has duplicate packet IDs");
    }

    #[test]
    fn s2c_unique_packet_ids() {
        let reg = S2CPacketLengthRegistry::new();
        let ids: Vec<u16> = reg.entries.iter().map(|e| e.packet_id).collect();
        let mut unique_ids = ids.clone();
        unique_ids.sort_unstable();
        unique_ids.dedup();
        assert_eq!(ids.len(), unique_ids.len(), "S2C has duplicate packet IDs");
    }

    #[test]
    fn total_entry_count_matches_registrations() {
        let c2s = C2SPacketLengthRegistry::new();
        let s2c = S2CPacketLengthRegistry::new();
        // Total from PacketRegistrations.inc: 1744 entries + 4 SRPacketR2 = 1748
        // But actual unique entries: C2S=695, S2C=1052, Total=1747
        assert_eq!(c2s.entries.len() + s2c.entries.len(), 1747);
    }

    #[test]
    fn unknown_packet_returns_unknown() {
        let c2s = C2SPacketLengthRegistry::new();
        let s2c = S2CPacketLengthRegistry::new();
        let info = c2s.lookup(0xFFFF);
        assert_eq!(info.kind, PacketLengthKind::Unknown);
        assert!(!info.recorded);
        let info = s2c.lookup(0xFFFF);
        assert_eq!(info.kind, PacketLengthKind::Unknown);
        assert!(!info.recorded);
    }

    #[test]
    fn binary_search_correctness() {
        let c2s = C2SPacketLengthRegistry::new();
        let s2c = S2CPacketLengthRegistry::new();
        // Test packets at beginning, middle, end for C2S
        assert_eq!(c2s.fixed_length(0x0064), Some(55));
        assert_eq!(c2s.fixed_length(0x0085), Some(10));
        assert_eq!(c2s.fixed_length(0x02BE), Some(2));
        assert_eq!(c2s.fixed_length(0x02C0), Some(4));
        // Test packets at beginning, middle, end for S2C
        assert!(s2c.is_variable(0x0069));
        assert_eq!(s2c.fixed_length(0x0086), Some(16));
        assert_eq!(s2c.fixed_length(0x02BD), Some(8));
        assert_eq!(s2c.fixed_length(0x02BF), Some(12));
    }
}
