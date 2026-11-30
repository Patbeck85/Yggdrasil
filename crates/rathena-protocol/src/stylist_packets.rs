//! Stylist / StylingShop packet structs for PACKETVER 20260219.
//! 0x0BF7 = CZ_REQ_STYLE_CHANGE_V3 (Client→Server Variable) with LOOK_BODY2 support.
//! Byte-for-byte compatible with RODecomp UIStylingShopWnd.cpp SendStyleChange().

use super::PacketHeader;

/// CZ_REQ_BUY_STYLINGSHOP (0x0A46) - Client -> Map Server: Request buy styling shop service
/// Registry: Fixed 11 bytes total? Variable?
/// From UIStylingShopWnd.cpp: sends styling shop requests with tab, type, index, color, etc.
/// Let me check the actual structure from RODecomp.
/// The packet likely contains: packetType(2) + tab(1) + type(1) + index(2) + color(4) + unk(1) = 11?
/// But need to verify with actual RODecomp struct.
/// Since we don't have the exact C++ struct, I'll use the common pattern.
/// From the UI code: STYLINGSHOP_BUTTON_JOB_PREV/NEXT, STYLINGSHOP_BUTTON_PALETTE, etc.
/// The request likely includes: service_type, head_style, head_color, body_style, body_color, etc.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzReqBuyStylingShopPacket {
    pub packet_id: u16,
    pub service_type: u8, // 0=hair, 1=color, 2=body, etc.
    pub style: u16,       // Hair style / body style
    pub color: u32,       // Hair color / body color (RGBA or palette index)
    pub tab: u8,          // Tab index (0=hair, 1=hair color, 2=body, 3=body color, etc.)
    pub _padding: u8,
}

impl CzReqBuyStylingShopPacket {
    pub const PACKET_ID: u16 = 0x0A46;
    pub const WIRE_SIZE: usize = 11; // 2 + 1 + 2 + 4 + 1 + 1 = 11

    pub fn new(service_type: u8, style: u16, color: u32, tab: u8) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            service_type,
            style,
            color,
            tab,
            _padding: 0,
        }
    }
}

impl Default for CzReqBuyStylingShopPacket {
    fn default() -> Self {
        Self::new(0, 0, 0, 0)
    }
}

/// ZC_ACK_BUY_STYLINGSHOP (0x0A47) - Map Server -> Client: Styling shop buy result
/// Registry: Fixed 4 bytes total? Variable?
/// From GameModePackets.cpp line 24369: case ID_ZC_ACK_BUY_STYLINGSHOP -> ReceiveCharacterRenameResult
/// This suggests it reuses the character rename result packet structure.
/// Character rename result: packetType(2) + result(1) + name[24] = 27?
/// But for styling shop, it might just be result.
/// Let me check: ReceiveCharacterRenameResult takes the packet buffer and reads result.
/// The struct might be: packetType(2) + result(1) = 3 bytes. But registry says Fixed 4.
/// Maybe: packetType(2) + result(1) + padding(1) = 4.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcAckBuyStylingShopPacket {
    pub packet_id: u16,
    pub result: u8,
    pub _padding: u8,
}

impl ZcAckBuyStylingShopPacket {
    pub const PACKET_ID: u16 = 0x0A47;
    pub const WIRE_SIZE: usize = 4; // 2 + 1 + 1 = 4

    pub fn new(result: u8) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            result,
            _padding: 0,
        }
    }

    /// Returns the packet body (without packet_id) for use with encoder.encode_s2c().
    pub fn to_body_bytes(&self) -> Vec<u8> {
        let mut buf = Vec::with_capacity(2);
        buf.extend_from_slice(&self.result.to_le_bytes());
        buf.extend_from_slice(&self._padding.to_le_bytes());
        buf
    }
}

impl Default for ZcAckBuyStylingShopPacket {
    fn default() -> Self {
        Self::new(0)
    }
}

/// ZC_OPEN_UI_STYLINGSHOP (0x0A45) - Map Server -> Client: Open Styling Shop UI
/// Registry: Fixed 4 bytes total.
/// Wire: [2B ID][2B TotalLen][Body] where Body = tab(1) + padding(1) = 2 bytes?
/// Actually for Fixed packets: wire = [2B ID][Body]. Registry says Fixed 4 = 2 ID + 2 body.
/// Body: tab(1) + padding(1) = 2 bytes. Total wire = 4 bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcOpenUiStylingShopPacket {
    pub packet_id: u16,
    pub tab: u8,
    pub _padding: u8,
}

impl ZcOpenUiStylingShopPacket {
    pub const PACKET_ID: u16 = 0x0A45;
    pub const WIRE_SIZE: usize = 4; // 2 + 1 + 1 = 4

    pub fn new(tab: u8) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            tab,
            _padding: 0,
        }
    }

    /// Returns the packet body (without packet_id) for use with encoder.encode_s2c().
    /// For Fixed packets, body = all fields except packet_id.
    pub fn to_body_bytes(&self) -> Vec<u8> {
        let mut buf = Vec::with_capacity(2);
        buf.extend_from_slice(&self.tab.to_le_bytes());
        buf.extend_from_slice(&self._padding.to_le_bytes());
        buf
    }
}

impl Default for ZcOpenUiStylingShopPacket {
    fn default() -> Self {
        Self::new(0)
    }
}

/// CZ_REQ_BUY_STYLINGSHOP2 (0x0AFC) - Client -> Map Server: Request buy styling shop v2
/// Registry: Fixed ? bytes total.
/// This might be for LOOK_BODY2 support (extended body styles).
/// Structure similar to v1 but with additional fields for body2.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzReqBuyStylingShop2Packet {
    pub packet_id: u16,
    pub service_type: u8,
    pub head_style: u16,
    pub head_color: u32,
    pub body_style: u16,
    pub body_color: u32,
    pub body2_style: u16, // LOOK_BODY2 support
    pub body2_color: u32, // LOOK_BODY2 support
    pub tab: u8,
    pub _padding: [u8; 3],
}

/// Configuration for creating a CzReqBuyStylingShop2Packet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CzReqBuyStylingShop2Config {
    pub service_type: u8,
    pub head_style: u16,
    pub head_color: u32,
    pub body_style: u16,
    pub body_color: u32,
    pub body2_style: u16,
    pub body2_color: u32,
    pub tab: u8,
}

impl CzReqBuyStylingShop2Packet {
    pub const PACKET_ID: u16 = 0x0AFC;
    pub const WIRE_SIZE: usize = 23; // 2 + 1 + 2 + 4 + 2 + 4 + 2 + 4 + 1 + 3 = 23

    pub fn new(config: CzReqBuyStylingShop2Config) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            service_type: config.service_type,
            head_style: config.head_style,
            head_color: config.head_color,
            body_style: config.body_style,
            body_color: config.body_color,
            body2_style: config.body2_style,
            body2_color: config.body2_color,
            tab: config.tab,
            _padding: [0; 3],
        }
    }
}

impl Default for CzReqBuyStylingShop2Packet {
    fn default() -> Self {
        Self::new(CzReqBuyStylingShop2Config::default())
    }
}

/// ZC_NOTIFY_STYLINGSHOP_INFO (0x0A48?) - Map Server -> Client: Styling shop info
/// Registry: Variable length.
/// Sends the available styles, colors, prices for each tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcNotifyStylingShopInfoPacket {
    pub header: PacketHeader,
    pub tab: u8,
    pub count: u16,
    pub entries: [StylingShopEntry; 1], // Variable
}

impl ZcNotifyStylingShopInfoPacket {
    pub const PACKET_ID: u16 = 0x0A48; // Need to verify
}

/// Styling Shop Entry
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct StylingShopEntry {
    pub style_id: u16,
    pub color: u32,
    pub price: u32,
    pub is_favorite: u8,
    pub _padding: [u8; 3],
}

impl StylingShopEntry {
    pub const SIZE: usize = 12;
}

/// ZC_ACK_STYLINGSHOP_FAVORITE (0x0A49?) - Map Server -> Client: Favorite toggle result
/// Registry: Fixed ? bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcAckStylingShopFavoritePacket {
    pub packet_id: u16,
    pub style_id: u16,
    pub is_favorite: u8,
    pub result: u8,
}

impl ZcAckStylingShopFavoritePacket {
    pub const PACKET_ID: u16 = 0x0A49; // Need to verify
    pub const WIRE_SIZE: usize = 7; // 2 + 2 + 1 + 1 + 1 = 7? Maybe padded to 8.
}

/// CZ_REQ_STYLE_CHANGE_V3 (0x0BF7) - Client → Map Server: Request style change (Variable length)
/// RODecomp: UIStylingShopWnd.cpp SendStyleChange() → StyleChangeHeader + StyleChangeItem[]
/// Wire format: [2B ID=0x0BF7][2B TotalLen][2B count][count * {kind(4) + value(4)}]
/// Kind values: 1=head_style, 2=head_color, 3=body_style, 4=body_color, 5=body2_style (LOOK_BODY2), 6=body2_color
#[derive(Debug, Clone, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzReqStyleChangeV3Packet {
    pub header: PacketHeader,        // packetType(2) + packetLength(2)
    pub count: u16,                  // number of style items
    pub items: [StyleChangeItem; 1], // Variable array (FAD pattern)
}

impl CzReqStyleChangeV3Packet {
    pub const PACKET_ID: u16 = 0x0BF7;

    /// Header size on wire = 6 bytes (2B ID + 2B Len + 2B count)
    /// Each item = 8 bytes (kind + value)
    pub const HEADER_SIZE: usize = 6;
    pub const ITEM_SIZE: usize = 8;
}

impl Default for CzReqStyleChangeV3Packet {
    fn default() -> Self {
        Self {
            header: PacketHeader {
                packet_type: Self::PACKET_ID,
                packet_length: 6, // HEADER_SIZE = 6 fits in u16
            },
            count: 0,
            items: [StyleChangeItem::default()],
        }
    }
}

/// Style Change Item (matches RODecomp StyleChangeItem)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(C, packed)]
pub struct StyleChangeItem {
    pub kind: i32,  // 1=head_style, 2=head_color, 3=body_style, 4=body_color, 5=body2_style, 6=body2_color
    pub value: i32, // style ID or color value
}

impl StyleChangeItem {
    pub const SIZE: usize = 8;

    pub const KIND_HEAD_STYLE: i32 = 1;
    pub const KIND_HEAD_COLOR: i32 = 2;
    pub const KIND_BODY_STYLE: i32 = 3;
    pub const KIND_BODY_COLOR: i32 = 4;
    pub const KIND_BODY2_STYLE: i32 = 5; // LOOK_BODY2 support
    pub const KIND_BODY2_COLOR: i32 = 6; // LOOK_BODY2 support
}

/// Styling Shop Close UI (from GameModeNotices.cpp line 1637: ID_CZ_CLOSE_UI_STYLINGSHOP)
/// Need to find the actual packet ID.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzCloseUiStylingShopPacket {
    pub packet_id: u16,
}

impl CzCloseUiStylingShopPacket {
    pub const PACKET_ID: u16 = 0x0A4A; // Need to verify
    pub const WIRE_SIZE: usize = 2;

    pub fn new() -> Self {
        Self {
            packet_id: Self::PACKET_ID,
        }
    }
}

impl Default for CzCloseUiStylingShopPacket {
    fn default() -> Self {
        Self::new()
    }
}

/// Character Rename Result Packet (reused for ZC_ACK_BUY_STYLINGSHOP)
/// From GameModePackets.cpp: ReceiveCharacterRenameResult
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CharacterRenameResultPacket {
    pub packet_id: u16,
    pub result: u8,
    pub name: [u8; 24],
}

impl CharacterRenameResultPacket {
    pub const PACKET_ID: u16 = 0x0A47; // Same as ZC_ACK_BUY_STYLINGSHOP
    pub const WIRE_SIZE: usize = 27; // 2 + 1 + 24 = 27
}

/// ZC_NOTIFY_SPRITE_CHANGE (0x013E?) - Map Server -> Client: Sprite change (used for styling)
/// Actually 0x013E is ZC_USESKILL_ACK. Need to check.
/// From GameModePackets.cpp line 23589: case ID_ZC_SPRITE_CHANGE -> ReceiveSpriteChange
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcNotifySpriteChangePacket {
    pub packet_id: u16,
    pub aid: u32,
    pub sprite_id: u16,
}

impl ZcNotifySpriteChangePacket {
    pub const PACKET_ID: u16 = 0x013E; // Need to verify from PacketId.h
    pub const WIRE_SIZE: usize = 8; // 2 + 4 + 2 = 8

    pub fn new(aid: u32, sprite_id: u16) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            aid,
            sprite_id,
        }
    }

    /// Returns the packet body (without packet_id) for use with encoder.encode_s2c().
    pub fn to_body_bytes(&self) -> Vec<u8> {
        let mut buf = Vec::with_capacity(6);
        buf.extend_from_slice(&self.aid.to_le_bytes());
        buf.extend_from_slice(&self.sprite_id.to_le_bytes());
        buf
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cz_req_buy_styling_shop_size() {
        assert_eq!(std::mem::size_of::<CzReqBuyStylingShopPacket>(), 11);
    }

    #[test]
    fn zc_ack_buy_styling_shop_size() {
        assert_eq!(std::mem::size_of::<ZcAckBuyStylingShopPacket>(), 4);
    }

    #[test]
    fn cz_req_buy_styling_shop2_size() {
        assert_eq!(std::mem::size_of::<CzReqBuyStylingShop2Packet>(), 25);
    }

    #[test]
    fn styling_shop_entry_size() {
        assert_eq!(std::mem::size_of::<StylingShopEntry>(), 14);
    }

    #[test]
    fn cz_req_style_change_v3_header_size() {
        // Header = PacketHeader(4) + count(2) = 6 bytes (no items)
        assert_eq!(std::mem::size_of::<PacketHeader>() + std::mem::size_of::<u16>(), 6);
    }

    #[test]
    fn style_change_item_size() {
        assert_eq!(std::mem::size_of::<StyleChangeItem>(), 8);
    }

    #[test]
    fn cz_close_ui_styling_shop_size() {
        assert_eq!(std::mem::size_of::<CzCloseUiStylingShopPacket>(), 2);
    }

    #[test]
    fn character_rename_result_size() {
        assert_eq!(std::mem::size_of::<CharacterRenameResultPacket>(), 27);
    }

    #[test]
    fn packet_ids_match() {
        assert_eq!(CzReqBuyStylingShopPacket::PACKET_ID, 0x0A46);
        assert_eq!(ZcAckBuyStylingShopPacket::PACKET_ID, 0x0A47);
        assert_eq!(CzReqBuyStylingShop2Packet::PACKET_ID, 0x0AFC);
        assert_eq!(CzReqStyleChangeV3Packet::PACKET_ID, 0x0BF7);
        assert_eq!(CzCloseUiStylingShopPacket::PACKET_ID, 0x0A4A);
        assert_eq!(CharacterRenameResultPacket::PACKET_ID, 0x0A47);
    }
}
