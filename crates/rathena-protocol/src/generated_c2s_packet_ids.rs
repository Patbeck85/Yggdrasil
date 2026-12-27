// Auto-generated from vendor/rodecomp-ref/Source/Network/Packets/PacketId.h
// DO NOT EDIT MANUALLY
// Regenerate with: crates/rathena-protocol/build.rs (only when vendor/rodecomp-ref/ exists)

use crate::PacketLengthKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u16)]
pub enum C2sPacketId {
    CaLogin = 0x0064,
    ChEnter = 0x0065,
    ChSelectChar = 0x0066,
    ChMakeChar = 0x0067,
    CzEnter = 0x0072,
    CzRequestTime = 0x007E,
    CzActorInit = 0x007D,
    CzRequestMove = 0x0085,
    CzRequestAct = 0x0089,
    CzRequestChat = 0x008C,
    CzItemPickup = 0x009F,
    CzThrow = 0x00A2,
    CzUseItem = 0x00A7,
    CzReqWearEquip = 0x00A9,
    CzReqTakeoffEquip = 0x00AB,
    CzReqItemExplanation = 0x00AD,
    CzRestart = 0x00B2,
    CzReqEmotion = 0x00BF,
    CzReqUserCount = 0x00C1,
    CzCreateChatroom = 0x00D5,
    CzReqEnterChatroom = 0x00D9,
    CzChangeChatroom = 0x00DE,
    CzReqRoleChange = 0x00E0,
    CzReqExpelMember = 0x00E2,
    CzExitRoom = 0x00E3,
    CzReqExchangeItem = 0x00E4,
    CzAddExchangeItem = 0x00E8,
    CzCompleteExchangeItem = 0x00EB,
    CzCancelExchangeItem = 0x00ED,
    CzExecExchangeItem = 0x00EF,
    CzCreateGroup = 0x00F9,
    CzReqJoinGroup = 0x00FC,
    CzJoinGroup = 0x00FF,
    CzReqLeaveGroup = 0x0100,
    CzReqExpelGroupMember = 0x0103,
    CzMakeGroup2 = 0x0110,
    CzAddMemberToGroup2 = 0x0111,
    CzPrivateAirplaneCall = 0x00D2,
    CzRequestMoveNewJapan = 0x02E5,
    CzRequestMove2 = 0x035F,
    CzItemCreate = 0x013F,
    CzReqEmotionExpansion = 0x0BE9,
}

impl C2sPacketId {
    pub const fn packet_id(self) -> u16 {
        self as u16
    }

    pub const fn length_kind(self) -> PacketLengthKind {
        match self {
            Self::CaLogin => PacketLengthKind::Fixed(53),
            Self::ChEnter => PacketLengthKind::Fixed(3),
            Self::ChSelectChar => PacketLengthKind::Fixed(3),
            Self::ChMakeChar => PacketLengthKind::Fixed(37),
            Self::CzEnter => PacketLengthKind::Fixed(23),
            Self::CzRequestTime => PacketLengthKind::Fixed(2),
            Self::CzActorInit => PacketLengthKind::Fixed(125),
            Self::CzRequestMove => PacketLengthKind::Fixed(10),
            Self::CzRequestAct => PacketLengthKind::Fixed(14),
            Self::CzRequestChat => PacketLengthKind::Variable,
            Self::CzItemPickup => PacketLengthKind::Fixed(6),
            Self::CzThrow => PacketLengthKind::Fixed(6),
            Self::CzUseItem => PacketLengthKind::Fixed(7),
            Self::CzReqWearEquip => PacketLengthKind::Fixed(6),
            Self::CzReqTakeoffEquip => PacketLengthKind::Fixed(6),
            Self::CzReqItemExplanation => PacketLengthKind::Fixed(4),
            Self::CzRestart => PacketLengthKind::Fixed(2),
            Self::CzReqEmotion => PacketLengthKind::Fixed(3),
            Self::CzReqUserCount => PacketLengthKind::Fixed(2),
            Self::CzCreateChatroom => PacketLengthKind::Fixed(34),
            Self::CzReqEnterChatroom => PacketLengthKind::Fixed(4),
            Self::CzChangeChatroom => PacketLengthKind::Fixed(24),
            Self::CzReqRoleChange => PacketLengthKind::Fixed(3),
            Self::CzReqExpelMember => PacketLengthKind::Fixed(4),
            Self::CzExitRoom => PacketLengthKind::Fixed(2),
            Self::CzReqExchangeItem => PacketLengthKind::Fixed(4),
            Self::CzAddExchangeItem => PacketLengthKind::Fixed(8),
            Self::CzCompleteExchangeItem => PacketLengthKind::Fixed(2),
            Self::CzCancelExchangeItem => PacketLengthKind::Fixed(2),
            Self::CzExecExchangeItem => PacketLengthKind::Fixed(2),
            Self::CzCreateGroup => PacketLengthKind::Fixed(24),
            Self::CzReqJoinGroup => PacketLengthKind::Fixed(2),
            Self::CzJoinGroup => PacketLengthKind::Fixed(2),
            Self::CzReqLeaveGroup => PacketLengthKind::Fixed(2),
            Self::CzReqExpelGroupMember => PacketLengthKind::Fixed(4),
            Self::CzMakeGroup2 => PacketLengthKind::Fixed(24),
            Self::CzAddMemberToGroup2 => PacketLengthKind::Fixed(4),
            Self::CzPrivateAirplaneCall => PacketLengthKind::Fixed(4),
            Self::CzRequestMoveNewJapan => PacketLengthKind::Fixed(9),
            Self::CzRequestMove2 => PacketLengthKind::Fixed(10),
            Self::CzItemCreate => PacketLengthKind::Fixed(23),
            Self::CzReqEmotionExpansion => PacketLengthKind::Fixed(2),
        }
    }
}
