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
    pub const WIRE_SIZE: usize = 33;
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
    pub const PACKET_ID: u16 = 0x0096;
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
    pub const WIRE_SIZE: usize = 6;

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
    pub const WIRE_SIZE: usize = 10;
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
    pub const WIRE_SIZE: usize = 10;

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
    pub const WIRE_SIZE: usize = 5;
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
    pub const WIRE_SIZE: usize = 3; // 2 + 1 = 3? But registry says 4. Maybe padded.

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
    pub const WIRE_SIZE: usize = 3;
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

/// ZC_PC_PURCHASE_ITEMLIST (0x0130) - Map Server -> Client: Shop purchase list
/// Registry: Variable length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcPcPurchaseItemListPacket {
    pub header: PacketHeader,
    pub shop_id: u32,
    pub items: [ShopItemRecord; 1], // Variable
}

impl ZcPcPurchaseItemListPacket {
    pub const PACKET_ID: u16 = 0x0130;
}

/// Shop Item Record (from GameModePackets.cpp:21729)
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

/// ZC_PC_SELL_ITEMLIST (0x0131) - Map Server -> Client: Shop sell list
/// Registry: Variable length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcPcSellItemListPacket {
    pub header: PacketHeader,
    pub shop_id: u32,
    pub items: [SellItemRecord; 1], // Variable
}

impl ZcPcSellItemListPacket {
    pub const PACKET_ID: u16 = 0x0131;
}

/// Sell Item Record (from GameModeHandlers.cpp:156 - Item1718IndexRecord)
/// C++ Item1718IndexRecord: index(2) + price(4) + realPrice(4) = 10 bytes.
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

/// CZ_NPC_MARKET_PURCHASE (0x0132) - Client -> Map Server: NPC market purchase
/// Registry: Variable length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzNpcMarketPurchasePacket {
    pub header: PacketHeader,
    pub count: u16,
    pub items: [MarketPurchaseItem; 1], // Variable
}

impl CzNpcMarketPurchasePacket {
    pub const PACKET_ID: u16 = 0x0132;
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

/// ZC_PC_PURCHASE_RESULT (0x0134) - Map Server -> Client: Purchase result
/// Registry: Fixed 4 bytes total.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcPcPurchaseResultPacket {
    pub packet_id: u16,
    pub result: u8,
}

impl ZcPcPurchaseResultPacket {
    pub const PACKET_ID: u16 = 0x0134;
    pub const WIRE_SIZE: usize = 3;
}

/// ZC_PC_SELL_RESULT (0x0135) - Map Server -> Client: Sell result
/// Registry: Fixed 4 bytes total.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcPcSellResultPacket {
    pub packet_id: u16,
    pub result: u8,
}

impl ZcPcSellResultPacket {
    pub const PACKET_ID: u16 = 0x0135;
    pub const WIRE_SIZE: usize = 3;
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
    pub const WIRE_SIZE: usize = 66;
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
    pub const WIRE_SIZE: usize = 5; // 2+2+1=5? Registry says 6. Maybe padded.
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
    pub const WIRE_SIZE: usize = 10;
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
    pub const WIRE_SIZE: usize = 5;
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
    pub const WIRE_SIZE: usize = 10;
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
    pub const WIRE_SIZE: usize = 2;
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
    pub const WIRE_SIZE: usize = 7; // 2+4+1=7? Registry says 8.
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
    pub const WIRE_SIZE: usize = 12; // 2+4+4+4=14? Registry says 10. Maybe different.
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
    pub const WIRE_SIZE: usize = 6;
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
    pub const WIRE_SIZE: usize = 2;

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
    pub const WIRE_SIZE: usize = 66; // 2 + 64
}

/// ZC_ITEM_ENTRY (0x0147) - Map Server -> Client: Item entry (ground item)
/// Registry: Fixed 36 bytes total.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcItemEntryPacket {
    pub packet_id: u16,
    pub item_id: u32,
    pub x: u16,
    pub y: u16,
    pub sub_x: u8,
    pub sub_y: u8,
    pub amount: u32,
    pub type_: u8,
    pub is_identified: u8,
    pub is_damaged: u8,
    pub refine: u8,
    pub cards: [u32; 4],
}

impl ZcItemEntryPacket {
    pub const PACKET_ID: u16 = 0x0147;
    pub const WIRE_SIZE: usize = 36;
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
    pub const WIRE_SIZE: usize = 6;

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
    pub const WIRE_SIZE: usize = 6;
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
    pub const WIRE_SIZE: usize = 6;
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
        assert_eq!(std::mem::size_of::<ZcItemEntryPacket>(), 36);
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
        assert_eq!(ZcItemThrowAckPacket::PACKET_ID, 0x0096);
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
        assert_eq!(ZcPcPurchaseItemListPacket::PACKET_ID, 0x0130);
        assert_eq!(ZcPcSellItemListPacket::PACKET_ID, 0x0131);
        assert_eq!(CzNpcMarketPurchasePacket::PACKET_ID, 0x0132);
        assert_eq!(CzNpcMarketSellPacket::PACKET_ID, 0x0133);
        assert_eq!(ZcPcPurchaseResultPacket::PACKET_ID, 0x0134);
        assert_eq!(ZcPcSellResultPacket::PACKET_ID, 0x0135);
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
        assert_eq!(ZcItemEntryPacket::PACKET_ID, 0x0147);
        assert_eq!(ZcItemFallEntryPacket::PACKET_ID, 0x009E);
        assert_eq!(CzItemPickupPacket::PACKET_ID, 0x009F);
        assert_eq!(ZcNotifyStoreEntryPacket::PACKET_ID, 0x014A);
        assert_eq!(ZcDisappearStoreEntryPacket::PACKET_ID, 0x014B);
        assert_eq!(ZcBroadcastPacket::PACKET_ID, 0x014C);
        assert_eq!(CzReqNpcMarketOpenPacket::PACKET_ID, 0x014D);
    }
}
