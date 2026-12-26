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
    pub const PACKET_LEN: u16 = 23;

    pub fn new(aid: u32, gid: u32, auth_code: i32, client_time: u32, sex: u8) -> Self {
        Self {
            packet_id: 0x0436,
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
    pub const WIRE_SIZE: usize = 6;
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
    pub const WIRE_SIZE: usize = 11;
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
    pub const WIRE_SIZE: usize = 2;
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
    pub const WIRE_SIZE: usize = 10;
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
    pub const PACKET_LEN: u16 = 10;

    pub fn new(dest_x: u16, dest_y: u16) -> Self {
        let mut packet = Self {
            packet_id: 0x035F,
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
    pub const PACKET_LEN: u16 = 6;

    pub fn new(item_id: u32) -> Self {
        Self {
            packet_id: 0x0362,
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
    pub const WIRE_SIZE: usize = 11;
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
    pub const WIRE_SIZE: usize = 16;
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
    pub const WIRE_SIZE: usize = 10;
    pub const PACKET_LEN: u16 = 10; // Actual wire size from C++ struct
}

/// ZC_NOTIFY_PLAYERMOVE (0x0087) - Map Server -> Client: Eigener Spieler läuft (Self).
/// C++ clif_walkok (vendor/rathena-ref/src/map/clif.cpp):
///   packetType(2) + moveStartTime(4) + moveData[6] = 12 Bytes.
/// Registry (lengths.rs): Fixed 12 → Wire = [2B ID][10B Body], kein Längenfeld.
/// Body = move_start_time(4, monotoner Server-Tick) + move_data(6, packed coords).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcNotifyPlayerMovePacket {
    pub packet_id: u16,
    pub move_start_time: u32,
    pub move_data: [u8; 6],
}

impl ZcNotifyPlayerMovePacket {
    pub const PACKET_ID: u16 = 0x0087;
    pub const WIRE_SIZE: usize = 12;
    pub const PACKET_LEN: u16 = 12; // Actual wire size from C++ struct
}

impl Default for ZcNotifyPlayerMovePacket {
    fn default() -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            move_start_time: 0,
            move_data: [0; 6],
        }
    }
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
    pub const WIRE_SIZE: usize = 22;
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
    pub const WIRE_SIZE: usize = 7;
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

// ============================================================================
// Pet / Mercenary / Homunculus / Elemental packets (DEPTH-3)
// Wortgleich gegen vendor/rodecomp-ref/Source/Client/Mode/GameModePackets.cpp
// und vendor/rathena-ref/src/map/{pet,homunculus,mercenary,elemental,clif}.cpp.
// ============================================================================

/// CZ_PET_MENU (0x01A1) - Client -> Server: Pet Menu waehlen.
/// Registry: Fixed(3) total -> 1 Body-Byte.
/// Body: menu_type(u8)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzPetMenuPacket {
    pub packet_id: u16,
    pub menu_type: u8,
}

impl CzPetMenuPacket {
    pub const PACKET_ID: u16 = 0x01A1;
    pub const WIRE_SIZE: usize = 3;
    pub const PACKET_LEN: u16 = 3;

    pub fn new(menu_type: u8) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            menu_type,
        }
    }
}

/// ZC_PROPERTY_PET (0x01A2) - Map Server -> Client: Pet Property.
/// Registry: Fixed(37) total -> 35 Body-Bytes.
/// Body: pet_id(u32) + class(u16) + name[24] + hunger(u8) + intimacy(u16) + equip(u16) = 35
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcPropertyPetPacket {
    pub packet_id: u16,
    pub pet_id: u32,
    pub class_: u16,
    pub name: [u8; 24],
    pub hunger: u8,
    pub intimacy: u16,
    pub equip: u16,
}

impl ZcPropertyPetPacket {
    pub const PACKET_ID: u16 = 0x01A2;
    pub const WIRE_SIZE: usize = 37;
    pub const PACKET_LEN: u16 = 37;
}

/// ZC_FEED_PET (0x01A3) - Map Server -> Client: Pet-Feed-Ack.
/// Registry: Fixed(7) total -> 5 Body-Bytes.
/// Body: result(u8) + food_item_id(i32)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcFeedPetAck {
    pub packet_id: u16,
    pub result: u8,
    pub food_item_id: i32,
}

impl ZcFeedPetAck {
    pub const PACKET_ID: u16 = 0x01A3;
    pub const WIRE_SIZE: usize = 7;
    pub const PACKET_LEN: u16 = 7;

    pub fn new(result: u8, food_item_id: i32) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            result,
            food_item_id,
        }
    }
}

/// ZC_CHANGESTATE_PET (0x01A4) - Map Server -> Client: Pet Status-Aenderung.
/// Registry: Fixed(11) total -> 9 Body-Bytes.
/// Spiegelt C++ `PetChangeStatePacket`: type(char) + aid(u32) + value(int) = 9.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcPetChangeStatePacket {
    pub packet_id: u16,
    pub pet_state_type: u8,
    pub aid: u32,
    pub value: i32,
}

impl ZcPetChangeStatePacket {
    pub const PACKET_ID: u16 = 0x01A4;
    pub const WIRE_SIZE: usize = 11;
    pub const PACKET_LEN: u16 = 11;

    pub fn new(pet_state_type: u8, aid: u32, value: i32) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            pet_state_type,
            aid,
            value,
        }
    }
}

/// ZC_PET_ACT (0x01AA) - Map Server -> Client: Pet-Aktion.
/// Registry: Fixed(10) total -> 8 Body-Bytes.
/// Body: aid(u32) + act(i32)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcPetActPacket {
    pub packet_id: u16,
    pub aid: u32,
    pub act: i32,
}

impl ZcPetActPacket {
    pub const PACKET_ID: u16 = 0x01AA;
    pub const WIRE_SIZE: usize = 10;
    pub const PACKET_LEN: u16 = 10;
}

/// CZ_PET_EGG_SELECT (0x0388) - Client -> Server: Pet-Ei zum Schluepfen waehlen.
/// Registry: Fixed(4) total -> 2 Body-Bytes.
/// Body: egg_index(i16)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzPetEggSelectPacket {
    pub packet_id: u16,
    pub egg_index: i16,
}

impl CzPetEggSelectPacket {
    pub const PACKET_LEN: u16 = 4;

    pub fn new(egg_index: i16) -> Self {
        Self {
            packet_id: 0x0388,
            egg_index,
        }
    }
}

/// CZ_PET_ACT (0x01A9) - Client -> Server: Pet-Aktion ausfuehren.
/// Registry: Fixed(6) total -> 4 Body-Bytes.
/// Body: act_type(u16) + value(u16)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzPetActPacket {
    pub packet_id: u16,
    pub act_type: u16,
    pub value: u16,
}

impl CzPetActPacket {
    pub const PACKET_ID: u16 = 0x01A9;
    pub const WIRE_SIZE: usize = 6;
    pub const PACKET_LEN: u16 = 6;

    pub fn new(act_type: u16, value: u16) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            act_type,
            value,
        }
    }
}

/// CZ_PET_FOOD (0x022D) - Client -> Server: Pet füttern.
/// Registry: Fixed(5) total -> 3 Body-Bytes.
/// Body: food_item_index(u16) + slot(u8)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzPetFoodPacket {
    pub packet_id: u16,
    pub food_item_index: u16,
    pub slot: u8,
}

impl CzPetFoodPacket {
    pub const PACKET_LEN: u16 = 5;

    pub fn new(food_item_index: u16, slot: u8) -> Self {
        Self {
            packet_id: 0x022D,
            food_item_index,
            slot,
        }
    }
}

/// CZ_RENAME_PET (0x01A5) - Client -> Server: Pet umbenennen.
/// Registry: Fixed(26) total -> 24 Body-Bytes.
/// Body: name[24]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzRenamePetPacket {
    pub packet_id: u16,
    pub name: [u8; 24],
}

impl CzRenamePetPacket {
    pub const PACKET_ID: u16 = 0x01A5;
    pub const WIRE_SIZE: usize = 26;
    pub const PACKET_LEN: u16 = 26;
}

/// Ein Market-Item-Eintrag in ZC_NPC_MARKET_OPEN.
/// Spiegelt C++ `PACKET_ZC_NPC_MARKET_OPEN_sub` (0x0F Byte):
/// nameId(i32) + type(u8) + price(u32) + qty(i32) + weight(u16) = 15
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct MarketItemEntry {
    pub name_id: i32,
    pub item_type: u8,
    pub price: u32,
    pub qty: i32,
    pub weight: u16,
}

/// ZC_NPC_MARKET_OPEN (0x09D5) - Map Server -> Client: Markt oeffnen (Variable).
/// Wire: [2B ID][2B TotalLen][ Body: count(u16) + MarketItemEntry*count ]
#[derive(Debug, Clone, PartialEq, Eq)]
#[repr(C, packed)]
#[non_exhaustive]
pub struct ZcNpcMarketOpenPacket {
    pub packet_id: u16,
    pub packet_length: u16,
    pub count: u16,
    // Variable-length MarketItemEntry-Array folgt im Body (kein festes Feld).
}

impl ZcNpcMarketOpenPacket {
    pub const PACKET_ID: u16 = 0x09D5;
    pub const HEADER_SIZE: usize = 6; // packet_id(2) + packet_length(2) + count(2)

    pub fn new(items: &[MarketItemEntry]) -> Self {
        let item_count = items.len();
        let total_items_size = item_count.saturating_mul(15);
        let packet_length = u16::try_from(Self::HEADER_SIZE.saturating_add(total_items_size)).unwrap_or(u16::MAX);
        let count = u16::try_from(item_count).unwrap_or(u16::MAX);
        Self {
            packet_id: Self::PACKET_ID,
            packet_length,
            count,
        }
    }

    pub fn to_body_bytes(&self, items: &[MarketItemEntry]) -> Vec<u8> {
        let item_count = items.len();
        let total_items_size = item_count.saturating_mul(15);
        let mut b = Vec::with_capacity(2usize.saturating_add(total_items_size));
        b.extend_from_slice(&self.count.to_le_bytes());
        for item in items {
            b.extend_from_slice(&item.name_id.to_le_bytes());
            b.push(item.item_type);
            b.extend_from_slice(&item.price.to_le_bytes());
            b.extend_from_slice(&item.qty.to_le_bytes());
            b.extend_from_slice(&item.weight.to_le_bytes());
        }
        b
    }
}

/// CZ_NPC_MARKET_PURCHASE (0x09D6) - Client -> Server: Markt-Kauf (Variable).
/// Wire: [2B ID][2B TotalLen][ Body: item_index(i32) + amount(i32) ]
#[derive(Debug, Clone, PartialEq, Eq)]
#[repr(C, packed)]
#[non_exhaustive]
pub struct CzNpcMarketPurchasePacket {
    pub packet_id: u16,
    pub packet_length: u16,
    pub item_index: i32,
    pub amount: i32,
}

impl CzNpcMarketPurchasePacket {
    pub const PACKET_ID: u16 = 0x09D6;
    pub const HEADER_SIZE: usize = 12; // packet_id(2) + packet_length(2) + item_index(4) + amount(4)
}

/// ZC_NPC_MARKET_PURCHASE_RESULT (0x09D7) - Map Server -> Client: Kauf-Ergebnis (Variable).
/// Wire: [2B ID][2B TotalLen][ Body: result(i16) + ParaResultRecord* ]
/// ParaResultRecord: item_id(i32) + quantity(i16) + location(i32) = 10 (C++ ParaResultRecord 0x0A)
#[derive(Debug, Clone, PartialEq, Eq)]
#[repr(C, packed)]
#[non_exhaustive]
pub struct ZcNpcMarketPurchaseResultPacket {
    pub packet_id: u16,
    pub packet_length: u16,
    pub result: i16,
}

impl ZcNpcMarketPurchaseResultPacket {
    pub const PACKET_ID: u16 = 0x09D7;
    pub const HEADER_SIZE: usize = 6; // packet_id(2) + packet_length(2) + result(2)

    pub fn new(result: MarketPurchaseResult) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            packet_length: u16::try_from(Self::HEADER_SIZE).unwrap_or(u16::MAX),
            result: result as i16,
        }
    }

    pub fn new_with_items(result: MarketPurchaseResult, items: Vec<(i32, i16, i32)>) -> Self {
        let item_count = items.len();
        let total_items_size = item_count.saturating_mul(10);
        let total_len = u16::try_from(Self::HEADER_SIZE.saturating_add(total_items_size)).unwrap_or(u16::MAX);
        Self {
            packet_id: Self::PACKET_ID,
            packet_length: total_len,
            result: result as i16,
        }
    }

    pub fn to_body_bytes(&self, items: &[(i32, i16, i32)]) -> Vec<u8> {
        let item_count = items.len();
        let total_items_size = item_count.saturating_mul(10);
        let mut b = Vec::with_capacity(2usize.saturating_add(total_items_size));
        b.extend_from_slice(&self.result.to_le_bytes());
        for (item_id, qty, location) in items {
            b.extend_from_slice(&item_id.to_le_bytes());
            b.extend_from_slice(&qty.to_le_bytes());
            b.extend_from_slice(&location.to_le_bytes());
        }
        b
    }
}

/// Kauf-Ergebnis-Codes (spiegelt C++ PURCHASE_* Enum).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarketPurchaseResult {
    Succeed = 0,
    FailMoney = 1,
    FailWeight = 2,
    FailCount = 3,
    FailEachItemCount = 4,
}

/// CZ_NPC_MARKET_CLOSE (0x09D8) - Client -> Server: Markt schliessen.
/// Registry: Fixed(2) total -> 0 Body-Bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzNpcMarketClosePacket {
    pub packet_id: u16,
}

impl CzNpcMarketClosePacket {
    pub const PACKET_ID: u16 = 0x09D8;
    pub const WIRE_SIZE: usize = 2;
    pub const PACKET_LEN: u16 = 2;
}

// ----------------------------------------------------------------------------
// db_roulette Pakete (DEPTH-3)
// ----------------------------------------------------------------------------

/// CZ_REQ_OPEN_ROULETTE (0x0A19) - Client -> Server: Roulette oeffnen.
/// Registry: Fixed(2) total -> 0 Body-Bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzReqOpenRoulettePacket {
    pub packet_id: u16,
}

impl CzReqOpenRoulettePacket {
    pub const PACKET_ID: u16 = 0x0A19;
    pub const WIRE_SIZE: usize = 2;
    pub const PACKET_LEN: u16 = 2;
}

/// CZ_REQ_ROULETTE_INFO (0x0A1B) - Client -> Server: Roulette-Info abfragen.
/// Registry: Fixed(2) total -> 0 Body-Bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzReqRouletteInfoPacket {
    pub packet_id: u16,
}

impl CzReqRouletteInfoPacket {
    pub const PACKET_ID: u16 = 0x0A1B;
    pub const WIRE_SIZE: usize = 2;
    pub const PACKET_LEN: u16 = 2;
}

/// CZ_REQ_CLOSE_ROULETTE (0x0A1D) - Client -> Server: Roulette schliessen.
/// Registry: Fixed(2) total -> 0 Body-Bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzReqCloseRoulettePacket {
    pub packet_id: u16,
}

impl CzReqCloseRoulettePacket {
    pub const PACKET_ID: u16 = 0x0A1D;
    pub const WIRE_SIZE: usize = 2;
    pub const PACKET_LEN: u16 = 2;
}

/// CZ_REQ_GENERATE_ROULETTE (0x0A1F) - Client -> Server: Roulette generieren/ziehen.
/// Registry: Fixed(2) total -> 0 Body-Bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzReqGenerateRoulettePacket {
    pub packet_id: u16,
}

impl CzReqGenerateRoulettePacket {
    pub const PACKET_ID: u16 = 0x0A1F;
    pub const WIRE_SIZE: usize = 2;
    pub const PACKET_LEN: u16 = 2;
}

/// CZ_RECV_ROULETTE_ITEM (0x0A21) - Client -> Server: Roulette-Item empfangen.
/// Registry: Fixed(3) total -> 1 Body-Byte (result).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzRecvRouletteItemPacket {
    pub packet_id: u16,
    pub result: u8,
}

impl CzRecvRouletteItemPacket {
    pub const PACKET_ID: u16 = 0x0A21;
    pub const WIRE_SIZE: usize = 3;
    pub const PACKET_LEN: u16 = 3;

    pub fn new(result: u8) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            result,
        }
    }
}

/// ZC_ACK_OPEN_ROULETTE (0x0A1A) - Map Server -> Client: Roulette oeffnen-Ack.
/// Registry: Fixed(25) total -> 23 Body-Bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcAckOpenRoulettePacket {
    pub packet_id: u16,
    pub roulette_type: u8,
    pub unk: [u8; 22],
}

impl ZcAckOpenRoulettePacket {
    pub const PACKET_ID: u16 = 0x0A1A;
    pub const WIRE_SIZE: usize = 25;
    pub const PACKET_LEN: u16 = 25;

    pub fn new(roulette_type: u8) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            roulette_type,
            unk: [0u8; 22],
        }
    }
}

/// ZC_ACK_ROULEITTE_INFO (0x0A1C) - Map Server -> Client: Roulette-Info (Variable).
#[derive(Debug, Clone, PartialEq, Eq)]
#[repr(C, packed)]
#[non_exhaustive]
pub struct ZcAckRouletteInfoPacket {
    pub packet_id: u16,
    pub packet_length: u16,
}

impl ZcAckRouletteInfoPacket {
    pub const PACKET_ID: u16 = 0x0A1C;
    pub const HEADER_SIZE: usize = 4;

    pub fn new(groups: &[RouletteGroupInfo]) -> Self {
        let mut total_items = 0usize;
        for g in groups {
            total_items = total_items.saturating_add(g.items.len());
        }
        let body_len = groups
            .len()
            .saturating_mul(2)
            .saturating_add(total_items.saturating_mul(12));
        let packet_length = u16::try_from(Self::HEADER_SIZE.saturating_add(body_len)).unwrap_or(u16::MAX);
        Self {
            packet_id: Self::PACKET_ID,
            packet_length,
        }
    }

    pub fn to_body_bytes(&self, groups: &[RouletteGroupInfo]) -> Vec<u8> {
        let mut b = Vec::new();
        let group_count = u8::try_from(groups.len()).unwrap_or(u8::MAX);
        b.push(group_count);
        for g in groups {
            b.push(g.group_id);
            let item_count = u8::try_from(g.items.len()).unwrap_or(u8::MAX);
            b.push(item_count);
            for item in &g.items {
                b.extend_from_slice(&item.item_id.to_le_bytes());
                b.extend_from_slice(&item.rate.to_le_bytes());
                b.extend_from_slice(&item.qty.to_le_bytes());
            }
        }
        b
    }
}

/// Roulette group info for ZC_ACK_ROULETTE_INFO
#[derive(Debug, Clone)]
pub struct RouletteGroupInfo {
    pub group_id: u8,
    pub items: Vec<RouletteItemInfo>,
}

/// Roulette item info for ZC_ACK_ROULETTE_INFO
#[derive(Debug, Clone)]
pub struct RouletteItemInfo {
    pub item_id: i32,
    pub rate: u32,
    pub qty: u32,
}

/// ZC_ACK_CLOSE_ROULETTE (0x0A1E) - Map Server -> Client: Roulette schliessen-Ack.
/// Registry: Fixed(3) total -> 1 Body-Byte (result).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcAckCloseRoulettePacket {
    pub packet_id: u16,
    pub result: u8,
}

impl ZcAckCloseRoulettePacket {
    pub const PACKET_ID: u16 = 0x0A1E;
    pub const WIRE_SIZE: usize = 3;
    pub const PACKET_LEN: u16 = 3;

    pub fn new(result: u8) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            result,
        }
    }
}

/// ZC_ACK_GENERATE_ROULETTE (0x0A20) - Map Server -> Client: Roulette-Generieren-Ack.
/// Registry: Fixed(23) total -> 21 Body-Bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcAckGenerateRoulettePacket {
    pub packet_id: u16,
    pub result: u8,
    pub addition_item_id: i32,
    pub unk: [u8; 17],
}

impl ZcAckGenerateRoulettePacket {
    pub const PACKET_ID: u16 = 0x0A20;
    pub const WIRE_SIZE: usize = 23;
    pub const PACKET_LEN: u16 = 23;

    pub fn new(result: u8, addition_item_id: i32) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            result,
            addition_item_id,
            unk: [0u8; 17],
        }
    }
}

/// ZC_RECV_ROULETTE_ITEM (0x0A22) - Map Server -> Client: Roulette-Item empfangen-Ack.
/// Registry: Fixed(7) total -> 5 Body-Bytes.
/// Spiegelt C++ `packet_roulette_itemrecv_ack`: packetType(2) + result(u8) + additionItemId(int) = 7.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcRecvRouletteItemPacket {
    pub packet_id: u16,
    pub result: u8,
    pub addition_item_id: i32,
}

impl ZcRecvRouletteItemPacket {
    pub const PACKET_ID: u16 = 0x0A22;
    pub const WIRE_SIZE: usize = 7;
    pub const PACKET_LEN: u16 = 7;

    pub fn new(result: u8, addition_item_id: i32) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            result,
            addition_item_id,
        }
    }
}

// ----------------------------------------------------------------------------
// Serialization-Helfer (manuell, keine bytemuck-Abhaengigkeit)
// ----------------------------------------------------------------------------

impl CzPetMenuPacket {
    pub fn to_body_bytes(&self) -> Vec<u8> {
        vec![self.menu_type]
    }
}

impl ZcPropertyPetPacket {
    pub fn to_body_bytes(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(35);
        b.extend_from_slice(&self.pet_id.to_le_bytes());
        b.extend_from_slice(&self.class_.to_le_bytes());
        b.extend_from_slice(&self.name);
        b.push(self.hunger);
        b.extend_from_slice(&self.intimacy.to_le_bytes());
        b.extend_from_slice(&self.equip.to_le_bytes());
        b
    }
}

impl ZcFeedPetAck {
    pub fn to_body_bytes(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(5);
        b.push(self.result);
        b.extend_from_slice(&self.food_item_id.to_le_bytes());
        b
    }
}

impl ZcPetChangeStatePacket {
    pub fn to_body_bytes(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(9);
        b.push(self.pet_state_type);
        b.extend_from_slice(&self.aid.to_le_bytes());
        b.extend_from_slice(&self.value.to_le_bytes());
        b
    }
}

impl ZcPetActPacket {
    pub fn to_body_bytes(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(8);
        b.extend_from_slice(&self.aid.to_le_bytes());
        b.extend_from_slice(&self.act.to_le_bytes());
        b
    }
}

impl CzPetEggSelectPacket {
    pub fn to_body_bytes(&self) -> Vec<u8> {
        self.egg_index.to_le_bytes().to_vec()
    }
}

impl CzPetActPacket {
    pub fn to_body_bytes(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(4);
        b.extend_from_slice(&self.act_type.to_le_bytes());
        b.extend_from_slice(&self.value.to_le_bytes());
        b
    }
}

impl CzPetFoodPacket {
    pub fn to_body_bytes(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(3);
        b.extend_from_slice(&self.food_item_index.to_le_bytes());
        b.push(self.slot);
        b
    }
}

impl CzRenamePetPacket {
    pub fn to_body_bytes(&self) -> Vec<u8> {
        self.name.to_vec()
    }
}

impl CzNpcMarketPurchasePacket {
    pub fn to_body_bytes(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(8);
        b.extend_from_slice(&self.item_index.to_le_bytes());
        b.extend_from_slice(&self.amount.to_le_bytes());
        b
    }
}

impl CzRecvRouletteItemPacket {
    pub fn to_body_bytes(&self) -> Vec<u8> {
        vec![self.result]
    }
}

impl ZcAckOpenRoulettePacket {
    pub fn to_body_bytes(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(23);
        b.push(self.roulette_type);
        b.extend_from_slice(&self.unk);
        b
    }
}

impl ZcAckCloseRoulettePacket {
    pub fn to_body_bytes(&self) -> Vec<u8> {
        vec![self.result]
    }
}

impl ZcAckGenerateRoulettePacket {
    pub fn to_body_bytes(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(21);
        b.push(self.result);
        b.extend_from_slice(&self.addition_item_id.to_le_bytes());
        b.extend_from_slice(&self.unk);
        b
    }
}

impl ZcRecvRouletteItemPacket {
    pub fn to_body_bytes(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(5);
        b.push(self.result);
        b.extend_from_slice(&self.addition_item_id.to_le_bytes());
        b
    }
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
        assert_eq!(ZcAidPacket::PACKET_ID, 0x0283);
        assert_eq!(CzNotifyActorInitPacket::PACKET_ID, 0x007D);
        assert_eq!(CzRequestMovePacket::PACKET_ID, 0x0085);
        assert_eq!(ZcNotifyMovePacket::PACKET_ID, 0x0086);
        assert_eq!(ZcStopMovePacket::PACKET_ID, 0x0088);
        assert_eq!(ZcNpcAckMapMovePacket::PACKET_ID, 0x0091);
        assert_eq!(ZcNotifyVanishPacket::PACKET_ID, 0x0080);
    }
}
