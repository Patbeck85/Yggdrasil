//! Inter-Server Protocol Module
//!
//! Defines the packet structures for Login <-> Char <-> Map server communication.
//! Based on RODecomp 20260219 and rAthena reference implementation.

use crate::{PacketLengthEntry, PacketLengthKind};
use bytes::{BufMut, BytesMut};
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;

/// Inter-server packet direction
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum InterServerDirection {
    /// Login Server -> Char Server
    LoginToChar = 0,
    /// Char Server -> Login Server
    CharToLogin = 1,
    /// Char Server -> Map Server
    CharToMap = 2,
    /// Map Server -> Char Server
    MapToChar = 3,
}

/// Inter-server packet categories
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u16)]
pub enum InterServerPacketCategory {
    /// Login <-> Char communication (0x27xx)
    LoginChar = 0x2700,
    /// Char <-> Map communication (0x2axx, 0x2bxx)
    CharMap = 0x2a00,
}

/// Login -> Char packets (0x27xx)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u16)]
pub enum LoginToCharPacket {
    /// Char -> Login: Connection request (0x2710)
    CharConnect = 0x2710,
    /// Login -> Char: Connection ack (0x2711)
    ConnectAck = 0x2711,
    /// Login -> Char: Auth request ack (0x2713)
    AuthReqAck = 0x2713,
    /// Char -> Login: User count (0x2714)
    UserCount = 0x2714,
    /// Char -> Login: Request account data (0x2716)
    ReqAccData = 0x2716,
    /// Login -> Char: Account data (0x2717)
    AccData = 0x2717,
    /// Login -> Char: Keepalive/ping (0x2718)
    KeepAlive = 0x2718,
    /// Char -> Login: Ping (0x2719)
    Ping = 0x2719,
    /// Char -> Login: Request account info (0x2720)
    ReqAccInfo = 0x2720,
    /// Login -> Char: Account info ack (0x2721)
    AccInfoAck = 0x2721,
    /// Login -> Char: Ack change sex (0x2723)
    AckChangeSex = 0x2723,
    /// Char -> Login: Account block/unblock (0x2724)
    AccountBlock = 0x2724,
    /// Char -> Login: Account ban (0x2725)
    AccountBan = 0x2725,
    /// Login -> Char: Global acc reg ack (0x2726)
    GlobalAccRegAck = 0x2726,
    /// Char -> Login: Change char sex (0x2727)
    ChangeCharSex = 0x2727,
    /// Char -> Login: Update global acc reg (0x2728)
    UpdGlobalAccReg = 0x2728,
    /// Char -> Login: Unban account (0x272a)
    UnbanAccount = 0x272a,
    /// Char -> Login: Set account online (0x272b)
    SetAccOnline = 0x272b,
    /// Char -> Login: Set account offline (0x272c)
    SetAccOffline = 0x272c,
    /// Char -> Login: Send account list to login (0x272d)
    SendAccList = 0x272d,
    /// Char -> Login: Request acc reg2 (0x272e)
    ReqAccReg2 = 0x272e,
    /// Login -> Char: Account ban notification (0x2731)
    AccBanNotification = 0x2731,
    /// Login -> Char: Ask kick (0x2734)
    AskKick = 0x2734,
    /// Login -> Char: Update IP (0x2735)
    UpdIp = 0x2735,
    /// Char -> Login: Update char server IP (0x2736)
    UpdCharIp = 0x2736,
    /// Char -> Login: Set all account offline (0x2737)
    SetAllAccOffline = 0x2737,
    /// Char -> Login: Pincode notify update (0x2738)
    PincodeNotifyUpdate = 0x2738,
    /// Char -> Login: Pincode notify error (0x2739)
    PincodeNotifyError = 0x2739,
    /// Char -> Login: Request VIP data (0x2742)
    ReqVipData = 0x2742,
    /// Login -> Char: VIP pack (0x2743)
    VipPack = 0x2743,
}

/// Char -> Login packets (0x27xx) - same IDs, different direction
pub type CharToLoginPacket = LoginToCharPacket;

/// Char -> Map packets (0x2axx, 0x2bxx)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u16)]
pub enum CharToMapPacket {
    /// Char -> Map: Connect ack (0x2af9)
    ConnectAck = 0x2af9,
    /// Char -> Map: Send misc info (0x2afb)
    SendMisc = 0x2afb,
    /// Char -> Map: Auth response with char data (0x2afd)
    AuthResponse = 0x2afd,
    /// Char -> Map: Player count (0x2b00)
    PlayerCount = 0x2b00,
    /// Char -> Map: Character selection result (0x2b03)
    CharSelRes = 0x2b03,
    /// Char -> Map: Map info exchange (0x2b04)
    MapInfo = 0x2b04,
    /// Char -> Map: Change map server ack (0x2b06)
    ChangeMapServAck = 0x2b06,
    /// Char -> Map: Char name response (0x2b09)
    CharNameResponse = 0x2b09,
    /// Char -> Map: Skill cooldown data (0x2b0b)
    SkillCooldownData = 0x2b0b,
    /// Char -> Map: Sex change notification (0x2b0d)
    SexChangeNotify = 0x2b0d,
    /// Char -> Map: Change status result (0x2b0f)
    ChangeStatusResult = 0x2b0f,
    /// Char -> Map: Update fame list (0x2b1b)
    SendFameList = 0x2b1b,
    /// Char -> Map: Update fame list single (0x2b22)
    UpdateFameList = 0x2b22,
    /// Char -> Map: Keepalive response (0x2b24)
    KeepAliveResponse = 0x2b24,
    /// Char -> Map: Auth failed (0x2b27)
    AuthFailed = 0x2b27,
    /// Char -> Map: VIP ack (0x2b2b)
    VipAck = 0x2b2b,
    /// Char -> Map: Bonus script data (0x2b2f)
    BonusScriptData = 0x2b2f,
    /// Char -> Map: Ban notification (0x2b14)
    BanNotification = 0x2b14,
    /// Char -> Map: Map server disconnect notification (0x2b20)
    MapServerDisconnect = 0x2b20,
    /// Char -> Map: Save ack (0x2b21)
    SaveAck = 0x2b21,
    /// Char -> Map: IP sync (0x2b1e)
    IpSync = 0x2b1e,
}

/// Map -> Char packets (0x2axx, 0x2bxx)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u16)]
pub enum MapToCharPacket {
    /// Map -> Char: Get map name / initial connection (0x2afa)
    GetMapName = 0x2afa,
    /// Map -> Char: Ask SC data (0x2afc)
    AskScData = 0x2afc,
    /// Map -> Char: Get user count (0x2afe)
    GetUserCount = 0x2afe,
    /// Map -> Char: Register map users (0x2aff)
    RegMapUser = 0x2aff,
    /// Map -> Char: Request save character (0x2b01)
    ReqSaveChar = 0x2b01,
    /// Map -> Char: Auth OK (character selection) (0x2b02)
    AuthOk = 0x2b02,
    /// Map -> Char: Request change map server (0x2b05)
    ReqChangeMapServ = 0x2b05,
    /// Map -> Char: Ask remove friend (0x2b07)
    AskRemoveFriend = 0x2b07,
    /// Map -> Char: Request char name (0x2b08)
    ReqCharName = 0x2b08,
    /// Map -> Char: Request skill cooldown (0x2b0a)
    ReqSkillCooldown = 0x2b0a,
    /// Map -> Char: Request new email (0x2b0c)
    ReqNewEmail = 0x2b0c,
    /// Map -> Char: Forward log change status (0x2b0e)
    FwLogChangeStatus = 0x2b0e,
    /// Map -> Char: Update fame list (0x2b10)
    UpdFameList = 0x2b10,
    /// Map -> Char: Request divorce (0x2b11)
    ReqDivorce = 0x2b11,
    /// Map -> Char: Update map IP (0x2b13)
    UpdMapIp = 0x2b13,
    /// Map -> Char: Request save skill cooldown (0x2b15)
    ReqSaveSkillCooldown = 0x2b15,
    /// Map -> Char: Set char offline (0x2b17)
    SetCharOffline = 0x2b17,
    /// Map -> Char: Set all offline (0x2b18)
    SetAllOffline = 0x2b18,
    /// Map -> Char: Set char online (0x2b19)
    SetCharOnline = 0x2b19,
    /// Map -> Char: Request fame list (0x2b1a)
    ReqFameList = 0x2b1a,
    /// Map -> Char: Save SC data (0x2b1c)
    SaveScData = 0x2b1c,
    /// Map -> Char: Keepalive (0x2b23)
    KeepAlive = 0x2b23,
    /// Map -> Char: Request auth (0x2b26)
    ReqAuth = 0x2b26,
    /// Map -> Char: Request char ban (0x2b28)
    ReqCharBan = 0x2b28,
    /// Map -> Char: Request char unban (0x2b2a)
    ReqCharUnban = 0x2b2a,
    /// Map -> Char: Bonus script get (0x2b2d)
    BonusScriptGet = 0x2b2d,
    /// Map -> Char: Bonus script save (0x2b2e)
    BonusScriptSave = 0x2b2e,
}

/// Inter-server packet header (2 bytes opcode only - no length field for fixed)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct InterPacketHeader {
    pub packet_id: u16,
}

impl InterPacketHeader {
    pub const SIZE: usize = 2;

    pub const fn new(packet_id: u16) -> Self {
        Self { packet_id }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        buf.put_u16_le(self.packet_id);
    }

    pub fn decode(buf: &[u8]) -> Option<Self> {
        if buf.len() < 2 {
            return None;
        }
        let mut arr = [0u8; 2];
        let Some(slice) = buf.get(..2) else {
            return None; // unreachable: buf.len() >= 2 checked above
        };
        arr.copy_from_slice(slice);
        Some(Self {
            packet_id: u16::from_le_bytes(arr),
        })
    }
}

/// Inter-server variable-length packet header (2 bytes opcode + 2 bytes length)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct InterPacketHeaderVar {
    pub packet_id: u16,
    pub length: u16,
}

impl InterPacketHeaderVar {
    pub const SIZE: usize = 4;

    pub const fn new(packet_id: u16, length: u16) -> Self {
        Self { packet_id, length }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        buf.put_u16_le(self.packet_id);
        buf.put_u16_le(self.length);
    }

    pub fn decode(buf: &[u8]) -> Option<Self> {
        if buf.len() < 4 {
            return None;
        }
        let mut packet_id_arr = [0u8; 2];
        let Some(packet_id_slice) = buf.get(..2) else {
            return None; // unreachable: buf.len() >= 4 checked above
        };
        packet_id_arr.copy_from_slice(packet_id_slice);
        let mut length_arr = [0u8; 2];
        let Some(length_slice) = buf.get(2..4) else {
            return None; // unreachable: buf.len() >= 4 checked above
        };
        length_arr.copy_from_slice(length_slice);
        Some(Self {
            packet_id: u16::from_le_bytes(packet_id_arr),
            length: u16::from_le_bytes(length_arr),
        })
    }
}

/// Inter-server packet kind for framing
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterPacketKind {
    Fixed(u16),
    Variable,
}

/// Login <-> Char inter-server registry
pub struct LoginCharPacketRegistry;

impl LoginCharPacketRegistry {
    /// All Login<->Char packets (0x27xx range) - ~40 packets
    pub const ENTRIES: &[PacketLengthEntry] = &[
        // Fixed-length packets (kind=1)
        PacketLengthEntry {
            packet_id: 0x2710,
            kind: PacketLengthKind::Fixed(86),
            recorded: true,
            min_length: 86,
        }, // CharConnect
        PacketLengthEntry {
            packet_id: 0x2711,
            kind: PacketLengthKind::Fixed(3),
            recorded: true,
            min_length: 3,
        }, // ConnectAck
        PacketLengthEntry {
            packet_id: 0x2713,
            kind: PacketLengthKind::Fixed(21),
            recorded: true,
            min_length: 21,
        }, // AuthReqAck
        PacketLengthEntry {
            packet_id: 0x2714,
            kind: PacketLengthKind::Fixed(6),
            recorded: true,
            min_length: 6,
        }, // UserCount
        PacketLengthEntry {
            packet_id: 0x2716,
            kind: PacketLengthKind::Fixed(6),
            recorded: true,
            min_length: 6,
        }, // ReqAccData
        PacketLengthEntry {
            packet_id: 0x2717,
            kind: PacketLengthKind::Fixed(75),
            recorded: true,
            min_length: 75,
        }, // AccData
        PacketLengthEntry {
            packet_id: 0x2718,
            kind: PacketLengthKind::Fixed(2),
            recorded: true,
            min_length: 2,
        }, // KeepAlive
        PacketLengthEntry {
            packet_id: 0x2719,
            kind: PacketLengthKind::Fixed(2),
            recorded: true,
            min_length: 2,
        }, // Ping
        PacketLengthEntry {
            packet_id: 0x2720,
            kind: PacketLengthKind::Fixed(18),
            recorded: true,
            min_length: 18,
        }, // ReqAccInfo
        PacketLengthEntry {
            packet_id: 0x2721,
            kind: PacketLengthKind::Variable,
            recorded: true,
            min_length: 4,
        }, // AccInfoAck (variable)
        PacketLengthEntry {
            packet_id: 0x2723,
            kind: PacketLengthKind::Fixed(7),
            recorded: true,
            min_length: 7,
        }, // AckChangeSex
        PacketLengthEntry {
            packet_id: 0x2724,
            kind: PacketLengthKind::Fixed(10),
            recorded: true,
            min_length: 10,
        }, // AccountBlock
        PacketLengthEntry {
            packet_id: 0x2725,
            kind: PacketLengthKind::Fixed(10),
            recorded: true,
            min_length: 10,
        }, // AccountBan
        PacketLengthEntry {
            packet_id: 0x2726,
            kind: PacketLengthKind::Variable,
            recorded: true,
            min_length: 4,
        }, // GlobalAccRegAck
        PacketLengthEntry {
            packet_id: 0x2727,
            kind: PacketLengthKind::Fixed(6),
            recorded: true,
            min_length: 6,
        }, // ChangeCharSex
        PacketLengthEntry {
            packet_id: 0x2728,
            kind: PacketLengthKind::Variable,
            recorded: true,
            min_length: 4,
        }, // UpdGlobalAccReg
        PacketLengthEntry {
            packet_id: 0x272a,
            kind: PacketLengthKind::Fixed(6),
            recorded: true,
            min_length: 6,
        }, // UnbanAccount
        PacketLengthEntry {
            packet_id: 0x272b,
            kind: PacketLengthKind::Fixed(6),
            recorded: true,
            min_length: 6,
        }, // SetAccOnline
        PacketLengthEntry {
            packet_id: 0x272c,
            kind: PacketLengthKind::Fixed(6),
            recorded: true,
            min_length: 6,
        }, // SetAccOffline
        PacketLengthEntry {
            packet_id: 0x272d,
            kind: PacketLengthKind::Variable,
            recorded: true,
            min_length: 4,
        }, // SendAccList
        PacketLengthEntry {
            packet_id: 0x272e,
            kind: PacketLengthKind::Fixed(10),
            recorded: true,
            min_length: 10,
        }, // ReqAccReg2
        PacketLengthEntry {
            packet_id: 0x2731,
            kind: PacketLengthKind::Fixed(11),
            recorded: true,
            min_length: 11,
        }, // AccBanNotification
        PacketLengthEntry {
            packet_id: 0x2734,
            kind: PacketLengthKind::Fixed(6),
            recorded: true,
            min_length: 6,
        }, // AskKick
        PacketLengthEntry {
            packet_id: 0x2735,
            kind: PacketLengthKind::Fixed(2),
            recorded: true,
            min_length: 2,
        }, // UpdIp
        PacketLengthEntry {
            packet_id: 0x2736,
            kind: PacketLengthKind::Fixed(6),
            recorded: true,
            min_length: 6,
        }, // UpdCharIp
        PacketLengthEntry {
            packet_id: 0x2737,
            kind: PacketLengthKind::Fixed(2),
            recorded: true,
            min_length: 2,
        }, // SetAllAccOffline
        PacketLengthEntry {
            packet_id: 0x2738,
            kind: PacketLengthKind::Variable,
            recorded: true,
            min_length: 4,
        }, // PincodeNotifyUpdate
        PacketLengthEntry {
            packet_id: 0x2739,
            kind: PacketLengthKind::Fixed(6),
            recorded: true,
            min_length: 6,
        }, // PincodeNotifyError
        PacketLengthEntry {
            packet_id: 0x2742,
            kind: PacketLengthKind::Fixed(15),
            recorded: true,
            min_length: 15,
        }, // ReqVipData
        PacketLengthEntry {
            packet_id: 0x2743,
            kind: PacketLengthKind::Variable,
            recorded: true,
            min_length: 4,
        }, // VipPack
    ];

    pub const fn new() -> Self {
        Self
    }

    pub fn get(&self, packet_id: u16) -> Option<PacketLengthEntry> {
        let idx = Self::ENTRIES.binary_search_by_key(&packet_id, |e| e.packet_id);
        idx.ok().and_then(|i| Self::ENTRIES.get(i)).copied()
    }
}

impl Default for LoginCharPacketRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// Char <-> Map inter-server registry
pub struct CharMapPacketRegistry;

impl CharMapPacketRegistry {
    /// All Char<->Map packets (0x2axx, 0x2bxx range) - ~50 packets
    pub const ENTRIES: &[PacketLengthEntry] = &[
        // 0x2axx range
        PacketLengthEntry {
            packet_id: 0x2af9,
            kind: PacketLengthKind::Fixed(3),
            recorded: true,
            min_length: 3,
        }, // ConnectAck
        PacketLengthEntry {
            packet_id: 0x2afb,
            kind: PacketLengthKind::Variable,
            recorded: true,
            min_length: 4,
        }, // SendMisc
        PacketLengthEntry {
            packet_id: 0x2afc,
            kind: PacketLengthKind::Fixed(10),
            recorded: true,
            min_length: 10,
        }, // AskScData
        PacketLengthEntry {
            packet_id: 0x2afe,
            kind: PacketLengthKind::Fixed(4),
            recorded: true,
            min_length: 4,
        }, // GetUserCount
        PacketLengthEntry {
            packet_id: 0x2aff,
            kind: PacketLengthKind::Variable,
            recorded: true,
            min_length: 4,
        }, // RegMapUser
        // 0x2bxx range
        PacketLengthEntry {
            packet_id: 0x2b00,
            kind: PacketLengthKind::Fixed(6),
            recorded: true,
            min_length: 6,
        }, // PlayerCount
        PacketLengthEntry {
            packet_id: 0x2b01,
            kind: PacketLengthKind::Variable,
            recorded: true,
            min_length: 4,
        }, // ReqSaveChar
        PacketLengthEntry {
            packet_id: 0x2b02,
            kind: PacketLengthKind::Fixed(18),
            recorded: true,
            min_length: 18,
        }, // AuthOk
        PacketLengthEntry {
            packet_id: 0x2b03,
            kind: PacketLengthKind::Fixed(7),
            recorded: true,
            min_length: 7,
        }, // CharSelRes
        PacketLengthEntry {
            packet_id: 0x2b04,
            kind: PacketLengthKind::Variable,
            recorded: true,
            min_length: 4,
        }, // MapInfo
        PacketLengthEntry {
            packet_id: 0x2b05,
            kind: PacketLengthKind::Variable,
            recorded: true,
            min_length: 4,
        }, // ReqChangeMapServ
        PacketLengthEntry {
            packet_id: 0x2b06,
            kind: PacketLengthKind::Variable,
            recorded: true,
            min_length: 4,
        }, // ChangeMapServAck
        PacketLengthEntry {
            packet_id: 0x2b07,
            kind: PacketLengthKind::Fixed(10),
            recorded: true,
            min_length: 10,
        }, // AskRemoveFriend
        PacketLengthEntry {
            packet_id: 0x2b08,
            kind: PacketLengthKind::Fixed(6),
            recorded: true,
            min_length: 6,
        }, // ReqCharName
        PacketLengthEntry {
            packet_id: 0x2b09,
            kind: PacketLengthKind::Fixed(30),
            recorded: true,
            min_length: 30,
        }, // CharNameResponse
        PacketLengthEntry {
            packet_id: 0x2b0a,
            kind: PacketLengthKind::Fixed(10),
            recorded: true,
            min_length: 10,
        }, // ReqSkillCooldown
        PacketLengthEntry {
            packet_id: 0x2b0b,
            kind: PacketLengthKind::Variable,
            recorded: true,
            min_length: 4,
        }, // SkillCooldownData
        PacketLengthEntry {
            packet_id: 0x2b0c,
            kind: PacketLengthKind::Fixed(86),
            recorded: true,
            min_length: 86,
        }, // ReqNewEmail
        PacketLengthEntry {
            packet_id: 0x2b0d,
            kind: PacketLengthKind::Fixed(7),
            recorded: true,
            min_length: 7,
        }, // SexChangeNotify
        PacketLengthEntry {
            packet_id: 0x2b0e,
            kind: PacketLengthKind::Fixed(44),
            recorded: true,
            min_length: 44,
        }, // FwLogChangeStatus
        PacketLengthEntry {
            packet_id: 0x2b0f,
            kind: PacketLengthKind::Fixed(34),
            recorded: true,
            min_length: 34,
        }, // ChangeStatusResult
        PacketLengthEntry {
            packet_id: 0x2b10,
            kind: PacketLengthKind::Fixed(11),
            recorded: true,
            min_length: 11,
        }, // UpdFameList
        PacketLengthEntry {
            packet_id: 0x2b11,
            kind: PacketLengthKind::Fixed(10),
            recorded: true,
            min_length: 10,
        }, // ReqDivorce
        PacketLengthEntry {
            packet_id: 0x2b12,
            kind: PacketLengthKind::Fixed(11),
            recorded: true,
            min_length: 11,
        }, // AckDivorce (sent by char)
        PacketLengthEntry {
            packet_id: 0x2b13,
            kind: PacketLengthKind::Fixed(6),
            recorded: true,
            min_length: 6,
        }, // UpdMapIp
        PacketLengthEntry {
            packet_id: 0x2b14,
            kind: PacketLengthKind::Fixed(11),
            recorded: true,
            min_length: 11,
        }, // BanNotification
        PacketLengthEntry {
            packet_id: 0x2b15,
            kind: PacketLengthKind::Variable,
            recorded: true,
            min_length: 4,
        }, // ReqSaveSkillCooldown
        PacketLengthEntry {
            packet_id: 0x2b17,
            kind: PacketLengthKind::Fixed(6),
            recorded: true,
            min_length: 6,
        }, // SetCharOffline
        PacketLengthEntry {
            packet_id: 0x2b18,
            kind: PacketLengthKind::Fixed(2),
            recorded: true,
            min_length: 2,
        }, // SetAllOffline
        PacketLengthEntry {
            packet_id: 0x2b19,
            kind: PacketLengthKind::Fixed(10),
            recorded: true,
            min_length: 10,
        }, // SetCharOnline
        PacketLengthEntry {
            packet_id: 0x2b1a,
            kind: PacketLengthKind::Fixed(2),
            recorded: true,
            min_length: 2,
        }, // ReqFameList
        PacketLengthEntry {
            packet_id: 0x2b1b,
            kind: PacketLengthKind::Variable,
            recorded: true,
            min_length: 4,
        }, // SendFameList
        PacketLengthEntry {
            packet_id: 0x2b1c,
            kind: PacketLengthKind::Variable,
            recorded: true,
            min_length: 4,
        }, // SaveScData
        PacketLengthEntry {
            packet_id: 0x2b1d,
            kind: PacketLengthKind::Variable,
            recorded: true,
            min_length: 4,
        }, // ScData
        PacketLengthEntry {
            packet_id: 0x2b1e,
            kind: PacketLengthKind::Fixed(2),
            recorded: true,
            min_length: 2,
        }, // IpSync
        PacketLengthEntry {
            packet_id: 0x2b1f,
            kind: PacketLengthKind::Variable,
            recorded: false,
            min_length: 4,
        }, // Reserved
        PacketLengthEntry {
            packet_id: 0x2b20,
            kind: PacketLengthKind::Variable,
            recorded: true,
            min_length: 4,
        }, // MapServerDisconnect
        PacketLengthEntry {
            packet_id: 0x2b21,
            kind: PacketLengthKind::Fixed(10),
            recorded: true,
            min_length: 10,
        }, // SaveAck
        PacketLengthEntry {
            packet_id: 0x2b22,
            kind: PacketLengthKind::Fixed(8),
            recorded: true,
            min_length: 8,
        }, // UpdateFameList
        PacketLengthEntry {
            packet_id: 0x2b23,
            kind: PacketLengthKind::Fixed(2),
            recorded: true,
            min_length: 2,
        }, // KeepAlive
        PacketLengthEntry {
            packet_id: 0x2b24,
            kind: PacketLengthKind::Fixed(2),
            recorded: true,
            min_length: 2,
        }, // KeepAliveResponse
        PacketLengthEntry {
            packet_id: 0x2b26,
            kind: PacketLengthKind::Fixed(20),
            recorded: true,
            min_length: 20,
        }, // ReqAuth
        PacketLengthEntry {
            packet_id: 0x2b27,
            kind: PacketLengthKind::Fixed(19),
            recorded: true,
            min_length: 19,
        }, // AuthFailed
        PacketLengthEntry {
            packet_id: 0x2b28,
            kind: PacketLengthKind::Variable,
            recorded: true,
            min_length: 4,
        }, // ReqCharBan
        PacketLengthEntry {
            packet_id: 0x2b2a,
            kind: PacketLengthKind::Variable,
            recorded: true,
            min_length: 4,
        }, // ReqCharUnban
        PacketLengthEntry {
            packet_id: 0x2b2b,
            kind: PacketLengthKind::Fixed(15),
            recorded: true,
            min_length: 15,
        }, // VipAck
        PacketLengthEntry {
            packet_id: 0x2b2d,
            kind: PacketLengthKind::Fixed(6),
            recorded: true,
            min_length: 6,
        }, // BonusScriptGet
        PacketLengthEntry {
            packet_id: 0x2b2e,
            kind: PacketLengthKind::Variable,
            recorded: true,
            min_length: 4,
        }, // BonusScriptSave
        PacketLengthEntry {
            packet_id: 0x2b2f,
            kind: PacketLengthKind::Variable,
            recorded: true,
            min_length: 4,
        }, // BonusScriptData
        PacketLengthEntry {
            packet_id: 0x2afd,
            kind: PacketLengthKind::Variable,
            recorded: true,
            min_length: 4,
        }, // AuthResponse (with mmo_charstatus)
    ];

    pub const fn new() -> Self {
        Self
    }

    pub fn get(&self, packet_id: u16) -> Option<PacketLengthEntry> {
        let idx = Self::ENTRIES.binary_search_by_key(&packet_id, |e| e.packet_id);
        idx.ok().and_then(|i| Self::ENTRIES.get(i)).copied()
    }
}

impl Default for CharMapPacketRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// Combined inter-server registry (Login<->Char + Char<->Map)
pub struct InterServerPacketRegistry;

impl InterServerPacketRegistry {
    pub const fn new() -> Self {
        Self
    }

    pub fn get(&self, packet_id: u16) -> Option<PacketLengthEntry> {
        // Try Login<->Char first
        if let Some(entry) = LoginCharPacketRegistry::new().get(packet_id) {
            return Some(entry);
        }
        // Then Char<->Map
        CharMapPacketRegistry::new().get(packet_id)
    }
}

impl Default for InterServerPacketRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// mTLS Configuration for inter-server authentication
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MtlsConfig {
    /// Path to CA certificate for verifying peer certificates
    pub ca_cert_path: String,
    /// Path to this server's certificate
    pub cert_path: String,
    /// Path to this server's private key
    pub key_path: String,
    /// Whether to require client certificate authentication
    pub require_client_cert: bool,
    /// Allowed Common Names (CN) for peer certificates
    pub allowed_cns: Vec<String>,
    /// Allowed Subject Alternative Names (SAN)
    pub allowed_sans: Vec<String>,
}

impl Default for MtlsConfig {
    fn default() -> Self {
        Self {
            ca_cert_path: "certs/ca.pem".to_string(),
            cert_path: "certs/server.pem".to_string(),
            key_path: "certs/server.key".to_string(),
            require_client_cert: true,
            allowed_cns: vec![
                "rathena-login".to_string(),
                "rathena-char".to_string(),
                "rathena-map".to_string(),
            ],
            allowed_sans: vec![
                "dns:rathena-login".to_string(),
                "dns:rathena-char".to_string(),
                "dns:rathena-map".to_string(),
            ],
        }
    }
}

/// HMAC Configuration for inter-server message authentication
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HmacConfig {
    /// HMAC key for inter-server message signing (32 bytes for HMAC-SHA256)
    pub key: [u8; 32],
    /// Whether HMAC is required for all inter-server packets
    pub required: bool,
    /// Packets exempt from HMAC (e.g., initial handshake)
    pub exempt_packets: Vec<u16>,
}

impl Default for HmacConfig {
    fn default() -> Self {
        Self {
            key: [0u8; 32],
            required: true,
            exempt_packets: vec![
                0x2710, // CharConnect
                0x2711, // ConnectAck
                0x2afa, // GetMapName (Map->Char initial)
                0x2af9, // ConnectAck (Char->Map)
            ],
        }
    }
}

/// Inter-server authentication state
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InterAuthState {
    /// Initial connection, not authenticated
    Unauthenticated,
    /// TLS handshake completed
    TlsEstablished,
    /// HMAC verified / credentials exchanged
    Authenticated,
    /// Full mTLS + HMAC verified
    FullyAuthenticated,
}

/// Inter-server connection info
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InterServerConnection {
    pub direction: InterServerDirection,
    pub remote_addr: SocketAddr,
    pub auth_state: InterAuthState,
    pub server_name: String,
    pub server_ip: u32,
    pub server_port: u16,
    pub maps: Vec<String>,
    pub user_count: u32,
}

/// Login -> Char: CharConnect (0x2710) - Char server connects to Login server
#[derive(Debug, Clone)]
pub struct CharConnectPacket {
    pub packet_id: u16,        // 0x2710
    pub userid: [u8; 24],      // Server communication username
    pub passwd: [u8; 24],      // Server communication password
    pub server_id: u32,        // Server ID (0 for auto)
    pub ip: u32,               // Char server IP (network byte order)
    pub port: u16,             // Char server port (network byte order)
    pub server_name: [u8; 20], // Server name
    pub unknown: u16,          // Usually 0
    pub maintenance: u16,      // Maintenance mode flag
    pub new_display: u16,      // New display flag
}

impl CharConnectPacket {
    pub const PACKET_ID: u16 = 0x2710;
    pub const FIXED_SIZE: usize = 86;
}

/// Login -> Char: ConnectAck (0x2711) - Login server responds to connection
#[derive(Debug, Clone)]
pub struct ConnectAckPacket {
    pub packet_id: u16, // 0x2711
    pub result: u8,     // 0 = success, non-zero = error code
}

impl ConnectAckPacket {
    pub const PACKET_ID: u16 = 0x2711;
    pub const FIXED_SIZE: usize = 3;
}

/// Login -> Char: AuthReqAck (0x2713) - Login server acknowledges auth request
#[derive(Debug, Clone)]
pub struct AuthReqAckPacket {
    pub packet_id: u16, // 0x2713
    pub account_id: u32,
    pub login_id1: u32,
    pub login_id2: u32,
    pub sex: u8,
    pub result: u8,
    pub request_id: u32,
    pub client_type: u8,
}

impl AuthReqAckPacket {
    pub const PACKET_ID: u16 = 0x2713;
    pub const FIXED_SIZE: usize = 21;
}

/// Login -> Char: AccData (0x2717) - Account data from login to char
#[derive(Debug, Clone)]
pub struct AccDataPacket {
    pub packet_id: u16, // 0x2717
    pub account_id: u32,
    pub email: [u8; 40],
    pub expiration_time: u32,
    pub group_id: u8,
    pub char_slots: u8,
    pub birthdate: [u8; 11],
    pub pincode: [u8; 5],
    pub pincode_change: u32,
    pub is_vip: u8,
    pub chars_vip: u8,
    pub chars_billing: u8,
}

impl AccDataPacket {
    pub const PACKET_ID: u16 = 0x2717;
    pub const FIXED_SIZE: usize = 75;
}

/// Char -> Map: AuthResponse (0x2afd) - Char server sends auth response to map
#[derive(Debug, Clone)]
pub struct AuthResponsePacket {
    pub packet_id: u16, // 0x2afd
    pub length: u16,    // Total packet length
    pub account_id: u32,
    pub login_id1: u32,
    pub login_id2: u32,
    pub expiration_time: u32,
    pub group_id: u32,
    pub changing_mapservers: u8,
    pub char_data: Vec<u8>, // mmo_charstatus (variable size)
}

impl AuthResponsePacket {
    pub const PACKET_ID: u16 = 0x2afd;
    pub const HEADER_SIZE: usize = 25; // Up to char_data
}

/// Map -> Char: ReqAuth (0x2b26) - Map server requests auth for player
#[derive(Debug, Clone)]
pub struct ReqAuthPacket {
    pub packet_id: u16, // 0x2b26
    pub account_id: u32,
    pub char_id: u32,
    pub login_id1: u32,
    pub sex: u8,
    pub ip: u32,
    pub autotrade: u8,
}

impl ReqAuthPacket {
    pub const PACKET_ID: u16 = 0x2b26;
    pub const FIXED_SIZE: usize = 20;
}

/// Map -> Char: GetMapName (0x2afa) - Map server sends its map list on connect
#[derive(Debug, Clone)]
pub struct GetMapNamePacket {
    pub packet_id: u16, // 0x2afa
    pub length: u16,
    pub map_names: Vec<String>, // Variable: count * MAP_NAME_LENGTH_EXT (15 bytes each)
}

impl GetMapNamePacket {
    pub const PACKET_ID: u16 = 0x2afa;
    pub const HEADER_SIZE: usize = 4;
    pub const MAP_NAME_LEN: usize = 15; // MAP_NAME_LENGTH_EXT
}

/// Char -> Map: SendMisc (0x2afb) - Char sends server names to map
#[derive(Debug, Clone)]
pub struct SendMiscPacket {
    pub packet_id: u16, // 0x2afb
    pub length: u16,
    pub status: u8, // 0 = success
    pub wisp_server_name: [u8; 24],
    pub server_name: [u8; 24],
}

impl SendMiscPacket {
    pub const PACKET_ID: u16 = 0x2afb;
    pub const FIXED_SIZE: usize = 5 + 24 + 24; // 53 bytes
}

/// Map -> Char: AuthOk (0x2b02) - Player selected character on map server
#[derive(Debug, Clone)]
pub struct AuthOkPacket {
    pub packet_id: u16, // 0x2b02
    pub account_id: u32,
    pub login_id1: u32,
    pub login_id2: u32,
    pub ip: u32,
}

impl AuthOkPacket {
    pub const PACKET_ID: u16 = 0x2b02;
    pub const FIXED_SIZE: usize = 18;
}

/// Char -> Map: CharSelRes (0x2b03) - Char server responds to character selection
#[derive(Debug, Clone)]
pub struct CharSelResPacket {
    pub packet_id: u16, // 0x2b03
    pub account_id: u32,
    pub result: u8, // 0 = fail, 1 = ok
}

impl CharSelResPacket {
    pub const PACKET_ID: u16 = 0x2b03;
    pub const FIXED_SIZE: usize = 7;
}

/// Char -> Map: PlayerCount (0x2b00) - Total player count broadcast
#[derive(Debug, Clone)]
pub struct PlayerCountPacket {
    pub packet_id: u16, // 0x2b00
    pub count: u32,
}

impl PlayerCountPacket {
    pub const PACKET_ID: u16 = 0x2b00;
    pub const FIXED_SIZE: usize = 6;
}

/// Char -> Map: BanNotification (0x2b14) - Notify map to disconnect banned player
#[derive(Debug, Clone)]
pub struct BanNotificationPacket {
    pub packet_id: u16, // 0x2b14
    pub char_id: u32,
    pub ban_type: u8,   // 0: status change, 1: ban
    pub timestamp: u32, // Status or ban end date
}

impl BanNotificationPacket {
    pub const PACKET_ID: u16 = 0x2b14;
    pub const FIXED_SIZE: usize = 11;
}

/// Map -> Char: ReqSaveChar (0x2b01) - Map requests char save
#[derive(Debug, Clone)]
pub struct ReqSaveCharPacket {
    pub packet_id: u16, // 0x2b01
    pub length: u16,
    pub account_id: u32,
    pub char_id: u32,
    pub final_save: u8,     // 1 = final save (set offline)
    pub unknown: u8,        // Padding?
    pub char_data: Vec<u8>, // mmo_charstatus
}

impl ReqSaveCharPacket {
    pub const PACKET_ID: u16 = 0x2b01;
    pub const HEADER_SIZE: usize = 13; // Up to char_data
}

/// Char -> Map: AuthFailed (0x2b27) - Auth failed response
#[derive(Debug, Clone)]
pub struct AuthFailedPacket {
    pub packet_id: u16, // 0x2b27
    pub account_id: u32,
    pub char_id: u32,
    pub login_id1: u32,
    pub sex: u8,
    pub ip: u32,
}

impl AuthFailedPacket {
    pub const PACKET_ID: u16 = 0x2b27;
    pub const FIXED_SIZE: usize = 19;
}
