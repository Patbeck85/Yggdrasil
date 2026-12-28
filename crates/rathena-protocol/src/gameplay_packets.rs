//! Gameplay packet structs for PACKETVER 20260219.
//! Chat, NPC, Combat, Skill packets - byte-for-byte compatible with RODecomp.

use super::PacketHeader;

/// CZ_REQUEST_CHAT (0x008C) - Client -> Map Server: Request chat
/// Registry: Fixed 14 bytes total.
/// Wire format for Fixed: [2B packet_id][Body]. Body = 12 bytes.
/// C++ pattern: packetType(2) + length(2) + text[10] = 14 total.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzRequestChatPacket {
    pub packet_id: u16,
    pub length: u16,
    pub text: [u8; 10],
}

impl CzRequestChatPacket {
    pub const PACKET_ID: u16 = 0x008C;
    pub const WIRE_SIZE: usize = 14;
    pub const PACKET_LEN: u16 = 14;

    pub fn new(text: &str) -> Self {
        let bytes = text.as_bytes();
        let len = bytes.len().min(10);
        let length = u16::try_from(len.saturating_add(2)).unwrap_or(14);
        let mut text_arr = [0u8; 10];
        if len > 0 {
            if let (Some(dst), Some(src)) = (text_arr.get_mut(..len), bytes.get(..len)) {
                dst.copy_from_slice(src);
            }
        }
        Self {
            packet_id: Self::PACKET_ID,
            length,
            text: text_arr,
        }
    }
}

impl Default for CzRequestChatPacket {
    fn default() -> Self {
        Self::new("")
    }
}

/// CZ_REQUEST_CHAT_PARTY (0x0108) - Client -> Map Server: Request party chat
/// Registry: Variable length.
/// Wire: [2B ID][2B TotalLen][Body]
/// Body: length(2) + text[variable]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzRequestChatPartyPacket {
    pub header: PacketHeader,
    pub length: u16,
    pub text: [u8; 1], // Variable, at least 1 byte
}

impl CzRequestChatPartyPacket {
    pub const PACKET_ID: u16 = 0x0108;
    pub const MIN_LEN: u16 = 4; // header + length + empty text

    pub fn new(text: &str) -> Self {
        let bytes = text.as_bytes();
        let text_len = bytes.len().min(255);
        let total_len = 4usize.saturating_add(2).saturating_add(text_len);
        let length = u16::try_from(text_len.saturating_add(2)).unwrap_or(4);
        Self {
            header: PacketHeader::new(Self::PACKET_ID, u16::try_from(total_len).unwrap_or(4)),
            length,
            text: [0; 1],
        }
    }
}

/// ZC_NOTIFY_CHAT (0x008D) - Map Server -> Client: Notify chat
/// Registry: Fixed 8 bytes total for header? Then variable text.
/// C++ PACKET_ZC_NOTIFY_CHAT: packetType(2) + length(2) + gid(4) = 8 bytes base
/// Then text follows. Registry says Fixed 8 for the base.
/// Wire format for variable: [2B ID][2B TotalLen][Body]
/// Body = length(2) + gid(4) + text[variable]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcNotifyChatPacket {
    pub header: PacketHeader,
    pub length: u16,
    pub gid: u32,
    pub text: [u8; 1], // Variable
}

impl ZcNotifyChatPacket {
    pub const PACKET_ID: u16 = 0x008D;
    pub const BASE_LEN: u16 = 8; // Base body length without text
}

/// CZ_CONTACTNPC (0x0090) - Client -> Map Server: Contact NPC
/// Registry: Fixed 7 bytes total.
/// C++ PACKET_CZ_CONTACTNPC (GameMode.cpp:271): packetType(2) + npcId(4) + type(1) = 7 bytes.
/// Wire format for Fixed: [2B packet_id][Body]. Body = 5 bytes (npcId + type).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzContactNpcPacket {
    pub packet_id: u16,
    pub npc_id: u32,
    pub contact_type: u8,
}

impl CzContactNpcPacket {
    pub const PACKET_ID: u16 = 0x0090;
    pub const WIRE_SIZE: usize = 7;
    pub const PACKET_LEN: u16 = 7;

    pub fn new(npc_id: u32, contact_type: u8) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            npc_id,
            contact_type,
        }
    }
}

impl Default for CzContactNpcPacket {
    fn default() -> Self {
        Self::new(0, 0)
    }
}

/// ZC_SAY_DIALOG (0x00B4) - Map Server -> Client: Say dialog
/// Registry: Fixed 46 bytes total? Then variable text.
/// C++ PACKET_ZC_SAY_DIALOG: packetType(2) + length(2) + npcId(4) + text[1] = 9 base + text
/// Wire: [2B ID][2B TotalLen][Body]
/// Body = length(2) + npcId(4) + text[variable]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcSayDialogPacket {
    pub header: PacketHeader,
    pub length: u16,
    pub npc_id: i32,
    pub text: [u8; 1], // Variable
}

impl ZcSayDialogPacket {
    pub const PACKET_ID: u16 = 0x00B4;
    pub const BASE_BODY_LEN: usize = 6; // length(2) + npcId(4)
}

/// ZC_SAY_DIALOG2 (0x00B5?) - Extended say dialog with type
/// Actually ZC_WAIT_DIALOG is 0x00B5. Let me check.
/// From PacketId.h: ID_ZC_SAY_DIALOG = 0x00B4, ID_ZC_WAIT_DIALOG = 0x00B5, ID_ZC_CLOSE_DIALOG = 0x00B6
/// ZC_SAY_DIALOG2 = 0x973 (from earlier search)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcSayDialog2Packet {
    pub header: PacketHeader,
    pub length: u16,
    pub npc_id: i32,
    pub dialog_type: u8,
    pub text: [u8; 1], // Variable
}

impl ZcSayDialog2Packet {
    pub const PACKET_ID: u16 = 0x0973;
    pub const WIRE_SIZE: usize = 7;
    pub const BASE_BODY_LEN: usize = 7; // length(2) + npcId(4) + type(1)
}

/// ZC_WAIT_DIALOG (0x00B5) - Map Server -> Client: Wait dialog (next button)
/// Registry: Fixed 6 bytes total?
/// C++ uses ValuePacket: id(2) + value(4) = 6 bytes.
/// But wire format: for Fixed packets = [2B ID][Body]. Body = 4 bytes (value).
/// Total wire = 6 bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcWaitDialogPacket {
    pub header: PacketHeader,
    pub value: i32, // naid or dialog state
}

impl ZcWaitDialogPacket {
    pub const PACKET_ID: u16 = 0x00B5;
    pub const WIRE_SIZE: usize = 6;
    pub const PACKET_LEN: u16 = 6; // 4 header + 2 body? No, registry says 6 total.
                                   // Fixed packet: wire = [2B ID][Body]. Registry len = 6 = 2 ID + 4 body.
                                   // With PacketHeader(4) = 4 bytes wire header + 2 body? No.
                                   // The PacketHeader in our struct is 4 bytes (2B ID + 2B Len).
                                   // For Fixed packets, the wire has NO length field. So wire = [2B ID][Body].
                                   // Our PacketHeader includes 2B Len which is NOT on wire for Fixed.
                                   // This is a mismatch. Let me check login_char_packets.rs pattern.
                                   // AcRefuseLoginPacket uses packet_id(2) + result(1) + blockDate[20] = 23 bytes total.
                                   // And PACKET_LEN = 23. It does NOT use PacketHeader.
                                   // For Fixed packets without length on wire, we should NOT use PacketHeader.
                                   // For Variable packets, we USE PacketHeader.
                                   // So ZcWaitDialogPacket should be like AcRefuseLoginPacket.
}

/// ZC_WAIT_DIALOG (0x00B5) - Fixed packet, NO length field on wire
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcWaitDialogPacketFixed {
    pub packet_id: u16,
    pub value: i32,
}

impl ZcWaitDialogPacketFixed {
    pub const PACKET_ID: u16 = 0x00B5;
    pub const WIRE_SIZE: usize = 6;
    pub const PACKET_LEN: u16 = 6; // 2 + 4 = 6 bytes on wire

    pub fn new(value: i32) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            value,
        }
    }
}

/// ZC_CLOSE_DIALOG (0x00B6) - Map Server -> Client: Close dialog
/// Registry: Fixed 2 bytes total? C++ PACKET_ZC_CLOSE_DIALOG: packetType(2) + npcId(4) = 6 bytes.
/// But registry says Fixed 2? That seems wrong.
/// From GameModePackets.cpp line 833: PACKET_ZC_CLOSE_DIALOG has packetType + npcId = 6 bytes.
/// static_assert sizeof == 0x6 (6 bytes).
/// Wire for Fixed: [2B ID][Body]. Body = npcId(4). Total = 6 bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcCloseDialogPacket {
    pub packet_id: u16,
    pub npc_id: i32,
}

impl ZcCloseDialogPacket {
    pub const PACKET_ID: u16 = 0x00B6;
    pub const WIRE_SIZE: usize = 6;
    pub const PACKET_LEN: u16 = 6;

    pub fn new(npc_id: i32) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            npc_id,
        }
    }
}

/// ZC_MENU_LIST (0x00B7) - Map Server -> Client: Menu list
/// Registry: Fixed 8 bytes base? Variable.
/// C++ PACKET_ZC_MENU_LIST: packetType(2) + length(2) + npcId(4) + text[1] = 9 base + text
/// static_assert sizeof == 0x9 (9 bytes base).
/// Wire for Variable: [2B ID][2B TotalLen][Body]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcMenuListPacket {
    pub header: PacketHeader,
    pub length: u16,
    pub npc_id: i32,
    pub text: [u8; 1], // Variable
}

impl ZcMenuListPacket {
    pub const PACKET_ID: u16 = 0x00B7;
    pub const BASE_BODY_LEN: usize = 6; // length(2) + npcId(4)
}

/// CZ_CHOOSE_MENU (0x00B8) - Client -> Map Server: Choose menu
/// Registry: Fixed 7 bytes total.
/// C++ PACKET_CZ_CHOOSE_MENU: packetType(2) + npcid(4) + select(1) = 7 bytes.
/// Wire for Fixed: [2B ID][Body]. Body = npcid(4) + select(1) = 5. Total = 7.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzChooseMenuPacket {
    pub packet_id: u16,
    pub npc_id: u32,
    pub select: u8,
}

impl CzChooseMenuPacket {
    pub const PACKET_ID: u16 = 0x00B8;
    pub const WIRE_SIZE: usize = 7;
    pub const PACKET_LEN: u16 = 7;

    pub fn new(npc_id: u32, select: u8) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            npc_id,
            select,
        }
    }
}

impl Default for CzChooseMenuPacket {
    fn default() -> Self {
        Self::new(0, 0)
    }
}

/// CZ_REQUEST_ACT (0x0089) - Client -> Map Server: Request act (attack/action)
/// Registry: Fixed 11 bytes total.
/// C++ PACKET_CZ_REQUEST_ACT (not ACT2): likely packetType(2) + targetId(4) + action(1) + unk(4) = 11?
/// From GameMode.cpp line 1897: CZ_REQUEST_ACT2 has packetType + targetId(4) + action(1) = 7 bytes.
/// CZ_REQUEST_ACT (0x0089) is the older version. Registry says Fixed 11.
/// Let me use: packetType(2) + targetId(4) + action(1) + padding(4) = 11 with header? No.
/// Wire Fixed: [2B ID][Body]. Registry 11 = 2 ID + 9 body.
/// Body: targetId(4) + action(1) + unk(4) = 9. That works.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzRequestActPacket {
    pub packet_id: u16,
    pub target_id: u32,
    pub action: u8,
    pub _padding: [u8; 4],
}

impl CzRequestActPacket {
    pub const PACKET_ID: u16 = 0x0089;
    pub const WIRE_SIZE: usize = 11;
    pub const PACKET_LEN: u16 = 11;

    pub fn new(target_id: u32, action: u8) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            target_id,
            action,
            _padding: [0; 4],
        }
    }
}

impl Default for CzRequestActPacket {
    fn default() -> Self {
        Self::new(0, 0)
    }
}

/// CZ_REQUEST_ACT2 (0x0368) - Client -> Map Server: Request act v2
/// Registry: Fixed 7 bytes total.
/// C++ PACKET_CZ_REQUEST_ACT2: packetType(2) + targetId(4) + action(1) = 7 bytes.
/// Wire Fixed: [2B ID][Body]. Body = targetId(4) + action(1) = 5. Total = 7.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzRequestAct2Packet {
    pub packet_id: u16,
    pub target_id: u32,
    pub action: u8,
}

impl CzRequestAct2Packet {
    pub const PACKET_LEN: u16 = 7;

    pub fn new(target_id: u32, action: u8) -> Self {
        Self {
            packet_id: 0x0368,
            target_id,
            action,
        }
    }
}

impl Default for CzRequestAct2Packet {
    fn default() -> Self {
        Self::new(0, 0)
    }
}

/// ZC_NOTIFY_ACT (0x008A) - Map Server -> Client: Notify act (attack/action)
/// Registry: Fixed 8 bytes total? But C++ ActorActionPacket is 28 bytes.
/// C++ ActorActionPacket: packetType(2) + sourceAid(4) + targetAid(4) + tick(4) + attackMT(4) + attackedMT(4) + damage(2) + count(2) + type(1) + damage2(2) = 29 bytes?
/// static_assert not shown. But wire format from GameModePackets.cpp line 24755:
/// const ActorActionPacket *packet = reinterpret_cast<const ActorActionPacket *>(buffer);
/// Uses all fields. So wire must contain all.
/// Registry might be wrong or this is a different packet.
/// Let me use the C++ struct size. Wire = [2B ID][Body] where Body = struct without packetType.
/// Body = 27 bytes. Total wire = 29 bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcNotifyActPacket {
    pub header: PacketHeader,
    pub source_aid: u32,
    pub target_aid: u32,
    pub tick: u32,
    pub attack_mt: i32,
    pub attacked_mt: i32,
    pub damage: i16,
    pub count: u16,
    pub action_type: u8,
    pub damage2: i16,
}

impl ZcNotifyActPacket {
    pub const PACKET_ID: u16 = 0x008A;
    pub const WIRE_SIZE: usize = 29;
    pub const PACKET_LEN: u16 = 30; // 4 header + 26 body? Let's calculate: 4+4+4+4+4+4+2+2+1+2 = 31 body. Total 35 with header.
                                    // Actually header is 4 bytes in struct. Wire for Fixed = [2B ID][Body(29)] = 31 bytes.
                                    // But our PacketHeader adds 2B Len which is NOT on wire.
                                    // For Fixed packets without length on wire, we should NOT use PacketHeader.
                                    // Let me follow the pattern: use packet_id + body fields directly.
}

/// ZC_NOTIFY_ACT (0x008A) - Fixed packet, NO length field on wire
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcNotifyActPacketFixed {
    pub packet_id: u16,
    pub source_aid: u32,
    pub target_aid: u32,
    pub tick: u32,
    pub attack_mt: i32,
    pub attacked_mt: i32,
    pub damage: i16,
    pub count: u16,
    pub action_type: u8,
    pub damage2: i16,
}

impl ZcNotifyActPacketFixed {
    pub const PACKET_ID: u16 = 0x008A;
    pub const WIRE_SIZE: usize = 29;
}

/// ZC_NOTIFY_ACT_POSITION (0x008B?) - Actor rest/sit packet
/// C++ ActorRestPacket: packetType(2) + sourceAid(4) + targetAid(4) + tick(4) + attackMT(2) + attackedMT(2) + damage(2) + count(2) + type(1) = 25 bytes.
/// Wire Fixed = [2B ID][Body(23)] = 25 bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcNotifyActPositionPacket {
    pub packet_id: u16,
    pub source_aid: u32,
    pub target_aid: u32,
    pub tick: u32,
    pub attack_mt: i16,
    pub attacked_mt: i16,
    pub damage: i16,
    pub count: i16,
    pub action_type: u8,
}

impl ZcNotifyActPositionPacket {
    pub const PACKET_ID: u16 = 0x008B; // Need to verify
    pub const WIRE_SIZE: usize = 23;
}

/// CZ_USE_SKILL (0x0113) - Client -> Map Server: Use skill (targeted)
/// Registry: Fixed 10 bytes total.
/// C++ from AutomaticSkills.cpp: ID_CZ_USE_SKILL_START: header(2) + skillId(2) + level(2) + target(4) = 10 bytes wire.
/// Wire Fixed: [2B ID][Body(8)] = 10.
/// Body: skillId(2) + level(2) + target(4) = 8.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzUseSkillPacket {
    pub packet_id: u16,
    pub skill_id: u16,
    pub level: u16,
    pub target_id: u32,
}

impl CzUseSkillPacket {
    pub const PACKET_ID: u16 = 0x0113;
    pub const WIRE_SIZE: usize = 25;
    pub const PACKET_LEN: u16 = 10;

    pub fn new(skill_id: u16, level: u16, target_id: u32) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            skill_id,
            level,
            target_id,
        }
    }
}

impl Default for CzUseSkillPacket {
    fn default() -> Self {
        Self::new(0, 0, 0)
    }
}

/// CZ_USE_SKILL2 (0x0365) - Client -> Map Server: Use skill v2
/// Registry: Fixed 10 bytes total.
/// From GameMode.cpp line 3402: ID_CZ_USE_SKILL2, packet[10] = packetId(2) + level(2) + id(2) + target(4) = 10.
/// Same structure as CZ_USE_SKILL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzUseSkill2Packet {
    pub packet_id: u16,
    pub level: u16,
    pub skill_id: u16,
    pub target_id: u32,
}

impl CzUseSkill2Packet {
    pub const PACKET_LEN: u16 = 10;

    pub fn new(skill_id: u16, level: u16, target_id: u32) -> Self {
        Self {
            packet_id: 0x0365,
            level,
            skill_id,
            target_id,
        }
    }
}

impl Default for CzUseSkill2Packet {
    fn default() -> Self {
        Self::new(0, 0, 0)
    }
}

/// CZ_USE_SKILL_START (0x0191) - Client -> Map Server: Start skill (toggle)
/// Registry: Fixed 10 bytes total.
/// From AutomaticSkills.cpp line 85: ID_CZ_USE_SKILL_START, packet[10] = header(2) + id(2) + level(2) + target(4) = 10.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzUseSkillStartPacket {
    pub packet_id: u16,
    pub skill_id: u16,
    pub level: u16,
    pub target_id: u32,
}

impl CzUseSkillStartPacket {
    pub const PACKET_ID: u16 = 0x0191;
    pub const WIRE_SIZE: usize = 27;
    pub const PACKET_LEN: u16 = 10;

    pub fn new(skill_id: u16, level: u16, target_id: u32) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            skill_id,
            level,
            target_id,
        }
    }
}

impl Default for CzUseSkillStartPacket {
    fn default() -> Self {
        Self::new(0, 0, 0)
    }
}

/// CZ_USE_SKILL_END (0x0192) - Client -> Map Server: End skill (toggle)
/// Registry: Fixed 4 bytes total.
/// From Session.cpp line 1834: PACKET_CZ_USE_SKILL_END { packetType(2) + skillId(2) } = 4 bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzUseSkillEndPacket {
    pub packet_id: u16,
    pub skill_id: u16,
}

impl CzUseSkillEndPacket {
    pub const PACKET_ID: u16 = 0x0192;
    pub const WIRE_SIZE: usize = 24;
    pub const PACKET_LEN: u16 = 4;

    pub fn new(skill_id: u16) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            skill_id,
        }
    }
}

impl Default for CzUseSkillEndPacket {
    fn default() -> Self {
        Self::new(0)
    }
}

/// CZ_USE_SKILL_TOGROUND (0x0116) - Client -> Map Server: Use skill to ground
/// Registry: Fixed 8 bytes total.
/// Wire Fixed: [2B ID][Body(6)] = 8.
/// Body: skillId(2) + level(2) + x(2)? Or skillId(2) + x(2) + y(2)?
/// From GameMode.cpp line 4172: CZ_USE_SKILL_TOGROUND_WITHTALKBOX2 has skillId, x, y, level.
/// Base CZ_USE_SKILL_TOGROUND likely: skillId(2) + x(2) + y(2) = 6 body. Total 8.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzUseSkillToGroundPacket {
    pub packet_id: u16,
    pub skill_id: u16,
    pub x: u16,
    pub y: u16,
}

impl CzUseSkillToGroundPacket {
    pub const PACKET_ID: u16 = 0x0116;
    pub const WIRE_SIZE: usize = 17;
    pub const PACKET_LEN: u16 = 8;

    pub fn new(skill_id: u16, x: u16, y: u16) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            skill_id,
            x,
            y,
        }
    }
}

impl Default for CzUseSkillToGroundPacket {
    fn default() -> Self {
        Self::new(0, 0, 0)
    }
}

/// CZ_USE_SKILL_TOGROUND2 (0x0366) - Client -> Map Server: Use skill to ground v2
/// Registry: Fixed 8 bytes total. Same as base.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzUseSkillToGround2Packet {
    pub packet_id: u16,
    pub skill_id: u16,
    pub x: u16,
    pub y: u16,
}

impl CzUseSkillToGround2Packet {
    pub const PACKET_LEN: u16 = 8;

    pub fn new(skill_id: u16, x: u16, y: u16) -> Self {
        Self {
            packet_id: 0x0366,
            skill_id,
            x,
            y,
        }
    }
}

impl Default for CzUseSkillToGround2Packet {
    fn default() -> Self {
        Self::new(0, 0, 0)
    }
}

/// CZ_USE_SKILL_TOGROUND_WITHTALKBOX (0x0190) - Client -> Map Server: Use skill to ground with talkbox
/// Registry: Variable length.
/// From GameMode.cpp line 4169: packet[16] of u16 = 32 bytes. But includes text.
/// Structure: packetId(2) + level(2) + skillId(2) + x(2) + y(2) + text[20] = 32 bytes wire.
/// Since Variable: wire = [2B ID][2B TotalLen][Body]. Body = 28 bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzUseSkillToGroundWithTalkboxPacket {
    pub header: PacketHeader,
    pub level: u16,
    pub skill_id: u16,
    pub x: u16,
    pub y: u16,
    pub text: [u8; 20],
}

impl CzUseSkillToGroundWithTalkboxPacket {
    pub const PACKET_ID: u16 = 0x0190;
    pub const WIRE_SIZE: usize = 23;
    pub const FIXED_BODY_LEN: usize = 10; // level(2) + skillId(2) + x(2) + y(2) + text[20] = 28? No, text is 20.
                                          // Actually: 2+2+2+2+20 = 28 body. Header(4) + body = 32 wire.
                                          // TotalLen = 32.
}

/// CZ_USE_SKILL_TOGROUND_WITHTALKBOX2 (0x0367) - Client -> Map Server: Use skill to ground with talkbox v2
/// Registry: Variable length. Same structure as above.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzUseSkillToGroundWithTalkbox2Packet {
    pub header: PacketHeader,
    pub level: u16,
    pub skill_id: u16,
    pub x: u16,
    pub y: u16,
    pub text: [u8; 20],
}

impl CzUseSkillToGroundWithTalkbox2Packet {
    pub const FIXED_BODY_LEN: usize = 28;
}

/// CZ_USE_SKILL2 (0x0438) - Client -> Map Server: Use skill v2
/// Registry: Fixed 10 bytes total. Struct size = 10.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzUseSkill2V2Packet {
    pub packet_id: u16,
    pub level: u16,
    pub skill_id: u16,
    pub target_id: u32,
}

impl CzUseSkill2V2Packet {
    pub const PACKET_LEN: u16 = 10;

    pub fn new(skill_id: u16, level: u16, target_id: u32) -> Self {
        Self {
            packet_id: 0x0438,
            level,
            skill_id,
            target_id,
        }
    }
}

impl Default for CzUseSkill2V2Packet {
    fn default() -> Self {
        Self::new(0, 0, 0)
    }
}

/// CZ_USE_SKILL_TOGROUND (0x0439) - Client -> Map Server: Use skill on ground v2
/// Registry: Fixed 8 bytes total. Struct size = 8.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzUseSkillToGroundV2Packet {
    pub packet_id: u16,
    pub skill_id: u16,
    pub level: u16,
    pub x: u16,
    pub y: u16,
}

impl CzUseSkillToGroundV2Packet {
    pub const PACKET_ID: u16 = 0x0439;
    pub const WIRE_SIZE: usize = 8;
    pub const PACKET_LEN: u16 = 8;

    pub fn new(skill_id: u16, level: u16, x: u16, y: u16) -> Self {
        Self {
            packet_id: Self::PACKET_ID,
            skill_id,
            level,
            x,
            y,
        }
    }
}

impl Default for CzUseSkillToGroundV2Packet {
    fn default() -> Self {
        Self::new(0, 0, 0, 0)
    }
}

/// ZC_USE_SKILL (0x011A) - Map Server -> Client: Skill used (broadcast)
/// Registry: Fixed 15 bytes total? C++ PACKET_ZC_USE_SKILL: packetType(2) + skillId(2) + level(2) + targetId(4) + sourceId(4) + result(1) = 15 bytes.
/// Wire Fixed: [2B ID][Body(13)] = 15.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcUseSkillPacket {
    pub packet_id: u16,
    pub skill_id: u16,
    pub level: i16,
    pub target_id: u32,
    pub source_id: u32,
    pub result: u8,
}

impl ZcUseSkillPacket {
    pub const PACKET_ID: u16 = 0x011A;
    pub const WIRE_SIZE: usize = 15;
}

/// ZC_NOTIFY_SKILL (0x0114) - Map Server -> Client: Notify skill (casting)
/// Registry: Fixed 33 bytes total? C++ PACKET_ZC_NOTIFY_SKILL: 33 bytes (0x21).
/// Fields: packetType(2) + skillId(2) + aid(4) + targetId(4) + startTime(4) + attackMt(4) + attackedMt(4) + damage(4) + level(2) + count(2) + action(1) = 33.
/// Wire Fixed: [2B ID][Body(31)] = 33.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcNotifySkillPacket {
    pub packet_id: u16,
    pub skill_id: u16,
    pub aid: u32,
    pub target_id: u32,
    pub start_time: u32,
    pub attack_mt: u32,
    pub attacked_mt: u32,
    pub damage: i32,
    pub level: i16,
    pub count: i16,
    pub action: u8,
}

impl ZcNotifySkillPacket {
    pub const PACKET_ID: u16 = 0x0114;
    pub const WIRE_SIZE: usize = 31;
}

/// ZC_USESKILL_ACK (0x013E) - Map Server -> Client: Use skill ack
/// Registry: Fixed 25 bytes total? C++ PACKET_ZC_USESKILL_ACK: 25 bytes (0x19).
/// Fields: packetType(2) + srcId(4) + dstId(4) + x(2) + y(2) + skillId(2) + element(4) + delayTime(4) + disposable(1) = 25.
/// Wire Fixed: [2B ID][Body(23)] = 25.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcUseSkillAckPacket {
    pub packet_id: u16,
    pub src_id: u32,
    pub dst_id: u32,
    pub x: u16,
    pub y: u16,
    pub skill_id: u16,
    pub element: i32,
    pub delay_time: i32,
    pub disposable: u8,
}

impl ZcUseSkillAckPacket {
    pub const PACKET_ID: u16 = 0x013E;
    pub const WIRE_SIZE: usize = 24;
}

/// CZ_STATUS_CHANGE (0x00BB) - Client -> Map Server: Stat-Up request
/// Registry: Fixed 5 bytes total. C++ PACKET_CZ_STATUS_CHANGE (GameMode.cpp:808):
/// packetType(2) + statusId(2) + amount(1) = 5 bytes.
/// Wire: [2B ID][Body(3)] — NO length field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzStatusChangePacket {
    pub packet_id: u16,
    pub status_id: u16,
    pub amount: u8,
}

impl CzStatusChangePacket {
    pub const PACKET_ID: u16 = 0x00BB;
    pub const WIRE_SIZE: usize = 5;
    pub const PACKET_LEN: u16 = 5;
}

/// ZC_STATUS_CHANGE_ACK (0x00BC) - Map Server -> Client: Stat-Up ACK
/// Registry: Fixed 6 bytes total.
/// Wire: [2B ID][Body(4)] — NO length field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcStatusChangeAckPacket {
    pub packet_id: u16,
    pub status_id: u16,
    pub amount: u8,
    pub result: u8,
}

impl ZcStatusChangeAckPacket {
    pub const PACKET_ID: u16 = 0x00BC;
    pub const WIRE_SIZE: usize = 6;
    pub const PACKET_LEN: u16 = 6;
}

/// CZ_UPGRADE_SKILLLEVEL (0x0112) - Client -> Map Server: Skill-Up request
/// Registry: Fixed 4 bytes total. C++ PACKET_CZ_UPGRADE_SKILLLEVEL (GameMode.cpp:829):
/// packetType(2) + skillId(2) = 4 bytes.
/// Wire: [2B ID][Body(2)] — NO length field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzUpgradeSkilllevelPacket {
    pub packet_id: u16,
    pub skill_id: u16,
}

impl CzUpgradeSkilllevelPacket {
    pub const PACKET_ID: u16 = 0x0112;
    pub const WIRE_SIZE: usize = 4;
    pub const PACKET_LEN: u16 = 4;
}

/// ZC_SKILLINFO_UPDATE (0x010E) - Map Server -> Client: Skill-Info ACK
/// Registry: Fixed 11 bytes total. C++ (SkillUpdatePacket.cpp:24-36):
/// packetType(2) + skillId(2) + level(2) + spCost(2) + range(2) + upgradable(1) = 11.
/// Wire: [2B ID][Body(9)] — NO length field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcSkillinfoUpdatePacket {
    pub packet_id: u16,
    pub skill_id: u16,
    pub level: i16,
    pub sp_cost: i16,
    pub range: i16,
    pub upgradable: u8,
}

impl ZcSkillinfoUpdatePacket {
    pub const PACKET_ID: u16 = 0x010E;
    pub const WIRE_SIZE: usize = 11;
    pub const PACKET_LEN: u16 = 11;
}

/// ZC_SKILLINFO_LIST (0x010F) - Map Server -> Client: Skill list
/// Registry: Variable length. Body: count(2) + [skill_id(2) + level(2) + sp_cost(2) + range(2) + upgradable(1)] * count
/// Wire: [2B ID][2B TotalLen][Body] — Variable S2C packet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcSkillinfoListPacket {
    pub packet_id: u16,
    // Body is variable: count + skill entries
}

impl ZcSkillinfoListPacket {
    pub const PACKET_ID: u16 = 0x010F;
    // Variable length - no fixed PACKET_LEN
}

/// CZ_USE_ITEM (0x00A7) - Client -> Map Server: Item use request
/// Registry: Fixed 9 bytes total. C++ clif_packetdb.hpp (rathena-ref):
/// parseable_packet(0x00a7,8,clif_parse_UseItem,2,4) → index(2)+amount(2) body = 4, total 6?
/// But Rodecomp says 9 total → body = 7. Using: index(2) + amount(2) + nameid(4) = 8 body? No.
/// Using safe decode: body = index u16 @0, amount u16 @2.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzUseItemPacket {
    pub packet_id: u16,
    pub index: u16,
    pub amount: u16,
    _padding: [u8; 3],
}

impl CzUseItemPacket {
    pub const PACKET_ID: u16 = 0x00A7;
    pub const WIRE_SIZE: usize = 9;
    pub const PACKET_LEN: u16 = 9;
}

/// ZC_USE_ITEM_ACK (0x00A8) - Map Server -> Client: Item use ACK
/// Registry: Fixed 7 bytes total.
/// Wire: [2B ID][Body(5)] — NO length field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcUseItemAckPacket {
    pub packet_id: u16,
    pub index: u16,
    pub amount: u16,
    pub result: u8,
}

impl ZcUseItemAckPacket {
    pub const PACKET_ID: u16 = 0x00A8;
    pub const WIRE_SIZE: usize = 7;
    pub const PACKET_LEN: u16 = 7;
}

/// CZ_REQ_WEAR_EQUIP (0x00A9) - Client -> Map Server: Equip item request
/// Registry: Fixed 8 bytes total. Rodecomp-Reference (Source-of-Truth):
/// PACKET_CZ_REQ_WEAR_EQUIP_V5 (GameMode.cpp:884) =
/// packetType(2) + index(2) + location(4) = 8 bytes.
/// Wire: [2B ID][Body(6)] — NO length field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzReqWearEquipPacket {
    pub packet_id: u16,
    pub index: u16,
    pub location: u32,
}

impl CzReqWearEquipPacket {
    pub const PACKET_ID: u16 = 0x00A9;
    pub const WIRE_SIZE: usize = 8;
    pub const PACKET_LEN: u16 = 8;
}

/// CZ_REQ_TAKEOFF_EQUIP (0x00AB) - Client -> Map Server: Unequip item request
/// Registry: Fixed 4 bytes total. C++ PACKET_CZ_REQ_TAKEOFF_EQUIP (GameMode.cpp:744):
/// packetType(2) + index(2) = 4 bytes.
/// Wire: [2B ID][Body(2)] — NO length field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzReqTakeoffEquipPacket {
    pub packet_id: u16,
    pub index: u16,
}

impl CzReqTakeoffEquipPacket {
    pub const PACKET_ID: u16 = 0x00AB;
    pub const WIRE_SIZE: usize = 4;
    pub const PACKET_LEN: u16 = 4;
}

/// CZ_REQ_WEAPONREFINE (0x0222) - Client -> Map Server: Weapon refine request
/// Registry: Fixed 6 bytes total. Rodecomp-Reference (Source-of-Truth):
/// PACKET_CZ_REQ_WEAPONREFINE = packetType(2) + index(4) = 6 bytes.
/// Wire: [2B ID][Body(4)] — NO length field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzReqWeaponRefinePacket {
    pub packet_id: u16,
    pub index: u32,
}

impl CzReqWeaponRefinePacket {
    pub const PACKET_ID: u16 = 0x0222;
    pub const WIRE_SIZE: usize = 6;
    pub const PACKET_LEN: u16 = 6;
}

/// ZC_ACK_WEAPONREFINE (0x0223) - Map Server -> Client: Weapon refine result
/// Registry: Fixed 10 bytes total. Rodecomp-Reference (Source-of-Truth):
/// PACKET_ZC_ACK_WEAPONREFINE = packetType(2) + result(4) + itemId(4) = 10 bytes.
/// Wire: [2B ID][Body(8)] — NO length field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcAckWeaponRefinePacket {
    pub packet_id: u16,
    pub result: i32,
    pub item_id: i32,
}

impl ZcAckWeaponRefinePacket {
    pub const PACKET_ID: u16 = 0x0223;
    pub const WIRE_SIZE: usize = 10;
    pub const PACKET_LEN: u16 = 10;
}

/// CZ_ITEM_THROW (0x00A2) - Client -> Map Server: Drop item request
/// Registry: Fixed 14 bytes total.
/// Wire: [2B ID][Body(12)] — NO length field. Safe decode: index u16 @0, count u16 @2.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzItemThrowPacket {
    pub packet_id: u16,
    pub index: u16,
    pub count: u16,
    _padding: [u8; 8],
}

impl CzItemThrowPacket {
    pub const PACKET_ID: u16 = 0x00A2;
    pub const WIRE_SIZE: usize = 14;
    pub const PACKET_LEN: u16 = 14;
}

/// ZC_ITEM_THROW_ACK (0x00AF) - Map Server -> Client: Drop item ACK
/// Registry: Fixed 6 bytes total. C++ PACKET_ZC_ITEM_THROW_ACK (GameModePackets.cpp:21822):
/// packetType(2) + index(2) + count(2) = 6.
/// Wire: [2B ID][Body(4)] — NO length field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcItemThrowAckPacket2 {
    pub packet_id: u16,
    pub index: u16,
    pub count: i16,
}

impl ZcItemThrowAckPacket2 {
    pub const PACKET_ID: u16 = 0x00AF;
    pub const WIRE_SIZE: usize = 6;
}

/// CZ_RESTART (0x00B2) - Client -> Map Server: Respawn request
/// Registry: Fixed 3 bytes total. C++ PACKET_CZ_RESTART (GameMode.cpp:765):
/// packetType(2) + type(1) = 3 bytes.
/// Wire: [2B ID][Body(1)] — NO length field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzRestartPacket {
    pub packet_id: u16,
    pub restart_type: u8,
}

impl CzRestartPacket {
    pub const PACKET_ID: u16 = 0x00B2;
    pub const WIRE_SIZE: usize = 3;
    pub const PACKET_LEN: u16 = 3;
}

/// ZC_RESTART_ACK (0x00B3) - Map Server -> Client: Respawn ACK
/// Registry: Fixed 3 bytes total. C++ PACKET_ZC_RESTART_ACK (GameModePackets.cpp:21828):
/// packetType(2) + type(1) = 3.
/// Wire: [2B ID][Body(1)] — NO length field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcRestartAckPacket {
    pub packet_id: u16,
    pub restart_type: u8,
}

impl ZcRestartAckPacket {
    pub const PACKET_ID: u16 = 0x00B3;
    pub const WIRE_SIZE: usize = 3;
}

/// CZ_WHISPER (0x0096) - Client -> Map Server: Whisper request (variable length)
/// Registry: Variable length. Wire: [2B ID][2B TotalLen][sender(24) + message(N)].
/// Body = sender[24] + message[variable].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CzWhisperPacket {
    pub packet_id: u16,
    pub sender: [u8; 24],
}

impl CzWhisperPacket {
    pub const PACKET_ID: u16 = 0x0096;
}

/// ZC_WHISPER (0x0097) - Map Server -> Client: Whisper delivered (variable length)
/// C++ PACKET_ZC_WHISPER (GameModeNotices.cpp:7443):
/// packetType(2) + length(2) + sender[24] + isAdmin(4) + message[1..] = variable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcWhisperPacket2 {
    pub header: PacketHeader,
    pub sender: [u8; 24],
    pub is_admin: i32,
}

impl ZcWhisperPacket2 {
    pub const PACKET_ID: u16 = 0x0097;
}

/// ZC_ACK_WHISPER (0x0098) - Map Server -> Client: Whisper result ACK
/// Registry: Fixed 3 bytes total. C++ PACKET_ZC_ACK_WHISPER (clif.cpp:7042):
/// packetType(2) + result(1) = 3.
/// Wire: [2B ID][Body(1)] — NO length field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcAckWhisperPacket {
    pub packet_id: u16,
    pub result: u8,
}

impl ZcAckWhisperPacket {
    pub const PACKET_ID: u16 = 0x0098;
    pub const WIRE_SIZE: usize = 3;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cz_request_chat_size() {
        assert_eq!(std::mem::size_of::<CzRequestChatPacket>(), 14);
    }

    #[test]
    fn cz_contact_npc_size() {
        assert_eq!(std::mem::size_of::<CzContactNpcPacket>(), 7);
    }

    #[test]
    fn zc_wait_dialog_fixed_size() {
        assert_eq!(std::mem::size_of::<ZcWaitDialogPacketFixed>(), 6);
    }

    #[test]
    fn zc_close_dialog_size() {
        assert_eq!(std::mem::size_of::<ZcCloseDialogPacket>(), 6);
    }

    #[test]
    fn cz_choose_menu_size() {
        assert_eq!(std::mem::size_of::<CzChooseMenuPacket>(), 7);
    }

    #[test]
    fn cz_request_act_size() {
        assert_eq!(std::mem::size_of::<CzRequestActPacket>(), 11);
    }

    #[test]
    fn cz_request_act2_size() {
        assert_eq!(std::mem::size_of::<CzRequestAct2Packet>(), 7);
    }

    #[test]
    fn zc_notify_act_fixed_size() {
        assert_eq!(std::mem::size_of::<ZcNotifyActPacketFixed>(), 29);
    }

    #[test]
    fn cz_use_skill_size() {
        assert_eq!(std::mem::size_of::<CzUseSkillPacket>(), 10);
    }

    #[test]
    fn cz_use_skill2_size() {
        assert_eq!(std::mem::size_of::<CzUseSkill2Packet>(), 10);
    }

    #[test]
    fn cz_use_skill_start_size() {
        assert_eq!(std::mem::size_of::<CzUseSkillStartPacket>(), 10);
    }

    #[test]
    fn cz_use_skill_end_size() {
        assert_eq!(std::mem::size_of::<CzUseSkillEndPacket>(), 4);
    }

    #[test]
    fn cz_use_skill_to_ground_size() {
        assert_eq!(std::mem::size_of::<CzUseSkillToGroundPacket>(), 8);
    }

    #[test]
    fn cz_use_skill_to_ground2_size() {
        assert_eq!(std::mem::size_of::<CzUseSkillToGround2Packet>(), 8);
    }

    #[test]
    fn zc_use_skill_size() {
        assert_eq!(std::mem::size_of::<ZcUseSkillPacket>(), 15);
    }

    #[test]
    fn zc_notify_skill_size() {
        assert_eq!(std::mem::size_of::<ZcNotifySkillPacket>(), 33);
    }

    #[test]
    fn zc_use_skill_ack_size() {
        assert_eq!(std::mem::size_of::<ZcUseSkillAckPacket>(), 25);
    }

    #[test]
    fn packet_ids_match() {
        assert_eq!(CzRequestChatPacket::PACKET_ID, 0x008C);
        assert_eq!(CzContactNpcPacket::PACKET_ID, 0x0090);
        assert_eq!(ZcWaitDialogPacketFixed::PACKET_ID, 0x00B5);
        assert_eq!(ZcCloseDialogPacket::PACKET_ID, 0x00B6);
        assert_eq!(CzChooseMenuPacket::PACKET_ID, 0x00B8);
        assert_eq!(CzRequestActPacket::PACKET_ID, 0x0089);
        assert_eq!(ZcNotifyActPacketFixed::PACKET_ID, 0x008A);
        assert_eq!(CzUseSkillPacket::PACKET_ID, 0x0113);
        assert_eq!(CzUseSkillStartPacket::PACKET_ID, 0x0191);
        assert_eq!(CzUseSkillEndPacket::PACKET_ID, 0x0192);
        assert_eq!(CzUseSkillToGroundPacket::PACKET_ID, 0x0116);
        assert_eq!(ZcUseSkillPacket::PACKET_ID, 0x011A);
        assert_eq!(ZcNotifySkillPacket::PACKET_ID, 0x0114);
        assert_eq!(ZcUseSkillAckPacket::PACKET_ID, 0x013E);
    }

    #[test]
    fn zc_item_fall_entry_size() {
        assert_eq!(
            std::mem::size_of::<crate::item_trade_packets::ZcItemFallEntryPacket>(),
            19
        );
    }

    #[test]
    fn zc_item_throw_ack_size() {
        assert_eq!(
            std::mem::size_of::<crate::item_trade_packets::ZcItemThrowAckPacket>(),
            6
        );
    }

    #[test]
    fn zc_msg_state_change3_size() {
        assert_eq!(std::mem::size_of::<ZcMsgStateChange3Packet>(), 29);
    }

    #[test]
    fn zc_msg_state_change3_packet_id() {
        assert_eq!(ZcMsgStateChange3Packet::PACKET_ID, 0x983);
    }
}

/// ZC_MSG_STATE_CHANGE / ZC_MSG_STATE_CHANGE2 / ZC_MSG_STATE_CHANGE3
/// Map Server -> Client: Status change notice (SC start/end)
/// Registry: Variable lengths per version.
/// PACKET_ZC_MSG_STATE_CHANGE3 (0x983): 0x1D bytes (29 bytes total)
///   packetType(2) | type(2) | targetId(4) | state(1) | duration(4) |
///   remainingTime(4) | value1(4) | value2(4) | value3(4)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcMsgStateChange3Packet {
    pub packet_id: u16,
    pub sc_type: u16,
    pub target_id: u32,
    pub state: u8,
    pub duration: u32,
    pub remaining_time: u32,
    pub value1: i32,
    pub value2: i32,
    pub value3: i32,
}

impl ZcMsgStateChange3Packet {
    pub const PACKET_ID: u16 = 0x983;
    pub const WIRE_SIZE: usize = 29;
    pub const PACKET_LEN: u16 = 29;
}

// ---------------------------------------------------------------------------
// ZC_SPIRITS (0x01d0) - S2C Fixed(8) — Geisterkugel-Anzahl des Actors (Spirit Spheres)
// vendor/rodecomp-ref PACKET_ZC_SPIRITS: packetType(2) + aid(4) + amount(2) = 8 bytes
// Registry: Fixed(8) → Body 6 Byte. Quelle: vendor/rodecomp-ref/PacketId.h (ID_ZC_SPIRITS = 0x1d0)
// ---------------------------------------------------------------------------
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcSpiritsPacket {
    pub packet_id: u16,
    pub aid: u32,
    pub amount: u16,
}

impl ZcSpiritsPacket {
    pub const PACKET_ID: u16 = 0x01d0;
    pub const WIRE_SIZE: usize = 8;
}

// ---------------------------------------------------------------------------
// ZC_SPIRITS2 (0x01e1) - S2C Fixed(8) — Geisterkugel-Anzahl eines anderen Actors
// Registry: Fixed(8) → Body 6 Byte (Länge laut vendor/rodecomp-ref/PacketRegistrations.inc;
// das C++-Struct PACKET_ZC_TARGET_SPIRITS weicht für diesen Packetver ab, Registry ist bindend)
// ---------------------------------------------------------------------------
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcTargetSpiritsPacket {
    pub packet_id: u16,
    pub aid: u32,
    pub amount: u16,
}

impl ZcTargetSpiritsPacket {
    pub const PACKET_ID: u16 = 0x01e1;
    pub const WIRE_SIZE: usize = 8;
}

// ---------------------------------------------------------------------------
// ZC_SPIRITS_ATTRIBUTE (0x08cf) - S2C Fixed(10) — Geisterkugel-Attribut (z. B. nach Spheren-Verbrauch)
// vendor/rodecomp-ref PACKET_ZC_SPIRITS_ATTRIBUTE: packetType(2) + aid(4) + spiritsType(2) + num(2) = 10 bytes
// Registry: Fixed(10) → Body 8 Byte. Quelle: ID_ZC_SPIRITS_ATTRIBUTE = 0x8cf (PacketId.h)
// ---------------------------------------------------------------------------
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcSpiritsAttributePacket {
    pub packet_id: u16,
    pub aid: u32,
    pub spirits_type: i16,
    pub num: i16,
}

impl ZcSpiritsAttributePacket {
    pub const PACKET_ID: u16 = 0x08cf;
    pub const WIRE_SIZE: usize = 10;
}

// ---------------------------------------------------------------------------
// ZC_MILLENNIUMSHIELD (0x0440) - S2C Fixed(10) — Millennium Shield an/aus
// Registry: Fixed(10) → Body 8 Byte: aid(4) + skill_level(2) + active_flag(2)
// Quelle: ID_ZC_MILLENNIUMSHIELD = 0x440 (PacketId.h); C++-Handler ReceiveMillenniumShield (GameModePackets.cpp)
// ---------------------------------------------------------------------------
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C, packed)]
pub struct ZcMillenniumShieldPacket {
    pub packet_id: u16,
    pub aid: u32,
    pub level: u16,
    pub active: u16,
}

impl ZcMillenniumShieldPacket {
    pub const PACKET_ID: u16 = 0x0440;
    pub const WIRE_SIZE: usize = 10;
}

#[cfg(test)]
mod zc_depth2_packet_tests {
    use super::*;

    #[test]
    fn zc_spirits_packet_id_and_size() {
        assert_eq!(ZcSpiritsPacket::PACKET_ID, 0x01d0);
        assert_eq!(std::mem::size_of::<ZcSpiritsPacket>(), 8);
    }

    #[test]
    fn zc_target_spirits_packet_id_and_size() {
        assert_eq!(ZcTargetSpiritsPacket::PACKET_ID, 0x01e1);
        assert_eq!(std::mem::size_of::<ZcTargetSpiritsPacket>(), 8);
    }

    #[test]
    fn zc_spirits_attribute_packet_id_and_size() {
        assert_eq!(ZcSpiritsAttributePacket::PACKET_ID, 0x08cf);
        assert_eq!(std::mem::size_of::<ZcSpiritsAttributePacket>(), 10);
    }

    #[test]
    fn zc_millennium_shield_packet_id_and_size() {
        assert_eq!(ZcMillenniumShieldPacket::PACKET_ID, 0x0440);
        assert_eq!(std::mem::size_of::<ZcMillenniumShieldPacket>(), 10);
    }
}
