// Auto-generated from vendor/rodecomp-ref/Source/Network/Packets/PacketId.h
// DO NOT EDIT MANUALLY

use crate::PacketLengthKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u16)]
pub enum S2cPacketId {
    AcAcceptLogin = 0x0069,
    AcRefuseLogin = 0x006A,
    HcAcceptEnter = 0x006B,
    HcAcceptMakechar = 0x006D,
    HcNotifyZonesvr = 0x0071,
    ZcAcceptEnter = 0x0073,
    ZcNotifyMove = 0x0086,
    ZcNotifyChat = 0x008D,
    ZcAid = 0x0283,
    ZcItemPickupAck = 0x00A0,
    ZcItemEntry = 0x009D,
    ZcItemFallEntry = 0x009E,
    ZcItemDisappear = 0x00A1,
}

impl S2cPacketId {
    pub const fn packet_id(self) -> u16 {
        self as u16
    }

    pub const fn length_kind(self) -> PacketLengthKind {
        match self {
            Self::AcAcceptLogin => PacketLengthKind::Variable,
            Self::AcRefuseLogin => PacketLengthKind::Fixed(23),
            Self::HcAcceptEnter => PacketLengthKind::Fixed(11),
            Self::HcAcceptMakechar => PacketLengthKind::Fixed(157),
            Self::HcNotifyZonesvr => PacketLengthKind::Fixed(28),
            Self::ZcAcceptEnter => PacketLengthKind::Fixed(11),
            Self::ZcNotifyMove => PacketLengthKind::Fixed(16),
            Self::ZcNotifyChat => PacketLengthKind::Variable,
            Self::ZcAid => PacketLengthKind::Fixed(6),
            Self::ZcItemPickupAck => PacketLengthKind::Fixed(30),
            Self::ZcItemEntry => PacketLengthKind::Fixed(19),
            Self::ZcItemFallEntry => PacketLengthKind::Fixed(19),
            Self::ZcItemDisappear => PacketLengthKind::Fixed(6),
        }
    }
}
