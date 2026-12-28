//! Login & Char Server packet structs for PACKETVER 20260219.
//! Byte-for-byte compatible with RODecomp reference client.

pub use super::PacketHeader;

/// CA_LOGIN (0x0064) - Client -> Login Server: Login request
/// Wire format (per RODecomp LoginMode.cpp AccountLoginPacket):
///   [2B id=0x0064][4B version][24B account_name][24B password][1B client_type] = 55 Byte
/// KEIN PacketHeader (kein Längenfeld) auf dem Wire! Der Encoder fügt nur die 2B-ID hinzu.
/// Body = 53 Byte: version(4) + account_name(24) + password(24) + client_type(1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CaLoginPacket {
    pub version: u32,
    pub account_name: [u8; 24],
    pub password: [u8; 24],
    pub client_type: u8,
}

impl CaLoginPacket {
    pub const PACKET_ID: u16 = 0x0064;
    pub const WIRE_SIZE: usize = 55;
    pub const PACKET_LEN: u16 = 55; // 2B ID + 53B body
    pub const BODY_LEN: usize = 53;
    pub fn new() -> Self {
        Self {
            version: 0,
            account_name: [0; 24],
            password: [0; 24],
            client_type: 0,
        }
    }
}

impl Default for CaLoginPacket {
    fn default() -> Self {
        Self::new()
    }
}

/// AC_ACCEPT_LOGIN (0x0069) - Login Server -> Client: Login accepted
/// Variable length. Fixed portion in registry: max 47 bytes total.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct AcAcceptLoginPacket {
    pub header: PacketHeader,
    pub auth_code: u32,
    pub login_id1: u32,
    pub login_id2: u32,
    pub account_id: u32,
    pub last_login_ip: u32,
    pub last_login_time: [u8; 24],
    pub sex: u8,
}

impl AcAcceptLoginPacket {
    pub const PACKET_ID: u16 = 0x0069;
    pub const FIXED_BODY_LEN: usize = 45;
}

/// AC_REFUSE_LOGIN (0x006A) - Login Server -> Client: Login refused
/// Wire format: id(2) + result(1) + blockDate[20] = 23 bytes (NO length field!)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct AcRefuseLoginPacket {
    pub packet_id: u16,
    pub result: u8,
    pub block_date: [u8; 20],
}

impl AcRefuseLoginPacket {
    pub const PACKET_ID: u16 = 0x006A;
    pub const WIRE_SIZE: usize = 23;
    pub const PACKET_LEN: u16 = 23;
    pub fn new(result: u8) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            result,
            block_date: [0; 20],
        }
    }
}

/// CH_ENTER (0x0065) - Client -> Char Server: Enter char server
/// Registry: 17 bytes fixed. 17 - 4 (header) = 13 body bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ChEnterPacket {
    pub header: PacketHeader,
    pub client_type: u8,
    pub account_id: u32,
    pub auth_code: u32,
    pub user_level: u16,
    pub sex: u8,
    pub _padding: u8,
}

impl ChEnterPacket {
    pub const PACKET_ID: u16 = 0x0065;
    pub const WIRE_SIZE: usize = 17;
    pub const PACKET_LEN: u16 = 17;
    pub fn new(account_id: u32, auth_code: u32, user_level: u16, sex: u8) -> Self {
        Self {
            header: PacketHeader::new(Self::PACKET_ID, Self::PACKET_LEN),
            client_type: 0,
            account_id,
            auth_code,
            user_level,
            sex,
            _padding: 0,
        }
    }
}

/// HC_ACCEPT_ENTER (0x006B) - Char Server -> Client: Enter accepted (char list)
/// RODecomp `AcceptEnterPacket` (LoginMode.cpp:142-148):
///   [2B id][2B length][CharacterSlotExtension(20B)][3B padding][CharacterInfo[]]
/// Es gibt KEIN `char_count: u8`-Feld; die Anzahl ergibt sich aus
/// (length - 27) / sizeof(CharacterInfo).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct HcAcceptEnterPacket {
    pub header: PacketHeader,
}

impl HcAcceptEnterPacket {
    pub const PACKET_ID: u16 = 0x006B;
    /// Wire-Header besteht nur aus id + length = 4 Byte. Danach folgen 20B Extension
    /// + 3B Padding, erst dann das CharacterInfo-Array.
    pub const HEADER_LEN: u16 = 4;
}

/// HC_ACCEPT_ENTER2 (0x082D) - Char Server -> Client: Enter accepted (extended)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct HcAcceptEnter2Packet {
    pub header: PacketHeader,
    pub char_count: u8,
}

impl HcAcceptEnter2Packet {
    pub const PACKET_ID: u16 = 0x082D;
    pub const HEADER_LEN: u16 = 5;
}

/// HC_ACCEPT_ENTER (0x09A0) - Char Server -> Client: Enter accepted (alt)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct HcAcceptEnterAltPacket {
    pub header: PacketHeader,
    pub char_count: u8,
}

impl HcAcceptEnterAltPacket {
    pub const PACKET_ID: u16 = 0x09A0;
    pub const WIRE_SIZE: usize = 6;
    pub const HEADER_LEN: u16 = 5;
}

/// HC_REFUSE_ENTER (0x006C) - Char Server -> Client: Enter refused
/// Registry: 3 bytes. NO length field! id(2) + result(1) = 3.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct HcRefuseEnterPacket {
    pub packet_id: u16,
    pub result: u8,
}

impl HcRefuseEnterPacket {
    pub const PACKET_ID: u16 = 0x006C;
    pub const WIRE_SIZE: usize = 3;
    pub const PACKET_LEN: u16 = 3;
    pub fn new(result: u8) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            result,
        }
    }
}

/// HC_NOTIFY_ZONESVR (0x0071) - Char Server -> Client: Notify zone servers
/// RODecomp `NotifyZoneServerPacket` (LoginMode.cpp:1461-1467):
///   [2B id=0x0071][4B gid][16B mapName][4B ip][2B port] = 28 Byte, FIXED, KEIN Längenfeld.
/// Es gibt KEIN `count`-Feld; genau ein Zone-Server-Eintrag wird gesendet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct HcNotifyZonesvrPacket {
    pub header: PacketHeader,
}

impl HcNotifyZonesvrPacket {
    pub const PACKET_ID: u16 = 0x0071;
    pub const WIRE_SIZE: usize = 28;
    /// Wire-Header ist nur die 2B-ID (Fixed-Paket hat kein Längenfeld auf dem Wire);
    /// Body = 26 Byte (gid+mapName+ip+port), Gesamtpaket 28 Byte.
    pub const HEADER_LEN: u16 = 4;
}

/// CH_SELECT_CHAR (0x0066) - Client -> Char Server: Select character
/// Registry: 3 bytes. NO length field! id(2) + slot(1) = 3.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ChSelectCharPacket {
    pub packet_id: u16,
    pub slot: u8,
}

impl ChSelectCharPacket {
    pub const PACKET_ID: u16 = 0x0066;
    pub const WIRE_SIZE: usize = 3;
    pub const PACKET_LEN: u16 = 3;
    pub fn new(slot: u8) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            slot,
        }
    }
}

/// CH_MAKE_CHAR (0x0067) - Client -> Char Server: Create character
/// Registry: 37 bytes fixed. 37 - 4 (header) = 33 body bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ChMakeCharPacket {
    pub header: PacketHeader,
    pub name: [u8; 22],
    pub slot: u8,
    pub hair_style: u8,
    pub hair_color: u8,
    pub job: u16,
    pub str: u8,
    pub agi: u8,
    pub vit: u8,
    pub int_: u8,
    pub dex: u8,
    pub luk: u8,
}

impl ChMakeCharPacket {
    pub const PACKET_ID: u16 = 0x0067;
    pub const WIRE_SIZE: usize = 37;
    pub const PACKET_LEN: u16 = 37;
    pub fn new(
        name: &str,
        slot: u8,
        hair_style: u8,
        hair_color: u8,
        job: u16,
        stats: (u8, u8, u8, u8, u8, u8),
    ) -> Self {
        let (str_, agi, vit, int_, dex, luk) = stats;
        let mut packet = Self {
            header: PacketHeader::new(Self::PACKET_ID, Self::PACKET_LEN),
            name: [0; 22],
            slot,
            hair_style,
            hair_color,
            job,
            str: str_,
            agi,
            vit,
            int_,
            dex,
            luk,
        };
        let name_bytes = name.as_bytes();
        let len = name_bytes.len().min(21);
        let src = name_bytes.get(..len).unwrap_or(&[]);
        if let Some(slice) = packet.name.get_mut(..len) {
            slice.copy_from_slice(src);
        }
        packet
    }
}

/// HC_ACCEPT_MAKECHAR (0x006D) - Char Server -> Client: Character creation accepted
/// Registry: 157 bytes fixed. 157 - 4 (header) = 153 = CharacterInfo size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct HcAcceptMakecharPacket {
    pub header: PacketHeader,
    pub char_info: CharacterInfo,
}

impl HcAcceptMakecharPacket {
    pub const PACKET_ID: u16 = 0x006D;
    pub const WIRE_SIZE: usize = 157;
    pub const PACKET_LEN: u16 = 157;
}

/// HC_REFUSE_MAKECHAR (0x006E) - Char Server -> Client: Character creation refused
/// Registry: 3 bytes. NO length field! id(2) + result(1) = 3.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct HcRefuseMakecharPacket {
    pub packet_id: u16,
    pub result: u8,
}

impl HcRefuseMakecharPacket {
    pub const PACKET_ID: u16 = 0x006E;
    pub const WIRE_SIZE: usize = 3;
    pub const PACKET_LEN: u16 = 3;
    pub fn new(result: u8) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            result,
        }
    }
}

/// CH_DELETE_CHAR (0x0068) - Client -> Char Server: Delete character
/// Registry: 46 bytes fixed. 46 - 4 (header) = 42 body bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ChDeleteCharPacket {
    pub header: PacketHeader,
    pub slot: u8,
    pub email: [u8; 40],
    pub _padding: u8,
}

impl ChDeleteCharPacket {
    pub const PACKET_ID: u16 = 0x0068;
    pub const WIRE_SIZE: usize = 46;
    pub const PACKET_LEN: u16 = 46;
    pub fn new(slot: u8, email: &str) -> Self {
        let mut packet = Self {
            header: PacketHeader::new(Self::PACKET_ID, Self::PACKET_LEN),
            slot,
            email: [0; 40],
            _padding: 0,
        };
        let email_bytes = email.as_bytes();
        let len = email_bytes.len().min(39);
        if let Some(slice) = packet.email.get_mut(..len) {
            slice.copy_from_slice(email_bytes.get(..len).unwrap_or(&[]));
        }
        packet
    }
}

/// HC_ACCEPT_DELETECHAR (0x006F) - Char Server -> Client: Character deletion accepted
/// Registry: 3 bytes. NO length field!
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct HcAcceptDeletecharPacket {
    pub packet_id: u16,
    pub result: u8,
}

impl HcAcceptDeletecharPacket {
    pub const PACKET_ID: u16 = 0x006F;
    pub const WIRE_SIZE: usize = 2;
    pub const PACKET_LEN: u16 = 3;
}

/// HC_REFUSE_DELETECHAR (0x0070) - Char Server -> Client: Character deletion refused
/// Registry: 3 bytes. NO length field!
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct HcRefuseDeletecharPacket {
    pub packet_id: u16,
    pub result: u8,
}

impl HcRefuseDeletecharPacket {
    pub const PACKET_ID: u16 = 0x0070;
    pub const WIRE_SIZE: usize = 3;
    pub const PACKET_LEN: u16 = 3;
    pub fn new(result: u8) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            result,
        }
    }
}

/// CharacterInfo structure (used in HC_ACCEPT_ENTER, HC_ACCEPT_MAKECHAR)
/// Size: 153 bytes (from RODecomp static_assert)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CharacterInfo {
    pub char_id: u32,
    pub name: [u8; 24],
    pub level: u16,
    pub job: u16,
    pub hair_style: u8,
    pub hair_color: u8,
    pub str: u8,
    pub agi: u8,
    pub vit: u8,
    pub int_: u8,
    pub dex: u8,
    pub luk: u8,
    pub zeny: u32,
    pub map_name: [u8; 16],
    pub options: u32,
    pub karma: i32,
    pub manner: i32,
    pub party_id: u32,
    pub guild_id: u32,
    pub partner_id: u32,
    pub father_id: u32,
    pub mother_id: u32,
    pub child_id: u32,
    pub delete_date: [u8; 16],
    pub robe: u32,
    pub body_palette: u8,
    pub head_palette: u8,
    pub body: u32,
    pub weapon: u32,
    pub shield: u32,
    pub head_top: u32,
    pub head_mid: u32,
    pub head_bottom: u32,
    pub hair: u32,
    pub clothes_color: u32,
    pub _padding: [u8; 3],
}

impl CharacterInfo {
    pub const SIZE: usize = 153;
}

/// ZoneServerInfo structure (used in HC_NOTIFY_ZONESVR)
/// Size per entry: 28 bytes (from registry fixed length)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZoneServerInfo {
    pub server_id: u16,
    pub ip: u32,
    pub port: u16,
    pub map_name: [u8; 16],
    pub users: u16,
    pub max_users: u16,
}

impl ZoneServerInfo {
    pub const SIZE: usize = 28;
}

/// Pincode request packet (CA_REQUEST_SECOND_PASSWORD = 0x02AD)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CaRequestSecondPasswordPacket {
    pub header: PacketHeader,
    pub flag: u8,
}

impl CaRequestSecondPasswordPacket {
    pub const PACKET_ID: u16 = 0x02AD;
    pub const WIRE_SIZE: usize = 8;
    pub const PACKET_LEN: u16 = 4;
}

/// Pincode input packet (CH_SECOND_PASSWD_ACK = 0x08B8)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ChSecondPasswdAckPacket {
    pub header: PacketHeader,
    pub pincode: [u8; 4],
}

impl ChSecondPasswdAckPacket {
    pub const PACKET_ID: u16 = 0x08B8;
    pub const WIRE_SIZE: usize = 10;
    pub const PACKET_LEN: u16 = 6;
    pub fn new(pincode: u32) -> Self {
        Self {
            header: PacketHeader::new(Self::PACKET_ID, Self::PACKET_LEN),
            pincode: pincode.to_le_bytes(),
        }
    }
}

/// Pincode change packet (CH_MAKE_SECOND_PASSWD = 0x08BA)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ChMakeSecondPasswdPacket {
    pub header: PacketHeader,
    pub pincode: [u8; 4],
}

impl ChMakeSecondPasswdPacket {
    pub const PACKET_ID: u16 = 0x08BA;
    pub const WIRE_SIZE: usize = 10;
    pub const PACKET_LEN: u16 = 6;
    pub fn new(pincode: u32) -> Self {
        Self {
            header: PacketHeader::new(Self::PACKET_ID, Self::PACKET_LEN),
            pincode: pincode.to_le_bytes(),
        }
    }
}

/// Pincode delete packet (CH_DELETE_SECOND_PASSWD = 0x08BC)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ChDeleteSecondPasswdPacket {
    pub header: PacketHeader,
}

impl ChDeleteSecondPasswdPacket {
    pub const PACKET_ID: u16 = 0x08BC;
    pub const WIRE_SIZE: usize = 10;
    pub const PACKET_LEN: u16 = 2;
}

/// Pincode edit packet (CH_EDIT_SECOND_PASSWD = 0x08BE)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ChEditSecondPasswdPacket {
    pub header: PacketHeader,
    pub old_pincode: [u8; 4],
    pub new_pincode: [u8; 4],
}

impl ChEditSecondPasswdPacket {
    pub const PACKET_ID: u16 = 0x08BE;
    pub const WIRE_SIZE: usize = 14;
    pub const PACKET_LEN: u16 = 10;
    pub fn new(old_pincode: u32, new_pincode: u32) -> Self {
        Self {
            header: PacketHeader::new(Self::PACKET_ID, Self::PACKET_LEN),
            old_pincode: old_pincode.to_le_bytes(),
            new_pincode: new_pincode.to_le_bytes(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ca_login_packet_size() {
        assert_eq!(std::mem::size_of::<CaLoginPacket>(), CaLoginPacket::BODY_LEN);
    }

    #[test]
    fn ac_accept_login_compiles() {
        let _p = AcAcceptLoginPacket {
            header: PacketHeader::new(AcAcceptLoginPacket::PACKET_ID, 47),
            auth_code: 0,
            login_id1: 0,
            login_id2: 0,
            account_id: 0,
            last_login_ip: 0,
            last_login_time: [0; 24],
            sex: 0,
        };
    }

    #[test]
    fn ac_refuse_login_size() {
        assert_eq!(std::mem::size_of::<AcRefuseLoginPacket>(), 23);
    }

    #[test]
    fn ch_enter_size() {
        assert_eq!(std::mem::size_of::<ChEnterPacket>(), 17);
    }

    #[test]
    fn hc_accept_enter_header_size() {
        assert_eq!(std::mem::size_of::<HcAcceptEnterPacket>(), 4);
    }

    #[test]
    fn ch_select_char_size() {
        assert_eq!(std::mem::size_of::<ChSelectCharPacket>(), 3);
    }

    #[test]
    fn ch_make_char_size() {
        assert_eq!(std::mem::size_of::<ChMakeCharPacket>(), 37);
    }

    #[test]
    fn hc_accept_makechar_size() {
        assert_eq!(std::mem::size_of::<HcAcceptMakecharPacket>(), 157);
    }

    #[test]
    fn ch_delete_char_size() {
        assert_eq!(std::mem::size_of::<ChDeleteCharPacket>(), 46);
    }

    #[test]
    fn character_info_size() {
        assert_eq!(std::mem::size_of::<CharacterInfo>(), 153);
    }

    #[test]
    fn zone_server_info_size() {
        assert_eq!(std::mem::size_of::<ZoneServerInfo>(), 28);
    }

    #[test]
    fn hc_refuse_enter_size() {
        assert_eq!(std::mem::size_of::<HcRefuseEnterPacket>(), 3);
    }

    #[test]
    fn hc_refuse_makechar_size() {
        assert_eq!(std::mem::size_of::<HcRefuseMakecharPacket>(), 3);
    }

    #[test]
    fn hc_accept_deletechar_size() {
        assert_eq!(std::mem::size_of::<HcAcceptDeletecharPacket>(), 3);
    }

    #[test]
    fn hc_refuse_deletechar_size() {
        assert_eq!(std::mem::size_of::<HcRefuseDeletecharPacket>(), 3);
    }

    #[test]
    fn pincode_packets_compile() {
        let _p1 = CaRequestSecondPasswordPacket {
            header: PacketHeader::new(0x02AD, 4),
            flag: 0,
        };
        let _p2 = ChSecondPasswdAckPacket {
            header: PacketHeader::new(0x08B8, 6),
            pincode: [0; 4],
        };
        let _p3 = ChMakeSecondPasswdPacket {
            header: PacketHeader::new(0x08BA, 6),
            pincode: [0; 4],
        };
        let _p4 = ChDeleteSecondPasswdPacket {
            header: PacketHeader::new(0x08BC, 2),
        };
        let _p5 = ChEditSecondPasswdPacket {
            header: PacketHeader::new(0x08BE, 10),
            old_pincode: [0; 4],
            new_pincode: [0; 4],
        };
    }

    #[test]
    fn packet_ids_match() {
        assert_eq!(CaLoginPacket::PACKET_ID, 0x0064);
        assert_eq!(AcAcceptLoginPacket::PACKET_ID, 0x0069);
        assert_eq!(AcRefuseLoginPacket::PACKET_ID, 0x006A);
        assert_eq!(ChEnterPacket::PACKET_ID, 0x0065);
        assert_eq!(HcAcceptEnterPacket::PACKET_ID, 0x006B);
        assert_eq!(HcAcceptEnter2Packet::PACKET_ID, 0x082D);
        assert_eq!(HcAcceptEnterAltPacket::PACKET_ID, 0x09A0);
        assert_eq!(HcRefuseEnterPacket::PACKET_ID, 0x006C);
        assert_eq!(HcNotifyZonesvrPacket::PACKET_ID, 0x0071);
        assert_eq!(ChSelectCharPacket::PACKET_ID, 0x0066);
        assert_eq!(ChMakeCharPacket::PACKET_ID, 0x0067);
        assert_eq!(HcAcceptMakecharPacket::PACKET_ID, 0x006D);
        assert_eq!(HcRefuseMakecharPacket::PACKET_ID, 0x006E);
        assert_eq!(ChDeleteCharPacket::PACKET_ID, 0x0068);
        assert_eq!(HcAcceptDeletecharPacket::PACKET_ID, 0x006F);
        assert_eq!(HcRefuseDeletecharPacket::PACKET_ID, 0x0070);
        assert_eq!(CaRequestSecondPasswordPacket::PACKET_ID, 0x02AD);
        assert_eq!(ChSecondPasswdAckPacket::PACKET_ID, 0x08B8);
        assert_eq!(ChMakeSecondPasswdPacket::PACKET_ID, 0x08BA);
        assert_eq!(ChDeleteSecondPasswdPacket::PACKET_ID, 0x08BC);
        assert_eq!(ChEditSecondPasswdPacket::PACKET_ID, 0x08BE);
    }
}
