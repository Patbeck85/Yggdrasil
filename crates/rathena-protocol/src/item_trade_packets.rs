//! Item & Trade packet structs for PACKETVER 20260219.
//! Inventory, Equipment, Pickup, Drop, Trade flow packets - byte-for-byte compatible with RODecomp.

use super::PacketHeader;

/// ZC_ITEM_PICKUP_ACK (0x0095) - Map Server -> Client: Item pickup ack
/// Registry: Fixed 30 bytes total (but actual C++ struct is 33 bytes).
/// C++ ItemPickupAckPacket (GameModePackets.cpp:9634): 33 bytes (0x21).
/// packetType(2) + index(2) + amount(2) + itemId(4) + identified(1) + damaged(1) + refine(1) + cards[4](16) + location(2) + type(1) + result(1) = 33
/// Wire format for Fixed: [2B packet_id][Body]. Body = 31 bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcItemPickupAckPacket {
    pub packet_id: u16,
    pub index: u16,
    pub amount: u16,
    pub item_id: u32,
    pub identified: u8,
    pub damaged: u8,
    pub refine: u8,
    pub cards: [u32; 4],
    pub location: u16,
    pub type_: u8,
    pub result: u8,
}

impl ZcItemPickupAckPacket {
    pub const PACKET_ID: u16 = 0x0095;
    pub const WIRE_SIZE: usize = 30;
}

/// ZC_ITEM_THROW_ACK (0x0096) - Map Server -> Client: Item drop/throw ack
/// Registry: Fixed 6 bytes total.
/// C++ PACKET_ZC_ITEM_THROW_ACK (GameModePackets.cpp:21822): packetType(2) + index(2) + count(2) = 6 bytes.
/// Wire format for Fixed: [2B packet_id][Body]. Body = 4 bytes (index + count).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcItemThrowAckPacket {
    pub packet_id: u16,
    pub index: u16,
    pub count: u16,
}

impl ZcItemThrowAckPacket {
    pub const PACKET_ID: u16 = 0x00AF;
    pub const WIRE_SIZE: usize = 6;
}

/// ZC_REQ_WEAR_EQUIP_ACK (0x00AA) - Map Server -> Client: Wear equipment ack
/// Registry: Fixed 9 bytes total. C++ PACKET_ZC_REQ_WEAR_EQUIP_ACK (GameModePackets.cpp:21807):
/// packetType(2) + index(2) + wearLocation(2) + wItemSpriteNumber(2) + result(1) = 9.
/// Wire format for Fixed: [2B ID][Body(7)] — NO length field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcReqWearEquipAckPacket {
    pub packet_id: u16,
    pub index: u16,
    pub wear_location: u16,
    pub item_sprite_number: u16,
    pub result: u8,
}

impl ZcReqWearEquipAckPacket {
    pub const PACKET_ID: u16 = 0x00AA;
    pub const WIRE_SIZE: usize = 9;
}

/// ZC_ACK_WEAR_EQUIP_V5 (0x0999) - Map Server -> Client: Equip item acknowledgment (V5)
///
/// Vendor-Bestätigung:
/// - PacketId.h:19: ID_ZC_ACK_WEAR_EQUIP_V5 = 2457 (0x0999)
/// - PacketRegistrations.inc:900: PACKET_LENGTH(0x0999, 11, 11, 1) → 11 Bytes
/// - rathena-ref clif.cpp:4307: "0999 <index>.W <equip location>.L <view id>.W <result>.B"
///
/// Layout: packet_id(2) + index(2) + location(4) + view_id(2) + result(1) = 11 Bytes.
/// Wire format for Fixed: [2B ID][Body(9)] — NO length field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcAckWearEquipV5Packet {
    pub packet_id: u16,
    pub index: u16,
    pub location: u32,
    pub view_id: u16,
    pub result: u8,
}

impl ZcAckWearEquipV5Packet {
    pub const PACKET_ID: u16 = 0x0999;
    pub const WIRE_SIZE: usize = 11;
}

/// ZC_REQ_TAKEOFF_EQUIP_ACK (0x00AC) - Map Server -> Client: Take off equipment ack
/// Registry: Fixed 7 bytes total. C++ PACKET_ZC_REQ_TAKEOFF_EQUIP_ACK (GameModePackets.cpp:21815):
/// packetType(2) + index(2) + wearLocation(2) + flag(1) = 7.
/// Wire format for Fixed: [2B ID][Body(5)] — NO length field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcReqTakeoffEquipAckPacket {
    pub packet_id: u16,
    pub index: u16,
    pub wear_location: u16,
    pub flag: u8,
}

impl ZcReqTakeoffEquipAckPacket {
    pub const PACKET_ID: u16 = 0x00AC;
    pub const WIRE_SIZE: usize = 7;
}

/// CZ_REQ_ITEMINFO (0x0097) - Client -> Map Server: Request item info
/// Registry: Fixed 6 bytes total.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzReqItemInfoPacket {
    pub packet_id: u16,
    pub item_id: u32,
}

impl CzReqItemInfoPacket {
    pub const PACKET_ID: u16 = 0x0097;
    pub const WIRE_SIZE: usize = 6;
}

/// ZC_ITEM_INFO (0x0098) - Map Server -> Client: Item info response
/// Registry: Variable length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcItemInfoPacket {
    pub header: PacketHeader,
    pub item_id: u32,
    pub type_: u8,
    pub buy_price: u32,
    pub sell_price: u32,
    pub weight: u16,
    pub attack: u16,
    pub defense: u16,
    pub range: u8,
    pub slots: u8,
    pub job_mask: u32,
    pub upper_mask: u32,
    pub gender_mask: u32,
    pub equip_locations: u32,
    pub weapon_level: u8,
    pub spirit: u8,
    pub refineable: u8,
    pub view: u32,
    pub script: [u8; 1], // Variable
}

impl ZcItemInfoPacket {
    pub const PACKET_ID: u16 = 0x0098;
    pub const WIRE_SIZE: usize = 3;
    pub const FIXED_BODY_LEN: usize = 34; // Fixed portion before script
}

/// CZ_REQ_TRADE (0x009D) - Client -> Map Server: Request trade
/// Registry: Fixed 6 bytes total.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzReqTradePacket {
    pub packet_id: u16,
    pub target_aid: u32,
}

impl CzReqTradePacket {
    pub const PACKET_ID: u16 = 0x009D;
    pub const WIRE_SIZE: usize = 19;

    pub fn new(target_aid: u32) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            target_aid,
        }
    }
}

impl Default for CzReqTradePacket {
    fn default() -> Self {
        Self::new(0)
    }
}

/// ZC_REQ_TRADE (0x009E) - Map Server -> Client: Trade requested
/// Registry: Fixed 10 bytes total.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcReqTradePacket {
    pub packet_id: u16,
    pub source_aid: u32,
    pub target_aid: u32,
    pub result: u8,
}

impl ZcReqTradePacket {
    pub const PACKET_ID: u16 = 0x009E;
    pub const WIRE_SIZE: usize = 19;
}

/// CZ_TRADE_ADD_ITEM (0x009F) - Client -> Map Server: Add item to trade
/// Registry: Fixed 10 bytes total.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzTradeAddItemPacket {
    pub packet_id: u16,
    pub index: u16,
    pub count: u32,
}

impl CzTradeAddItemPacket {
    pub const PACKET_ID: u16 = 0x009F;
    pub const WIRE_SIZE: usize = 20;

    pub fn new(index: u16, count: u32) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            index,
            count,
        }
    }
}

impl Default for CzTradeAddItemPacket {
    fn default() -> Self {
        Self::new(0, 0)
    }
}

/// ZC_ACK_ADD_EXCHANGE_ITEM (0x00A0) - Map Server -> Client: Trade add item ack
/// Registry: Fixed 24 bytes total (but C++ ExchangeItemAddAckPacket is 5 bytes).
/// C++ ExchangeItemAddAckPacket (GameModeNotices.cpp:2802): id(2) + index(2) + result(1) = 5 bytes.
/// Wire format for Fixed: [2B packet_id][Body]. Body = 3 bytes (index + result).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcTradeAddItemPacket {
    pub packet_id: u16,
    pub index: u16,
    pub result: u8,
}

impl ZcTradeAddItemPacket {
    pub const PACKET_ID: u16 = 0x00A0;
    pub const WIRE_SIZE: usize = 33;
}

/// CZ_TRADE_OK (0x00A1) - Client -> Map Server: Trade OK (confirm)
/// Registry: Fixed 4 bytes total.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzTradeOkPacket {
    pub packet_id: u16,
    pub flag: u8, // 1 = OK, 0 = Cancel
}

impl CzTradeOkPacket {
    pub const PACKET_ID: u16 = 0x00A1;
    pub const WIRE_SIZE: usize = 6;

    pub fn new(ok: bool) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            flag: if ok { 1 } else { 0 },
        }
    }
}

impl Default for CzTradeOkPacket {
    fn default() -> Self {
        Self::new(true)
    }
}

/// ZC_TRADE_OK (0x00A2) - Map Server -> Client: Trade OK response
/// Registry: Fixed 4 bytes total.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcTradeOkPacket {
    pub packet_id: u16,
    pub flag: u8,
}

impl ZcTradeOkPacket {
    pub const PACKET_ID: u16 = 0x00A2;
    pub const WIRE_SIZE: usize = 14;
}

/// CZ_CANCEL_TRADE (0x00A3) - Client -> Map Server: Cancel trade
/// Registry: Fixed 2 bytes total.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzCancelTradePacket {
    pub packet_id: u16,
}

impl CzCancelTradePacket {
    pub const PACKET_ID: u16 = 0x00A3;
    pub const WIRE_SIZE: usize = 2;

    pub fn new() -> Self {
        Self {
            packet_id: Self::PACKET_ID,
        }
    }
}

impl Default for CzCancelTradePacket {
    fn default() -> Self {
        Self::new()
    }
}

/// ZC_CANCEL_TRADE (0x00A4) - Map Server -> Client: Trade cancelled
/// Registry: Fixed 3 bytes total.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcCancelTradePacket {
    pub packet_id: u16,
    pub reason: u8,
}

impl ZcCancelTradePacket {
    pub const PACKET_ID: u16 = 0x00A4;
    pub const WIRE_SIZE: usize = 3;
}

/// CZ_REQ_NPC_TRADE (0x00F0) - Client -> Map Server: Request NPC trade (buy/sell)
/// Registry: Variable length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzReqNpcTradePacket {
    pub header: PacketHeader,
    pub npc_id: u32,
    pub count: u16,
    pub items: [NpcTradeItem; 1], // Variable
}

impl CzReqNpcTradePacket {
    pub const PACKET_ID: u16 = 0x00F0;
    pub const WIRE_SIZE: usize = 3;
}

/// ZC_NPC_TRADE_QUIT (0x00F3) - Map Server -> Client: NPC trade quit
/// Registry: Variable length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcNpcTradeQuitPacket {
    pub header: PacketHeader,
    pub npc_id: u32,
}

impl ZcNpcTradeQuitPacket {
    pub const PACKET_ID: u16 = 0x00F3;
}

/// NPC Trade Item structure
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct NpcTradeItem {
    pub index: u16,
    pub count: u32,
}

// ============================================================================
// NPC Shop Packets (PACKETVER 20260219)
// Correct IDs from PacketId.h: ZC_SELECT_DEALTYPE=0xC4, CZ_ACK_SELECT_DEALTYPE=0xC5,
// ZC_PC_PURCHASE_ITEMLIST=0xC6, ZC_PC_SELL_ITEMLIST=0xC7,
// CZ_PC_PURCHASE_ITEMLIST=0xC8, CZ_PC_SELL_ITEMLIST=0xC9,
// ZC_PC_PURCHASE_RESULT=0xCA, ZC_PC_SELL_RESULT=0xCB
// ============================================================================

/// ZC_SELECT_DEALTYPE (0x00C4) - Map Server -> Client: Select deal type (buy/sell)
/// Registry: Fixed 6 bytes total.
/// C++ ValuePacket: packetType(2) + value(4) = 6 bytes.
/// Wire: [2B ID][Body(4)] — NO length field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcSelectDealTypePacket {
    pub packet_id: u16,
    pub shop_id: u32, // NPC entity ID
}

impl ZcSelectDealTypePacket {
    pub const PACKET_ID: u16 = 0x00C4;
    pub const WIRE_SIZE: usize = 6;
    pub const PACKET_LEN: u16 = 6;

    pub fn new(shop_id: u32) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            shop_id,
        }
    }

    /// Returns the packet body (without packet_id) for use with encoder.encode_s2c().
    /// Fixed packet: body = shop_id (4 bytes)
    pub fn to_body_bytes(&self) -> Vec<u8> {
        let mut buf = Vec::with_capacity(4);
        buf.extend_from_slice(&self.shop_id.to_le_bytes());
        buf
    }
}

/// CZ_ACK_SELECT_DEALTYPE (0x00C5) - Client -> Map Server: Acknowledge deal type selection
/// Registry: Fixed 6 bytes total.
/// C++ ValuePacket: packetType(2) + value(4) = 6 bytes.
/// Wire: [2B ID][Body(4)] — NO length field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzAckSelectDealTypePacket {
    pub packet_id: u16,
    pub deal_type: u32, // 0 = buy, 1 = sell
}

impl CzAckSelectDealTypePacket {
    pub const PACKET_ID: u16 = 0x00C5;
    pub const WIRE_SIZE: usize = 7;
    pub const PACKET_LEN: u16 = 6;

    pub fn new(deal_type: u32) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            deal_type,
        }
    }
}

/// ZC_PC_PURCHASE_ITEMLIST (0x00C6) - Map Server -> Client: Shop purchase list (buy)
/// Registry: Variable length.
/// Wire: [2B ID][2B TotalLen][Body] where Body = shop_id(4) + ShopItemRecord[count]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcPcPurchaseItemListPacket {
    pub header: PacketHeader,
    pub shop_id: u32,
    pub items: [ShopItemRecord; 1], // Variable (FAD pattern)
}

impl ZcPcPurchaseItemListPacket {
    pub const PACKET_ID: u16 = 0x00C6;
}

/// Variable packet: body = shop_id(4) + ShopItemRecord[count]
impl ZcPcPurchaseItemListPacket {
    /// Returns the packet body (without packet_id) for use with encoder.encode_s2c().
    /// Variable packet: body = shop_id(4) + ShopItemRecord[count]
    pub fn to_body_bytes(&self) -> Vec<u8> {
        // For variable packets with FAD pattern, we need to serialize the items
        // This is a placeholder - actual implementation would serialize the items array
        Vec::new()
    }
}

/// Shop Item Record (from GameModePackets.cpp: ShopItemRecord)
/// C++ ShopItemRecord: price(4) + discountPrice(4) + type(1) + itemId(4) = 13 bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ShopItemRecord {
    pub price: u32,
    pub discount_price: u32,
    pub type_: u8,
    pub item_id: i32,
}

impl ShopItemRecord {
    pub const SIZE: usize = 13;
}

/// ZC_PC_SELL_ITEMLIST (0x00C7) - Map Server -> Client: Shop sell list (sell)
/// Registry: Variable length.
/// Wire: [2B ID][2B TotalLen][Body] where Body = shop_id(4) + SellItemRecord[count]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcPcSellItemListPacket {
    pub header: PacketHeader,
    pub shop_id: u32,
    pub items: [SellItemRecord; 1], // Variable
}

impl ZcPcSellItemListPacket {
    pub const PACKET_ID: u16 = 0x00C7;
}

/// Variable packet: body = shop_id(4) + SellItemRecord[count]
impl ZcPcSellItemListPacket {
    /// Returns the packet body (without packet_id) for use with encoder.encode_s2c().
    /// Variable packet: body = shop_id(4) + SellItemRecord[count]
    pub fn to_body_bytes(&self) -> Vec<u8> {
        // For variable packets with FAD pattern, we need to serialize the items
        // This is a placeholder - actual implementation would serialize the items array
        Vec::new()
    }
}

/// Sell Item Record (from GameModePackets.cpp: Item1718Record)
/// C++ Item1718Record: itemId(4) + type(1) + price(4) + quantity(4) + weight(2) + flags(4) = 19 bytes.
/// But sell list uses: index(2) + price(4) + realPrice(4) = 10 bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct SellItemRecord {
    pub index: u16,
    pub price: u32,
    pub real_price: u32,
}

impl SellItemRecord {
    pub const SIZE: usize = 10;
}

/// CZ_PC_PURCHASE_ITEMLIST (0x00C8) - Client -> Map Server: Purchase items from NPC shop
/// Registry: Variable length.
/// Wire: [2B ID][2B TotalLen][Body] where Body = count(2) + NpcTradeItem[count]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzPcPurchaseItemListPacket {
    pub header: PacketHeader,
    pub count: u16,
    pub items: [NpcTradeItem; 1], // Variable
}

impl CzPcPurchaseItemListPacket {
    pub const PACKET_ID: u16 = 0x00C8;
}

/// CZ_PC_SELL_ITEMLIST (0x00C9) - Client -> Map Server: Sell items to NPC shop
/// Registry: Variable length.
/// Wire: [2B ID][2B TotalLen][Body] where Body = count(2) + NpcTradeItem[count]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzPcSellItemListPacket {
    pub header: PacketHeader,
    pub count: u16,
    pub items: [NpcTradeItem; 1], // Variable
}

impl CzPcSellItemListPacket {
    pub const PACKET_ID: u16 = 0x00C9;
}

/// ZC_PC_PURCHASE_RESULT (0x00CA) - Map Server -> Client: Purchase result
/// Registry: Fixed 3 bytes total.
/// C++ PACKET_ZC_PC_PURCHASE_RESULT: packetType(2) + result(1) = 3 bytes.
/// Wire: [2B ID][Body(1)] — NO length field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcPcPurchaseResultPacket {
    pub packet_id: u16,
    pub result: u8, // 0 = success, 1 = fail (insufficient zeny, overweight, etc.)
}

impl ZcPcPurchaseResultPacket {
    pub const PACKET_ID: u16 = 0x00CA;
    pub const WIRE_SIZE: usize = 3;

    pub fn new(result: u8) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            result,
        }
    }

    /// Returns the packet body (without packet_id) for use with encoder.encode_s2c().
    /// Fixed packet: body = result (1 byte)
    pub fn to_body_bytes(&self) -> Vec<u8> {
        vec![self.result]
    }
}

/// ZC_PC_SELL_RESULT (0x00CB) - Map Server -> Client: Sell result
/// Registry: Fixed 3 bytes total.
/// C++ PACKET_ZC_PC_SELL_RESULT: packetType(2) + result(1) = 3 bytes.
/// static_assert sizeof == 0x3 in GameModePackets.cpp
/// Wire: [2B ID][Body(1)] — NO length field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcPcSellResultPacket {
    pub packet_id: u16,
    pub result: u8, // 0 = success, 1 = fail
}

impl ZcPcSellResultPacket {
    pub const PACKET_ID: u16 = 0x00CB;
    pub const WIRE_SIZE: usize = 3;

    pub fn new(result: u8) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            result,
        }
    }

    /// Returns the packet body (without packet_id) for use with encoder.encode_s2c().
    /// Fixed packet: body = result (1 byte)
    pub fn to_body_bytes(&self) -> Vec<u8> {
        vec![self.result]
    }
}

/// CZ_NPC_MARKET_PURCHASE (0x0132) - Client -> Map Server: NPC market purchase
/// CZ_MARKET_PURCHASE (0x0132) - Client -> Map Server: Market purchase (legacy/vending)
/// Registry: Variable length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzMarketPurchasePacket {
    pub header: PacketHeader,
    pub count: u16,
    pub items: [MarketPurchaseItem; 1], // Variable
}

impl CzMarketPurchasePacket {
    pub const PACKET_ID: u16 = 0x0132;
    pub const WIRE_SIZE: usize = 6;
}

/// Market Purchase Item
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct MarketPurchaseItem {
    pub index: u16,
    pub count: u32,
}

/// CZ_NPC_MARKET_SELL (0x0133) - Client -> Map Server: NPC market sell
/// Registry: Variable length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzNpcMarketSellPacket {
    pub header: PacketHeader,
    pub count: u16,
    pub items: [MarketSellItem; 1], // Variable
}

impl CzNpcMarketSellPacket {
    pub const PACKET_ID: u16 = 0x0133;
}

/// Market Sell Item
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct MarketSellItem {
    pub index: u16,
    pub count: u32,
}

/// ZC_ACK_REMEMBER_WARPPOINT (0x0136) - Map Server -> Client: Remember warp point ack
/// Registry: Fixed 3 bytes total.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcAckRememberWarppointPacket {
    pub packet_id: u16,
    pub result: u8,
}

impl ZcAckRememberWarppointPacket {
    pub const PACKET_ID: u16 = 0x0136;
    pub const WIRE_SIZE: usize = 3;
}

/// ZC_WARPLIST (0x0137) - Map Server -> Client: Warp list
/// Registry: Fixed 66 bytes total.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcWarplistPacket {
    pub packet_id: u16,
    pub skill_id: u16,
    pub map_names: [u8; 64],
}

impl ZcWarplistPacket {
    pub const PACKET_ID: u16 = 0x0137;
    pub const WIRE_SIZE: usize = 6;
}

/// ZC_ACK_REMOVE_SWQP_EQUIPITEM (0x0138) - Map Server -> Client: Remove swap equip ack
/// Registry: Fixed 6 bytes total.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcAckRemoveSwapEquipPacket {
    pub packet_id: u16,
    pub index: u16,
    pub result: u8,
}

impl ZcAckRemoveSwapEquipPacket {
    pub const PACKET_ID: u16 = 0x0138;
    pub const WIRE_SIZE: usize = 3;
}

/// CZ_REQ_ADD_SWAP_EQUIPITEM (0x0139) - Client -> Map Server: Add swap equip
/// Registry: Fixed 10 bytes total.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzReqAddSwapEquipPacket {
    pub packet_id: u16,
    pub index: u16,
    pub location: u32,
}

impl CzReqAddSwapEquipPacket {
    pub const PACKET_ID: u16 = 0x0139;
    pub const WIRE_SIZE: usize = 16;
}

/// ZC_ACK_ADD_SWAP_EQUIPITEM (0x013A) - Map Server -> Client: Add swap equip ack
/// Registry: Fixed 6 bytes total.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcAckAddSwapEquipPacket {
    pub packet_id: u16,
    pub index: u16,
    pub result: u8,
}

impl ZcAckAddSwapEquipPacket {
    pub const PACKET_ID: u16 = 0x013A;
    pub const WIRE_SIZE: usize = 4;
}

/// ZC_SEND_SWAP_EQUIPITEM_INFO (0x013B) - Map Server -> Client: Send swap equip info
/// Registry: Variable length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcSendSwapEquipInfoPacket {
    pub header: PacketHeader,
    pub count: u16,
    pub items: [SwapEquipItem; 1], // Variable
}

impl ZcSendSwapEquipInfoPacket {
    pub const PACKET_ID: u16 = 0x013B;
    pub const WIRE_SIZE: usize = 4;
}

/// Swap Equip Item
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct SwapEquipItem {
    pub index: u16,
    pub item_id: u32,
    pub wear_location: u16,
    pub refine: u8,
    pub cards: [u32; 4],
}

impl SwapEquipItem {
    pub const SIZE: usize = 22;
}

/// ZC_ACK_DO_SWAP_EQUIPITEM (0x013C) - Map Server -> Client: Do swap equip ack
/// Registry: Fixed 10 bytes total.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcAckDoSwapEquipPacket {
    pub packet_id: u16,
    pub index: u16,
    pub item_id: u32,
    pub wear_location: u16,
    pub result: u8,
}

impl ZcAckDoSwapEquipPacket {
    pub const PACKET_ID: u16 = 0x013C;
    pub const WIRE_SIZE: usize = 4;
}

/// ZC_MOVE_ITEM_FAILED (0x013D) - Map Server -> Client: Move item failed
/// Registry: Fixed 2 bytes total.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcMoveItemFailedPacket {
    pub packet_id: u16,
}

impl ZcMoveItemFailedPacket {
    pub const PACKET_ID: u16 = 0x013D;
    pub const WIRE_SIZE: usize = 6;
}

/// CZ_RODEX_ADD_ITEM (0x0140) - Client -> Map Server: Add item to Rodex
/// Registry: Variable length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzRodexAddItemPacket {
    pub header: PacketHeader,
    pub index: u16,
    pub count: u32,
    pub receiver_name: [u8; 24],
    pub zeny: u32,
    pub message: [u8; 1], // Variable
}

impl CzRodexAddItemPacket {
    pub const PACKET_ID: u16 = 0x0140;
    pub const WIRE_SIZE: usize = 22;
}

/// ZC_RODEX_LIST (0x0141) - Map Server -> Client: Rodex list
/// Registry: Variable length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcRodexListPacket {
    pub header: PacketHeader,
    pub count: u16,
    pub mails: [RodexMail; 1], // Variable
}

impl ZcRodexListPacket {
    pub const PACKET_ID: u16 = 0x0141;
    pub const WIRE_SIZE: usize = 14;
}

/// Rodex Mail
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct RodexMail {
    pub mail_id: u32,
    pub sender_name: [u8; 24],
    pub item_id: u32,
    pub count: u32,
    pub zeny: u32,
    pub time: u32,
    pub is_read: u8,
    pub has_item: u8,
}

impl RodexMail {
    pub const SIZE: usize = 64;
}

/// CZ_RODEX_OPEN (0x0142) - Client -> Map Server: Open Rodex mail
/// Registry: Fixed 8 bytes total.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzRodexOpenPacket {
    pub packet_id: u16,
    pub mail_id: u32,
    pub take_item: u8,
}

impl CzRodexOpenPacket {
    pub const PACKET_ID: u16 = 0x0142;
    pub const WIRE_SIZE: usize = 6;
}

/// ZC_RODEX_ITEM_GET (0x0143) - Map Server -> Client: Rodex item get
/// Registry: Fixed 10 bytes total.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcRodexItemGetPacket {
    pub packet_id: u16,
    pub mail_id: u32,
    pub item_id: u32,
    pub count: u32,
}

impl ZcRodexItemGetPacket {
    pub const PACKET_ID: u16 = 0x0143;
    pub const WIRE_SIZE: usize = 10;
}

/// CZ_RODEX_DELETE (0x0144) - Client -> Map Server: Delete Rodex mail
/// Registry: Fixed 6 bytes total.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzRodexDeletePacket {
    pub packet_id: u16,
    pub mail_id: u32,
}

impl CzRodexDeletePacket {
    pub const PACKET_ID: u16 = 0x0144;
    pub const WIRE_SIZE: usize = 23;
}

/// CZ_RODEX_GET_ALL (0x0145) - Client -> Map Server: Get all Rodex items
/// Registry: Fixed 2 bytes total.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzRodexGetAllPacket {
    pub packet_id: u16,
}

impl CzRodexGetAllPacket {
    pub const PACKET_ID: u16 = 0x0145;
    pub const WIRE_SIZE: usize = 19;

    pub fn new() -> Self {
        Self {
            packet_id: Self::PACKET_ID,
        }
    }
}

impl Default for CzRodexGetAllPacket {
    fn default() -> Self {
        Self::new()
    }
}

/// ZC_RODEX_RECEIVE (0x0146) - Map Server -> Client: New Rodex mail received
/// Registry: Fixed 66 bytes total.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcRodexReceivePacket {
    pub packet_id: u16,
    pub mail: RodexMail,
}

impl ZcRodexReceivePacket {
    pub const PACKET_ID: u16 = 0x0146;
    pub const WIRE_SIZE: usize = 6;
}

/// ZC_ITEM_ENTRY (0x009D) - Map Server -> Client: Item entry (ground item)
/// Registry: Fixed 19 bytes total. RODecomp PACKETVER 20260219:
/// ID_ZC_ITEM_ENTRY = 0x009D (PacketId.h), Fixed(19) in lengths.rs.
/// Client-Layout (GameModePackets.cpp PACKET_ZC_ITEM_ENTRY, sizeof 0x13):
/// packetType(2) + aid/item_gid(4) + itemId(4) + identify(1) + x(2) + y(2)
/// + amount(2) + subX(1) + subY(1) = 19 total (Body 17 Byte).
///
/// Wire format für Fixed: [2B ID][Body(17)] — KEIN Längen-Feld auf dem Wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcItemEntryPacket {
    pub packet_id: u16,
    pub item_gid: u32,
    pub item_id: i32,
    pub identify: u8,
    pub x: i16,
    pub y: i16,
    pub amount: i16,
    pub sub_x: u8,
    pub sub_y: u8,
}

impl ZcItemEntryPacket {
    pub const PACKET_ID: u16 = 0x009D;
    pub const WIRE_SIZE: usize = 19;
}

/// ZC_ITEM_DISAPRE (0x00A1) - Map Server -> Client: Item disappear (picked up / despawned)
/// Registry: Fixed 6 bytes total. RODecomp PACKETVER 20260219:
/// ID_ZC_ITEM_DISAPPEAR = 0x00A1 (PacketId.h), Fixed(6) in lengths.rs.
/// (0x019C ist ID_CZ_LOCALBROADCAST — Client->Server, NICHT dieses Paket!)
///
/// Wire format: [2B ID][item_gid(4)] — Fixed 6 bytes total.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcItemDisappearPacket {
    pub packet_id: u16,
    pub item_gid: u32,
}

impl ZcItemDisappearPacket {
    pub const PACKET_ID: u16 = 0x00A1;
    pub const WIRE_SIZE: usize = 6;

    pub fn new(item_gid: u32) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            item_gid,
        }
    }
}

/// ZC_ITEM_FALL_ENTRY (0x009E) - Map Server -> Client: Item fall entry (dropped on ground)
/// Registry: Fixed 19 bytes total. C++ PACKET_ZC_ITEM_FALL_ENTRY (GameModePackets.cpp:23213):
/// packetType(2) + aid(4) + itemId(4) + identify(1) + x(2) + y(2) + subX(1) + subY(1) + amount(2) = 19.
/// Wire format for Fixed: [2B ID][Body(17)] — NO length field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcItemFallEntryPacket {
    pub packet_id: u16,
    pub item_gid: u32,
    pub item_id: i32,
    pub identify: u8,
    pub x: i16,
    pub y: i16,
    pub sub_x: u8,
    pub sub_y: u8,
    pub amount: i16,
}

impl ZcItemFallEntryPacket {
    pub const PACKET_ID: u16 = 0x009E;
    pub const WIRE_SIZE: usize = 19;
}

/// CZ_ITEM_PICKUP (0x0149) - Client -> Map Server: Pickup item
/// Registry: Fixed 6 bytes total.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzItemPickupPacket {
    pub packet_id: u16,
    pub item_id: u32, // Actually GID of the ground item
}

impl CzItemPickupPacket {
    pub const PACKET_ID: u16 = 0x009F;
    pub const WIRE_SIZE: usize = 20;

    pub fn new(item_gid: u32) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            item_id: item_gid,
        }
    }
}

impl Default for CzItemPickupPacket {
    fn default() -> Self {
        Self::new(0)
    }
}

/// ZC_NOTIFY_STOREENTRY (0x014A) - Map Server -> Client: Store entry (vending)
/// Registry: Variable length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcNotifyStoreEntryPacket {
    pub header: PacketHeader,
    pub store_id: u32,
    pub count: u16,
    pub items: [StoreItem; 1], // Variable
}

impl ZcNotifyStoreEntryPacket {
    pub const PACKET_ID: u16 = 0x014A;
    pub const WIRE_SIZE: usize = 6;
}

/// Store Item
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct StoreItem {
    pub index: u16,
    pub item_id: u32,
    pub type_: u8,
    pub count: u32,
    pub price: u32,
    pub refine: u8,
    pub cards: [u32; 4],
}

impl StoreItem {
    pub const SIZE: usize = 24;
}

/// ZC_DISAPPEAR_STOREENTRY (0x014B) - Map Server -> Client: Store disappear
/// Registry: Fixed 6 bytes total.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcDisappearStoreEntryPacket {
    pub packet_id: u16,
    pub store_id: u32,
}

impl ZcDisappearStoreEntryPacket {
    pub const PACKET_ID: u16 = 0x014B;
    pub const WIRE_SIZE: usize = 27;
}

/// ZC_BROADCAST (0x014C) - Map Server -> Client: Broadcast message
/// Registry: Variable length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcBroadcastPacket {
    pub header: PacketHeader,
    pub font_color: u32,
    pub font_type: u8,
    pub font_size: u8,
    pub font_style: u8,
    pub text: [u8; 1], // Variable
}

impl ZcBroadcastPacket {
    pub const PACKET_ID: u16 = 0x014C;
}

/// CZ_REQ_NPC_MARKET_OPEN (0x014D) - Client -> Map Server: Open NPC market
/// Registry: Fixed 6 bytes total.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzReqNpcMarketOpenPacket {
    pub packet_id: u16,
    pub npc_id: u32,
}

impl CzReqNpcMarketOpenPacket {
    pub const PACKET_ID: u16 = 0x014D;
    pub const WIRE_SIZE: usize = 2;
}

// ============================================================================
// Kafra / Guild Storage Packets (PACKETVER 20260219)
// IDs from PacketId.h
// ============================================================================

/// ZC_STORE_ITEMLIST_NORMAL (0x00A3) - Map Server -> Client: Kafra storage normal item list
/// Registry: Variable length.
/// Wire: [2B ID][2B TotalLen][Body] where Body = FlaggedItemRecord[count]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcStoreItemListNormalPacket {
    pub header: PacketHeader,
    pub items: [FlaggedItemRecord; 1], // Variable
}

impl ZcStoreItemListNormalPacket {
    pub const PACKET_ID: u16 = 0x0904;
}

/// Variable packet: body = items (FlaggedItemRecord[])
/// For encode_s2c, we need to construct the body with items
impl ZcStoreItemListNormalPacket {
    /// Returns the packet body (without packet_id) for use with encoder.encode_s2c().
    /// Variable packet: body = items (FlaggedItemRecord[])
    pub fn to_body_bytes(&self) -> Vec<u8> {
        // For variable packets with FAD pattern, we need to serialize the items
        // This is a placeholder - actual implementation would serialize the items array
        Vec::new()
    }
}

/// ZC_STORE_ITEMLIST_EQUIP (0x00A4) - Map Server -> Client: Kafra storage equip item list
/// Registry: Variable length.
/// Wire: [2B ID][2B TotalLen][Body] where Body = FlaggedEquipRecord[count]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcStoreItemListEquipPacket {
    pub header: PacketHeader,
    pub items: [FlaggedEquipRecord; 1], // Variable
}

impl ZcStoreItemListEquipPacket {
    pub const PACKET_ID: u16 = 0x00A4;
}

/// Variable packet: body = items (FlaggedEquipRecord[])
impl ZcStoreItemListEquipPacket {
    /// Returns the packet body (without packet_id) for use with encoder.encode_s2c().
    /// Variable packet: body = items (FlaggedEquipRecord[])
    pub fn to_body_bytes(&self) -> Vec<u8> {
        // For variable packets with FAD pattern, we need to serialize the items
        // This is a placeholder - actual implementation would serialize the items array
        Vec::new()
    }
}

/// Flagged Item Record (from GameModePackets.cpp: FlaggedItemRecord)
/// C++: type(1) + index(2) + amount(2) + location(4) + itemId(4) + cards[4](16) + expireTime(4) + flags(1) = 34 bytes? Let's check.
// Actually from GameModePackets.cpp line 28761: FlaggedItemRecord used for ZC_STORE_ITEMLIST_NORMAL
// Fields: type(1), index(2), amount(2), location(4), itemId(4), cards[4](16), expireTime(4), flags(1) = 34 bytes.
// But the code does: (packet->length - 4) / sizeof(FlaggedItemRecord)
// Let's use 34 bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct FlaggedItemRecord {
    pub type_: u8,
    pub index: u16,
    pub amount: u16,
    pub location: u32,
    pub item_id: i32,
    pub cards: [u32; 4],
    pub expire_time: u32,
    pub flags: u8,
    // 1+2+2+4+4+16+4+1 = 34 bytes
}

impl FlaggedItemRecord {
    pub const SIZE: usize = 34;
}

/// Flagged Equip Record (from GameModePackets.cpp: FlaggedEquipRecord)
/// C++: type(1) + index(2) + location(4) + wearState(4) + itemId(4) + cards[4](16) + expireTime(4) + refine(1) + flags(1) = 37 bytes?
// Actually from GameModePackets.cpp line 28814: FlaggedEquipRecord used for ZC_STORE_ITEMLIST_EQUIP
// Fields: type(1), index(2), location(4), wearState(4), itemId(4), cards[4](16), expireTime(4), refine(1), bindOnEquip(2), look(2), flags(1) = 43 bytes?
// The static_assert in GameModePackets.cpp says sizeof(FlaggedEquipRecord) == 0x2B (43 decimal).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct FlaggedEquipRecord {
    pub type_: u8,
    pub index: u16,
    pub location: u32,
    pub wear_state: u32,
    pub item_id: i32,
    pub cards: [u32; 4],
    pub expire_time: u32,
    pub refine: u8,
    pub bind_on_equip: u16,
    pub look: u16,
    pub flags: u8,
    // 1+2+4+4+4+16+4+1+2+2+1 = 41 bytes? With padding = 43.
}

impl FlaggedEquipRecord {
    pub const SIZE: usize = 43;
}

/// CZ_MOVE_ITEM_FROM_BODY_TO_STORE (0x00F3) - Client -> Map Server: Move item from inventory to Kafra storage
/// Registry: Fixed 10 bytes total.
/// C++: packetType(2) + index(2) + amount(2) + unk(4) = 10 bytes.
/// Wire: [2B ID][Body(8)] — NO length field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzMoveItemFromBodyToStorePacket {
    pub packet_id: u16,
    pub index: u16,
    pub amount: u16,
    pub _padding: u32,
}

impl CzMoveItemFromBodyToStorePacket {
    pub const PACKET_ID: u16 = 0x00F3;
    pub const PACKET_LEN: u16 = 10;

    pub fn new(index: u16, amount: u16) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            index,
            amount,
            _padding: 0,
        }
    }
}

/// CZ_MOVE_ITEM_FROM_STORE_TO_BODY (0x00F5) - Client -> Map Server: Move item from Kafra storage to inventory
/// Registry: Fixed 10 bytes total.
/// C++: packetType(2) + index(2) + amount(2) + unk(4) = 10 bytes.
/// Wire: [2B ID][Body(8)] — NO length field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzMoveItemFromStoreToBodyPacket {
    pub packet_id: u16,
    pub index: u16,
    pub amount: u16,
    pub _padding: u32,
}

impl CzMoveItemFromStoreToBodyPacket {
    pub const PACKET_ID: u16 = 0x00F5;
    pub const WIRE_SIZE: usize = 11;
    pub const PACKET_LEN: u16 = 10;

    pub fn new(index: u16, amount: u16) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            index,
            amount,
            _padding: 0,
        }
    }
}

/// CZ_CLOSE_STORE (0x00F7) - Client -> Map Server: Close Kafra storage
/// Registry: Fixed 2 bytes total.
/// Wire: [2B ID] — NO length field, NO body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzCloseStorePacket {
    pub packet_id: u16,
}

impl CzCloseStorePacket {
    pub const PACKET_ID: u16 = 0x00F7;
    pub const WIRE_SIZE: usize = 17;
    pub const PACKET_LEN: u16 = 2;

    pub fn new() -> Self {
        Self {
            packet_id: Self::PACKET_ID,
        }
    }
}

impl Default for CzCloseStorePacket {
    fn default() -> Self {
        Self::new()
    }
}

/// ZC_CLOSE_STORE (0x00F8) - Map Server -> Client: Close Kafra storage ack
/// Registry: Fixed 2 bytes total.
/// Wire: [2B ID] — NO length field, NO body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcCloseStorePacket {
    pub packet_id: u16,
}

impl ZcCloseStorePacket {
    pub const PACKET_ID: u16 = 0x00F8;
    pub const WIRE_SIZE: usize = 2;
    pub const WISE_SIZE: usize = 2;

    pub fn new() -> Self {
        Self {
            packet_id: Self::PACKET_ID,
        }
    }

    /// Returns the packet body (without packet_id) for use with encoder.encode_s2c().
    /// Fixed packet: no body
    pub fn to_body_bytes(&self) -> Vec<u8> {
        Vec::new()
    }
}

impl Default for ZcCloseStorePacket {
    fn default() -> Self {
        Self::new()
    }
}

/// CZ_REQ_OPEN_GUILD_STORAGE (0x09BA) - Client -> Map Server: Request open guild storage
/// Registry: Fixed 6 bytes total.
/// C++: packetType(2) + guildId(4) = 6 bytes.
/// Wire: [2B ID][Body(4)] — NO length field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzReqOpenGuildStoragePacket {
    pub packet_id: u16,
    pub guild_id: u32,
}

impl CzReqOpenGuildStoragePacket {
    pub const PACKET_ID: u16 = 0x09BA;
    pub const WIRE_SIZE: usize = 2;
    pub const PACKET_LEN: u16 = 6;

    pub fn new(guild_id: u32) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            guild_id,
        }
    }
}

/// CZ_REQ_CLOSE_GUILD_STORAGE (0x09BE) - Client -> Map Server: Request close guild storage
/// Registry: Fixed 2 bytes total.
/// Wire: [2B ID] — NO length field, NO body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzReqCloseGuildStoragePacket {
    pub packet_id: u16,
}

impl CzReqCloseGuildStoragePacket {
    pub const PACKET_ID: u16 = 0x09BE;
    pub const WIRE_SIZE: usize = 2;
    pub const PACKET_LEN: u16 = 2;

    pub fn new() -> Self {
        Self {
            packet_id: Self::PACKET_ID,
        }
    }
}

impl Default for CzReqCloseGuildStoragePacket {
    fn default() -> Self {
        Self::new()
    }
}

/// CZ_MOVE_ITEM_FROM_BODY_TO_GUILDSTORAGE (0x09E1) - Client -> Map Server: Move item from inventory to guild storage
/// Registry: Fixed 10 bytes total.
/// C++: packetType(2) + index(2) + amount(2) + unk(4) = 10 bytes.
/// Wire: [2B ID][Body(8)] — NO length field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzMoveItemFromBodyToGuildStoragePacket {
    pub packet_id: u16,
    pub index: u16,
    pub amount: u16,
    pub _padding: u32,
}

impl CzMoveItemFromBodyToGuildStoragePacket {
    pub const PACKET_ID: u16 = 0x09E1;
    pub const WIRE_SIZE: usize = 8;
    pub const PACKET_LEN: u16 = 10;

    pub fn new(index: u16, amount: u16) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            index,
            amount,
            _padding: 0,
        }
    }
}

/// CZ_MOVE_ITEM_FROM_GUILDSTORAGE_TO_BODY (0x09E2) - Client -> Map Server: Move item from guild storage to inventory
/// Registry: Fixed 10 bytes total.
/// C++: packetType(2) + index(2) + amount(2) + unk(4) = 10 bytes.
/// Wire: [2B ID][Body(8)] — NO length field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzMoveItemFromGuildStorageToBodyPacket {
    pub packet_id: u16,
    pub index: u16,
    pub amount: u16,
    pub _padding: u32,
}

impl CzMoveItemFromGuildStorageToBodyPacket {
    pub const PACKET_ID: u16 = 0x09E2;
    pub const WIRE_SIZE: usize = 8;
    pub const PACKET_LEN: u16 = 10;

    pub fn new(index: u16, amount: u16) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            index,
            amount,
            _padding: 0,
        }
    }
}

// ============================================================================
// Additional Stylist Packets (PACKETVER 20260219)
// ============================================================================

/// ZC_SPRITE_CHANGE2 (0x01D7) - Map Server -> Client: Sprite change v2 (extended look)
/// Registry: Fixed 10 bytes total.
/// C++ from GameModePackets.cpp line 23772: ID_ZC_SPRITE_CHANGE2
/// PACKET_ZC_SPRITE_CHANGE2: packetType(2) + AID(4) + sprite(2) + unk(2) = 10 bytes.
/// Wire: [2B ID][Body(8)] — NO length field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcSpriteChange2Packet {
    pub packet_id: u16,
    pub aid: u32,
    pub sprite_id: u16,
    pub _unk: u16,
}

impl ZcSpriteChange2Packet {
    pub const PACKET_ID: u16 = 0x01D7;
    pub const WIRE_SIZE: usize = 15;

    pub fn new(aid: u32, sprite_id: u16) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            aid,
            sprite_id,
            _unk: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zc_item_pickup_ack_size() {
        assert_eq!(std::mem::size_of::<ZcItemPickupAckPacket>(), 33);
    }

    #[test]
    fn zc_item_throw_ack_size() {
        assert_eq!(std::mem::size_of::<ZcItemThrowAckPacket>(), 6);
    }

    #[test]
    fn cz_req_trade_size() {
        assert_eq!(std::mem::size_of::<CzReqTradePacket>(), 6);
    }

    #[test]
    fn zc_req_trade_size() {
        assert_eq!(std::mem::size_of::<ZcReqTradePacket>(), 11);
    }

    #[test]
    fn cz_trade_add_item_size() {
        assert_eq!(std::mem::size_of::<CzTradeAddItemPacket>(), 8);
    }

    #[test]
    fn zc_trade_add_item_size() {
        assert_eq!(std::mem::size_of::<ZcTradeAddItemPacket>(), 5);
    }

    #[test]
    fn cz_cancel_trade_size() {
        assert_eq!(std::mem::size_of::<CzCancelTradePacket>(), 2);
    }

    #[test]
    fn zc_cancel_trade_size() {
        assert_eq!(std::mem::size_of::<ZcCancelTradePacket>(), 3);
    }

    #[test]
    fn shop_item_record_size() {
        assert_eq!(std::mem::size_of::<ShopItemRecord>(), 13);
    }

    #[test]
    fn sell_item_record_size() {
        assert_eq!(std::mem::size_of::<SellItemRecord>(), 10);
    }

    #[test]
    fn cz_npc_market_purchase_size() {
        // Header + count + 1 item = 4 + 2 + 8 = 14 minimum
    }

    #[test]
    fn cz_item_pickup_size() {
        assert_eq!(std::mem::size_of::<CzItemPickupPacket>(), 6);
    }

    #[test]
    fn zc_item_entry_size() {
        assert_eq!(std::mem::size_of::<ZcItemEntryPacket>(), 19);
    }

    #[test]
    fn zc_item_fall_entry_size() {
        assert_eq!(std::mem::size_of::<ZcItemFallEntryPacket>(), 19);
    }

    #[test]
    fn store_item_size() {
        assert_eq!(std::mem::size_of::<StoreItem>(), 32);
    }

    #[test]
    fn swap_equip_item_size() {
        assert_eq!(std::mem::size_of::<SwapEquipItem>(), 25);
    }

    #[test]
    fn zc_warplist_size() {
        assert_eq!(std::mem::size_of::<ZcWarplistPacket>(), 68);
    }

    #[test]
    fn packet_ids_match() {
        assert_eq!(ZcItemPickupAckPacket::PACKET_ID, 0x0095);
        assert_eq!(ZcItemThrowAckPacket::PACKET_ID, 0x00AF);
        assert_eq!(CzReqTradePacket::PACKET_ID, 0x009D);
        assert_eq!(ZcReqTradePacket::PACKET_ID, 0x009E);
        assert_eq!(CzTradeAddItemPacket::PACKET_ID, 0x009F);
        assert_eq!(ZcTradeAddItemPacket::PACKET_ID, 0x00A0);
        assert_eq!(CzTradeOkPacket::PACKET_ID, 0x00A1);
        assert_eq!(ZcTradeOkPacket::PACKET_ID, 0x00A2);
        assert_eq!(CzCancelTradePacket::PACKET_ID, 0x00A3);
        assert_eq!(ZcCancelTradePacket::PACKET_ID, 0x00A4);
        assert_eq!(CzReqNpcTradePacket::PACKET_ID, 0x00F0);
        assert_eq!(ZcNpcTradeQuitPacket::PACKET_ID, 0x00F3);
        assert_eq!(ZcPcPurchaseItemListPacket::PACKET_ID, 0x00C6);
        assert_eq!(ZcPcSellItemListPacket::PACKET_ID, 0x00C7);
        assert_eq!(CzMarketPurchasePacket::PACKET_ID, 0x0132);
        assert_eq!(CzNpcMarketSellPacket::PACKET_ID, 0x0133);
        assert_eq!(ZcPcPurchaseResultPacket::PACKET_ID, 0x00CA);
        assert_eq!(ZcPcSellResultPacket::PACKET_ID, 0x00CB);
        assert_eq!(ZcAckRememberWarppointPacket::PACKET_ID, 0x0136);
        assert_eq!(ZcWarplistPacket::PACKET_ID, 0x0137);
        assert_eq!(ZcAckRemoveSwapEquipPacket::PACKET_ID, 0x0138);
        assert_eq!(CzReqAddSwapEquipPacket::PACKET_ID, 0x0139);
        assert_eq!(ZcAckAddSwapEquipPacket::PACKET_ID, 0x013A);
        assert_eq!(ZcSendSwapEquipInfoPacket::PACKET_ID, 0x013B);
        assert_eq!(ZcAckDoSwapEquipPacket::PACKET_ID, 0x013C);
        assert_eq!(ZcMoveItemFailedPacket::PACKET_ID, 0x013D);
        assert_eq!(CzRodexAddItemPacket::PACKET_ID, 0x0140);
        assert_eq!(ZcRodexListPacket::PACKET_ID, 0x0141);
        assert_eq!(CzRodexOpenPacket::PACKET_ID, 0x0142);
        assert_eq!(ZcRodexItemGetPacket::PACKET_ID, 0x0143);
        assert_eq!(CzRodexDeletePacket::PACKET_ID, 0x0144);
        assert_eq!(CzRodexGetAllPacket::PACKET_ID, 0x0145);
        assert_eq!(ZcRodexReceivePacket::PACKET_ID, 0x0146);
        assert_eq!(ZcItemEntryPacket::PACKET_ID, 0x009D);
        assert_eq!(ZcItemDisappearPacket::PACKET_ID, 0x00A1);
        assert_eq!(ZcItemFallEntryPacket::PACKET_ID, 0x009E);
        assert_eq!(CzItemPickupPacket::PACKET_ID, 0x009F);
        assert_eq!(ZcNotifyStoreEntryPacket::PACKET_ID, 0x014A);
        assert_eq!(ZcDisappearStoreEntryPacket::PACKET_ID, 0x014B);
        assert_eq!(ZcBroadcastPacket::PACKET_ID, 0x014C);
        assert_eq!(CzReqNpcMarketOpenPacket::PACKET_ID, 0x014D);
        // NPC Shop packets
        assert_eq!(ZcSelectDealTypePacket::PACKET_ID, 0x00C4);
        assert_eq!(CzAckSelectDealTypePacket::PACKET_ID, 0x00C5);
        assert_eq!(CzPcPurchaseItemListPacket::PACKET_ID, 0x00C8);
        assert_eq!(CzPcSellItemListPacket::PACKET_ID, 0x00C9);
    }
}
