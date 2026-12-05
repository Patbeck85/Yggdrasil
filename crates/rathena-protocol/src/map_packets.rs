//! Map & Movement packet structs for PACKETVER 20260219.
//! Byte-for-byte compatible with RODecomp reference client.

/// ZoneEnterPacket / CZ_ENTER2 (0x0436) - Client -> Map Server: Enter zone request
/// Registry: Fixed 23 bytes total. Struct size = 23 (matches registry).
/// Wire format: [2B ID][Body] (NO length field on wire for Fixed packets)
/// C++ ZoneEnterPacket: packetType(2) + aid(4) + gid(4) + authCode(4) + padding[4] + clientTime(4) + sex(1) = 23
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzEnter2Packet {
    pub packet_id: u16,
    pub aid: u32,
    pub gid: u32,
    pub auth_code: i32,
    pub _padding: [u8; 4],
    pub client_time: u32,
    pub sex: u8,
}

impl CzEnter2Packet {
    pub const PACKET_ID: u16 = 0x0436;
    pub const PACKET_LEN: u16 = 23;

    pub fn new(aid: u32, gid: u32, auth_code: i32, client_time: u32, sex: u8) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            aid,
            gid,
            auth_code,
            _padding: [0; 4],
            client_time,
            sex,
        }
    }
}

impl Default for CzEnter2Packet {
    fn default() -> Self {
        Self::new(0, 0, 0, 0, 0)
    }
}

/// ZC_AID (0x0283) - Map Server -> Client: AID notification
/// Registry: Fixed 20 bytes total. Struct size = 20.
/// C++ PACKET_ZC_AID: packetType(2) + aid(4) + gid(4) + authCode(4) + unk1(4) + unk2(2) = 20
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcAidPacket {
    pub packet_id: u16,
    pub aid: u32,
    pub gid: u32,
    pub auth_code: i32,
    pub unk1: i32,
    pub unk2: u16,
}

impl ZcAidPacket {
    pub const PACKET_ID: u16 = 0x0283;
    pub const PACKET_LEN: u16 = 20;
}

/// ZC_ACCEPT_ENTER - Map Server -> Client: Accept enter map
/// Registry: Fixed 11 bytes total. Struct size = 11.
/// Exact C++ struct unknown - using minimal placeholder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcAcceptEnterPacket {
    pub packet_id: u16,
    pub result: u8,
    pub _padding: [u8; 8], // Pad to 11 bytes
}

impl ZcAcceptEnterPacket {
    pub const PACKET_ID: u16 = 0x0073; // ID_ZC_ACCEPT_ENTER per vendor/rodecomp-ref PacketId.h
    pub const PACKET_LEN: u16 = 11;
}

/// CZ_NOTIFY_ACTORINIT (0x007D) - Client -> Map Server: Actor init notification
/// Registry: Fixed 2 bytes total. NO header on wire! Just packetType.
/// C++ PACKET_CZ_NOTIFY_ACTORINIT: packetType(2) = 2 bytes
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzNotifyActorInitPacket {
    pub packet_id: u16,
}

impl CzNotifyActorInitPacket {
    pub const PACKET_ID: u16 = 0x007D;
    pub const PACKET_LEN: u16 = 2;

    pub fn new() -> Self {
        Self {
            packet_id: Self::PACKET_ID,
        }
    }
}

impl Default for CzNotifyActorInitPacket {
    fn default() -> Self {
        Self::new()
    }
}

/// CZ_REQUEST_MOVE (0x0085) - Client -> Map Server: Request move (legacy)
/// Registry: Fixed 10 bytes total. Struct size = 10.
/// Wire: [2B ID][Body(8)]. Body: destination[3] + padding[5] = 8.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzRequestMovePacket {
    pub packet_id: u16,
    pub destination: [u8; 3],
    pub _padding: [u8; 5],
}

impl CzRequestMovePacket {
    pub const PACKET_ID: u16 = 0x0085;
    pub const PACKET_LEN: u16 = 10;

    pub fn new(dest_x: u16, dest_y: u16) -> Self {
        let mut packet = Self {
            packet_id: Self::PACKET_ID,
            destination: [0; 3],
            _padding: [0; 5],
        };
        packet.destination[0] = (dest_x & 0xFF) as u8;
        packet.destination[1] = ((dest_x >> 8) & 0x0F) as u8 | (((dest_y & 0x0F) as u8) << 4);
        packet.destination[2] = ((dest_y >> 4) & 0xFF) as u8;
        packet
    }
}

impl Default for CzRequestMovePacket {
    fn default() -> Self {
        Self::new(0, 0)
    }
}

/// CZ_REQUEST_MOVE2 (0x035F) - Client -> Map Server: Request move v2
/// Registry: Fixed 10 bytes total. Struct size = 10.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzRequestMove2Packet {
    pub packet_id: u16,
    pub destination: [u8; 3],
    pub _padding: [u8; 5],
}

impl CzRequestMove2Packet {
    pub const PACKET_ID: u16 = 0x035F;
    pub const PACKET_LEN: u16 = 10;

    pub fn new(dest_x: u16, dest_y: u16) -> Self {
        let mut packet = Self {
            packet_id: Self::PACKET_ID,
            destination: [0; 3],
            _padding: [0; 5],
        };
        packet.destination[0] = (dest_x & 0xFF) as u8;
        packet.destination[1] = ((dest_x >> 8) & 0x0F) as u8 | (((dest_y & 0x0F) as u8) << 4);
        packet.destination[2] = ((dest_y >> 4) & 0xFF) as u8;
        packet
    }
}

impl Default for CzRequestMove2Packet {
    fn default() -> Self {
        Self::new(0, 0)
    }
}

/// CZ_ITEM_PICKUP2 (0x0362) - Client -> Map Server: Pickup item v2
/// Registry: Fixed 6 bytes total. Struct size = 6.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzItemPickup2Packet {
    pub packet_id: u16,
    pub item_id: u32,
}

impl CzItemPickup2Packet {
    pub const PACKET_ID: u16 = 0x0362;
    pub const PACKET_LEN: u16 = 6;

    pub fn new(item_id: u32) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            item_id,
        }
    }
}

impl Default for CzItemPickup2Packet {
    fn default() -> Self {
        Self::new(0)
    }
}

/// CZ_SHORTCUT_KEY_CHANGE (0x02BA) - Client -> Map Server: Change shortcut key
/// Registry: Fixed 11 bytes total. Struct size = 11.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzShortcutKeyChangePacket {
    pub packet_id: u16,
    pub type_: u8,
    pub id: u32,
    pub shortcut: u16,
    pub _padding: [u8; 2],
}

impl CzShortcutKeyChangePacket {
    pub const PACKET_ID: u16 = 0x02BA;
    pub const PACKET_LEN: u16 = 11;

    pub fn new(type_: u8, id: u32, shortcut: u16) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            type_,
            id,
            shortcut,
            _padding: [0; 2],
        }
    }
}

impl Default for CzShortcutKeyChangePacket {
    fn default() -> Self {
        Self::new(0, 0, 0)
    }
}

/// ZC_NOTIFY_MOVE (0x0086) - Map Server -> Client: Notify actor move
/// Registry: Fixed 16 bytes total. Struct size = 16.
/// C++ PACKET_ZC_NOTIFY_MOVE: packetType(2) + aid(4) + moveStartTime(4) + moveData[6] = 16
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcNotifyMovePacket {
    pub packet_id: u16,
    pub aid: u32,
    pub move_start_time: u32,
    pub move_data: [u8; 6],
}

impl ZcNotifyMovePacket {
    pub const PACKET_ID: u16 = 0x0086;
    pub const PACKET_LEN: u16 = 16;
}

/// ZC_STOPMOVE (0x0088) - Map Server -> Client: Stop move
/// Registry: Fixed 8 bytes total? But C++ ActorStopPacket is 10 bytes with packetType.
/// Wire for Fixed: [2B ID][Body]. Registry 8 = 2 ID + 6 body.
/// C++ ActorStopPacket: packetType(2) + aid(4) + x(2) + y(2) = 10 bytes total.
/// Body = aid(4) + x(2) + y(2) = 8. Wire = 10 bytes.
/// Registry might be wrong. Using C++ struct size: 10 bytes wire = 2 ID + 8 body.
/// But we'll make struct size = 10 to match C++.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcStopMovePacket {
    pub packet_id: u16,
    pub aid: u32,
    pub x: u16,
    pub y: u16,
}

impl ZcStopMovePacket {
    pub const PACKET_ID: u16 = 0x0088;
    pub const PACKET_LEN: u16 = 10; // Actual wire size from C++ struct
}

/// ZC_NPCACK_MAPMOVE (0x0091) - Map Server -> Client: NPC ack map move
/// Registry: Fixed 7 bytes total? C++ MapMovePacket: packetType(2) + mapName[16] + x(2) + y(2) = 22.
/// Registry might be wrong. Using C++ struct: 22 bytes wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcNpcAckMapMovePacket {
    pub packet_id: u16,
    pub map_name: [u8; 16],
    pub x: u16,
    pub y: u16,
}

impl ZcNpcAckMapMovePacket {
    pub const PACKET_ID: u16 = 0x0091;
    pub const PACKET_LEN: u16 = 22; // Actual wire size from C++ struct
}

/// ZC_NOTIFY_VANISH (0x0080) - Map Server -> Client: Actor vanish
/// Registry: Fixed 7 bytes total. Struct size = 7.
/// C++: packetType(2) + aid(4) + type(1) = 7 bytes wire (ActorDisappearPacket).
/// Body = aid(4) + type(1). Wire = 2 + 5 = 7.
/// Type: 0 = CLR_OUTSIGHT (out of sight), 1 = CLR_DEAD (dead).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcNotifyVanishPacket {
    pub packet_id: u16,
    pub aid: u32,
    pub vanish_type: u8,
}

impl ZcNotifyVanishPacket {
    pub const PACKET_ID: u16 = 0x0080;
    pub const PACKET_LEN: u16 = 7;
}

/// Actor entry packet variants (S2C variable length)
/// These are used for ZC_NOTIFY_NEWENTRY, ZC_NOTIFY_STANDENTRY, ZC_NOTIFY_MOVEENTRY
/// The actual struct depends on the sub-packet ID.
/// Variable packets use PacketHeader (4 bytes) on wire: [2B ID][2B Len][Body]
/// C++ structs include packetType(2) + packetLength(2) + body.
/// Rust struct: PacketHeader(4) + body = C++ static_assert size.
/// Common base for actor entry packets (NEWENTRY/STANDENTRY variants)
/// Not directly used - use specific variants below.
/// ZC_NOTIFY_STANDENTRY (0x0078) - Actor stand entry (basic)
/// Fixed size (old format). C++ ActorStandEntryPacket (old) = 64 bytes (0x40).
/// Wire format: [2B ID][Body(62)] - NO length field.
/// C++: packetType(2) + aid(4) + speed(2) + body_state(2) + health_state(2) + effect_state(4) + job(2) + head(2) + weapon(4) + shield(4) + accessory(2) + accessory2(2) + accessory3(2) + head_palette(2) + body_palette(2) + head_dir(2) + guild_id(4) + guild_version(2) + honor(2) + virtue(4) + pk_mode(1) + sex(1) + pos_dir[3](3) + x_size(1) + y_size(1) + state(1) + level(2) + font(2) = 64
/// Rust: packet_id(2) + body(62) = 64.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ActorStandEntryPacketOld {
    pub packet_id: u16,
    pub aid: u32,
    pub speed: i16,
    pub body_state: i16,
    pub health_state: i16,
    pub effect_state: i32,
    pub job: i16,
    pub head: i16,
    pub weapon: i32,
    pub shield: i32,
    pub accessory: i16,
    pub accessory2: i16,
    pub accessory3: i16,
    pub head_palette: i16,
    pub body_palette: i16,
    pub head_dir: i16,
    pub guild_id: i32,
    pub guild_version: i16,
    pub honor: i16,
    pub virtue: i32,
    pub pk_mode: u8,
    pub sex: u8,
    pub pos_dir: [u8; 3],
    pub x_size: u8,
    pub y_size: u8,
    pub state: u8,
    pub level: i16,
    pub font: i16,
}

impl ActorStandEntryPacketOld {
    pub const FIXED_SIZE: usize = 64; // 0x40 from C++ static_assert
}

/// ZC_NOTIFY_NEWENTRY (0x0079) - Actor new entry
/// Fixed size. C++ ActorTypedEntryPacket = 55 bytes (0x37).
/// Wire format: [2B ID][Body(53)] - NO length field.
/// C++: packetType(2) + object_type(1) + aid(4) + speed(2) + body_state(2) + health_state(2) + effect_state(2) + job(2) + head(2) + weapon(2) + accessory(2) + shield(2) + accessory2(2) + accessory3(2) + head_palette(2) + body_palette(2) + head_dir(2) + guild_id(4) + guild_version(2) + honor(2) + virtue(2) + pk_mode(1) + sex(1) + pos_dir[3](3) + x_size(1) + y_size(1) + state(1) + level(2) = 55
/// Rust: packet_id(2) + body(53) = 55.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ActorTypedEntryPacket {
    pub packet_id: u16,
    pub object_type: u8,
    pub aid: u32,
    pub speed: i16,
    pub body_state: i16,
    pub health_state: i16,
    pub effect_state: i16,
    pub job: i16,
    pub head: i16,
    pub weapon: i16,
    pub accessory: i16,
    pub shield: i16,
    pub accessory2: i16,
    pub accessory3: i16,
    pub head_palette: i16,
    pub body_palette: i16,
    pub head_dir: i16,
    pub guild_id: i32,
    pub guild_version: i16,
    pub honor: i16,
    pub virtue: i16,
    pub pk_mode: u8,
    pub sex: u8,
    pub pos_dir: [u8; 3],
    pub x_size: u8,
    pub y_size: u8,
    pub state: u8,
    pub level: i16,
}

impl ActorTypedEntryPacket {
    pub const FIXED_SIZE: usize = 55; // 0x37 from C++ static_assert
}

/// ZC_NOTIFY_STANDENTRY_NPC (0x007C) - NPC stand entry
/// Fixed size. C++ NpcStandEntryPacket = 44 bytes (0x2C).
/// Wire: [2B ID][Body(42)] - NO length field.
/// C++: packetType(2) + objectType(1) + aid(4) + speed(2) + bodyState(2) + healthState(2) + effectState(2) + head(2) + weapon(2) + accessory(2) + job(2) + shield(2) + accessory2(2) + accessory3(2) + headPalette(2) + bodyPalette(2) + headDir(2) + pkMode(1) + sex(1) + posDir[3](3) + xSize(1) + ySize(1) + actorFlags(2) = 44
/// Rust: packet_id(2) + body(42) = 44.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct NpcStandEntryPacket {
    pub packet_id: u16,
    pub object_type: u8,
    pub aid: u32,
    pub speed: i16,
    pub body_state: i16,
    pub health_state: i16,
    pub effect_state: i16,
    pub head: i16,
    pub weapon: i16,
    pub accessory: i16,
    pub job: i16,
    pub shield: i16,
    pub accessory2: i16,
    pub accessory3: i16,
    pub head_palette: i16,
    pub body_palette: i16,
    pub head_dir: i16,
    pub pk_mode: u8,
    pub sex: u8,
    pub pos_dir: [u8; 3],
    pub x_size: u8,
    pub y_size: u8,
    pub actor_flags: u16,
}

impl NpcStandEntryPacket {
    pub const FIXED_SIZE: usize = 44; // 0x2C from C++ static_assert
}

/// ZC_NOTIFY_MOVEENTRY (0x0087) - Actor move entry
/// Variable length. C++ ActorMoveEntryPacket (GameModePackets) = 88 bytes (0x58).
/// Wire: [2B ID][2B Len][Body(84)].
/// C++: packetType(2) + packetLength(2) + objectType(1) + aid(4) + gid(4) + speed(2) + bodyState(2) + healthState(2) + effectState(4) + job(2) + head(2) + weapon(8) + accessory(2) + moveStartTime(4) + accessory2(2) + accessory3(2) + headPalette(2) + bodyPalette(2) + headDir(2) + robe(2) + guildId(4) + guildVersion(2) + honor(2) + virtue(4) + pkMode(1) + sex(1) + moveData[6](6) + xSize(1) + ySize(1) + level(2) + font(2) + maxHp(4) + hp(4) + isBoss(1) = 88
/// Rust: packet_id(2) + packet_length(2) + body(84) = 88. NO body field at end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ActorMoveEntryPacket {
    pub packet_id: u16,
    pub packet_length: u16,
    pub object_type: u8,
    pub aid: u32,
    pub gid: u32,
    pub speed: i16,
    pub body_state: i16,
    pub health_state: i16,
    pub effect_state: i32,
    pub job: i16,
    pub head: i16,
    pub weapon: i64,
    pub accessory: i16,
    pub move_start_time: u32,
    pub accessory2: i16,
    pub accessory3: i16,
    pub head_palette: i16,
    pub body_palette: i16,
    pub head_dir: i16,
    pub robe: i16,
    pub guild_id: i32,
    pub guild_version: i16,
    pub honor: i16,
    pub virtue: i32,
    pub pk_mode: u8,
    pub sex: u8,
    pub move_data: [u8; 6],
    pub x_size: u8,
    pub y_size: u8,
    pub level: i16,
    pub font: i16,
    pub max_hp: i32,
    pub hp: i32,
    pub is_boss: u8,
}

impl ActorMoveEntryPacket {
    pub const FIXED_SIZE: usize = 88; // 0x58 from C++ static_assert
}

/// Actor Move Entry Body Packet (extends ActorMoveEntryPacket with body field)
/// C++ ActorMoveEntryBodyPacket = 90 bytes (0x5A).
/// C++: ActorMoveEntryPacket(88) + body(2) = 90.
/// Rust: ActorMoveEntryPacket(88) + body(2) = 90.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ActorMoveEntryBodyPacket {
    pub base: ActorMoveEntryPacket,
    pub body: i16,
}

impl ActorMoveEntryBodyPacket {
    pub const FIXED_SIZE: usize = 90; // 0x5A from C++ static_assert
}

/// Actor Move Entry Legacy Packet (older version)
/// C++ ActorMoveEntryLegacyPacket = 84 bytes (0x54).
/// C++: packetType(2) + packetLength(2) + objectType(1) + aid(4) + speed(2) + bodyState(2) + healthState(2) + effectState(4) + job(2) + head(2) + weapon(4) + shield(4) + accessory(2) + moveStartTime(4) + accessory2(2) + accessory3(2) + headPalette(2) + bodyPalette(2) + headDir(2) + robe(2) + guildId(4) + guildVersion(2) + honor(2) + virtue(4) + pkMode(1) + sex(1) + moveData[6](6) + xSize(1) + ySize(1) + level(2) + font(2) + maxHp(4) + hp(4) + isBoss(1) = 84
/// NO body field at end.
/// Rust: packet_id(2) + packet_length(2) + body(80) = 84.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ActorMoveEntryLegacyPacket {
    pub packet_id: u16,
    pub packet_length: u16,
    pub object_type: u8,
    pub aid: u32,
    pub speed: i16,
    pub body_state: i16,
    pub health_state: i16,
    pub effect_state: i32,
    pub job: i16,
    pub head: i16,
    pub weapon: i32,
    pub shield: i32,
    pub accessory: i16,
    pub move_start_time: u32,
    pub accessory2: i16,
    pub accessory3: i16,
    pub head_palette: i16,
    pub body_palette: i16,
    pub head_dir: i16,
    pub robe: i16,
    pub guild_id: i32,
    pub guild_version: i16,
    pub honor: i16,
    pub virtue: i32,
    pub pk_mode: u8,
    pub sex: u8,
    pub move_data: [u8; 6],
    pub x_size: u8,
    pub y_size: u8,
    pub level: i16,
    pub font: i16,
    pub max_hp: i32,
    pub hp: i32,
    pub is_boss: u8,
}

impl ActorMoveEntryLegacyPacket {
    pub const FIXED_SIZE: usize = 84; // 0x54 from static_assert
}

/// Actor Stand Entry Packet (modern version with packet_length)
/// C++ ActorStandEntryPacket (EntityInit) = 84 bytes (0x54).
/// C++: packetType(2) + packetLength(2) + objectType(1) + accountId(4) + characterId(4) + speed(2) + bodyState(2) + healthState(2) + effectState(4) + job(2) + head(2) + weapon(8) + accessory(2) + accessory2(2) + accessory3(2) + headPalette(2) + bodyPalette(2) + headDirection(2) + robe(2) + guildId(4) + emblemVersion(2) + honor(2) + virtue(4) + isPkModeOn(1) + sex(1) + posDir[3](3) + xSize(1) + ySize(1) + state(1) + level(2) + font(2) + maxHp(4) + hp(4) + isBoss(1) + body(2) = 84
/// Rust: packet_id(2) + packet_length(2) + body(80) = 84.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ActorStandEntryPacket {
    pub packet_id: u16,
    pub packet_length: u16,
    pub object_type: u8,
    pub account_id: u32,
    pub character_id: u32,
    pub speed: u16,
    pub body_state: u16,
    pub health_state: u16,
    pub effect_state: u32,
    pub job: u16,
    pub head: u16,
    pub weapon: i64,
    pub accessory: u16,
    pub accessory2: u16,
    pub accessory3: u16,
    pub head_palette: u16,
    pub body_palette: u16,
    pub head_direction: u16,
    pub robe: u16,
    pub guild_id: u32,
    pub emblem_version: u16,
    pub honor: u16,
    pub virtue: u32,
    pub is_pk_mode_on: u8,
    pub sex: u8,
    pub pos_dir: [u8; 3],
    pub x_size: u8,
    pub y_size: u8,
    pub state: u8,
    pub level: u16,
    pub font: u16,
    pub max_hp: i32,
    pub hp: i32,
    pub is_boss: u8,
    pub body: u16,
}

impl ActorStandEntryPacket {
    pub const FIXED_SIZE: usize = 84; // 0x54 from C++ static_assert
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cz_enter2_size() {
        assert_eq!(std::mem::size_of::<CzEnter2Packet>(), 23);
    }

    #[test]
    fn zc_aid_size() {
        assert_eq!(std::mem::size_of::<ZcAidPacket>(), 20);
    }

    #[test]
    fn cz_notify_actor_init_size() {
        assert_eq!(std::mem::size_of::<CzNotifyActorInitPacket>(), 2);
    }

    #[test]
    fn cz_request_move_size() {
        assert_eq!(std::mem::size_of::<CzRequestMovePacket>(), 10);
    }

    #[test]
    fn cz_request_move2_size() {
        assert_eq!(std::mem::size_of::<CzRequestMove2Packet>(), 10);
    }

    #[test]
    fn zc_notify_move_size() {
        assert_eq!(std::mem::size_of::<ZcNotifyMovePacket>(), 16);
    }

    #[test]
    fn zc_stop_move_size() {
        assert_eq!(std::mem::size_of::<ZcStopMovePacket>(), 10);
    }

    #[test]
    fn zc_npc_ack_map_move_size() {
        assert_eq!(std::mem::size_of::<ZcNpcAckMapMovePacket>(), 22);
    }

    #[test]
    fn zc_notify_vanish_size() {
        assert_eq!(std::mem::size_of::<ZcNotifyVanishPacket>(), 7);
    }

    #[test]
    fn actor_move_entry_size() {
        assert_eq!(std::mem::size_of::<ActorMoveEntryPacket>(), 88);
    }

    #[test]
    fn actor_move_entry_body_size() {
        assert_eq!(std::mem::size_of::<ActorMoveEntryBodyPacket>(), 90);
    }

    #[test]
    fn actor_move_entry_legacy_size() {
        assert_eq!(std::mem::size_of::<ActorMoveEntryLegacyPacket>(), 84);
    }

    #[test]
    fn actor_stand_entry_size() {
        assert_eq!(std::mem::size_of::<ActorStandEntryPacket>(), 84);
    }

    #[test]
    fn actor_typed_entry_size() {
        assert_eq!(std::mem::size_of::<ActorTypedEntryPacket>(), 55);
    }

    #[test]
    fn npc_stand_entry_size() {
        assert_eq!(std::mem::size_of::<NpcStandEntryPacket>(), 44);
    }

    #[test]
    fn actor_stand_entry_old_size() {
        assert_eq!(std::mem::size_of::<ActorStandEntryPacketOld>(), 64);
    }

    #[test]
    fn packet_ids_match() {
        assert_eq!(CzEnter2Packet::PACKET_ID, 0x0436);
        assert_eq!(ZcAidPacket::PACKET_ID, 0x0283);
        assert_eq!(CzNotifyActorInitPacket::PACKET_ID, 0x007D);
        assert_eq!(CzRequestMovePacket::PACKET_ID, 0x0085);
        assert_eq!(CzRequestMove2Packet::PACKET_ID, 0x035F);
        assert_eq!(ZcNotifyMovePacket::PACKET_ID, 0x0086);
        assert_eq!(ZcStopMovePacket::PACKET_ID, 0x0088);
        assert_eq!(ZcNpcAckMapMovePacket::PACKET_ID, 0x0091);
        assert_eq!(ZcNotifyVanishPacket::PACKET_ID, 0x0080);
    }
}
