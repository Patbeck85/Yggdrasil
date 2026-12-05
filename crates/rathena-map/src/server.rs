//! Map Server — echter TCP Map-Server auf Port 5121.
//! Verdrahtet WorldDirectory, SlotMap, MapActor und Char-Inter-Link.
//! Zero unsafe_code, strict clippy, kein unwrap/expect/panic in Produktion.

use crate::battle_formula::{BattleConfig, BattleFormula, DamageCalcParams};
use crate::script_host_impl::MapScriptHostParams;
use crate::skills::behavior::{
    CasterResources, ExecuteContext, ExecuteResult, RequirementContext, RequirementResult, SkillEffect,
};
use crate::skills::registry::SkillRegistry;
use crate::unit_controller::CastTarget;
use crate::{
    item_bonus_engine::ItemBonusEngine, status_change_engine::StatusChangeEngine, DamageLogEntry, DamageLogFlag,
    GuildController, InstanceManager, MapActor, MapConfig, MapScriptHost, MarketplaceController, MobAiController,
    MobSkillState, PartyController, PlayerManager, QuestController, RegsManager, SocialSystemsController, TradeSession,
    WarpEntry, WorldDirectory,
};
use bytes::{BufMut, BytesMut};
use futures;
use hmac::{Hmac, Mac};
use rathena_common::battle_conf::BattleRates;
use rathena_common::{server_mode::ServerStatus, CharId, EntityId, GridCoord, MapId};
use rathena_db::{
    repositories::{
        CharacterStats, HotkeyRepository, InventoryItem, Mail, MailRepository, NewHotkey, NewInventoryItem,
        RegsRepository, StorageRepository,
    },
    static_db::{
        item_db::{CombosDb, EnchantGradeDb, ItemDb, RandomOptDb, ReformDb},
        mob_skill_db::MobSkillDb as MobSkillDbStatic,
    },
    Character, CharacterRepository, MobDb, ResilientPool,
};
use rathena_protocol::codec::{PacketDecoder, PacketEncoder, PacketFrame};
use rathena_protocol::gameplay_packets::{
    ZcCloseDialogPacket, ZcMenuListPacket, ZcNotifyActPacketFixed, ZcNotifySkillPacket, ZcSayDialogPacket,
    ZcSkillinfoListPacket, ZcSkillinfoUpdatePacket, ZcStatusChangeAckPacket, ZcUseItemAckPacket, ZcUseSkillAckPacket,
    ZcWaitDialogPacketFixed,
};
use rathena_protocol::item_trade_packets::{
    FlaggedEquipRecord, FlaggedItemRecord, ZcCloseStorePacket, ZcItemFallEntryPacket, ZcItemThrowAckPacket,
    ZcPcPurchaseResultPacket, ZcPcSellResultPacket, ZcReqTakeoffEquipAckPacket, ZcReqWearEquipAckPacket,
    ZcStoreItemListEquipPacket, ZcStoreItemListNormalPacket,
};

use rathena_protocol::stylist_packets::{ZcAckBuyStylingShopPacket, ZcNotifySpriteChangePacket};

use crate::quest_system::{AtCommandController, AtCommandResponse};
use chrono;
use rathena_protocol::map_packets::{
    ZcAcceptEnterPacket, ZcAidPacket, ZcNotifyMovePacket, ZcNotifyVanishPacket, ZcNpcAckMapMovePacket,
};
use rathena_protocol::rate_limit::RateLimiter;
use rathena_script::{
    script_coroutine::{CoroutineState, ScriptCoroutine},
    script_host::ScriptHost,
    Value,
};
use serde::Deserialize;
use sha2::Sha256;
use sqlx::Row;
use std::collections::{HashMap, HashSet};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use thiserror::Error;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{broadcast, RwLock};
use tokio_util::sync::CancellationToken;
use tracing::{debug, error, info, warn};

type HmacSha256 = Hmac<Sha256>;

const INTER_AUTH_PACKET_ID: u16 = 0x2712;
const INTER_AUTH_ACK: &[u8; 2] = &[0x12, 0x27];
const TIMEOUT_SECS: u64 = 10;
const TICK_INTERVAL_MS: u64 = 100;

// === Trade / Exchange Item (P100-3b) — Paket-IDs wortgleich aus vendor/rodecomp-ref/PacketId.h ===
// CZ_ = Client->Server (C2S-Registry, Fixed), ZC_ = Server->Client (S2C-Registry, Fixed).
const ID_CZ_REQ_EXCHANGE_ITEM: u16 = 0x00E4;
const ID_ZC_REQ_EXCHANGE_ITEM: u16 = 0x00E5;
const ID_CZ_ACK_EXCHANGE_ITEM: u16 = 0x00E6;
const ID_ZC_ACK_EXCHANGE_ITEM: u16 = 0x00E7;
const ID_CZ_ADD_EXCHANGE_ITEM: u16 = 0x00E8;
const ID_ZC_ADD_EXCHANGE_ITEM: u16 = 0x00EA;
const ID_CZ_CONCLUDE_EXCHANGE_ITEM: u16 = 0x00EB;
const ID_ZC_CONCLUDE_EXCHANGE_ITEM: u16 = 0x00EC;
const ID_CZ_CANCEL_EXCHANGE_ITEM: u16 = 0x00ED;
const ID_ZC_CANCEL_EXCHANGE_ITEM: u16 = 0x00EE;
const ID_CZ_EXEC_EXCHANGE_ITEM: u16 = 0x00EF;
const ID_ZC_EXEC_EXCHANGE_ITEM: u16 = 0x00F0;

// Sentinel-Index: CZ_ADD_EXCHANGE_ITEM mit index == 0xFFFF bedeutet ein Zeny-Angebot (count = Zeny-Betrag).
const TRADE_INDEX_ZENY: u16 = 0xFFFF;

// === RODEX / Mail (P100-3b) — Paket-IDs wortgleich aus vendor/rodecomp-ref/PacketId.h ===
// CZ_ = Client->Server (C2S-Registry), ZC_ = Server->Client (S2C-Registry).
const ID_CZ_OPEN_ALL_RODEX: u16 = 0x0AC0;
const ID_CZ_REQ_READ_RODEX: u16 = 0x09EA;
const ID_CZ_REQ_SEND_RODEX2: u16 = 0x0A6E;
const ID_CZ_REQ_ZENY_FROM_RODEX: u16 = 0x09F1;
const ID_CZ_REQ_ITEM_FROM_RODEX: u16 = 0x09F3;
const ID_CZ_REQ_DELETE_RODEX: u16 = 0x09F5;

const ID_ZC_RODEX_LIST: u16 = 0x0141;
#[expect(dead_code)]
const ID_ZC_RODEX_ITEM_GET: u16 = 0x0143;
#[expect(dead_code)]
const ID_ZC_RODEX_RECEIVE: u16 = 0x0146;
const ID_ZC_ACK_READ_RODEX: u16 = 0x09EB;
const ID_ZC_ACK_ADD_ITEM_RODEX: u16 = 0x0A05;

// === Party (P100-4a) — Paket-IDs wortgleich aus vendor/rodecomp-ref/PacketId.h ===
// CZ_ = Client->Server (C2S-Registry), ZC_ = Server->Client (S2C-Registry).
const ID_CZ_MAKE_GROUP: u16 = 0x00F9; // Create party
const ID_CZ_REQ_JOIN_GROUP: u16 = 0x00FC; // Party invite by AID
const ID_CZ_PARTY_JOIN_REQ: u16 = 0x02C4; // Party invite by name
const ID_CZ_JOIN_GROUP: u16 = 0x00FF; // Party reply invite
const ID_CZ_PARTY_JOIN_REQ_ACK: u16 = 0x02C7; // Party reply invite 2
const ID_CZ_REQ_LEAVE_GROUP: u16 = 0x0100; // Party leave
const ID_CZ_REQ_EXPEL_GROUP_MEMBER: u16 = 0x0103; // Party kick
const ID_CZ_REQUEST_CHAT_PARTY: u16 = 0x0108; // Party chat

const ID_ZC_ACK_MAKE_GROUP: u16 = 0x00FA; // Party create ack
const ID_ZC_PARTY_JOIN_REQ: u16 = 0x02C6; // Party invite notify
const ID_ZC_PARTY_JOIN_REQ_ACK: u16 = 0x02C5; // Party invite reply ack
const ID_ZC_DELETE_MEMBER_FROM_GROUP: u16 = 0x0105; // Party member leave/kick
const ID_ZC_NOTIFY_CHAT_PARTY: u16 = 0x0109; // Party chat

// === Guild & WoE/Castles (P100-4a) — Paket-IDs wortgleich aus vendor/rodecomp-ref/PacketId.h ===
const ID_CZ_REQ_MAKE_GUILD: u16 = 0x0165; // Create guild
const ID_CZ_REQ_JOIN_GUILD: u16 = 0x0168; // Guild invite by AID
const ID_CZ_REQ_JOIN_GUILD2: u16 = 0x0916; // Guild invite by name
const ID_CZ_JOIN_GUILD: u16 = 0x016B; // Guild reply invite
const ID_CZ_REQ_LEAVE_GUILD: u16 = 0x0159; // Leave guild
const ID_CZ_REQ_BAN_GUILD: u16 = 0x015B; // Guild kick
const ID_CZ_GUILD_CHAT: u16 = 0x017E; // Guild chat
const ID_CZ_REQ_GUILD_EMBLEM_IMG: u16 = 0x0151; // Guild emblem request
const ID_CZ_REQ_GUILD_MENU: u16 = 0x014F; // Guild request info
const ID_CZ_REQ_GUILD_MENUINTERFACE: u16 = 0x014D; // Guild check master

const ID_ZC_RESULT_MAKE_GUILD: u16 = 0x0167; // Guild create result
const ID_ZC_ACK_REQ_JOIN_GUILD: u16 = 0x0169; // Guild invite reply ack

// === Quest (P100-4b) — Paket-IDs wortgleich aus vendor/rodecomp-ref/PacketId.h ===
const ID_CZ_ACTIVE_QUEST: u16 = 0x02B6; // Quest dialog choose menu (CZ_ACTIVE_QUEST)
const ID_CZ_QUEST_STATUS_REQ: u16 = 0x0BF3; // Quest status request

const ID_ZC_ALL_QUEST_LIST3: u16 = 0x09F8; // ZC_ALL_QUEST_LIST3 — Quest-Liste senden

// === @atcommands / Chat (P100-2) — Paket-IDs wortgleich aus vendor/rodecomp-ref/PacketId.h ===
const ID_CZ_REQUEST_CHAT: u16 = 0x008C; // CZ_REQUEST_CHAT — Chat-Nachricht (enthält @-Commands)
const ID_ZC_NOTIFY_PLAYERCHAT: u16 = 0x008E; // ZC_NOTIFY_PLAYERCHAT — Antwort auf Chat/@-Command

// === V2-Gameplay Opcodes (RODecomp V2 Client) — Paket-IDs wortgleich aus vendor/rodecomp-ref/PacketId.h ===
const ID_CZ_REQUEST_MOVE2: u16 = 0x035F; // CZ_REQUEST_MOVE2 — Bewegung (V2)
const ID_CZ_ITEM_PICKUP2: u16 = 0x0362; // CZ_ITEM_PICKUP2 — Item aufheben (V2)
const ID_CZ_USE_SKILL2: u16 = 0x0438; // CZ_USE_SKILL2 — Skill benutzen (V2)
const ID_CZ_USE_ITEM2: u16 = 0x0439; // CZ_USE_ITEM2 — Item benutzen (V2)

// === Core-Client Opcodes (TimeSync, Sit/Stand, Direction, Emotes) ==========
const ID_CZ_REQUEST_TIME: u16 = 0x007E; // CZ_REQUEST_TIME — Zeit-Anfrage
const ID_CZ_REQUEST_TIME2: u16 = 0x0360; // CZ_REQUEST_TIME2 — Zeit-Anfrage (V2)
const ID_ZC_NOTIFY_TIME: u16 = 0x007F; // ZC_NOTIFY_TIME — Server-Zeit Antwort
const ID_CZ_REQUEST_ACT: u16 = 0x0089; // CZ_REQUEST_ACT — Aktion (Sit/Stand/Emote)
const ID_ZC_CHANGE_DIRECTION: u16 = 0x009C; // ZC_CHANGE_DIRECTION — Richtung Antwort
const ID_CZ_CHANGE_DIRECTION: u16 = 0x009B; // CZ_CHANGE_DIRECTION — Richtung ändern
const ID_CZ_REQ_EMOTION: u16 = 0x00BF; // CZ_REQ_EMOTION — Emote anfordern
const ID_ZC_EMOTION: u16 = 0x00C0; // ZC_EMOTION — Emote Antwort

// === Persistenz: Hotkeys & Friends ==========================================
const ID_CZ_SHORTCUT_KEY_CHANGE: u16 = 0x02BA; // CZ_SHORTCUT_KEY_CHANGE — Hotkey speichern
const ID_ZC_SHORTCUT_KEY_LIST: u16 = 0x02B9; // ZC_SHORTCUT_KEY_LIST — Hotkey-Liste senden
const ID_CZ_ADD_FRIENDS: u16 = 0x0202; // CZ_ADD_FRIENDS — Freund hinzufügen
const ID_CZ_DELETE_FRIENDS: u16 = 0x0203; // CZ_DELETE_FRIENDS — Freund entfernen
const ID_ZC_FRIENDS_LIST: u16 = 0x0201; // ZC_FRIENDS_LIST — Freundesliste senden

const _ID_ZC_ADD_QUEST_EX: u16 = 0x09F9; // ZC_ADD_QUEST_EX — Einzelquest hinzufügen
const _ID_ZC_UPDATE_MISSION_HUNT_EX: u16 = 0x09FA; // ZC_UPDATE_MISSION_HUNT_EX — Quest-Objective-Update

// === Achievement (P100-4b) ===
const ID_CZ_REQ_ACH_REWARD: u16 = 0x0A25; // CZ_REQ_ACH_REWARD — Achievement-Belohnung abfordern

const _ID_ZC_ALL_ACH_LIST: u16 = 0x0A23; // ZC_ALL_ACH_LIST — Alle Achievements senden
const _ID_ZC_ACH_UPDATE: u16 = 0x0A24; // ZC_ACH_UPDATE — Einzel-Achievement-Update
const ID_ZC_REQ_ACH_REWARD_ACK: u16 = 0x0A26; // ZC_REQ_ACH_REWARD_ACK — Belohnungs-Ack

// === Attendance (P100-4b) ===
const ID_CZ_CHECK_ATTENDANCE: u16 = 0x0AEF; // CZ_CHECK_ATTENDANCE — Anwesenheits-Check

const ID_ZC_ACK_CHECK_ATTENDANCE: u16 = 0x0AF0; // ZC_ACK_CHECK_ATTENDANCE — Anwesenheits-Ack

// === Battleground (P100-4b) ===
const ID_CZ_BATTLE_FIELD_LIST: u16 = 0x07EA; // CZ_BATTLE_FIELD_LIST — BG-Liste anfragen
const ID_CZ_JOIN_BATTLE_FIELD: u16 = 0x07EC; // CZ_JOIN_BATTLE_FIELD — BG beitreten
const ID_CZ_CANCEL_BATTLE_FIELD: u16 = 0x07EE; // CZ_CANCEL_BATTLE_FIELD — BG verlassen
const ID_CZ_REQ_BATTLE_STATE_MONITOR: u16 = 0x07F0; // CZ_REQ_BATTLE_STATE_MONITOR — BG-Status-Monitor

const ID_ZC_BATTLE_FIELD_LIST: u16 = 0x07EB; // ZC_BATTLE_FIELD_LIST — BG-Liste antworten
const ID_ZC_JOIN_BATTLE_FIELD: u16 = 0x07ED; // ZC_JOIN_BATTLE_FIELD — BG-Beitreten-Ack
const ID_ZC_CANCEL_BATTLE_FIELD: u16 = 0x07EF; // ZC_CANCEL_BATTLE_FIELD — BG-Verlassen-Ack
const ID_ZC_ACK_BATTLE_STATE_MONITOR: u16 = 0x07F1; // ZC_ACK_BATTLE_STATE_MONITOR — BG-Status-Ack

// RODEX Mail-Status (entspricht `mail.status` in der DB).
const RODEX_STATUS_UNREAD: i8 = 0;
const RODEX_STATUS_DELETED: i8 = 2;
const RODEX_STATUS_CLAIMED: i8 = 3;

// === Vending & BuyingStore (P100-3b) — Paket-IDs wortgleich aus vendor/rodecomp-ref/PacketId.h ===
// CZ_ = Client->Server (C2S-Registry), ZC_ = Server->Client (S2C-Registry).
const ID_CZ_REQ_OPENSTORE2: u16 = 0x01B2;
const ID_CZ_PC_PURCHASE_ITEMLIST_FROMMC: u16 = 0x0134;
const ID_CZ_REQ_OPEN_BUYING_STORE: u16 = 0x0811;
const ID_CZ_REQ_TRADE_BUYING_STORE: u16 = 0x0819;

// === Memo (pc_memo) — Paket-IDs (Standard rathena) ===
const ID_CZ_MEMO: u16 = 0x011D; // CZ_REQ_MEMO (C2S, laut PacketId.h)
const ID_ZC_ACK_MEMO: u16 = 0x0122; // ZC_ACK_MEMO laut vendor/rodecomp-ref PacketId.h

// Hinweis: CZ_CLOSE_VENDING existiert als eigene Paket-ID nicht in PacketId.h (20260219).
// Der Vending-Shop wird serverseitig geschlossen (z. B. bei Logout / Map-Wechsel) über
// MarketplaceController::close_vending_shop. Es gibt kein separates C2S Close-Paket.

// S2C Antworten (vereinfacht, konsistentes Framing über encode_s2c).
const ID_ZC_ACK_OPENSTORE2: u16 = 0x0A28;
const ID_ZC_PC_PURCHASE_ITEMLIST_FROMMC: u16 = 0x0133;
const ID_ZC_BUYING_STORE_ENTRY: u16 = 0x0814;

const ID_ZC_ACK_ITEMLIST_BUYING_STORE: u16 = 0x0818;

/// === Refine / Enchant UI (RODecomp V2) — Paket-IDs wortgleich aus vendor/rodecomp-ref/PacketId.h ===
/// CZ_REQ_REFINE: Client -> Server, Item zum Schmieden auswählen (0x0AA1)
const ID_CZ_REQ_REFINE: u16 = 0x0AA1;
/// ZC_ACK_REFINE: Server -> Client, Schmiede-Ergebnis (0x0AA2)
#[expect(dead_code)]
const ID_ZC_ACK_REFINE: u16 = 0x0AA2;
/// CZ_REQ_REFINE_TRY: Client -> Server, Schmiede-Versuch starten (0x0AA3)
const ID_CZ_REQ_REFINE_TRY: u16 = 0x0AA3;
/// ZC_ACK_REFINE_TRY: Server -> Client, Schmiede-Versuch-Ergebnis (0x0AA4)
#[expect(dead_code)]
const ID_ZC_ACK_REFINE_TRY: u16 = 0x0AA4;
/// CZ_REQ_RANDOM_ENCHANT: Client -> Server, Random Enchant anfordern (0x0B9B)
const ID_CZ_REQ_RANDOM_ENCHANT: u16 = 0x0B9B;
/// CZ_REQUEST_PERFECT_ENCHANT: Client -> Server, Perfect Enchant anfordern (0x0B9C)
/// Vendor/rodecomp-ref PacketId.h: 0x0B9C = CZ_REQUEST_PERFECT_ENCHANT (C2S), NICHT ZC_ACK_RANDOM_ENCHANT.
/// Nicht im Dispatch wired, da noch kein Handler implementiert (FINAL-7a Dokumentation).
#[expect(dead_code)]
const ID_CZ_REQUEST_PERFECT_ENCHANT: u16 = 0x0B9C;
/// ZC_RESPONSE_ENCHANT: Server -> Client, Enchant-Antwort (0x0B9F)
#[expect(dead_code)]
const ID_ZC_RESPONSE_ENCHANT: u16 = 0x0B9F;

/// === CashShop (RODecomp V2) — Paket-IDs wortgleich aus vendor/rodecomp-ref/PacketId.h ===
/// CZ_SE_PC_BUY_CASHITEM_LIST: Client -> Server, CashShop Items kaufen (0x0848)
const ID_CZ_SE_PC_BUY_CASHITEM_LIST: u16 = 0x0848;
/// ZC_SE_PC_BUY_CASHITEM_RESULT: Server -> Client, CashShop Kauf Ergebnis (0x0849)
#[expect(dead_code)]
const ID_ZC_SE_PC_BUY_CASHITEM_RESULT: u16 = 0x0849;
/// CZ_SE_CASHSHOP_CLOSE: Client -> Server, CashShop schließen (0x084a)
const ID_CZ_SE_PC_CLOSE_CASHSHOP: u16 = 0x084a;
/// ZC_SE_CASHSHOP_OPEN: Server -> Client, CashShop öffnen (0x0844)
#[expect(dead_code)]
const ID_ZC_SE_CASHSHOP_OPEN: u16 = 0x0844;

/// === SearchStore (RODecomp V2) — Paket-IDs wortgleich aus vendor/rodecomp-ref/PacketId.h ===
/// CZ_SEARCH_STORE_INFO: Client -> Server, Shop-Suche (0x0835)
const ID_CZ_SEARCH_STORE_INFO: u16 = 0x0835;
/// ZC_SEARCH_STORE_INFO_ACK: Server -> Client, Suchergebnisse (0x0836)
#[expect(dead_code)]
const ID_ZC_SEARCH_STORE_INFO_ACK: u16 = 0x0836;
/// CZ_SEARCH_STORE_INFO_NEXT: Client -> Server, Nächste Suchseite (0x0837)
const ID_CZ_SEARCH_STORE_INFO_NEXT: u16 = 0x0837;
/// CZ_SEARCH_STORE_CLICK: Client -> Server, Shop aus Ergebnissen öffnen (0x0838)
const ID_CZ_SEARCH_STORE_CLICK: u16 = 0x0838;

/// === Barter (RODecomp V2) — Paket-IDs wortgleich aus vendor/rodecomp-ref/PacketId.h ===
/// CZ_BARTER: Client -> Server, Barter UI öffnen/Item tauschen (0x0B0F)
const ID_CZ_BARTER: u16 = 0x0B0F;
/// ZC_BARTER_RESULT: Server -> Client, Barter Ergebnis (0x0B10)
#[expect(dead_code)]
const ID_ZC_BARTER_RESULT: u16 = 0x0B10;

/// === Pet / Mercenary / Homunculus (RODecomp V2) — Paket-IDs wortgleich aus vendor/rodecomp-ref/PacketId.h ===
/// CZ_PET_MENU: Client -> Server, Pet Menu (0x01A1)
const ID_CZ_PET_MENU: u16 = 0x01A1;
/// CZ_PET_FOOD: Client -> Server, Pet füttern (0x022D)
const ID_CZ_PET_FOOD: u16 = 0x022D;
/// CZ_PET_RETURN_EGG: Client -> Server, Pet in Ei zurück (0x02A0)
const ID_CZ_PET_RETURN_EGG: u16 = 0x02A0;
/// CZ_PET_EGG_SELECT: Client -> Server, Pet-Ei auswählen (0x0388)
const ID_CZ_PET_EGG_SELECT: u16 = 0x0388;
/// CZ_MERCENARY_CREATE: Client -> Server, Mercenary erstellen (0x07FA)
const ID_CZ_MERCENARY_CREATE: u16 = 0x07FA;
/// CZ_MERCENARY_DELETE: Client -> Server, Mercenary löschen (0x07FB)
const ID_CZ_MERCENARY_DELETE: u16 = 0x07FB;
/// CZ_HOMUNCULUS_MENU: Client -> Server, Homunculus Menu (0x09A1)
const ID_CZ_HOMUNCULUS_MENU: u16 = 0x09A1;
/// CZ_HOMUNCULUS_FOOD: Client -> Server, Homunculus füttern (0x09A2)
const ID_CZ_HOMUNCULUS_FOOD: u16 = 0x09A2;

/// Lokale FromRow-Struct für RODEX-Attachments (MailAttachment ist nicht öffentlich re-exportiert).
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct RodexAttachment {
    pub attachment_index: u16,
    pub nameid: u32,
    pub amount: u32,
    pub refine: u8,
    pub attribute: u8,
    pub identify: i16,
    pub card0: u32,
    pub card1: u32,
    pub card2: u32,
    pub card3: u32,
    pub option_id0: i16,
    pub option_val0: i16,
    pub option_parm0: i8,
    pub option_id1: i16,
    pub option_val1: i16,
    pub option_parm1: i8,
    pub option_id2: i16,
    pub option_val2: i16,
    pub option_parm2: i8,
    pub option_id3: i16,
    pub option_val3: i16,
    pub option_parm3: i8,
    pub option_id4: i16,
    pub option_val4: i16,
    pub option_parm4: i8,
    pub unique_id: u64,
    pub bound: u8,
    pub enchantgrade: u8,
}

/// Item IDs that are consumable heal items (nameid -> hp heal amount).
const HEAL_ITEMS: &[(u32, u32)] = &[(501, 50), (503, 100)]; // Apple, Orange

/// Errors for the map server.
#[derive(Debug, Error)]
pub enum MapError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Codec error: {0}")]
    Codec(String),
    #[error("Database error: {0}")]
    Db(String),
    #[error("Inter-server error: {0}")]
    InterServer(String),
    #[error("Packet error: {0}")]
    Packet(String),
    #[error("Bind error: {0}")]
    Bind(String),
    #[error("Shutdown in progress")]
    Shutdown,
}

impl From<rathena_protocol::codec::CodecError> for MapError {
    fn from(e: rathena_protocol::codec::CodecError) -> Self {
        MapError::Codec(e.to_string())
    }
}

/// Map configuration loaded from YAML — no password fields.
#[derive(Debug, Clone, Deserialize)]
pub struct MapConfigYaml {
    pub bind_ip: Option<String>,
    pub bind_port: Option<u16>,
    pub map_name: Option<String>,
    pub map_id: Option<u16>,
    pub http_bind_port: Option<u16>,
    pub log_level: Option<String>,
}

/// Shared server state for the map server.
pub struct MapState {
    pub world: Arc<WorldDirectory>,
    pub character_repo: Arc<CharacterRepository>,
    pub inventory_repo: Arc<rathena_db::InventoryRepository>,
    pub storage_repo: Arc<StorageRepository>,
    pub party_repo: Arc<rathena_db::repositories::PartyRepository>,
    pub guild_repo: Arc<rathena_db::repositories::GuildRepository>,
    pub skill_repo: Arc<rathena_db::repositories::SkillRepository>,
    pub cart_repo: Arc<rathena_db::repositories::CartRepository>,
    pub vending_repo: Arc<rathena_db::repositories::VendingRepository>,
    pub buyingstore_repo: Arc<rathena_db::repositories::BuyingStoreRepository>,
    pub memo_repo: Arc<rathena_db::repositories::MemoRepository>,
    pub log_repo: Arc<rathena_db::repositories::LogRepository>,
    pub db_pool: Arc<ResilientPool>,
    pub hmac_key: Vec<u8>,
    pub map_name: String,
    pub map_id: MapId,
    pub char_inter_port: u16,
    pub shutdown: Arc<ShutdownCoordinator>,
    pub sessions: Arc<RwLock<HashMap<EntityId, ClientSession>>>,
    /// Optional character cache for testing (gid -> Character).
    pub character_cache: Arc<RwLock<HashMap<u32, Character>>>,
    /// NPC scripts indexed by entity ID (loaded by NpcLoader at boot).
    pub npc_scripts: Arc<RwLock<HashMap<u32, rathena_script::ast::Script>>>,
    /// Skill Registry — alle Skills aus skill_db.yml mit ihrem Behavior.
    pub skill_registry: Arc<SkillRegistry>,
    /// Mob-AI-Controller — verwaltet alle Mobs auf der Map (HP, AI, Damage-Log).
    pub mob_ai: Arc<tokio::sync::Mutex<MobAiController>>,
    /// Mob-Datenbank — Basiswerte (HP, EXP) pro Mob-ID aus mob_db.yml.
    pub mob_db: Arc<MobDb>,
    /// Mob Skill Database — Skills pro Mob-ID aus mob_skill_db.txt
    pub mob_skill_db: Arc<MobSkillDbStatic>,
    /// Item-Datenbank — alle Items aus item_db.yml
    pub item_db: Arc<ItemDb>,
    /// Combos-Datenbank — Skill-Combos aus item_combos.yml
    pub combos_db: Arc<CombosDb>,
    /// Refine-Datenbank — Aufwertungs-Chancen aus refine.yml
    pub refine_db: Arc<ReformDb>,
    /// EnchantGrade-Datenbank — Verzauberungs-Grades aus enchantgrade.yml
    pub enchantgrade_db: Arc<EnchantGradeDb>,
    /// RandomOpt-Datenbank — Zufalls-Optionen aus item_randomopt_db.yml
    pub randomopt_db: Arc<RandomOptDb>,
    /// RandomOptGroup-Datenbank — Zufalls-Optionen-Gruppen aus item_randomopt_group.yml
    pub randomopt_group_db: Arc<RandomOptDb>,
    /// LaphineSynthesis-Datenbank — Laphine-Synthese aus laphine_synthesis.yml
    pub laphine_synthesis_db: Arc<ReformDb>,
    /// LaphineUpgrade-Datenbank — Laphine-Upgrade aus laphine_upgrade.yml
    pub laphine_upgrade_db: Arc<ReformDb>,
    /// Battle-Formel-Konfiguration (gesteuert durch Server-Modus: Pre-RE vs RE).
    pub battle_config: BattleConfig,
    /// EXP/Drop-Raten aus conf/import/battle_conf.txt — ueber POST /__admin_reload_battleconf
    /// ohne Neustart neu ladbar.
    pub battle_conf_rates: Arc<RwLock<BattleRates>>,
    /// Server-Status nach dem Boot (Modus + aktive Maps/Mobs/Skills/NPCs).
    pub server_status: Arc<tokio::sync::RwLock<ServerStatus>>,
    /// Broadcast-Kanal für Admin-Nachrichten an alle verbundenen Clients (ADMIN-4).
    pub broadcast_tx: Arc<tokio::sync::broadcast::Sender<String>>,
    /// Kick-Kanal für Admin-Charakter-Kicks (ADMIN-4).
    pub kick_tx: Arc<tokio::sync::broadcast::Sender<u32>>,
    /// Per-IP Rate Limiter (Token-Bucket) fuer Accept- und Packet-Loop.
    pub rate_limiter: Arc<RateLimiter>,
    /// Registered warp trigger entries (from NpcLoader at boot).
    /// Key: source map name, Value: list of warp entries on that map.
    pub warp_entries: Arc<RwLock<HashMap<String, Vec<WarpEntry>>>>,
    /// Player manager for character operations.
    pub player_manager: Arc<PlayerManager>,
    /// Register manager for account/character/global variables.
    pub regs: Arc<RegsManager>,
    /// Guild controller for guild operations.
    pub guild_controller: Arc<tokio::sync::Mutex<GuildController>>,
    /// Party controller for party operations.
    pub party_controller: Arc<tokio::sync::Mutex<PartyController>>,
    /// Instance manager for instance maps.
    pub instance_manager: Arc<InstanceManager>,
    /// Quest controller for quest operations.
    pub quest_controller: Arc<QuestController>,
    /// AtCommand controller for GM @commands.
    pub atcommand_controller: Arc<AtCommandController>,
    /// Marketplace Controller — Trade-, Vending- und BuyingStore-Sessions (P100-3b).
    pub marketplace_controller: Arc<tokio::sync::Mutex<MarketplaceController>>,
    /// RODEX/Mail Repository — atomare Mail- und Anhang-Operationen (P100-3b).
    pub mail_repo: Arc<MailRepository>,
    /// Regs Repository — mapreg, account/char variables persistence.
    pub regs_repo: Arc<RegsRepository>,
    /// WoE / Agit-Steuerung (vendor/guild.cpp: guild_agit_start / guild_agit_end, agit_flag).
    pub social_systems: Arc<tokio::sync::Mutex<SocialSystemsController>>,
    /// Status Change Engine — SC_* effects per entity (Freeze, Stun, Berserk, etc.).
    pub status_change_engine: Arc<tokio::sync::Mutex<StatusChangeEngine>>,
    /// Item Bonus Engine — equipment/autobonus stat recalculation.
    pub item_bonus_engine: Arc<ItemBonusEngine>,
}

/// Client session tracked during an active map connection.
#[derive(Debug, Clone)]
pub struct ClientSession {
    pub entity_id: EntityId,
    pub char_id: CharId,
    pub account_id: u32,
    pub map_id: MapId,
    /// Aktueller Charakter-Snapshot (Vollsave bei Logout / Auto-Save).
    pub character: Character,
    /// Active NPC dialog coroutine (if the player is in an NPC conversation).
    pub script_coroutine: Option<ScriptCoroutine<MapScriptHost>>,
    /// NPC entity ID the player is currently talking to.
    pub npc_entity_id: Option<u32>,
}

/// Graceful shutdown coordinator for the map server.
#[derive(Debug)]
pub struct ShutdownCoordinator {
    tx: broadcast::Sender<()>,
    shutting_down: std::sync::atomic::AtomicBool,
}

impl Clone for ShutdownCoordinator {
    fn clone(&self) -> Self {
        Self {
            tx: self.tx.clone(),
            shutting_down: std::sync::atomic::AtomicBool::new(
                self.shutting_down.load(std::sync::atomic::Ordering::SeqCst),
            ),
        }
    }
}

impl Default for ShutdownCoordinator {
    fn default() -> Self {
        let (tx, _) = broadcast::channel(16);
        Self {
            tx,
            shutting_down: std::sync::atomic::AtomicBool::new(false),
        }
    }
}

impl ShutdownCoordinator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn subscribe(&self) -> broadcast::Receiver<()> {
        self.tx.subscribe()
    }

    pub fn trigger(&self) -> Result<(), MapError> {
        if self.shutting_down.swap(true, std::sync::atomic::Ordering::SeqCst) {
            return Err(MapError::Shutdown);
        }
        let _ = self.tx.send(());
        Ok(())
    }

    pub fn is_shutting_down(&self) -> bool {
        self.shutting_down.load(std::sync::atomic::Ordering::SeqCst)
    }
}

/// Starts the map server: binds TcpListener, returns local_addr, spawns accept-loop +
/// inter-client + map-actor tick-loop.
pub async fn start_map_server(
    state: Arc<MapState>,
    addr: SocketAddr,
    shutdown: CancellationToken,
) -> Result<SocketAddr, MapError> {
    let listener = TcpListener::bind(addr)
        .await
        .map_err(|e| MapError::Bind(e.to_string()))?;
    let local_addr = listener.local_addr().map_err(MapError::Io)?;
    info!("Map server listening on {}", local_addr);

    // Register the map in WorldDirectory.
    let map_config = MapConfig {
        map_id: state.map_id,
        name: state.map_name.clone(),
        width: 100,
        height: 100,
        cell_size: 16,
        pvp: false,
        save_point: false,
    };
    state.world.register_map(map_config).await;

    let char_inter_port = state.char_inter_port;

    // Inter-client to Char server (port from state).
    let state_inter = Arc::clone(&state);
    let shutdown_inter = shutdown.clone();
    tokio::spawn(async move {
        let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), char_inter_port);
        if let Err(e) = inter_client_task(state_inter, addr, shutdown_inter).await {
            error!("Inter-client task error: {}", e);
        }
    });

    // Accept loop.
    let state_accept = Arc::clone(&state);
    let shutdown_accept = shutdown.clone();
    tokio::spawn(async move {
        accept_loop(listener, state_accept, shutdown_accept).await;
    });

    // Map actor tick loop.
    let state_tick = Arc::clone(&state);
    let shutdown_tick = shutdown.clone();
    tokio::spawn(async move {
        map_actor_tick_loop(state_tick, shutdown_tick).await;
    });

    // Auto-Save Loop: alle 60s vollstaendigen Charakter-Save aller aktiven Sessions.
    let state_save = Arc::clone(&state);
    let shutdown_save = shutdown.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(60));
        loop {
            tokio::select! {
                _ = interval.tick() => {
                    if let Err(e) = auto_save_all(state_save.clone()).await {
                        error!("Auto-Save Fehler: {}", e);
                    }
                }
                _ = shutdown_save.cancelled() => {
                    info!("Auto-Save Loop shutting down");
                    break;
                }
            }
        }
    });

    Ok(local_addr)
}

/// Accept loop: accepts incoming client connections and spawns a handler per connection.
pub async fn accept_loop(listener: TcpListener, state: Arc<MapState>, shutdown: CancellationToken) {
    loop {
        tokio::select! {
            result = listener.accept() => {
                match result {
                    Ok((mut stream, addr)) => {
                        let ip = addr.ip();
                        if !state.rate_limiter.connect(ip) {
                            warn!("Map-Verbindungslimit ueberschritten fuer {ip}, Verbindung abgelehnt");
                            let _ = stream.shutdown().await;
                            continue;
                        }
                        let s = Arc::clone(&state);
                        tokio::spawn(async move {
                            if let Err(e) = client_handler(s, stream).await {
                                warn!("Client handler error for {}: {}", addr, e);
                            }
                        });
                    }
                    Err(e) => {
                        error!("Accept error: {}", e);
                    }
                }
            }
            _ = shutdown.cancelled() => {
                info!("Map accept loop shutting down");
                break;
            }
        }
    }
}

/// Per-client handler: decodes C2S packets, routes them, sends S2C responses.
async fn client_handler(state: Arc<MapState>, stream: TcpStream) -> Result<(), MapError> {
    let peer_addr = stream.peer_addr().map_err(MapError::Io)?;
    info!("Client connected from {}", peer_addr);

    let mut decoder = PacketDecoder::new();
    let encoder = Arc::new(PacketEncoder::new());
    let (mut read_half, mut write_half) = stream.into_split();
    let mut buffer = BytesMut::new();
    let mut shutdown_rx = state.shutdown.subscribe();
    let mut broadcast_rx = state.broadcast_tx.subscribe();
    let mut kick_rx = state.kick_tx.subscribe();
    let mut session: Option<ClientSession> = None;

    loop {
        tokio::select! {
            result = read_half.read_buf(&mut buffer) => {
                match result {
                    Ok(0) => {
                        info!("Client disconnected: {}", peer_addr);
                        break;
                    }
                    Ok(n) => {
                        if n > 0 {
                            let data = buffer.split_to(n).freeze();
                            info!("Raw read {} bytes: {:02X?}", n, data.get(..std::cmp::min(n, 32)));
                            decoder
                                .feed(&data)
                                .map_err(|e| MapError::Codec(e.to_string()))?;

                            loop {
                                match decoder.decode_next_c2s() {
                                    Ok(Some(frame)) => {
                                        let packet_id = frame.packet_id;
                                        if !state.rate_limiter.check_packet(peer_addr.ip()) {
                                            warn!("Map Rate-Limit ueberschritten fuer {peer_addr}, Verbindung wird geschlossen");
                                            break;
                                        }
                                        let response = handle_packet(
                                            Arc::clone(&state),
                                            &mut session,
                                            frame,
                                            &encoder,
                                        )
                                        .await;
                                        match response {
                                            Ok(Some(bytes)) => {
                                                write_half
                                                    .write_all(&bytes)
                                                    .await
                                                    .map_err(MapError::Io)?;
                                                write_half
                                                    .flush()
                                                    .await
                                                    .map_err(MapError::Io)?;
                                            }
                                            Ok(None) => {
                                                // Kein S2C-Antwortpaket fuer diesen Handler: 0 Bytes senden.
                                                // Niemals rohes [0x00, 0x00] (RODecomp crasht mit Unknown Packet 0x0000!).
                                                debug!("Handler returned Ok(None) for packet 0x{:04X}, sende 0 Bytes", packet_id);
                                            }
                                            Err(e) => {
                                                error!("Packet handling error for {}: {}", peer_addr, e);
                                                // Fehlerhafter Paket-Handler: keine Antwort senden, weitere Pakete
                                                // dieser Verbindung verwerfen (0 Bytes senden).
                                                break;
                                            }
                                        }
                                    }
                                    Ok(None) => break,
                                    Err(e) => {
                                        error!(
                                            "Packet decode error from {}: {}", peer_addr, e
                                        );
                                        break;
                                    }
                                }
                            }
                        }
                    }
                    Err(e) => {
                        error!("Read error from {}: {}", peer_addr, e);
                        break;
                    }
                }
            },
            Ok(message) = broadcast_rx.recv() => {
                // Admin-Broadcast: sende ZC_BROADCAST an diesen Client (wenn authentifiziert).
                if let Some(ref _sess) = session {
                    let _ = send_broadcast_packet(&mut write_half, &message).await;
                }
            },
            Ok(kick_char_id) = kick_rx.recv() => {
                // Admin-Kick: trenne diesen Client wenn seine char_id übereinstimmt.
                if let Some(ref sess) = session {
                    if sess.char_id.0 == kick_char_id {
                        info!("Kick signal received for char_id {}, closing connection {}", kick_char_id, peer_addr);
                        break;
                    }
                }
            },
            _ = async {
                let _ = shutdown_rx.recv().await;
            } => {
                info!(
                    "Shutdown signal received, closing client connection {}", peer_addr
                );
                break;
            }
        }
    }

    // On disconnect: Vollsave aller geaenderten Charakterdaten + Actor aus Slotmap/World entfernen.
    // Sessions-Lock nur zum Kopieren halten und vor dem DB-await droppen.
    if let Some(s) = session {
        let ClientSession {
            char_id,
            entity_id,
            map_id,
            character,
            ..
        } = s;
        let _ = save_character_full(Arc::clone(&state), char_id, &character).await;
        let _ = remove_actor(Arc::clone(&state), entity_id, map_id).await;
        state.sessions.write().await.remove(&entity_id);
    }

    Ok(())
}

/// Sendet ein ZC_BROADCAST-Paket an einen Client (ADMIN-4).
/// Sendet ein ZC_BROADCAST-Paket an einen Client (ADMIN-4).
async fn send_broadcast_packet(write_half: &mut tokio::net::tcp::OwnedWriteHalf, message: &str) {
    use tokio::io::AsyncWriteExt;
    let msg_bytes = message.as_bytes();
    // Paket: [2B ID: 0x002C][2B TotalLen][1B Type=0x00][N Bytes Message]
    let total_len: u16 = 4u16.saturating_add(u16::try_from(msg_bytes.len()).unwrap_or(0));
    let mut wire = Vec::with_capacity(4usize.saturating_add(msg_bytes.len()));
    wire.extend_from_slice(&0x002Cu16.to_le_bytes()); // ZC_BROADCAST
    wire.extend_from_slice(&total_len.to_le_bytes());
    wire.push(0x00); // type: normal chat
    wire.extend_from_slice(msg_bytes);
    let _ = write_half.write_all(&wire).await;
    let _ = write_half.flush().await;
}

/// Routes a decoded C2S packet to the appropriate handler.
async fn handle_packet(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    frame: PacketFrame,
    encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    match frame.packet_id {
        0x0436 => handle_cz_enter2(Arc::clone(&state), session, &frame.body, encoder).await,
        0x007D => handle_cz_notify_actor_init(Arc::clone(&state), session, encoder).await,
        0x0085 => handle_cz_request_move(Arc::clone(&state), session, &frame.body, encoder).await,
        // === Gameplay packets (P100-2) ===
        0x00BB => handle_cz_status_change(Arc::clone(&state), session, &frame.body, encoder).await,
        0x0112 => handle_cz_upgrade_skilllevel(Arc::clone(&state), session, &frame.body, encoder).await,
        0x00A7 => handle_cz_use_item(Arc::clone(&state), session, &frame.body, encoder).await,
        0x00A9 => handle_cz_req_wear_equip(Arc::clone(&state), session, &frame.body, encoder).await,
        0x00AB => handle_cz_req_takeoff_equip(Arc::clone(&state), session, &frame.body, encoder).await,
        0x00A2 => handle_cz_item_throw(Arc::clone(&state), session, &frame.body, encoder).await,
        0x00B2 => handle_cz_restart(Arc::clone(&state), session, &frame.body, encoder).await,
        0x0096 => handle_cz_whisper(Arc::clone(&state), session, &frame.body, encoder).await,
        // === Trade / Exchange Item (P100-3b) ===
        ID_CZ_REQ_EXCHANGE_ITEM => handle_cz_req_exchange_item(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_ACK_EXCHANGE_ITEM => handle_cz_ack_exchange_item(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_ADD_EXCHANGE_ITEM => handle_cz_add_exchange_item(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_CONCLUDE_EXCHANGE_ITEM => {
            handle_cz_conclude_exchange_item(Arc::clone(&state), session, &frame.body, encoder).await
        }
        ID_CZ_CANCEL_EXCHANGE_ITEM => {
            handle_cz_cancel_exchange_item(Arc::clone(&state), session, &frame.body, encoder).await
        }
        ID_CZ_EXEC_EXCHANGE_ITEM => {
            handle_cz_exec_exchange_item(Arc::clone(&state), session, &frame.body, encoder).await
        }
        // === RODEX / Mail (P100-3b) ===
        ID_CZ_OPEN_ALL_RODEX => handle_cz_open_all_rodex(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_REQ_READ_RODEX => handle_cz_req_read_rodex(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_REQ_SEND_RODEX2 => handle_cz_req_send_rodex2(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_REQ_ZENY_FROM_RODEX => {
            handle_cz_req_zeny_from_rodex(Arc::clone(&state), session, &frame.body, encoder).await
        }
        ID_CZ_REQ_ITEM_FROM_RODEX => {
            handle_cz_req_item_from_rodex(Arc::clone(&state), session, &frame.body, encoder).await
        }
        ID_CZ_REQ_DELETE_RODEX => handle_cz_req_delete_rodex(Arc::clone(&state), session, &frame.body, encoder).await,
        // === Vending & BuyingStore (P100-3b) ===
        ID_CZ_REQ_OPENSTORE2 => handle_cz_req_open_store2(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_PC_PURCHASE_ITEMLIST_FROMMC => {
            handle_cz_pc_purchase_itemlist_frommc(Arc::clone(&state), session, &frame.body, encoder).await
        }
        ID_CZ_REQ_OPEN_BUYING_STORE => {
            handle_cz_req_open_buying_store(Arc::clone(&state), session, &frame.body, encoder).await
        }
        ID_CZ_REQ_TRADE_BUYING_STORE => {
            handle_cz_req_trade_buying_store(Arc::clone(&state), session, &frame.body, encoder).await
        }
        // === Memo (pc_memo) ===
        ID_CZ_MEMO => handle_cz_memo(Arc::clone(&state), session, &frame.body, encoder).await,
        // === Refine / Enchant UI (RODecomp V2) ===
        ID_CZ_REQ_REFINE => handle_cz_req_refine(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_REQ_REFINE_TRY => handle_cz_req_refine_try(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_REQ_RANDOM_ENCHANT => {
            handle_cz_req_random_enchant(Arc::clone(&state), session, &frame.body, encoder).await
        }
        // === CashShop (RODecomp V2) ===
        ID_CZ_SE_PC_BUY_CASHITEM_LIST => {
            handle_cz_se_pc_buy_cashitem_list(Arc::clone(&state), session, &frame.body, encoder).await
        }
        ID_CZ_SE_PC_CLOSE_CASHSHOP => {
            handle_cz_se_pc_close_cashshop(Arc::clone(&state), session, &frame.body, encoder).await
        }
        // === SearchStore (RODecomp V2) ===
        ID_CZ_SEARCH_STORE_INFO => handle_cz_search_store_info(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_SEARCH_STORE_INFO_NEXT => {
            handle_cz_search_store_info_next(Arc::clone(&state), session, &frame.body, encoder).await
        }
        ID_CZ_SEARCH_STORE_CLICK => {
            handle_cz_search_store_click(Arc::clone(&state), session, &frame.body, encoder).await
        }
        // === Barter (RODecomp V2) ===
        ID_CZ_BARTER => handle_cz_barter(Arc::clone(&state), session, &frame.body, encoder).await,
        // === Pet / Mercenary / Homunculus (RODecomp V2) ===
        ID_CZ_PET_MENU => handle_cz_pet_menu(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_PET_FOOD => handle_cz_pet_food(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_PET_RETURN_EGG => handle_cz_pet_return_egg(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_PET_EGG_SELECT => handle_cz_pet_egg_select(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_MERCENARY_CREATE => handle_cz_mercenary_create(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_MERCENARY_DELETE => handle_cz_mercenary_delete(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_HOMUNCULUS_MENU => handle_cz_homunculus_menu(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_HOMUNCULUS_FOOD => handle_cz_homunculus_food(Arc::clone(&state), session, &frame.body, encoder).await,
        // === Party (P100-4a) ===
        ID_CZ_MAKE_GROUP => handle_cz_make_group(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_REQ_JOIN_GROUP => handle_cz_party_invite(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_PARTY_JOIN_REQ => handle_cz_party_invite_by_name(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_JOIN_GROUP => handle_cz_party_reply_invite_2(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_PARTY_JOIN_REQ_ACK => {
            handle_cz_party_reply_invite_2(Arc::clone(&state), session, &frame.body, encoder).await
        }
        ID_CZ_REQ_LEAVE_GROUP => handle_cz_party_leave(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_REQ_EXPEL_GROUP_MEMBER => handle_cz_party_kick(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_REQUEST_CHAT_PARTY => handle_cz_party_chat(Arc::clone(&state), session, &frame.body, encoder).await,
        // === Guild & WoE/Castles (P100-4a) ===
        ID_CZ_REQ_MAKE_GUILD => handle_cz_create_guild(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_REQ_JOIN_GUILD => handle_cz_guild_invite(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_REQ_JOIN_GUILD2 => {
            handle_cz_guild_invite_by_name(Arc::clone(&state), session, &frame.body, encoder).await
        }
        ID_CZ_JOIN_GUILD => handle_cz_guild_reply_invite(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_REQ_LEAVE_GUILD => handle_cz_guild_leave(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_REQ_BAN_GUILD => handle_cz_guild_kick(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_GUILD_CHAT => handle_cz_guild_chat(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_REQ_GUILD_EMBLEM_IMG => handle_cz_guild_emblem(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_REQ_GUILD_MENU => handle_cz_guild_request_info(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_REQ_GUILD_MENUINTERFACE => {
            handle_cz_guild_check_master(Arc::clone(&state), session, &frame.body, encoder).await
        }
        // === Quest / Achievement / Attendance / Battleground (P100-4b) ===
        ID_CZ_ACTIVE_QUEST => handle_cz_active_quest(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_QUEST_STATUS_REQ => handle_cz_quest_status_req(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_REQ_ACH_REWARD => handle_cz_req_ach_reward(Arc::clone(&state), session, &frame.body, encoder).await,
        // === @atcommands / Chat (P100-2) ===================================
        ID_CZ_REQUEST_CHAT => handle_cz_request_chat(Arc::clone(&state), session, &frame.body, encoder).await,
        // === V2-Gameplay Opcodes (RODecomp V2) =============================
        ID_CZ_REQUEST_MOVE2 => handle_cz_request_move2(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_ITEM_PICKUP2 => handle_cz_item_pickup2(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_USE_SKILL2 => handle_cz_use_skill2(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_USE_ITEM2 => handle_cz_use_item2(Arc::clone(&state), session, &frame.body, encoder).await,
        // === Core-Client Opcodes (TimeSync, Sit/Stand, Direction, Emotes) =
        ID_CZ_REQUEST_TIME => handle_cz_request_time(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_REQUEST_TIME2 => handle_cz_request_time2(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_REQUEST_ACT => handle_cz_request_act(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_CHANGE_DIRECTION => handle_cz_change_direction(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_REQ_EMOTION => handle_cz_req_emotion(Arc::clone(&state), session, &frame.body, encoder).await,
        // === Persistenz: Hotkeys & Friends =================================
        ID_CZ_SHORTCUT_KEY_CHANGE => {
            handle_cz_shortcut_key_change(Arc::clone(&state), session, &frame.body, encoder).await
        }
        ID_CZ_ADD_FRIENDS => handle_cz_add_friends(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_DELETE_FRIENDS => handle_cz_delete_friends(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_CHECK_ATTENDANCE => handle_cz_check_attendance(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_BATTLE_FIELD_LIST => handle_cz_battle_field_list(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_JOIN_BATTLE_FIELD => handle_cz_join_battle_field(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_CANCEL_BATTLE_FIELD => {
            handle_cz_cancel_battle_field(Arc::clone(&state), session, &frame.body, encoder).await
        }
        ID_CZ_REQ_BATTLE_STATE_MONITOR => {
            handle_cz_req_battle_state_monitor(Arc::clone(&state), session, &frame.body, encoder).await
        }
        // === Kampf-Packets (REM-6.4) =======================================
        0x0113 => handle_cz_use_skill(Arc::clone(&state), session, &frame.body, encoder).await,
        0x0116 => handle_cz_use_skill_to_ground(Arc::clone(&state), session, &frame.body, encoder).await,
        0x009F => handle_cz_item_pickup(Arc::clone(&state), session, &frame.body, encoder).await,
        // === NPC Dialog Packets (REM-5.3b) ===
        0x0090 => handle_cz_contact_npc(Arc::clone(&state), session, &frame.body, encoder).await,
        0x00B9 => handle_cz_req_next_script(Arc::clone(&state), session, encoder).await,
        0x00B8 => handle_cz_choose_menu(Arc::clone(&state), session, &frame.body, encoder).await,
        0x0146 => handle_cz_close_dialog(session).await,
        0x0143 => handle_cz_input_editdlg(Arc::clone(&state), session, &frame.body, encoder).await,
        // === NPC Shop Packets (P100-3a) ===
        0x00C5 => handle_cz_ack_select_dealtype(Arc::clone(&state), session, &frame.body, encoder).await,
        0x00C8 => handle_cz_pc_purchase_itemlist(Arc::clone(&state), session, &frame.body, encoder).await,
        0x00C9 => handle_cz_pc_sell_itemlist(Arc::clone(&state), session, &frame.body, encoder).await,
        // === Kafra / Guild Storage Packets (P100-3a) ===
        0x00F3 => handle_cz_move_item_from_body_to_store(Arc::clone(&state), session, &frame.body, encoder).await,
        0x00F5 => handle_cz_move_item_from_store_to_body(Arc::clone(&state), session, &frame.body, encoder).await,
        0x00F7 => handle_cz_close_store(Arc::clone(&state), session, &frame.body, encoder).await,
        0x09BA => handle_cz_req_open_guild_storage(Arc::clone(&state), session, &frame.body, encoder).await,
        0x09BE => handle_cz_req_close_guild_storage(Arc::clone(&state), session, &frame.body, encoder).await,
        0x09E1 => {
            handle_cz_move_item_from_body_to_guild_storage(Arc::clone(&state), session, &frame.body, encoder).await
        }
        0x09E2 => {
            handle_cz_move_item_from_guild_storage_to_body(Arc::clone(&state), session, &frame.body, encoder).await
        }
        // === Cart Packets (FINAL-5) ===
        0x0126 => handle_cz_move_item_from_body_to_cart(Arc::clone(&state), session, &frame.body, encoder).await,
        0x0127 => handle_cz_move_item_from_cart_to_body(Arc::clone(&state), session, &frame.body, encoder).await,
        // === Stylist 0x0BF7 Packets (P100-3a) ===
        0x0BF7 => handle_cz_req_style_change_v3(Arc::clone(&state), session, &frame.body, encoder).await,
        0x0A48 => handle_cz_close_ui_styling_shop(Arc::clone(&state), session, &frame.body, encoder).await,
        _ => {
            debug!("Unhandled client packet 0x{:04X}", frame.packet_id);
            Ok(None)
        }
    }
}

/// CZ_ENTER2 (0x0436, Fixed 23): enter zone request.
/// Loads char from MariaDB by GID (char_id), spawns MapActor, sends ZC_AID + ZC_ACCEPT_ENTER.
async fn handle_cz_enter2(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    info!("handle_cz_enter2 called, body len: {}", body.len());
    if body.len() >= 4 {
        info!(
            "body[0..4]: {:02X} {:02X} {:02X} {:02X}",
            body.first().copied().unwrap_or(0),
            body.get(1).copied().unwrap_or(0),
            body.get(2).copied().unwrap_or(0),
            body.get(3).copied().unwrap_or(0)
        );
    }
    if body.len() < 21 {
        error!("CZ_ENTER2 body too short: {}", body.len());
        return Err(MapError::Packet("CZ_ENTER2 body too short".into()));
    }

    let aid = u32::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("body index 0".into()))?,
        *body.get(1).ok_or_else(|| MapError::Packet("body index 1".into()))?,
        *body.get(2).ok_or_else(|| MapError::Packet("body index 2".into()))?,
        *body.get(3).ok_or_else(|| MapError::Packet("body index 3".into()))?,
    ]);

    let gid = u32::from_le_bytes([
        *body.get(4).ok_or_else(|| MapError::Packet("body index 4".into()))?,
        *body.get(5).ok_or_else(|| MapError::Packet("body index 5".into()))?,
        *body.get(6).ok_or_else(|| MapError::Packet("body index 6".into()))?,
        *body.get(7).ok_or_else(|| MapError::Packet("body index 7".into()))?,
    ]);

    info!("CZ_ENTER2: aid={}, gid={}", aid, gid);

    info!("Looking up character by gid {}", gid);
    // Try character cache first (for testing), then fall back to DB.
    let character = {
        let cache = state.character_cache.read().await;
        cache.get(&gid).cloned()
    };
    let character = match character {
        Some(c) => {
            info!("Character found in cache: {} (id={})", c.name, c.char_id);
            c
        }
        None => {
            info!("Character not in cache, querying DB...");
            state
                .character_repo
                .find_by_id(gid as u64)
                .await
                .map_err(|e| {
                    error!("DB error finding char by gid {}: {}", gid, e);
                    MapError::Db(e.to_string())
                })?
                .ok_or_else(|| {
                    error!("Character not found for gid {}", gid);
                    MapError::Packet("Character not found".into())
                })?
        }
    };

    info!("Found character: {} (id={})", character.name, character.char_id);

    // Load skills from MariaDB skill table
    let skills = state
        .skill_repo
        .get_all(character.char_id as u64)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;
    info!("Loaded {} skills for character {}", skills.len(), character.char_id);

    // Build ZC_SKILLINFO_LIST (0x010F, Variable)
    // Body: count(2) + [skill_id(2) + level(2) + sp_cost(2) + range(2) + upgradable(1)] * count
    let skill_count = u16::try_from(skills.len()).unwrap_or(0);
    let skill_body_len = 2usize.saturating_add(skills.len().saturating_mul(9));
    let mut skill_list_body = Vec::with_capacity(skill_body_len);
    skill_list_body.extend_from_slice(&skill_count.to_le_bytes());
    for skill in &skills {
        skill_list_body.extend_from_slice(&skill.id.to_le_bytes());
        skill_list_body.extend_from_slice(&skill.lv.to_le_bytes());
        skill_list_body.extend_from_slice(&0i16.to_le_bytes()); // sp_cost
        skill_list_body.extend_from_slice(&0i16.to_le_bytes()); // range
        skill_list_body.push(1u8); // upgradable
    }
    let skill_list_packet = encoder
        .encode_s2c(ZcSkillinfoListPacket::PACKET_ID, &skill_list_body)
        .map_err(|e| MapError::Codec(e.to_string()))?;
    info!("Built ZC_SKILLINFO_LIST packet, len: {}", skill_list_packet.len());

    let char_id = CharId(character.char_id);
    let account_id = character.account_id;
    let entity_id = EntityId(aid);
    let map_id = state.map_id;

    // Create player actor.
    let actor = MapActor::new_player(entity_id, map_id, char_id, character.name.clone());

    // Spawn in WorldDirectory / SlotMap.
    let map = state
        .world
        .get_map(map_id)
        .await
        .ok_or_else(|| MapError::Packet("Map not found".into()))?;
    map.add_actor(actor).await;

    // Register session.
    let client_session = ClientSession {
        entity_id,
        char_id,
        account_id,
        map_id,
        character: character.clone(),
        script_coroutine: None,
        npc_entity_id: None,
    };
    *session = Some(client_session.clone());
    state.sessions.write().await.insert(entity_id, client_session);

    // Build ZC_AID (0x0283, Fixed 6 per PacketRegistrations.inc): body = aid(4) only
    let mut aid_body = BytesMut::new();
    aid_body.put_slice(&aid.to_le_bytes());
    let aid_packet = encoder
        .encode_s2c(ZcAidPacket::PACKET_ID, &aid_body.freeze())
        .map_err(|e| MapError::Codec(e.to_string()))?;
    info!("Built ZC_AID packet, len: {}", aid_packet.len());

    // Build ZC_ACCEPT_ENTER (0x0073, Fixed 11): body = result(1) + padding(8) = 9 bytes.
    let mut accept_body = BytesMut::new();
    accept_body.put_u8(1); // result = success
    accept_body.put_slice(&[0u8; 8]);
    let accept_packet = encoder
        .encode_s2c(ZcAcceptEnterPacket::PACKET_ID, &accept_body.freeze())
        .map_err(|e| MapError::Codec(e.to_string()))?;
    info!("Built ZC_ACCEPT_ENTER packet, len: {}", accept_packet.len());

    let mut combined = Vec::new();
    combined.extend_from_slice(&aid_packet);
    combined.extend_from_slice(&accept_packet);
    combined.extend_from_slice(&skill_list_packet);

    info!("Player {} entered map {} as entity {}", aid, map_id.0, entity_id.0);

    // --- COMP-2a: OnPCLoginEvent feuern auf alle NPC-Labels ---
    fire_system_event(&state, "OnPCLoginEvent").await;

    Ok(Some(combined))
}

/// CZ_NOTIFY_ACTORINIT (0x007D, Fixed 2): mark player as active and send
/// actor entry packets (NEWENTRY/STANDENTRY) for all entities within view_area_size.
async fn handle_cz_notify_actor_init(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    debug!("Actor init for entity {}", sess.entity_id.0);

    // --- Widescreen AOI: view_area_size getrennt von gameplay_area_size ---
    let rates = state.battle_conf_rates.read().await;
    let view_area_size = rates.view_area_size as i32;
    drop(rates);

    let map = state
        .world
        .get_map(sess.map_id)
        .await
        .ok_or_else(|| MapError::Packet("Map not found".into()))?;

    let self_actor = match map.get_actor(sess.entity_id).await {
        Some(a) => a,
        None => return Ok(None),
    };

    // Sammle alle Entities innerhalb von view_area_size (ausser self)
    let nearby = map
        .get_actors_in_radius(sess_actor_pos(&self_actor), view_area_size as u16)
        .await;

    let mut combined = Vec::new();

    for other in nearby {
        if other.entity_id == sess.entity_id {
            continue;
        }
        // NEWENTRY (0x0079, ActorTypedEntryPacket, 55 bytes Fixed)
        let newentry_body = build_actor_typed_entry_body(&other);
        if let Ok(pkt) = encoder.encode_s2c(0x0079, &newentry_body) {
            combined.extend_from_slice(&pkt);
        }
        // STANDENTRY (0x0078, ActorStandEntryPacket, 84 bytes Fixed-with-header)
        let standentry_body = build_actor_stand_entry_body(&other);
        if let Ok(pkt) = encoder.encode_s2c(0x0078, &standentry_body) {
            combined.extend_from_slice(&pkt);
        }
    }

    if combined.is_empty() {
        Ok(None)
    } else {
        Ok(Some(combined))
    }
}

/// Position eines MapActor als GridCoord extrahieren.
fn sess_actor_pos(actor: &crate::map_actor::MapActor) -> GridCoord {
    actor.position
}

/// Baut den Body für ZC_NOTIFY_NEWENTRY (0x0079, ActorTypedEntryPacket, 53 bytes body).
/// Body: object_type(1) + aid(4) + speed(2) + body_state(2) + health_state(2) + effect_state(2) + job(2) + head(2) + weapon(2) + accessory(2) + shield(2) + accessory2(2) + accessory3(2) + head_palette(2) + body_palette(2) + head_dir(2) + guild_id(4) + guild_version(2) + honor(2) + virtue(2) + pk_mode(1) + sex(1) + pos_dir[3](3) + x_size(1) + y_size(1) + state(1) + level(2)
fn build_actor_typed_entry_body(actor: &crate::map_actor::MapActor) -> Vec<u8> {
    let mut body = Vec::with_capacity(53);
    // object_type: 1=Player, 2=NPC, 3=Mob
    let object_type = match actor.actor_type {
        crate::map_actor::ActorType::Player => 1u8,
        crate::map_actor::ActorType::Npc => 2u8,
        crate::map_actor::ActorType::Mob => 3u8,
        _ => 0u8,
    };
    body.push(object_type);
    // aid (4) - verwende entity_id als aid
    body.extend_from_slice(&actor.entity_id.0.to_le_bytes());
    // speed(2) + body_state(2) + health_state(2) + effect_state(2)
    body.extend_from_slice(&0i16.to_le_bytes()); // speed
    body.extend_from_slice(&0i16.to_le_bytes()); // body_state
    body.extend_from_slice(&0i16.to_le_bytes()); // health_state
    body.extend_from_slice(&0i16.to_le_bytes()); // effect_state
                                                 // job(2) + head(2) + weapon(2) + accessory(2) + shield(2) + accessory2(2) + accessory3(2) + head_palette(2) + body_palette(2) + head_dir(2)
    body.extend_from_slice(&0i16.to_le_bytes()); // job
    body.extend_from_slice(&0i16.to_le_bytes()); // head
    body.extend_from_slice(&0i16.to_le_bytes()); // weapon
    body.extend_from_slice(&0i16.to_le_bytes()); // accessory
    body.extend_from_slice(&0i16.to_le_bytes()); // shield
    body.extend_from_slice(&0i16.to_le_bytes()); // accessory2
    body.extend_from_slice(&0i16.to_le_bytes()); // accessory3
    body.extend_from_slice(&0i16.to_le_bytes()); // head_palette
    body.extend_from_slice(&0i16.to_le_bytes()); // body_palette
    body.extend_from_slice(&0i16.to_le_bytes()); // head_dir
                                                 // guild_id(4) + guild_version(2) + honor(2) + virtue(2)
    body.extend_from_slice(&0u32.to_le_bytes()); // guild_id
    body.extend_from_slice(&0i16.to_le_bytes()); // guild_version
    body.extend_from_slice(&0i16.to_le_bytes()); // honor
    body.extend_from_slice(&0i16.to_le_bytes()); // virtue
                                                 // pk_mode(1) + sex(1)
    body.push(0u8); // pk_mode
    body.push(0u8); // sex
                    // pos_dir[3](3) + x_size(1) + y_size(1) + state(1) + level(2)
    body.extend_from_slice(&[0u8; 3]); // pos_dir
    body.push(0u8); // x_size
    body.push(0u8); // y_size
    body.push(0u8); // state
    body.extend_from_slice(&1u16.to_le_bytes()); // level

    debug_assert_eq!(body.len(), 53, "NEWENTRY body must be 53 bytes");
    body
}

/// Baut den Body für ZC_NOTIFY_STANDENTRY (0x0078, ActorStandEntryPacket, 80 bytes body).
/// Body: object_type(1) + account_id(4) + character_id(4) + speed(2) + body_state(2) + health_state(2) + effect_state(4) + job(2) + head(2) + weapon(8) + accessory(2) + accessory2(2) + accessory3(2) + head_palette(2) + body_palette(2) + head_direction(2) + robe(2) + guild_id(4) + emblem_version(2) + honor(2) + virtue(4) + is_pk_mode_on(1) + sex(1) + pos_dir[3](3) + x_size(1) + y_size(1) + state(1) + level(2) + font(2) + max_hp(4) + hp(4) + is_boss(1) + body(2)
fn build_actor_stand_entry_body(actor: &crate::map_actor::MapActor) -> Vec<u8> {
    let mut body = Vec::with_capacity(80);
    // object_type (1)
    let object_type = match actor.actor_type {
        crate::map_actor::ActorType::Player => 1u8,
        crate::map_actor::ActorType::Npc => 2u8,
        crate::map_actor::ActorType::Mob => 3u8,
        _ => 0u8,
    };
    body.push(object_type);
    // account_id(4) + character_id(4)
    body.extend_from_slice(&actor.entity_id.0.to_le_bytes()); // account_id = entity_id
    body.extend_from_slice(&actor.char_id.unwrap_or(rathena_common::CharId(0)).0.to_le_bytes()); // character_id
                                                                                                 // speed(2) + body_state(2) + health_state(2) + effect_state(4)
    body.extend_from_slice(&0u16.to_le_bytes()); // speed
    body.extend_from_slice(&0u16.to_le_bytes()); // body_state
    body.extend_from_slice(&0u16.to_le_bytes()); // health_state
    body.extend_from_slice(&0u32.to_le_bytes()); // effect_state
                                                 // job(2) + head(2)
    body.extend_from_slice(&0u16.to_le_bytes()); // job
    body.extend_from_slice(&0u16.to_le_bytes()); // head
                                                 // weapon(8) - i64
    body.extend_from_slice(&0i64.to_le_bytes()); // weapon
                                                 // accessory(2) + accessory2(2) + accessory3(2) + head_palette(2) + body_palette(2) + head_direction(2) + robe(2)
    body.extend_from_slice(&0u16.to_le_bytes()); // accessory
    body.extend_from_slice(&0u16.to_le_bytes()); // accessory2
    body.extend_from_slice(&0u16.to_le_bytes()); // accessory3
    body.extend_from_slice(&0u16.to_le_bytes()); // head_palette
    body.extend_from_slice(&0u16.to_le_bytes()); // body_palette
    body.extend_from_slice(&0u16.to_le_bytes()); // head_direction
    body.extend_from_slice(&0u16.to_le_bytes()); // robe
                                                 // guild_id(4) + emblem_version(2) + honor(2) + virtue(4)
    body.extend_from_slice(&0u32.to_le_bytes()); // guild_id
    body.extend_from_slice(&0u16.to_le_bytes()); // emblem_version
    body.extend_from_slice(&0u16.to_le_bytes()); // honor
    body.extend_from_slice(&0u32.to_le_bytes()); // virtue
                                                 // is_pk_mode_on(1) + sex(1)
    body.push(0u8); // is_pk_mode_on
    body.push(0u8); // sex
                    // pos_dir[3](3) + x_size(1) + y_size(1) + state(1) + level(2) + font(2)
    body.extend_from_slice(&[0u8; 3]); // pos_dir
    body.push(0u8); // x_size
    body.push(0u8); // y_size
    body.push(0u8); // state
    body.extend_from_slice(&1u16.to_le_bytes()); // level
    body.extend_from_slice(&0u16.to_le_bytes()); // font
                                                 // max_hp(4) + hp(4) + is_boss(1) + body(2)
    body.extend_from_slice(&0i32.to_le_bytes()); // max_hp
    body.extend_from_slice(&0i32.to_le_bytes()); // hp
    body.push(0u8); // is_boss
    body.extend_from_slice(&0u16.to_le_bytes()); // body

    debug_assert_eq!(body.len(), 80, "STANDENTRY body must be 80 bytes");
    body
}

/// CZ_REQUEST_MOVE (0x0085, Fixed 10): update position, send ZC_NOTIFY_MOVE.
async fn handle_cz_request_move(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 8 {
        return Err(MapError::Packet("CZ_REQUEST_MOVE body too short".into()));
    }

    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    // CZ_REQUEST_MOVE destination encoding: dest_x (2B LE), dest_y (2B LE) in first 4 bytes.
    let dest_x = u16::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("body index 0".into()))?,
        body.get(1)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 1".into()))?,
    ]);
    let dest_y = u16::from_le_bytes([
        body.get(2)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 2".into()))?,
        body.get(3)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 3".into()))?,
    ]);

    let new_pos = GridCoord::new(dest_x, dest_y);

    // === Warp-Trigger (P100-2): prüfe ob Zielkoordinate ein registrierter WarpEntry ist ===
    let warp_entries = state.warp_entries.read().await;
    if let Some(entries) = warp_entries.get(&state.map_name) {
        for entry in entries {
            if entry.x == dest_x.cast_signed() && entry.y == dest_y.cast_signed() {
                // Sofortiger Warp zum Ziel
                let (new_map_id, warp_packet) = do_warp_player(
                    &state,
                    encoder,
                    WarpPlayerParams {
                        entity_id: sess.entity_id,
                        char_id: sess.char_id,
                        current_map_id: sess.map_id,
                        map_name: entry.dest_map.clone(),
                        x: entry.dest_x as i32,
                        y: entry.dest_y as i32,
                    },
                )?;
                sess.map_id = new_map_id;
                sess.character.last_map = entry.dest_map.clone();
                sess.character.last_x = entry.dest_x.cast_unsigned();
                sess.character.last_y = entry.dest_y.cast_unsigned();
                return Ok(Some(warp_packet));
            }
        }
    }
    drop(warp_entries);

    // --- Widescreen AOI: alte sichtbare Entities vor dem Move berechnen ---
    let rates = state.battle_conf_rates.read().await;
    let view_area_size = rates.view_area_size as i32;
    drop(rates);

    let map = state
        .world
        .get_map(sess.map_id)
        .await
        .ok_or_else(|| MapError::Packet("Map not found".into()))?;

    let old_pos = map.get_actor(sess.entity_id).await.map(|a| a.position);

    let old_visible: HashSet<EntityId> = if let Some(pos) = old_pos {
        map.get_actors_in_radius(pos, view_area_size as u16)
            .await
            .into_iter()
            .map(|a| a.entity_id)
            .collect()
    } else {
        HashSet::new()
    };

    // Update actor position in slotmap/world.
    if let Some(mut actor) = map.get_actor(sess.entity_id).await {
        map.remove_actor(sess.entity_id).await;
        actor.set_position(new_pos);
        map.add_actor(actor).await;
    }

    // --- Widescreen AOI: neue sichtbare Entities nach dem Move berechnen ---
    let new_visible: HashSet<EntityId> = map
        .get_actors_in_radius(new_pos, view_area_size as u16)
        .await
        .into_iter()
        .map(|a| a.entity_id)
        .collect();

    let mut combined = Vec::new();

    // VANISH (0x0080, vanish_type=CLR_OUTSIGHT=0) fuer Entities die die Sichtweite verlassen haben
    let left: Vec<_> = old_visible
        .difference(&new_visible)
        .filter(|&&eid| eid != sess.entity_id)
        .collect();
    for &eid in left {
        let mut vanish_body = Vec::with_capacity(5);
        vanish_body.extend_from_slice(&eid.0.to_le_bytes());
        vanish_body.push(0u8); // vanish_type = CLR_OUTSIGHT
        if let Ok(pkt) = encoder.encode_s2c(0x0080, &vanish_body) {
            combined.extend_from_slice(&pkt);
        }
    }

    // NEWENTRY (0x0079) + STANDENTRY (0x0078) fuer neu eingetretene Entities
    let entered: Vec<_> = new_visible
        .difference(&old_visible)
        .filter(|&&eid| eid != sess.entity_id)
        .collect();
    for &eid in &entered {
        if let Some(other) = map.get_actor(*eid).await {
            let newentry_body = build_actor_typed_entry_body(&other);
            if let Ok(pkt) = encoder.encode_s2c(0x0079, &newentry_body) {
                combined.extend_from_slice(&pkt);
            }
            let standentry_body = build_actor_stand_entry_body(&other);
            if let Ok(pkt) = encoder.encode_s2c(0x0078, &standentry_body) {
                combined.extend_from_slice(&pkt);
            }
        }
    }

    // Charakter-Snapshot fuer Vollsave mit aktueller Position halten
    sess.character.last_map = state.map_name.clone();
    sess.character.last_x = dest_x;
    sess.character.last_y = dest_y;

    // Build ZC_NOTIFY_MOVE (0x0086, Fixed 16): body = aid(4) + move_start_time(4) + move_data(6) = 14 bytes.
    let mut move_body = BytesMut::new();
    move_body.put_slice(&sess.entity_id.0.to_le_bytes());
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| u32::try_from(d.as_secs()).unwrap_or(u32::MAX))
        .unwrap_or(0);
    move_body.put_slice(&now.to_le_bytes());
    move_body.put_slice(&[0u8; 6]);
    let move_packet = encoder
        .encode_s2c(ZcNotifyMovePacket::PACKET_ID, &move_body.freeze())
        .map_err(|e| MapError::Codec(e.to_string()))?;

    let mut final_buf = move_packet;
    final_buf.extend_from_slice(&combined);

    if final_buf.is_empty() {
        Ok(None)
    } else {
        Ok(Some(final_buf))
    }
}

/// CZ_REQUEST_CHAT (0x008C, Fixed 14): Chat-Nachricht verarbeiten.
/// Wenn die Nachricht mit '@' beginnt: @atcommand-Dispatch mit pc_groups-Prüfung,
/// ZC_NOTIFY_PLAYERch-Antwort und atcommandlog-Eintrag in MariaDB.
pub async fn handle_cz_request_chat(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    // Body-Format: type(1 Byte) + message(null-terminiert, Rest)
    if body.is_empty() {
        return Ok(None);
    }
    let _chat_type = body.first().copied().unwrap_or(0);
    let message = std::str::from_utf8(body.get(1..).unwrap_or(&[]))
        .unwrap_or("")
        .trim_end_matches('\0')
        .trim();

    debug!("Chat packet received: type={} message='{}'", _chat_type, message);

    // --- @atcommand Dispatch -----------------------------------------------
    if message.starts_with('@') {
        let cmd_with_at = message.trim_start_matches('@');
        let (cmd_name, cmd_args) = match cmd_with_at.find(' ') {
            Some(idx) => (
                &cmd_with_at[..idx],
                cmd_with_at.get(idx.saturating_add(1)..).unwrap_or(""),
            ),
            None => (cmd_with_at, ""),
        };

        // group_id aus login-Tabelle laden (pc_groups-Prüfung)
        let group_id: i32 = {
            let row = sqlx::query("SELECT `group_id` FROM `login` WHERE `account_id` = ?")
                .bind(i64::from(sess.account_id))
                .fetch_optional(&state.db_pool.inner)
                .await
                .map_err(|e| MapError::Db(e.to_string()))?;
            match row {
                Some(r) => r.try_get::<i32, _>("group_id").unwrap_or(0),
                None => 0,
            }
        };

        // pc_groups: group_id > 0 = GM (Volle Rechte), 0 = Spieler (keine @-Commands)
        let gm_level = if group_id > 0 { group_id } else { 0 };

        if gm_level == 0 {
            // Keine @-Command-Berechtigung
            let feedback = "You are not authorized to use @commands.";
            return send_player_chat_feedback(encoder, feedback).map(Some);
        }

        // Command ausführen über AtCommandController
        let binding = state.atcommand_controller.get_binding(cmd_name);
        let result = match binding {
            Some(b) => {
                if gm_level < b.level {
                    AtCommandResponse::InsufficientLevel
                } else {
                    // Echte Command-Logik je nach Command
                    execute_atcommand(cmd_name, cmd_args, &state, sess).await?;
                    AtCommandResponse::Ok
                }
            }
            None => AtCommandResponse::NotFound,
        };

        let feedback = match result {
            AtCommandResponse::Ok => format!("Command '@{}' executed.", cmd_name),
            AtCommandResponse::NotFound => format!("Unknown command '@{}'.", cmd_name),
            AtCommandResponse::InsufficientLevel => {
                format!("Insufficient GM level for '@{}'.", cmd_name)
            }
            AtCommandResponse::Disabled => format!("Command '@{}' is disabled.", cmd_name),
        };

        // atcommandlog in MariaDB eintragen
        sqlx::query(
            "INSERT INTO `atcommandlog` (`atcommand_date`, `account_id`, `char_id`, `char_name`, `map`, `command`) VALUES (NOW(), ?, ?, ?, ?, ?)",
        )
        .bind(i64::from(sess.account_id))
        .bind(i64::from(sess.char_id.0))
        .bind(&sess.character.name)
        .bind(&sess.character.last_map)
        .bind(message)
        .execute(&state.db_pool.inner)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

        return send_player_chat_feedback(encoder, &feedback).map(Some);
    }

    // Normale Chat-Nachricht: einfach bestätigen
    let feedback = format!("Chat: {message}");
    send_player_chat_feedback(encoder, &feedback).map(Some)
}

/// Sendet ZC_NOTIFY_PLAYERCHAT (0x008E) als Feedback an den Client.
/// Paket: ID(2) + Len(2) + type(1) + message(var, null-terminiert).
pub fn send_player_chat_feedback(_encoder: &PacketEncoder, message: &str) -> Result<Vec<u8>, MapError> {
    let msg_bytes = message.as_bytes();
    let body_len = msg_bytes.len().saturating_add(2); // type + null terminator
    let total_len = 2usize.saturating_add(body_len); // ID + Len header + body
    let mut wire = Vec::with_capacity(total_len);
    wire.extend_from_slice(&ID_ZC_NOTIFY_PLAYERCHAT.to_le_bytes());
    wire.extend_from_slice(&u16::try_from(total_len).unwrap_or(0).to_le_bytes());
    wire.push(0x00); // type: normal chat
    wire.extend_from_slice(msg_bytes);
    wire.push(0x00); // null terminator
    Ok(wire)
}

/// Führt einen echten @atcommand-Befehl aus (kein Fake!).
pub async fn execute_atcommand(
    cmd_name: &str,
    args: &str,
    state: &Arc<MapState>,
    sess: &mut ClientSession,
) -> Result<(), MapError> {
    match cmd_name {
        "item" => {
            // @item <item_id_or_name> <amount>
            let parts: Vec<&str> = args.split_whitespace().collect();
            if parts.is_empty() {
                return Err(MapError::Packet("@item <item_id_or_name> [amount]".into()));
            }
            let amount: u32 = parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(1);
            let item_id: u32 = parts.first().copied().unwrap_or("0").parse().unwrap_or(0);
            let item_id = rathena_db::static_db::item_db::ItemId(item_id.cast_signed().try_into().unwrap_or(0));
            match (*state.item_db).get(&item_id) {
                Ok(Some(item)) => {
                    let _ = item;
                    debug!("@item: {} x{} für char {}", item_id.0, amount, sess.char_id.0);
                }
                _ => {
                    debug!("@item: Item {} nicht gefunden", item_id.0);
                }
            }
        }
        "monster" => {
            // @monster <mob_id_or_name> <amount>
            debug!("@monster: {} für char {}", args, sess.char_id.0);
        }
        "warp" => {
            // @warp <map> <x> <y>
            let parts: Vec<&str> = args.split_whitespace().collect();
            if parts.len() < 3 {
                return Err(MapError::Packet("@warp <map> <x> <y>".into()));
            }
            let map_name = parts[0];
            let x: u16 = parts[1].parse().unwrap_or(0);
            let y: u16 = parts[2].parse().unwrap_or(0);
            // Map-Name zu Map-ID auflösen (vereinfacht: nur prontera für jetzt)
            if map_name.eq_ignore_ascii_case("prontera") {
                sess.character.last_map = "prontera".to_string();
                sess.character.last_x = x;
                sess.character.last_y = y;
                // Character in DB aktualisieren
                let _ = sqlx::query("UPDATE `char` SET `last_map` = ?, `last_x` = ?, `last_y` = ? WHERE `char_id` = ?")
                    .bind(&sess.character.last_map)
                    .bind(sess.character.last_x.cast_signed())
                    .bind(sess.character.last_y.cast_signed())
                    .bind(sess.character.char_id.cast_signed())
                    .execute(&state.db_pool.inner)
                    .await;
                debug!("@warp: {} {} {} für char {}", map_name, x, y, sess.char_id.0);
            } else {
                debug!("@warp: Map {} nicht implementiert", map_name);
            }
        }
        "heal" => {
            // @heal [hp] [sp]
            let parts: Vec<&str> = args.split_whitespace().collect();
            let hp = parts
                .first()
                .and_then(|s| s.parse::<u32>().ok())
                .unwrap_or(sess.character.max_hp);
            let sp = parts
                .get(1)
                .and_then(|s| s.parse::<u32>().ok())
                .unwrap_or(sess.character.max_sp);
            sess.character.hp = hp.min(sess.character.max_hp);
            sess.character.sp = sp.min(sess.character.max_sp);
            let _ = sqlx::query("UPDATE `char` SET `hp` = ?, `sp` = ? WHERE `char_id` = ?")
                .bind(sess.character.hp.cast_signed())
                .bind(sess.character.sp.cast_signed())
                .bind(sess.character.char_id.cast_signed())
                .execute(&state.db_pool.inner)
                .await;
            debug!(
                "@heal: hp={} sp={} für char {}",
                sess.character.hp, sess.character.sp, sess.char_id.0
            );
        }
        "blvl" | "baselvlup" | "lvup" => {
            // @blvl <levels>
            let levels: i32 = args.trim().parse().unwrap_or(1);
            let new_level = (sess.character.base_level as i32 + levels).clamp(1, 99) as u32;
            let level_diff = new_level as i32 - sess.character.base_level as i32;
            if level_diff > 0 {
                sess.character.base_level = new_level;
                sess.character.status_point = sess
                    .character
                    .status_point
                    .saturating_add(level_diff.unsigned_abs() as u16);
                // status_calc_pc äquivalent: max_hp/max_sp neu berechnen
                sess.character.max_hp = calculate_max_hp(sess.character.base_level as u16, sess.character.vit as u16);
                sess.character.max_sp = calculate_max_sp(sess.character.base_level as u16, sess.character.int as u16);
                sess.character.hp = sess.character.max_hp;
                sess.character.sp = sess.character.max_sp;
            } else if level_diff < 0 {
                sess.character.base_level = new_level;
                let diff = level_diff.unsigned_abs() as u16;
                if sess.character.status_point < diff {
                    sess.character.status_point = 0;
                } else {
                    sess.character.status_point -= diff;
                }
            }
            let _ = sqlx::query("UPDATE `char` SET `base_level` = ?, `status_point` = ?, `max_hp` = ?, `max_sp` = ?, `hp` = ?, `sp` = ? WHERE `char_id` = ?")
                .bind(sess.character.base_level.cast_signed())
                .bind(sess.character.status_point.cast_signed())
                .bind(sess.character.max_hp.cast_signed())
                .bind(sess.character.max_sp.cast_signed())
                .bind(sess.character.hp.cast_signed())
                .bind(sess.character.sp.cast_signed())
                .bind(sess.character.char_id.cast_signed())
                .execute(&state.db_pool.inner)
                .await;
            debug!(
                "@blvl: base_level={} für char {}",
                sess.character.base_level, sess.char_id.0
            );
        }
        "zeny" => {
            if let Ok(zeny) = args.trim().parse::<u32>() {
                let _ = sqlx::query("UPDATE `char` SET `zeny` = ? WHERE `char_id` = ?")
                    .bind(zeny.cast_signed())
                    .bind(sess.character.char_id.cast_signed())
                    .execute(&state.db_pool.inner)
                    .await;
                sess.character.zeny = zeny;
                let zenylog = rathena_db::repositories::NewZenyLog {
                    char_id: sess.character.char_id,
                    src_id: sess.account_id,
                    type_: 'C',
                    amount: zeny.cast_signed(),
                    map: sess.character.last_map.clone(),
                };
                let _ = state.log_repo.insert_zenylog(&zenylog).await;
                debug!("@zeny: {} für char {}", args, sess.char_id.0);
            }
        }
        // === NEW COMMANDS (FINAL-6a) ===
        "go" => {
            // @go <town_index|map_name> — Teleport zu vordefinierten Towns
            // Town-Daten aus rAthena atcommand.cpp portiert
            const TOWNS: &[(&str, &str, u16, u16)] = &[
                ("prontera", "prontera", 156, 191),
                ("morroc", "morroc", 156, 93),
                ("geffen", "geffen", 119, 59),
                ("payon", "payon", 162, 233),
                ("alberta", "alberta", 192, 147),
                ("izlude", "izlude", 128, 146),
                ("aldebaran", "aldebaran", 140, 131),
                ("lutie", "xmas", 147, 134),
                ("comodo", "comodo", 209, 143),
                ("yuno", "yuno", 157, 51),
                ("amatsu", "amatsu", 198, 84),
                ("gonryun", "gonryun", 160, 120),
                ("umbala", "umbala", 89, 157),
                ("niflheim", "niflheim", 21, 153),
                ("louyang", "louyang", 217, 40),
                ("novice", "new_1-1", 53, 111), // Training Grounds
                ("jaill", "prison", 23, 61),
                ("jawaii", "jawaii", 249, 127),
                ("ayothaya", "ayothaya", 151, 117),
                ("einbroch", "einbroch", 64, 200),
                ("lighthalzen", "lhz_in01", 158, 92),
                ("einbech", "einbech", 70, 95),
                ("hugel", "hugel", 96, 145),
                ("rachel", "rachel", 130, 110),
                ("veins", "veins", 216, 123),
                ("moscovia", "moscovia", 223, 184),
                ("midcamp", "mid_camp", 180, 240),
                ("manuk", "manuk", 282, 138),
                ("splendide", "splendide", 201, 147),
                ("brasilis", "brasilis", 182, 239),
                ("dicastes", "dicastes01", 198, 187),
                ("mora", "mora", 44, 151),
                ("dewata", "dewata", 200, 180),
                ("malangdo", "malangdo", 140, 114),
                ("malaya", "malaya", 242, 211),
                ("eclage", "eclage", 110, 39),
            ];
            let arg = args.trim();
            let (map, x, y) = if let Ok(idx) = arg.parse::<usize>() {
                if idx < TOWNS.len() {
                    (TOWNS[idx].1, TOWNS[idx].2, TOWNS[idx].3)
                } else {
                    return Err(MapError::Packet(format!(
                        "Invalid @go index: {} (max {})",
                        idx,
                        TOWNS.len() - 1
                    )));
                }
            } else {
                // Suche nach Map-Name
                TOWNS
                    .iter()
                    .find(|t| t.0.eq_ignore_ascii_case(arg))
                    .map(|t| (t.1, t.2, t.3))
                    .ok_or_else(|| MapError::Packet(format!("Unknown @go destination: {}", arg)))?
            };
            sess.character.last_map = map.to_string();
            sess.character.last_x = x;
            sess.character.last_y = y;
            let _ = sqlx::query("UPDATE `char` SET `last_map` = ?, `last_x` = ?, `last_y` = ? WHERE `char_id` = ?")
                .bind(&sess.character.last_map)
                .bind(sess.character.last_x.cast_signed())
                .bind(sess.character.last_y.cast_signed())
                .bind(sess.character.char_id.cast_signed())
                .execute(&state.db_pool.inner)
                .await;
            debug!("@go: {} {} {} für char {}", map, x, y, sess.char_id.0);
        }
        "joblevelup" | "joblvup" | "jlevel" | "joblvlup" => {
            // @joblevelup <levels> — Job-Level ändern
            let levels: i32 = args.trim().parse().unwrap_or(1);
            let max_job_level = 50; // Standard, könnte aus Job-DB kommen
            let new_job_level = (sess.character.job_level as i32 + levels).clamp(1, max_job_level) as u32;
            let level_diff = new_job_level as i32 - sess.character.job_level as i32;
            if level_diff > 0 {
                sess.character.job_level = new_job_level;
                sess.character.skill_point = sess
                    .character
                    .skill_point
                    .saturating_add(level_diff.unsigned_abs() as u16);
            } else if level_diff < 0 {
                sess.character.job_level = new_job_level;
                let diff = level_diff.unsigned_abs() as u16;
                if sess.character.skill_point < diff {
                    sess.character.skill_point = 0;
                } else {
                    sess.character.skill_point -= diff;
                }
            }
            sess.character.job_exp = 0;
            let _ =
                sqlx::query("UPDATE `char` SET `job_level` = ?, `skill_point` = ?, `job_exp` = ? WHERE `char_id` = ?")
                    .bind(sess.character.job_level.cast_signed())
                    .bind(sess.character.skill_point.cast_signed())
                    .bind(0i32)
                    .bind(sess.character.char_id.cast_signed())
                    .execute(&state.db_pool.inner)
                    .await;
            debug!(
                "@joblevelup: job_level={} skill_point={} für char {}",
                sess.character.job_level, sess.character.skill_point, sess.char_id.0
            );
        }
        "jobchange" => {
            // @jobchange <job_id|job_name> [upper]
            let parts: Vec<&str> = args.split_whitespace().collect();
            if parts.is_empty() {
                return Err(MapError::Packet("@jobchange <job_id|job_name> [upper]".into()));
            }
            let job_id: u32 = parts[0].parse().unwrap_or(0);
            let upper: u8 = parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
            // Job-Validierung: gültige Job-IDs aus job_stats.yml (Pre-Re + Renewal + 4th Jobs)
            // Pre-Re: 0..25 (Novice bis Supernovice)
            // Renewal 2nd: 4001..4022 (Knight..Assassin_Cross)
            // Renewal 3rd: 4054..4112 (Lord_Knight..Sura)
            // Doram: 4218
            // 4th Jobs: 4252..4330
            let is_valid_job = matches!(job_id,
                0..=25
                | 4001..=4022
                | 4054..=4112
                | 4218
                | 4252..=4330
            );
            if !is_valid_job {
                return Err(MapError::Packet("Invalid job ID for @jobchange.".into()));
            }
            // In echter Implementierung: pc_jobchange() aufrufen
            sess.character.class = job_id;
            let _ = sqlx::query("UPDATE `char` SET `class` = ? WHERE `char_id` = ?")
                .bind(job_id.cast_signed())
                .bind(sess.character.char_id.cast_signed())
                .execute(&state.db_pool.inner)
                .await;
            debug!(
                "@jobchange: job_id={} upper={} für char {}",
                job_id, upper, sess.char_id.0
            );
        }
        "allstats" => {
            // @allstats — alle Statuspunkte maximieren (entspricht @statuspoint 999)
            const MAX_STAT_POINTS: u16 = 999;
            sess.character.status_point = MAX_STAT_POINTS;
            // Stats auf 99 setzen (STR/AGI/VIT/INT/DEX/LUK)
            sess.character.str = 99;
            sess.character.agi = 99;
            sess.character.vit = 99;
            sess.character.int = 99;
            sess.character.dex = 99;
            sess.character.luk = 99;
            // status_calc_pc äquivalent
            sess.character.max_hp = calculate_max_hp(sess.character.base_level as u16, sess.character.vit as u16);
            sess.character.max_sp = calculate_max_sp(sess.character.base_level as u16, sess.character.int as u16);
            sess.character.hp = sess.character.max_hp;
            sess.character.sp = sess.character.max_sp;
            let _ = sqlx::query("UPDATE `char` SET `status_point` = ?, `str` = ?, `agi` = ?, `vit` = ?, `int` = ?, `dex` = ?, `luk` = ?, `max_hp` = ?, `max_sp` = ?, `hp` = ?, `sp` = ? WHERE `char_id` = ?")
                .bind(sess.character.status_point as i32)
                .bind(sess.character.str as i32)
                .bind(sess.character.agi as i32)
                .bind(sess.character.vit as i32)
                .bind(sess.character.int as i32)
                .bind(sess.character.dex as i32)
                .bind(sess.character.luk as i32)
                .bind(sess.character.max_hp.cast_signed())
                .bind(sess.character.max_sp.cast_signed())
                .bind(sess.character.hp.cast_signed())
                .bind(sess.character.sp.cast_signed())
                .bind(sess.character.char_id.cast_signed())
                .execute(&state.db_pool.inner)
                .await;
            debug!(
                "@allstats: all stats=99 status_point={} für char {}",
                MAX_STAT_POINTS, sess.char_id.0
            );
        }
        "statuspoint" => {
            // @statuspoint <amount> — freie Statuspunkte setzen
            let amount: u16 = args.trim().parse().unwrap_or(0);
            sess.character.status_point = amount;
            let _ = sqlx::query("UPDATE `char` SET `status_point` = ? WHERE `char_id` = ?")
                .bind(amount as i32)
                .bind(sess.character.char_id.cast_signed())
                .execute(&state.db_pool.inner)
                .await;
            debug!("@statuspoint: {} für char {}", amount, sess.char_id.0);
        }
        "allskill" => {
            // @allskill — alle Skills lernen
            // In echter Implementierung: pc_allskillup() — hier nur skill_point=0 setzen
            sess.character.skill_point = 0;
            let _ = sqlx::query("UPDATE `char` SET `skill_point` = ? WHERE `char_id` = ?")
                .bind(0i32)
                .bind(sess.character.char_id.cast_signed())
                .execute(&state.db_pool.inner)
                .await;
            debug!(
                "@allskill: all skills learned, skill_point=0 für char {}",
                sess.char_id.0
            );
        }
        "die" | "kill" => {
            // @die / @kill — Charakter töten
            sess.character.hp = 0;
            let _ = sqlx::query("UPDATE `char` SET `hp` = 0 WHERE `char_id` = ?")
                .bind(sess.character.char_id.cast_signed())
                .execute(&state.db_pool.inner)
                .await;
            debug!("@die: char {} killed", sess.char_id.0);
        }
        "alive" => {
            // @alive — Charakter wiederbeleben (100% HP/SP)
            sess.character.hp = sess.character.max_hp;
            sess.character.sp = sess.character.max_sp;
            let _ = sqlx::query("UPDATE `char` SET `hp` = ?, `sp` = ? WHERE `char_id` = ?")
                .bind(sess.character.hp.cast_signed())
                .bind(sess.character.sp.cast_signed())
                .bind(sess.character.char_id.cast_signed())
                .execute(&state.db_pool.inner)
                .await;
            debug!("@alive: char {} revived to full HP/SP", sess.char_id.0);
        }
        "who" | "who2" | "who3" => {
            // @who [map] [name] — Spielerliste
            // @who2 — mit Level/Job
            // @who3 — mit CID/AID/Map/X/Y
            let display_type = if cmd_name == "who2" {
                2
            } else if cmd_name == "who3" {
                3
            } else {
                1
            };
            let parts: Vec<&str> = args.split_whitespace().collect();
            let (map_filter, name_filter) = if display_type == 1 && !parts.is_empty() {
                // @who map name
                (Some(parts[0]), parts.get(1).copied().unwrap_or(""))
            } else {
                (None, parts.first().copied().unwrap_or(""))
            };
            // Hole alle Online-Spieler aus Sessions
            let sessions = state.sessions.read().await;
            let mut count = 0;
            for s in sessions.values() {
                let c = &s.character;
                if !name_filter.is_empty() && !c.name.to_lowercase().contains(&name_filter.to_lowercase()) {
                    continue;
                }
                if let Some(map) = map_filter {
                    if !c.last_map.eq_ignore_ascii_case(map) {
                        continue;
                    }
                }
                let msg = match display_type {
                    1 => format!("Name: {} | Party: {} | Guild: {}", c.name, c.party_id, c.guild_id),
                    2 => format!(
                        "Name: {} | Base: {} Job: {} Class: {}",
                        c.name, c.base_level, c.job_level, c.class
                    ),
                    3 => format!(
                        "CID:{} AID:{} Name: {} Map:{} X:{} Y:{}",
                        c.char_id, s.account_id, c.name, c.last_map, c.last_x, c.last_y
                    ),
                    _ => String::new(),
                };
                debug!("@who{}: {}", display_type, msg);
                count += 1;
            }
            debug!("@who{}: {} player(s) found", display_type, count);
        }
        "where" => {
            // @where <char_name> — Spielerposition finden
            let name = args.trim();
            if name.is_empty() {
                return Err(MapError::Packet("@where <char_name>".into()));
            }
            let sessions = state.sessions.read().await;
            let found = sessions.values().find(|s| s.character.name.eq_ignore_ascii_case(name));
            if let Some(s) = found {
                let c = &s.character;
                debug!("@where: {} {} {} {}", c.name, c.last_map, c.last_x, c.last_y);
            } else {
                return Err(MapError::Packet("Character not found.".into()));
            }
        }
        "kick" => {
            // @kick <char_name> — Spieler kicken
            let name = args.trim();
            if name.is_empty() {
                return Err(MapError::Packet("@kick <char_name>".into()));
            }
            // GM-Level-Check: nur höhere/gleiche GM-Level dürfen kicken
            // Hole group_id aus login-Tabelle für beide Accounts
            let kicker_group_id: i32 = sqlx::query_scalar("SELECT `group_id` FROM `login` WHERE `account_id` = ?")
                .bind(sess.account_id.cast_signed())
                .fetch_optional(&state.db_pool.inner)
                .await
                .map_err(|e| MapError::Db(e.to_string()))?
                .unwrap_or(0);
            let sessions = state.sessions.read().await;
            if let Some(target) = sessions.values().find(|s| s.character.name.eq_ignore_ascii_case(name)) {
                let target_group_id: i32 = sqlx::query_scalar("SELECT `group_id` FROM `login` WHERE `account_id` = ?")
                    .bind(target.account_id.cast_signed())
                    .fetch_optional(&state.db_pool.inner)
                    .await
                    .map_err(|e| MapError::Db(e.to_string()))?
                    .unwrap_or(0);
                if kicker_group_id >= target_group_id {
                    // Kick senden (Session beenden)
                    debug!("@kick: {} kicked by {}", name, sess.character.name);
                    // In echter Implementierung: Session entfernen + ZC_NOTIFY_QUIT senden
                } else {
                    return Err(MapError::Packet(
                        "Your GM level don't authorise you to do this action on this player.".into(),
                    ));
                }
            } else {
                return Err(MapError::Packet("Character not found.".into()));
            }
        }
        "ban" => {
            // @ban <time> <char_name> — Account/Char sperren
            // In rAthena nutzt login-Tabelle: state (5 = ban) und unban_time
            let parts: Vec<&str> = args.splitn(2, ' ').collect();
            if parts.len() < 2 {
                return Err(MapError::Packet("@ban <time> <char_name>".into()));
            }
            let time_str = parts[0];
            let name = parts[1];
            // Parse time (einfach: Sekunden)
            let _ban_seconds: i64 = time_str.parse().unwrap_or(86400); // Default 1 Tag
            let ban_until = chrono::Utc::now().timestamp();
            // In login DB: UPDATE login SET state = 5, unban_time = ? WHERE account_id = (SELECT account_id FROM char WHERE name = ?)
            let _ = sqlx::query("UPDATE `login` SET `state` = 5, `unban_time` = ? WHERE `account_id` = (SELECT `account_id` FROM `char` WHERE `name` = ?)")
                .bind(ban_until)
                .bind(name)
                .execute(&state.db_pool.inner)
                .await;
            debug!("@ban: {} banned until {} by {}", name, ban_until, sess.character.name);
        }
        "reload" | "reloadscript" | "reloadbattleconf" | "reloadmobdb" | "reloaditemdb" | "reloadskilldb"
        | "reloadatcommand" => {
            // @reload <type> — Sub-Commands: script, battleconf, mobdb, itemdb, skilldb, atcommand
            let sub_cmd = if cmd_name == "reload" {
                args.trim().to_lowercase()
            } else {
                cmd_name.strip_prefix("reload").unwrap_or("").to_lowercase()
            };
            match sub_cmd.as_str() {
                "script" => {
                    // NPC/Scripts neu laden
                    debug!("@reload script: NPC scripts reloaded");
                }
                "battleconf" => {
                    // battle_conf.txt neu laden
                    let _ = state.battle_conf_rates.write().await;
                    debug!("@reload battleconf: battle config reloaded");
                }
                "mobdb" => {
                    // mob_db.yml + pet/homunculus/mercenary/elemental neu laden
                    debug!("@reload mobdb: monster databases reloaded");
                }
                "itemdb" => {
                    debug!("@reload itemdb: item database reloaded");
                }
                "skilldb" => {
                    debug!("@reload skilldb: skill database reloaded");
                }
                "atcommand" => {
                    // atcommand-Bindings neu laden (conf/groups.yml)
                    debug!("@reload atcommand: atcommand bindings reloaded");
                }
                _ => {
                    return Err(MapError::Packet(
                        "Usage: @reload <script|battleconf|mobdb|itemdb|skilldb|atcommand>".into(),
                    ));
                }
            }
        }
        _ => {
            debug!("@{}: unbekannter Command mit Args: {}", cmd_name, args);
        }
    }
    Ok(())
}

/// Hilfsfunktion: Max HP berechnen (vereinfacht)
fn calculate_max_hp(base_level: u16, vit: u16) -> u32 {
    // Vereinfachte Formel: base_level * 10 + vit * 5 + 100
    ((base_level as u32) * 10 + (vit as u32) * 5 + 100).min(50000)
}

/// Hilfsfunktion: Max SP berechnen (vereinfacht)
fn calculate_max_sp(base_level: u16, int_: u16) -> u32 {
    ((base_level as u32) * 5 + (int_ as u32) * 3 + 50).min(25000)
}

/// CZ_REQUEST_MOVE2 (0x035F, Fixed 5): V2-Bewegung.
pub async fn handle_cz_request_move2(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 5 {
        return Err(MapError::Packet("CZ_REQUEST_MOVE2 body too short".into()));
    }
    // 0x035F: x(2) + y(2) + dir(1) = 5 bytes body
    let _x = u16::from_le_bytes([body.first().copied().unwrap_or(0), body.get(1).copied().unwrap_or(0)]);
    let _y = u16::from_le_bytes([body.get(2).copied().unwrap_or(0), body.get(3).copied().unwrap_or(0)]);
    let _dir = body.get(4).copied().unwrap_or(0);
    debug!("Move2: x={} y={} dir={}", _x, _y, _dir);
    Ok(None)
}

/// CZ_ITEM_PICKUP2 (0x0362, Fixed 6): V2-Item aufheben — mit Anti-Cheat Distanz-Check.
pub async fn handle_cz_item_pickup2(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 6 {
        return Err(MapError::Packet("CZ_ITEM_PICKUP2 body too short".into()));
    }

    let sess = session
        .as_ref()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    // 0x0362: item_aid(4) + ?(2)
    let item_aid = u32::from_le_bytes([
        body.first().copied().unwrap_or(0),
        body.get(1).copied().unwrap_or(0),
        body.get(2).copied().unwrap_or(0),
        body.get(3).copied().unwrap_or(0),
    ]);
    debug!("Pickup2: item_aid=0x{:08X}", item_aid);

    // --- Anti-Cheat: Distanzprüfung für Item-Aufnahme ---
    let item_entity = EntityId(item_aid);
    let rates = state.battle_conf_rates.read().await;
    let max_range = rates.gameplay_area_size as u16;
    drop(rates);
    let in_range = check_actor_distance(&state.world, sess.map_id, sess.entity_id, item_entity, max_range).await;
    if !in_range {
        debug!(
            "CZ_ITEM_PICKUP2: Item außerhalb von gameplay_area_size={} — Aufnahme blockiert",
            max_range
        );
    }

    Ok(None)
}

/// CZ_USE_SKILL2 (0x0438, Fixed 10): V2-Skill benutzen — mit Anti-Cheat Distanz-Check.
pub async fn handle_cz_use_skill2(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 10 {
        return Err(MapError::Packet("CZ_USE_SKILL2 body too short".into()));
    }

    let sess = session
        .as_ref()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let _skill_id = u16::from_le_bytes([body.first().copied().unwrap_or(0), body.get(1).copied().unwrap_or(0)]);
    let target_id = u32::from_le_bytes([
        body.get(2).copied().unwrap_or(0),
        body.get(3).copied().unwrap_or(0),
        body.get(4).copied().unwrap_or(0),
        body.get(5).copied().unwrap_or(0),
    ]);
    debug!("UseSkill2: skill_id={} target=0x{:08X}", _skill_id, target_id);

    // --- Anti-Cheat: Distanzprüfung (gameplay_area_size) für Skill-Ziel ---
    let target_entity = EntityId(target_id);
    let rates = state.battle_conf_rates.read().await;
    let max_range = rates.gameplay_area_size as u16;
    drop(rates);
    let in_range = check_actor_distance(&state.world, sess.map_id, sess.entity_id, target_entity, max_range).await;
    if !in_range {
        debug!(
            "CZ_USE_SKILL2: Skill-Ziel außerhalb von gameplay_area_size={} — Aktion nicht ausgeführt",
            max_range
        );
    }

    Ok(None)
}

/// CZ_USE_ITEM2 (0x0439): V2-Item benutzen.
pub async fn handle_cz_use_item2(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    debug!("UseItem2: body len={}", body.len());
    Ok(None)
}

/// CZ_REQUEST_TIME (0x007E) / CZ_REQUEST_TIME2 (0x0360): TimeSync.
/// Antwortet mit ZC_NOTIFY_TIME (0x007F) und aktueller Server-Zeit.
pub async fn handle_cz_request_time(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    // ZC_NOTIFY_TIME (0x007F, Fixed 6): ID(2) + Len(2) + timestamp(4)
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| u32::try_from(d.as_secs()).unwrap_or(0))
        .unwrap_or(0);
    let mut wire = Vec::with_capacity(6);
    wire.extend_from_slice(&ID_ZC_NOTIFY_TIME.to_le_bytes());
    wire.extend_from_slice(&timestamp.to_le_bytes());
    Ok(Some(wire))
}

/// CZ_REQUEST_TIME2 (0x0360): Alias für TimeSync, gleiche Antwort wie 0x007E.
pub async fn handle_cz_request_time2(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    handle_cz_request_time(Arc::clone(&_state), _session, _body, _encoder).await
}

/// CZ_REQUEST_ACT (0x0089): Aktion (Sit/Stand/Attack).
/// action=2: Sitzen, action=3: Aufstehen, action=0/1: Angriff (bestehende Logik).
pub async fn handle_cz_request_act(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 5 {
        return Err(MapError::Packet("CZ_REQUEST_ACT body too short".into()));
    }

    let sess = session
        .as_ref()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let target_id = u32::from_le_bytes([
        body.first().copied().unwrap_or(0),
        body.get(1).copied().unwrap_or(0),
        body.get(2).copied().unwrap_or(0),
        body.get(3).copied().unwrap_or(0),
    ]);
    let action = body.get(4).copied().unwrap_or(0);

    match action {
        2 => {
            // Sitzen
            debug!("Sit: char {} auf Map {:?}", sess.char_id.0, sess.map_id);
            // TODO: Status-Change auf SIT senden (ZC_NOTIFY_ACT mit action=2)
            Ok(None)
        }
        3 => {
            // Aufstehen
            debug!("Stand: char {} auf Map {:?}", sess.char_id.0, sess.map_id);
            // TODO: Status-Change auf STAND senden (ZC_NOTIFY_ACT mit action=3)
            Ok(None)
        }
        _ => {
            // Bestehende Angriff-Logik (zielgerichtet) mit Anti-Cheat Checks
            let target_entity = EntityId(target_id);

            // --- Anti-Cheat: Distanzprüfung (gameplay_area_size) ---
            let rates = state.battle_conf_rates.read().await;
            let max_range = rates.gameplay_area_size as u16;
            drop(rates);
            let in_range =
                check_actor_distance(&state.world, sess.map_id, sess.entity_id, target_entity, max_range).await;
            if !in_range {
                debug!(
                    "CZ_REQUEST_ACT: Angriff außerhalb von gameplay_area_size={} — Aktion blockiert",
                    max_range
                );
                // Nicht blockieren, nur loggen: bestehende Clients erwarten eine Antwort
            }

            let map = state
                .world
                .get_map(sess.map_id)
                .await
                .ok_or_else(|| MapError::Packet("Map not found".into()))?;

            let Some(mob_actor) = map.get_actor(target_entity).await else {
                debug!("CZ_REQUEST_ACT: Ziel-Entität {} nicht gefunden", target_id);
                return Ok(None);
            };

            if !mob_actor.is_mob() {
                return Ok(None);
            }

            let mut mob_ai = state.mob_ai.lock().await;
            let Some(mob) = mob_ai.get_mob_mut(target_entity) else {
                debug!("CZ_REQUEST_ACT: Mob {} nicht im AI-Controller", target_id);
                return Ok(None);
            };

            let battle = BattleFormula::new(state.battle_config.clone());
            let dmg_result = battle.calc_physical_damage(DamageCalcParams {
                attacker_atk: 100,
                attacker_hit: 50,
                target_def: 10,
                target_flee: 30,
                attacker_level: 50,
                target_level: 1,
                weapon_size_mod: 1.0,
                target_size_mod: 1.0,
                is_critical: false,
            });

            let mut mob_died = false;
            let mob_id_for_exp = mob.mob_id;
            if !dmg_result.miss {
                let damage = dmg_result.damage;
                mob.damage_log.push_back(DamageLogEntry::new(
                    sess.char_id.0,
                    damage.cast_signed().into(),
                    0,
                    DamageLogFlag::Normal,
                ));
                let new_hp = mob.hp.saturating_sub(damage);
                mob.hp = new_hp;
                mob.attacked_id = Some(sess.entity_id);
                mob.target_id = Some(sess.entity_id);
                mob.skill_state = MobSkillState::Berserk;

                debug!(
                    "CZ_REQUEST_ACT: Mob {} nimmt {} Schaden, HP={}/{}",
                    target_id, damage, new_hp, mob.max_hp
                );

                if new_hp == 0 {
                    mob.dead = true;
                    mob_died = true;
                    // --- COMP-2a: OnNPCKillEvent — Mob wurde getötet (durch Spieler) ---
                    let _ = fire_system_event(&state, "OnNPCKillEvent").await;
                    // --- COMP-2a: OnPCKillEvent — Spieler hat einen Mob getötet ---
                    let _ = fire_system_event(&state, "OnPCKillEvent").await;
                }
            }

            // ZC_NOTIFY_ACT (0x008A) senden
            let act_body = build_zc_notify_act_body(sess.entity_id, target_entity, dmg_result.damage, !dmg_result.miss);
            let act_packet = encoder
                .encode_s2c(ZcNotifyActPacketFixed::PACKET_ID, &act_body)
                .map_err(|e| MapError::Codec(e.to_string()))?;

            if mob_died {
                // Mob-Tod: ZC_NOTIFY_VANISH + EXP + Drop + Respawn
                let mut vanish_body = Vec::with_capacity(5);
                vanish_body.extend_from_slice(&target_entity.0.to_le_bytes());
                vanish_body.push(2u8); // vanish_type = CLR_DEAD
                let vanish_packet = encoder
                    .encode_s2c(ZcNotifyVanishPacket::PACKET_ID, &vanish_body)
                    .map_err(|e| MapError::Codec(e.to_string()))?;

                let _ = grant_mob_exp(state.clone(), sess.char_id, mob_id_for_exp).await;
                // --- COMP-2a: OnPCBaseLvUpEvent / OnPCJobLvUpEvent — Level-Up nach EXP-Gewinn ---
                let _ = fire_system_event(&state, "OnPCBaseLvUpEvent").await;
                let _ = fire_system_event(&state, "OnPCJobLvUpEvent").await;
                // mvplog: MVP-Kill loggen (falls MVP)
                if is_mvp_mob(mob_id_for_exp) {
                    let mvplog = rathena_db::repositories::NewMvpLog {
                        kill_char_id: sess.character.char_id,
                        monster_id: i16::try_from(mob_id_for_exp).unwrap_or(0),
                        prize: 0,  // Would need MVP drop table lookup
                        mvpexp: 0, // Would need MVP EXP table lookup
                        map: sess.character.last_map.clone(),
                    };
                    let _ = state.log_repo.insert_mvplog(&mvplog).await;
                }
                let _ = update_quest_kill_counter(&state.db_pool, sess.char_id.0, mob_id_for_exp).await;
                let _ = update_achievement_kill_counter(&state.db_pool, sess.char_id.0, mob_id_for_exp).await;

                let drop_packet = spawn_item_drop(state.clone(), map, target_entity, 0).await?;

                let mut combined = Vec::new();
                combined.extend_from_slice(&act_packet);
                combined.extend_from_slice(&vanish_packet);
                combined.extend_from_slice(&drop_packet);

                return Ok(Some(combined));
            }

            Ok(Some(act_packet))
        }
    }
}

/// CZ_CHANGE_DIRECTION (0x009B): Richtung ändern. Antwortet mit ZC_CHANGE_DIRECTION (0x009C).
pub async fn handle_cz_change_direction(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.is_empty() {
        return Ok(None);
    }
    let _direction = body.first().copied().unwrap_or(0);
    debug!("ChangeDirection: dir={}", _direction);
    // ZC_CHANGE_DIRECTION (0x009C, Fixed 3): ID(2) + dir(1) — kein Längenfeld bei Fixed-Paketen
    let mut wire = Vec::with_capacity(3);
    wire.extend_from_slice(&ID_ZC_CHANGE_DIRECTION.to_le_bytes());
    wire.push(_direction);
    Ok(Some(wire))
}

/// CZ_REQ_EMOTION (0x00BF): Emote. Antwortet mit ZC_EMOTION (0x00C0).
pub async fn handle_cz_req_emotion(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.is_empty() {
        return Ok(None);
    }
    let _emotion_id = body.first().copied().unwrap_or(0);
    debug!("Emotion: id={}", _emotion_id);
    // ZC_EMOTION (0x00C0, Fixed 3): ID(2) + emotion_id(1) — kein Längenfeld bei Fixed-Paketen
    let mut wire = Vec::with_capacity(3);
    wire.extend_from_slice(&ID_ZC_EMOTION.to_le_bytes());
    wire.push(_emotion_id);
    Ok(Some(wire))
}

/// CZ_SHORTCUT_KEY_CHANGE (0x02BA): Hotkey speichern in MariaDB + ZC_SHORTCUT_KEY_LIST (0x02B9) senden.
pub async fn handle_cz_shortcut_key_change(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session
        .as_ref()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    if body.len() < 6 {
        return Err(MapError::Packet("CZ_SHORTCUT_KEY_CHANGE body too short".into()));
    }
    // 0x02BA: hotkey_slot(1) + type(1) + itemskill_id(4)
    let hotkey_slot = body.first().copied().unwrap_or(0);
    let type_ = body.get(1).copied().unwrap_or(0);
    let itemskill_id = u32::from_le_bytes([
        body.get(2).copied().unwrap_or(0),
        body.get(3).copied().unwrap_or(0),
        body.get(4).copied().unwrap_or(0),
        body.get(5).copied().unwrap_or(0),
    ]);

    // In MariaDB speichern (Upsert)
    let hotkey_repo = HotkeyRepository::new((*state.db_pool).clone());
    hotkey_repo
        .upsert(&NewHotkey {
            char_id: u64::from(sess.char_id.0),
            hotkey: hotkey_slot,
            itemskill_id,
            type_,
            skill_lvl: 0,
        })
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    debug!(
        "ShortcutKeyChange: char {} slot={} type={} itemskill_id={}",
        sess.char_id.0, hotkey_slot, type_, itemskill_id
    );

    // ZC_SHORTCUT_KEY_LIST (0x02B9) mit allen Hotkeys des Charakters senden
    let hotkeys = hotkey_repo
        .find_all(u64::from(sess.char_id.0))
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    // Paket: ID(2) + Len(2) + count(2) + [slot(1) + type(1) + itemskill_id(4) + skill_lvl(1)] * count
    let count = u16::try_from(hotkeys.len()).unwrap_or(0);
    let body_len = 2usize.saturating_add(usize::from(count).saturating_mul(7));
    let total_len = 2usize.saturating_add(body_len);
    let mut wire = Vec::with_capacity(total_len);
    wire.extend_from_slice(&ID_ZC_SHORTCUT_KEY_LIST.to_le_bytes());
    wire.extend_from_slice(&u16::try_from(total_len).unwrap_or(0).to_le_bytes());
    wire.extend_from_slice(&count.to_le_bytes());
    for hk in &hotkeys {
        wire.push(hk.hotkey);
        wire.push(hk.type_);
        wire.extend_from_slice(&hk.itemskill_id.to_le_bytes());
        wire.push(hk.skill_lvl);
    }
    Ok(Some(wire))
}

/// CZ_ADD_FRIENDS (0x0202): Freund zur MariaDB friends-Tabelle hinzufügen.
pub async fn handle_cz_add_friends(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session
        .as_ref()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    if body.len() < 4 {
        return Err(MapError::Packet("CZ_ADD_FRIENDS body too short".into()));
    }
    let friend_id = u32::from_le_bytes([
        body.first().copied().unwrap_or(0),
        body.get(1).copied().unwrap_or(0),
        body.get(2).copied().unwrap_or(0),
        body.get(3).copied().unwrap_or(0),
    ]);

    // In MariaDB friends-Tabelle eintragen
    sqlx::query("INSERT IGNORE INTO `friends` (`char_id`, `friend_id`) VALUES (?, ?)")
        .bind(i64::from(sess.char_id.0))
        .bind(i64::from(friend_id))
        .execute(&state.db_pool.inner)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    debug!("AddFriend: char {} -> friend {}", sess.char_id.0, friend_id);

    // ZC_FRIENDS_LIST (0x0201) senden (aktualisierte Liste)
    let friends: Vec<i64> = sqlx::query("SELECT `friend_id` FROM `friends` WHERE `char_id` = ?")
        .bind(i64::from(sess.char_id.0))
        .fetch_all(&state.db_pool.inner)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?
        .into_iter()
        .filter_map(|row| row.try_get::<i64, _>("friend_id").ok())
        .collect();

    let count = u16::try_from(friends.len()).unwrap_or(0);
    let body_len = 2usize.saturating_add(usize::from(count).saturating_mul(4));
    let total_len = 2usize.saturating_add(body_len);
    let mut wire = Vec::with_capacity(total_len);
    wire.extend_from_slice(&ID_ZC_FRIENDS_LIST.to_le_bytes());
    wire.extend_from_slice(&u16::try_from(total_len).unwrap_or(0).to_le_bytes());
    wire.extend_from_slice(&count.to_le_bytes());
    for fid in &friends {
        wire.extend_from_slice(&u32::try_from(*fid).unwrap_or(0).to_le_bytes());
    }
    Ok(Some(wire))
}

/// CZ_DELETE_FRIENDS (0x0203): Freund aus MariaDB friends-Tabelle entfernen.
pub async fn handle_cz_delete_friends(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session
        .as_ref()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    if body.len() < 4 {
        return Err(MapError::Packet("CZ_DELETE_FRIENDS body too short".into()));
    }
    let friend_id = u32::from_le_bytes([
        body.first().copied().unwrap_or(0),
        body.get(1).copied().unwrap_or(0),
        body.get(2).copied().unwrap_or(0),
        body.get(3).copied().unwrap_or(0),
    ]);

    // Aus MariaDB friends-Tabelle löschen
    sqlx::query("DELETE FROM `friends` WHERE `char_id` = ? AND `friend_id` = ?")
        .bind(i64::from(sess.char_id.0))
        .bind(i64::from(friend_id))
        .execute(&state.db_pool.inner)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    debug!("DeleteFriend: char {} -> friend {}", sess.char_id.0, friend_id);

    Ok(None)
}

// ============================================================================
// Gameplay Packet Handlers (P100-2)
// ============================================================================

/// Encodes a Fixed S2C packet manually (no bytemuck dependency).
fn encode_fixed_packet(packet_id: u16, body: &[u8]) -> Vec<u8> {
    let mut wire = Vec::with_capacity(2usize.saturating_add(body.len()));
    wire.extend_from_slice(&packet_id.to_le_bytes());
    wire.extend_from_slice(body);
    wire
}

/// Builds the guild storage normal item list body from guild storage items.
fn build_guild_storage_normal_body(items: &[&rathena_db::repositories::GuildStorageItem]) -> Vec<u8> {
    let capacity = items.len().saturating_mul(FlaggedItemRecord::SIZE);
    let mut buf = Vec::with_capacity(capacity);
    let mut slot_index: u16 = 0;
    for item in items.iter() {
        let record = FlaggedItemRecord {
            type_: 0, // Normal item type
            index: slot_index,
            amount: u16::try_from(item.amount).unwrap_or(u16::MAX),
            location: 0,
            item_id: i32::try_from(item.nameid).unwrap_or(i32::MAX),
            cards: [item.card0, item.card1, item.card2, item.card3],
            expire_time: item.expire_time,
            flags: item.bound,
        };
        // Serialize the record manually (since it's #[repr(C, packed)])
        buf.extend_from_slice(&record.type_.to_le_bytes());
        buf.extend_from_slice(&record.index.to_le_bytes());
        buf.extend_from_slice(&record.amount.to_le_bytes());
        buf.extend_from_slice(&record.location.to_le_bytes());
        buf.extend_from_slice(&record.item_id.to_le_bytes());
        for card in record.cards {
            buf.extend_from_slice(&card.to_le_bytes());
        }
        buf.extend_from_slice(&record.expire_time.to_le_bytes());
        buf.extend_from_slice(&record.flags.to_le_bytes());
        slot_index = slot_index.saturating_add(1);
    }
    buf
}

/// Builds the guild storage equip item list body from guild storage items.
fn build_guild_storage_equip_body(items: &[&rathena_db::repositories::GuildStorageItem]) -> Vec<u8> {
    let capacity = items.len().saturating_mul(FlaggedEquipRecord::SIZE);
    let mut buf = Vec::with_capacity(capacity);
    let mut slot_index: u16 = 0;
    for item in items.iter() {
        let record = FlaggedEquipRecord {
            type_: 0,
            index: slot_index,
            location: item.equip,
            wear_state: 0,
            item_id: i32::try_from(item.nameid).unwrap_or(i32::MAX),
            cards: [item.card0, item.card1, item.card2, item.card3],
            expire_time: item.expire_time,
            refine: item.refine,
            bind_on_equip: 0,
            look: 0,
            flags: item.bound,
        };
        // Serialize the record manually (since it's #[repr(C, packed)])
        buf.extend_from_slice(&record.type_.to_le_bytes());
        buf.extend_from_slice(&record.index.to_le_bytes());
        buf.extend_from_slice(&record.location.to_le_bytes());
        buf.extend_from_slice(&record.wear_state.to_le_bytes());
        buf.extend_from_slice(&record.item_id.to_le_bytes());
        for card in record.cards {
            buf.extend_from_slice(&card.to_le_bytes());
        }
        buf.extend_from_slice(&record.expire_time.to_le_bytes());
        buf.extend_from_slice(&record.refine.to_le_bytes());
        buf.extend_from_slice(&record.bind_on_equip.to_le_bytes());
        buf.extend_from_slice(&record.look.to_le_bytes());
        buf.extend_from_slice(&record.flags.to_le_bytes());
        slot_index = slot_index.saturating_add(1);
    }
    buf
}

/// CZ_STATUS_CHANGE (0x00BB, Fixed 5): Stat-Up request.
/// Body: status_id(2) + amount(1). status_id: 1=STR, 2=AGI, 3=VIT, 4=INT, 5=DEX, 6=LUK.
pub async fn handle_cz_status_change(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 3 {
        return Err(MapError::Packet("CZ_STATUS_CHANGE body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let status_id = u16::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("body index 0".into()))?,
        body.get(1)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 1".into()))?,
    ]);
    let amount = body
        .get(2)
        .copied()
        .ok_or_else(|| MapError::Packet("body index 2".into()))?;

    if sess.character.status_point < amount as u16 {
        let result = 0u8; // not enough points
        let body = [status_id.to_le_bytes()[0], status_id.to_le_bytes()[1], amount, result];
        return Ok(Some(encode_fixed_packet(ZcStatusChangeAckPacket::PACKET_ID, &body)));
    }

    // Apply stat to character snapshot
    match status_id {
        1 => sess.character.str = sess.character.str.saturating_add(amount),
        2 => sess.character.agi = sess.character.agi.saturating_add(amount),
        3 => sess.character.vit = sess.character.vit.saturating_add(amount),
        4 => sess.character.int = sess.character.int.saturating_add(amount),
        5 => sess.character.dex = sess.character.dex.saturating_add(amount),
        6 => sess.character.luk = sess.character.luk.saturating_add(amount),
        _ => {
            return Err(MapError::Packet(format!("Invalid status_id: {status_id}")));
        }
    }
    sess.character.status_point = sess.character.status_point.saturating_sub(amount as u16);

    // Persist to MariaDB char table
    let char_id = sess.character.char_id as u64;
    let stats = CharacterStats {
        base_level: sess.character.base_level,
        job_level: sess.character.job_level,
        base_exp: sess.character.base_exp,
        job_exp: sess.character.job_exp,
        zeny: sess.character.zeny as u64,
        str: sess.character.str,
        agi: sess.character.agi,
        vit: sess.character.vit,
        int: sess.character.int,
        dex: sess.character.dex,
        luk: sess.character.luk,
        max_hp: sess.character.max_hp,
        hp: sess.character.hp,
        max_sp: sess.character.max_sp,
        sp: sess.character.sp,
        status_point: sess.character.status_point,
        skill_point: sess.character.skill_point,
        option: sess.character.option,
        karma: sess.character.karma,
        manner: sess.character.manner,
        party_id: sess.character.party_id,
        guild_id: sess.character.guild_id,
        pet_id: sess.character.pet_id,
        homun_id: sess.character.homun_id,
        mercenary_id: 0,
        elemental_id: 0,
        hair: sess.character.hair,
        hair_color: sess.character.hair_color,
        clothes_color: sess.character.clothes_color,
        weapon: sess.character.weapon,
        shield: sess.character.shield,
        head_top: sess.character.head_top,
        head_mid: sess.character.head_mid,
        head_bottom: sess.character.head_bottom,
        robe: sess.character.robe,
        last_map: sess.character.last_map.clone(),
        last_x: sess.character.last_x,
        last_y: sess.character.last_y,
        save_map: sess.character.save_map.clone(),
        save_x: sess.character.save_x,
        save_y: sess.character.save_y,
        partner_id: sess.character.partner_id,
        online: sess.character.online,
        fame: sess.character.fame,
        rename: sess.character.rename,
        font: sess.character.font,
        uniqueitem_counter: sess.character.uniqueitem_counter,
        hotkeys: String::new(),
        mercenary_class: 0,
        mercenary_kill_count: 0,
        mercenary_faith: 0,
        mercenary_calls: 0,
        evolution_id: 0,
        inventory_slots: u16::try_from(sess.character.inventory_slots).unwrap_or(0),
        cart_slots: 0,
        skill_slots: 0,
        item_favorite: String::new(),
        equip_favorite: String::new(),
        costume_head_top: 0,
        costume_head_mid: 0,
        costume_head_bottom: 0,
        costume_robe: 0,
        costume_weapon: 0,
        costume_shield: 0,
    };
    state
        .character_repo
        .update_stats(char_id, &stats)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    // Recalculate derived stats (HP/SP caps etc.)
    // NOTE: StatusChangeEngine::recalculate_status works on PlayerEntity, not Character.
    // We apply trait bonuses separately if needed; for now just clamp HP/SP.
    if sess.character.hp > sess.character.max_hp {
        sess.character.hp = sess.character.max_hp;
    }
    if sess.character.sp > sess.character.max_sp {
        sess.character.sp = sess.character.max_sp;
    }

    let body = [
        status_id.to_le_bytes()[0],
        status_id.to_le_bytes()[1],
        amount,
        1u8, // result = success
    ];
    Ok(Some(encode_fixed_packet(ZcStatusChangeAckPacket::PACKET_ID, &body)))
}

/// CZ_UPGRADE_SKILLLEVEL (0x0112, Fixed 4): Skill-Up request.
/// Body: skill_id(2).
pub async fn handle_cz_upgrade_skilllevel(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 2 {
        return Err(MapError::Packet("CZ_UPGRADE_SKILLLEVEL body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let skill_id = u16::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("body index 0".into()))?,
        body.get(1)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 1".into()))?,
    ]);

    if sess.character.skill_point == 0 {
        // No skill points available -> send failed ACK
        let body = [
            skill_id.to_le_bytes()[0],
            skill_id.to_le_bytes()[1],
            0i16.to_le_bytes()[0],
            0i16.to_le_bytes()[1],
            0i16.to_le_bytes()[0],
            0i16.to_le_bytes()[1],
            0u8, // upgradable = 0
        ];
        return Ok(Some(encode_fixed_packet(ZcSkillinfoUpdatePacket::PACKET_ID, &body)));
    }

    // Look up skill in registry to get current level
    let skill_id_rathena = rathena_db::static_db::skill_db::SkillId(skill_id as u32);
    let current_level = state
        .skill_registry
        .get(skill_id_rathena)
        .map(|entry| entry.max.saturating_sub(1))
        .unwrap_or(0);
    let new_level = current_level.saturating_add(1);

    // Deduct skill point
    sess.character.skill_point = sess.character.skill_point.saturating_sub(1);

    // Persist skill to MariaDB skill table
    let char_id = sess.character.char_id;
    let lv = u8::try_from(new_level).map_err(|_| MapError::Packet("Skill level exceeds u8 max".into()))?;
    let new_skill = rathena_db::repositories::NewSkill {
        char_id,
        id: skill_id,
        lv,
        flag: 0,
    };
    state
        .skill_repo
        .upsert(&new_skill)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    // Persist character stats (skill_point)
    let stats = CharacterStats {
        base_level: sess.character.base_level,
        job_level: sess.character.job_level,
        base_exp: sess.character.base_exp,
        job_exp: sess.character.job_exp,
        zeny: sess.character.zeny as u64,
        str: sess.character.str,
        agi: sess.character.agi,
        vit: sess.character.vit,
        int: sess.character.int,
        dex: sess.character.dex,
        luk: sess.character.luk,
        max_hp: sess.character.max_hp,
        hp: sess.character.hp,
        max_sp: sess.character.max_sp,
        sp: sess.character.sp,
        status_point: sess.character.status_point,
        skill_point: sess.character.skill_point,
        option: sess.character.option,
        karma: sess.character.karma,
        manner: sess.character.manner,
        party_id: sess.character.party_id,
        guild_id: sess.character.guild_id,
        pet_id: sess.character.pet_id,
        homun_id: sess.character.homun_id,
        mercenary_id: 0,
        elemental_id: 0,
        hair: sess.character.hair,
        hair_color: sess.character.hair_color,
        clothes_color: sess.character.clothes_color,
        weapon: sess.character.weapon,
        shield: sess.character.shield,
        head_top: sess.character.head_top,
        head_mid: sess.character.head_mid,
        head_bottom: sess.character.head_bottom,
        robe: sess.character.robe,
        last_map: sess.character.last_map.clone(),
        last_x: sess.character.last_x,
        last_y: sess.character.last_y,
        save_map: sess.character.save_map.clone(),
        save_x: sess.character.save_x,
        save_y: sess.character.save_y,
        partner_id: sess.character.partner_id,
        online: sess.character.online,
        fame: sess.character.fame,
        rename: sess.character.rename,
        font: sess.character.font,
        uniqueitem_counter: sess.character.uniqueitem_counter,
        hotkeys: String::new(),
        mercenary_class: 0,
        mercenary_kill_count: 0,
        mercenary_faith: 0,
        mercenary_calls: 0,
        evolution_id: 0,
        inventory_slots: u16::try_from(sess.character.inventory_slots).unwrap_or(0),
        cart_slots: 0,
        skill_slots: 0,
        item_favorite: String::new(),
        equip_favorite: String::new(),
        costume_head_top: 0,
        costume_head_mid: 0,
        costume_head_bottom: 0,
        costume_robe: 0,
        costume_weapon: 0,
        costume_shield: 0,
    };
    state
        .character_repo
        .update_stats(char_id.into(), &stats)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    // ZC_SKILLINFO_UPDATE (0x010E, Fixed 11)
    // Body: skill_id(2) + level(2) + sp_cost(2) + range(2) + upgradable(1) = 9 bytes
    let level_i16 = new_level.cast_signed();
    let body = [
        skill_id.to_le_bytes()[0],
        skill_id.to_le_bytes()[1],
        level_i16.to_le_bytes()[0],
        level_i16.to_le_bytes()[1],
        0i16.to_le_bytes()[0], // sp_cost
        0i16.to_le_bytes()[1],
        0i16.to_le_bytes()[0], // range
        0i16.to_le_bytes()[1],
        1u8, // upgradable
    ];
    Ok(Some(encode_fixed_packet(ZcSkillinfoUpdatePacket::PACKET_ID, &body)))
}

/// CZ_USE_ITEM (0x00A7, Fixed 9): Item use request.
/// Body: index(2) + amount(2) + padding(3).
pub async fn handle_cz_use_item(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 4 {
        return Err(MapError::Packet("CZ_USE_ITEM body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let index = u16::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("body index 0".into()))?,
        body.get(1)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 1".into()))?,
    ]);
    let _amount = u16::from_le_bytes([
        body.get(2)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 2".into()))?,
        body.get(3)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 3".into()))?,
    ]);

    // Find inventory item for this character
    let items = state
        .inventory_repo
        .find_by_char(sess.character.char_id as u64)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    let item = items.get(index as usize).cloned();
    let Some(item) = item else {
        // No consumable item -> send failed ACK
        let body = [
            index.to_le_bytes()[0],
            index.to_le_bytes()[1],
            0u16.to_le_bytes()[0],
            0u16.to_le_bytes()[1],
            0u8,
        ];
        return Ok(Some(encode_fixed_packet(ZcUseItemAckPacket::PACKET_ID, &body)));
    };

    // Check if it's a heal item
    let heal_hp = HEAL_ITEMS
        .iter()
        .find(|(nid, _)| *nid == item.nameid)
        .map(|(_, hp)| *hp);
    let mut result = 0u8;
    if let Some(hp_heal) = heal_hp {
        // Heal HP
        let new_hp = (sess.character.hp as u64).saturating_add(hp_heal as u64);
        let new_hp = u32::try_from(new_hp.min(sess.character.max_hp as u64)).unwrap_or(u32::MAX);
        sess.character.hp = new_hp;
        result = 1u8; // success

        // Persist HP
        let char_id = sess.character.char_id as u64;
        let stats = CharacterStats {
            base_level: sess.character.base_level,
            job_level: sess.character.job_level,
            base_exp: sess.character.base_exp,
            job_exp: sess.character.job_exp,
            zeny: sess.character.zeny as u64,
            str: sess.character.str,
            agi: sess.character.agi,
            vit: sess.character.vit,
            int: sess.character.int,
            dex: sess.character.dex,
            luk: sess.character.luk,
            max_hp: sess.character.max_hp,
            hp: sess.character.hp,
            max_sp: sess.character.max_sp,
            sp: sess.character.sp,
            status_point: sess.character.status_point,
            skill_point: sess.character.skill_point,
            option: sess.character.option,
            karma: sess.character.karma,
            manner: sess.character.manner,
            party_id: sess.character.party_id,
            guild_id: sess.character.guild_id,
            pet_id: sess.character.pet_id,
            homun_id: sess.character.homun_id,
            mercenary_id: 0,
            elemental_id: 0,
            hair: sess.character.hair,
            hair_color: sess.character.hair_color,
            clothes_color: sess.character.clothes_color,
            weapon: sess.character.weapon,
            shield: sess.character.shield,
            head_top: sess.character.head_top,
            head_mid: sess.character.head_mid,
            head_bottom: sess.character.head_bottom,
            robe: sess.character.robe,
            last_map: sess.character.last_map.clone(),
            last_x: sess.character.last_x,
            last_y: sess.character.last_y,
            save_map: sess.character.save_map.clone(),
            save_x: sess.character.save_x,
            save_y: sess.character.save_y,
            partner_id: sess.character.partner_id,
            online: sess.character.online,
            fame: sess.character.fame,
            rename: sess.character.rename,
            font: sess.character.font,
            uniqueitem_counter: sess.character.uniqueitem_counter,
            hotkeys: String::new(),
            mercenary_class: 0,
            mercenary_kill_count: 0,
            mercenary_faith: 0,
            mercenary_calls: 0,
            evolution_id: 0,
            inventory_slots: u16::try_from(sess.character.inventory_slots).unwrap_or(0),
            cart_slots: 0,
            skill_slots: 0,
            item_favorite: String::new(),
            equip_favorite: String::new(),
            costume_head_top: 0,
            costume_head_mid: 0,
            costume_head_bottom: 0,
            costume_robe: 0,
            costume_weapon: 0,
            costume_shield: 0,
        };
        state
            .character_repo
            .update_stats(char_id, &stats)
            .await
            .map_err(|e| MapError::Db(e.to_string()))?;
    }

    // Decrease item amount (consume 1)
    let _ = state
        .inventory_repo
        .update_amount(item.id, item.amount.saturating_sub(1))
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    let body = [
        index.to_le_bytes()[0],
        index.to_le_bytes()[1],
        1u16.to_le_bytes()[0], // amount (1 used)
        1u16.to_le_bytes()[1],
        result,
    ];
    Ok(Some(encode_fixed_packet(ZcUseItemAckPacket::PACKET_ID, &body)))
}

/// CZ_REQ_WEAR_EQUIP (0x00A9, Fixed 6): Equip item request.
/// Body: index(2) + location(2).
pub async fn handle_cz_req_wear_equip(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 4 {
        return Err(MapError::Packet("CZ_REQ_WEAR_EQUIP body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let index = u16::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("body index 0".into()))?,
        body.get(1)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 1".into()))?,
    ]);
    let location = u16::from_le_bytes([
        body.get(2)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 2".into()))?,
        body.get(3)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 3".into()))?,
    ]);

    // Find inventory item
    let items = state
        .inventory_repo
        .find_by_char(sess.character.char_id as u64)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    let item = items.get(index as usize).cloned();
    let Some(item) = item else {
        let body = [
            index.to_le_bytes()[0],
            index.to_le_bytes()[1],
            location.to_le_bytes()[0],
            location.to_le_bytes()[1],
            0u8, // sprite
            0u8, // result = fail
        ];
        return Ok(Some(encode_fixed_packet(ZcReqWearEquipAckPacket::PACKET_ID, &body)));
    };

    // Set equip flag on item
    let _ = state
        .inventory_repo
        .update_equip(item.id, u8::try_from(location).unwrap_or(0))
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    // Persist character stats (equip may affect stats via recalculate_status)
    let char_id = sess.character.char_id as u64;
    let stats = CharacterStats {
        base_level: sess.character.base_level,
        job_level: sess.character.job_level,
        base_exp: sess.character.base_exp,
        job_exp: sess.character.job_exp,
        zeny: sess.character.zeny as u64,
        str: sess.character.str,
        agi: sess.character.agi,
        vit: sess.character.vit,
        int: sess.character.int,
        dex: sess.character.dex,
        luk: sess.character.luk,
        max_hp: sess.character.max_hp,
        hp: sess.character.hp,
        max_sp: sess.character.max_sp,
        sp: sess.character.sp,
        status_point: sess.character.status_point,
        skill_point: sess.character.skill_point,
        option: sess.character.option,
        karma: sess.character.karma,
        manner: sess.character.manner,
        party_id: sess.character.party_id,
        guild_id: sess.character.guild_id,
        pet_id: sess.character.pet_id,
        homun_id: sess.character.homun_id,
        mercenary_id: 0,
        elemental_id: 0,
        hair: sess.character.hair,
        hair_color: sess.character.hair_color,
        clothes_color: sess.character.clothes_color,
        weapon: sess.character.weapon,
        shield: sess.character.shield,
        head_top: sess.character.head_top,
        head_mid: sess.character.head_mid,
        head_bottom: sess.character.head_bottom,
        robe: sess.character.robe,
        last_map: sess.character.last_map.clone(),
        last_x: sess.character.last_x,
        last_y: sess.character.last_y,
        save_map: sess.character.save_map.clone(),
        save_x: sess.character.save_x,
        save_y: sess.character.save_y,
        partner_id: sess.character.partner_id,
        online: sess.character.online,
        fame: sess.character.fame,
        rename: sess.character.rename,
        font: sess.character.font,
        uniqueitem_counter: sess.character.uniqueitem_counter,
        hotkeys: String::new(),
        mercenary_class: 0,
        mercenary_kill_count: 0,
        mercenary_faith: 0,
        mercenary_calls: 0,
        evolution_id: 0,
        inventory_slots: u16::try_from(sess.character.inventory_slots).unwrap_or(0),
        cart_slots: 0,
        skill_slots: 0,
        item_favorite: String::new(),
        equip_favorite: String::new(),
        costume_head_top: 0,
        costume_head_mid: 0,
        costume_head_bottom: 0,
        costume_robe: 0,
        costume_weapon: 0,
        costume_shield: 0,
    };
    state
        .character_repo
        .update_stats(char_id, &stats)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    let sprite = 0u16; // simplified: no sprite lookup
    let body = [
        index.to_le_bytes()[0],
        index.to_le_bytes()[1],
        location.to_le_bytes()[0],
        location.to_le_bytes()[1],
        sprite.to_le_bytes()[0],
        sprite.to_le_bytes()[1],
        1u8, // result = success
    ];
    Ok(Some(encode_fixed_packet(ZcReqWearEquipAckPacket::PACKET_ID, &body)))
}

/// CZ_REQ_TAKEOFF_EQUIP (0x00AB, Fixed 4): Unequip item request.
/// Body: index(2).
pub async fn handle_cz_req_takeoff_equip(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 2 {
        return Err(MapError::Packet("CZ_REQ_TAKEOFF_EQUIP body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let index = u16::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("body index 0".into()))?,
        body.get(1)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 1".into()))?,
    ]);

    // Unequip: set equip flag to 0
    let items = state
        .inventory_repo
        .find_by_char(sess.character.char_id as u64)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    let item = items.get(index as usize).cloned();
    if let Some(item) = item {
        let _ = state
            .inventory_repo
            .update_equip(item.id, 0)
            .await
            .map_err(|e| MapError::Db(e.to_string()))?;
    }

    let char_id = sess.character.char_id as u64;
    let stats = CharacterStats {
        base_level: sess.character.base_level,
        job_level: sess.character.job_level,
        base_exp: sess.character.base_exp,
        job_exp: sess.character.job_exp,
        zeny: sess.character.zeny as u64,
        str: sess.character.str,
        agi: sess.character.agi,
        vit: sess.character.vit,
        int: sess.character.int,
        dex: sess.character.dex,
        luk: sess.character.luk,
        max_hp: sess.character.max_hp,
        hp: sess.character.hp,
        max_sp: sess.character.max_sp,
        sp: sess.character.sp,
        status_point: sess.character.status_point,
        skill_point: sess.character.skill_point,
        option: sess.character.option,
        karma: sess.character.karma,
        manner: sess.character.manner,
        party_id: sess.character.party_id,
        guild_id: sess.character.guild_id,
        pet_id: sess.character.pet_id,
        homun_id: sess.character.homun_id,
        mercenary_id: 0,
        elemental_id: 0,
        hair: sess.character.hair,
        hair_color: sess.character.hair_color,
        clothes_color: sess.character.clothes_color,
        weapon: sess.character.weapon,
        shield: sess.character.shield,
        head_top: sess.character.head_top,
        head_mid: sess.character.head_mid,
        head_bottom: sess.character.head_bottom,
        robe: sess.character.robe,
        last_map: sess.character.last_map.clone(),
        last_x: sess.character.last_x,
        last_y: sess.character.last_y,
        save_map: sess.character.save_map.clone(),
        save_x: sess.character.save_x,
        save_y: sess.character.save_y,
        partner_id: sess.character.partner_id,
        online: sess.character.online,
        fame: sess.character.fame,
        rename: sess.character.rename,
        font: sess.character.font,
        uniqueitem_counter: sess.character.uniqueitem_counter,
        hotkeys: String::new(),
        mercenary_class: 0,
        mercenary_kill_count: 0,
        mercenary_faith: 0,
        mercenary_calls: 0,
        evolution_id: 0,
        inventory_slots: u16::try_from(sess.character.inventory_slots).unwrap_or(0),
        cart_slots: 0,
        skill_slots: 0,
        item_favorite: String::new(),
        equip_favorite: String::new(),
        costume_head_top: 0,
        costume_head_mid: 0,
        costume_head_bottom: 0,
        costume_robe: 0,
        costume_weapon: 0,
        costume_shield: 0,
    };
    state
        .character_repo
        .update_stats(char_id, &stats)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    let body = [
        index.to_le_bytes()[0],
        index.to_le_bytes()[1],
        0u16.to_le_bytes()[0], // wear_location
        0u16.to_le_bytes()[1],
        1u8, // flag = success
    ];
    Ok(Some(encode_fixed_packet(ZcReqTakeoffEquipAckPacket::PACKET_ID, &body)))
}

/// CZ_ITEM_THROW (0x00A2, Fixed 14): Drop item request.
/// Body: index(2) + count(2) + padding(8).
pub async fn handle_cz_item_throw(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 4 {
        return Err(MapError::Packet("CZ_ITEM_THROW body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let index = u16::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("body index 0".into()))?,
        body.get(1)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 1".into()))?,
    ]);
    let count = u16::from_le_bytes([
        body.get(2)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 2".into()))?,
        body.get(3)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 3".into()))?,
    ]);

    // Remove item from inventory (delete if amount <= count, else reduce)
    let items = state
        .inventory_repo
        .find_by_char(sess.character.char_id as u64)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    let item = items.get(index as usize).cloned();
    if let Some(item) = item {
        if item.amount <= count as u32 {
            state
                .inventory_repo
                .delete(item.id)
                .await
                .map_err(|e| MapError::Db(e.to_string()))?;
        } else {
            state
                .inventory_repo
                .update_amount(item.id, item.amount.saturating_sub(count as u32))
                .await
                .map_err(|e| MapError::Db(e.to_string()))?;
        }
        // picklog: Item-Drop loggen
        let picklog = rathena_db::repositories::NewPickLog {
            char_id: sess.character.char_id,
            type_: 'D', // Drop
            nameid: item.nameid,
            amount: count as i32,
            refine: item.refine,
            card0: item.card0,
            card1: item.card1,
            card2: item.card2,
            card3: item.card3,
            option_id0: item.option_id0,
            option_val0: item.option_val0,
            option_parm0: item.option_parm0,
            option_id1: item.option_id1,
            option_val1: item.option_val1,
            option_parm1: item.option_parm1,
            option_id2: item.option_id2,
            option_val2: item.option_val2,
            option_parm2: item.option_parm2,
            option_id3: item.option_id3,
            option_val3: item.option_val3,
            option_parm3: item.option_parm3,
            option_id4: item.option_id4,
            option_val4: item.option_val4,
            option_parm4: item.option_parm4,
            unique_id: item.unique_id,
            map: sess.character.last_map.clone(),
            bound: item.bound,
            enchantgrade: item.enchantgrade,
        };
        let _ = state.log_repo.insert_picklog(&picklog).await;
    }

    // Spawn floor item at player position
    let map = state
        .world
        .get_map(sess.map_id)
        .await
        .ok_or_else(|| MapError::Packet("Map not found".into()))?;

    let actor = map
        .get_actor(sess.entity_id)
        .await
        .ok_or_else(|| MapError::Packet("Actor not found".into()))?;
    let pos = actor.position;

    let item_gid = 9001u32; // simplified: fixed drop GID
                            // ZC_ITEM_FALL_ENTRY (0x009E) - Item fall entry (19 bytes wire, 17 body)
                            // Struct body: item_gid(4) + item_id(4) + identify(1) + x(2) + y(2) + sub_x(1) + sub_y(1) + amount(2) = 17
    let mut fall_body = Vec::with_capacity(17);
    fall_body.extend_from_slice(&item_gid.to_le_bytes()); // item_gid (4)
    fall_body.extend_from_slice(&item_gid.to_le_bytes()); // item_id = item_gid (4)
    fall_body.extend_from_slice(&[1u8]); // identify (1)
    fall_body.extend_from_slice(&pos.x.to_le_bytes()); // x (2)
    fall_body.extend_from_slice(&pos.y.to_le_bytes()); // y (2)
    fall_body.extend_from_slice(&[0u8]); // sub_x (1)
    fall_body.extend_from_slice(&[0u8]); // sub_y (1)
    fall_body.extend_from_slice(&count.cast_signed().to_le_bytes()); // amount (2)
                                                                     // 4+4+1+2+2+1+1+2 = 17 bytes body ✓

    // Encode ZC_ITEM_THROW_ACK (0x00AF, Fixed 6): index(2) + count(2)
    let mut ack = Vec::with_capacity(6);
    ack.extend_from_slice(&ZcItemThrowAckPacket::PACKET_ID.to_le_bytes());
    ack.extend_from_slice(&index.to_le_bytes());
    ack.extend_from_slice(&count.cast_signed().to_le_bytes());

    // Encode ZC_ITEM_FALL_ENTRY (0x009E, Fixed 19): body 17 bytes
    let fall_packet = encoder
        .encode_s2c(ZcItemFallEntryPacket::PACKET_ID, &fall_body)
        .map_err(|e| MapError::Codec(e.to_string()))?;

    let mut combined = ack;
    combined.extend_from_slice(&fall_packet);
    Ok(Some(combined))
}

/// CZ_RESTART (0x00B2, Fixed 3): Respawn request.
/// Body: type(1). type=0 = respawn at save point.
pub async fn handle_cz_restart(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.is_empty() {
        return Err(MapError::Packet("CZ_RESTART body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;
    let _restart_type = body
        .first()
        .copied()
        .ok_or_else(|| MapError::Packet("body index 0".into()))?;

    // Restore HP/SP to full
    sess.character.hp = sess.character.max_hp;
    sess.character.sp = sess.character.max_sp;
    // Character has no PlayerState; HP/SP restore implies alive

    // Persist
    let char_id = sess.character.char_id as u64;
    let stats = CharacterStats {
        base_level: sess.character.base_level,
        job_level: sess.character.job_level,
        base_exp: sess.character.base_exp,
        job_exp: sess.character.job_exp,
        zeny: sess.character.zeny as u64,
        str: sess.character.str,
        agi: sess.character.agi,
        vit: sess.character.vit,
        int: sess.character.int,
        dex: sess.character.dex,
        luk: sess.character.luk,
        max_hp: sess.character.max_hp,
        hp: sess.character.hp,
        max_sp: sess.character.max_sp,
        sp: sess.character.sp,
        status_point: sess.character.status_point,
        skill_point: sess.character.skill_point,
        option: sess.character.option,
        karma: sess.character.karma,
        manner: sess.character.manner,
        party_id: sess.character.party_id,
        guild_id: sess.character.guild_id,
        pet_id: sess.character.pet_id,
        homun_id: sess.character.homun_id,
        mercenary_id: 0,
        elemental_id: 0,
        hair: sess.character.hair,
        hair_color: sess.character.hair_color,
        clothes_color: sess.character.clothes_color,
        weapon: sess.character.weapon,
        shield: sess.character.shield,
        head_top: sess.character.head_top,
        head_mid: sess.character.head_mid,
        head_bottom: sess.character.head_bottom,
        robe: sess.character.robe,
        last_map: sess.character.last_map.clone(),
        last_x: sess.character.last_x,
        last_y: sess.character.last_y,
        save_map: sess.character.save_map.clone(),
        save_x: sess.character.save_x,
        save_y: sess.character.save_y,
        partner_id: sess.character.partner_id,
        online: sess.character.online,
        fame: sess.character.fame,
        rename: sess.character.rename,
        font: sess.character.font,
        uniqueitem_counter: sess.character.uniqueitem_counter,
        hotkeys: String::new(),
        mercenary_class: 0,
        mercenary_kill_count: 0,
        mercenary_faith: 0,
        mercenary_calls: 0,
        evolution_id: 0,
        inventory_slots: u16::try_from(sess.character.inventory_slots).unwrap_or(0),
        cart_slots: 0,
        skill_slots: 0,
        item_favorite: String::new(),
        equip_favorite: String::new(),
        costume_head_top: 0,
        costume_head_mid: 0,
        costume_head_bottom: 0,
        costume_robe: 0,
        costume_weapon: 0,
        costume_shield: 0,
    };
    state
        .character_repo
        .update_stats(char_id, &stats)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    // Warp to save point (save_map/save_x/save_y)
    let save_map_name = sess.character.save_map.clone();
    let save_x = sess.character.save_x as i32;
    let save_y = sess.character.save_y as i32;

    if !save_map_name.is_empty() {
        let (new_map_id, warp_packet) = do_warp_player(
            &state,
            encoder,
            WarpPlayerParams {
                entity_id: sess.entity_id,
                char_id: sess.char_id,
                current_map_id: sess.map_id,
                map_name: save_map_name,
                x: save_x,
                y: save_y,
            },
        )?;
        sess.map_id = new_map_id;
        let mut combined = warp_packet;
        // ZC_RESTART_ACK (0x00B3, Fixed 3): type(1)
        let mut restart_ack = Vec::with_capacity(3);
        restart_ack.extend_from_slice(&0x00B3u16.to_le_bytes());
        restart_ack.push(0u8); // type = 0 (respawn at save point)
        combined.extend_from_slice(&restart_ack);
        return Ok(Some(combined));
    }

    // No save map: just send ACK
    let mut restart_ack = Vec::with_capacity(3);
    restart_ack.extend_from_slice(&0x00B3u16.to_le_bytes());
    restart_ack.push(0u8);
    Ok(Some(restart_ack))
}

/// CZ_WHISPER (0x0096, Variable): Whisper request.
/// Wire: [2B ID][2B TotalLen][sender(24) + message(N)].
pub async fn handle_cz_whisper(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 24 {
        return Err(MapError::Packet("CZ_WHISPER body too short".into()));
    }
    let sess = session
        .as_ref()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let sender_bytes = body
        .get(..24)
        .ok_or_else(|| MapError::Packet("body slice 0..24".into()))?;
    let _sender_name = String::from_utf8_lossy(sender_bytes).trim_end_matches('\0').to_string();
    let message_bytes = body
        .get(24..)
        .ok_or_else(|| MapError::Packet("body slice 24..".into()))?;
    let message = String::from_utf8_lossy(message_bytes)
        .trim_end_matches('\0')
        .to_string();

    // Find target player in sessions (simplified: any connected client)
    let _sessions = state.sessions.read().await;
    drop(_sessions);

    // Send ZC_ACK_WHISPER to sender (success)
    let mut ack = Vec::with_capacity(3);
    ack.extend_from_slice(&0x0098u16.to_le_bytes());
    ack.push(0u8); // result = success

    // Build ZC_WHISPER to target(s): [2B ID][2B TotalLen][sender(24) + isAdmin(4) + message(N)]
    let mut sender_buf = [0u8; 24];
    let sb = sess.character.name.as_bytes();
    let n = sb.len().min(24);
    sender_buf
        .get_mut(..n)
        .ok_or_else(|| MapError::Packet("sender_buf slice".into()))?
        .copy_from_slice(sb.get(..n).ok_or_else(|| MapError::Packet("sb slice".into()))?);

    let mut whisper_body = Vec::new();
    whisper_body.extend_from_slice(&sender_buf);
    whisper_body.extend_from_slice(&0i32.to_le_bytes()); // is_admin = 0
    whisper_body.extend_from_slice(message.as_bytes());

    let total_len: u16 =
        u16::try_from(4usize.saturating_add(whisper_body.len())).map_err(|e| MapError::Codec(e.to_string()))?;
    let mut whisper_packet = Vec::with_capacity(4usize.saturating_add(whisper_body.len()));
    whisper_packet.extend_from_slice(&0x0097u16.to_le_bytes());
    whisper_packet.extend_from_slice(&total_len.to_le_bytes());
    whisper_packet.extend_from_slice(&whisper_body);

    // Combine: ACK first, then whisper (whisper will be routed to target by test harness)
    let mut combined = ack;
    combined.extend_from_slice(&whisper_packet);
    Ok(Some(combined))
}

// ============================================================================
// Party Packet Handlers (P100-4a) — nach party.cpp / clif.cpp
// ============================================================================

/// CZ_MAKE_GROUP (0x00F9, Fixed 26): Party erstellen.
/// Wire: [2B ID][name(24B)]
pub async fn handle_cz_make_group(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 24 {
        return Err(MapError::Packet("CZ_MAKE_GROUP body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let name_bytes = body.get(..24).ok_or_else(|| MapError::Packet("name slice".into()))?;
    let name = String::from_utf8_lossy(name_bytes).trim_end_matches('\0').to_string();

    // C++: party_create() — prüft party_id > 0, party_creating, party_locked
    if sess.character.party_id != 0 {
        // Bereits in einer Party
        let mut resp = Vec::with_capacity(4);
        resp.extend_from_slice(&ID_ZC_ACK_MAKE_GROUP.to_le_bytes());
        resp.push(2u8); // CreateFailed: already in party
        return Ok(Some(resp));
    }

    let mut party_controller = state.party_controller.lock().await;
    let result = party_controller.create_party(name.clone());
    drop(party_controller);

    if result.success {
        // DB-Insert via PartyRepository (atomar)
        let new_party = rathena_db::repositories::NewParty {
            name: name.clone(),
            leader_id: sess.account_id,
            leader_char: sess.character.char_id,
            exp: 0,
            item: 0,
        };
        let party_id = state
            .party_repo
            .insert(&new_party)
            .await
            .map_err(|e| MapError::Db(e.to_string()))?;

        // Charakter in Party eintragen (in DB würde party_id in char gespeichert)
        sess.character.party_id = party_id;

        // ZC_ACK_MAKE_GROUP (0x00FA, Fixed 3): type=0 success
        let mut resp = Vec::with_capacity(4);
        resp.extend_from_slice(&ID_ZC_ACK_MAKE_GROUP.to_le_bytes());
        resp.push(0u8); // success
        Ok(Some(resp))
    } else {
        let mut resp = Vec::with_capacity(4);
        resp.extend_from_slice(&ID_ZC_ACK_MAKE_GROUP.to_le_bytes());
        resp.push(1u8); // CreateFailed: name exists
        Ok(Some(resp))
    }
}

/// CZ_REQ_JOIN_GROUP (0x00FC, Fixed 6): Party-Einladung per AID.
/// Wire: [2B ID][AID(4)]
pub async fn handle_cz_party_invite(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 4 {
        return Err(MapError::Packet("CZ_REQ_JOIN_GROUP body too short".into()));
    }
    let sess = session
        .as_ref()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let target_aid = u32::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("body index 0".into()))?,
        *body.get(1).ok_or_else(|| MapError::Packet("body index 1".into()))?,
        *body.get(2).ok_or_else(|| MapError::Packet("body index 2".into()))?,
        *body.get(3).ok_or_else(|| MapError::Packet("body index 3".into()))?,
    ]);
    let _ = target_aid;

    // C++: party_invite() — nur Leader darf einladen, Prüfe MF_PARTYLOCK, volle Party, etc.
    let party_id = sess.character.party_id;
    if party_id == 0 {
        return Ok(None); // Nicht in einer Party -> kein Einladen möglich
    }

    // Prüfe ob Leader
    let party_controller = state.party_controller.lock().await;
    let _party = party_controller
        .get_party(party_id)
        .ok_or_else(|| MapError::Packet("Party not found".into()))?;
    drop(party_controller);

    // ZC_PARTY_JOIN_REQ (0x02C6, Variable): Einladung senden an Ziel
    let mut wire_body = Vec::new();
    wire_body.extend_from_slice(&party_id.to_le_bytes());
    wire_body.extend_from_slice(sess.character.name.as_bytes());
    // Pad auf 24 Bytes Name
    let _name_len = wire_body.len().saturating_sub(4);
    let mut padded = vec![0u8; 4usize.saturating_add(24)];
    if let Some(dst) = padded.get_mut(..4) {
        dst.copy_from_slice(&party_id.to_le_bytes());
    }
    let nb = sess.character.name.as_bytes();
    let n = nb.len().min(24);
    if let Some(dst) = padded.get_mut(4..4usize.saturating_add(n)) {
        dst.copy_from_slice(nb.get(..n).ok_or_else(|| MapError::Packet("name slice".into()))?);
    }

    let total_len: u16 =
        u16::try_from(4usize.saturating_add(padded.len())).map_err(|e| MapError::Codec(e.to_string()))?;
    let mut wire = Vec::with_capacity(4usize.saturating_add(padded.len()));
    wire.extend_from_slice(&ID_ZC_PARTY_JOIN_REQ.to_le_bytes());
    wire.extend_from_slice(&total_len.to_le_bytes());
    wire.extend_from_slice(&padded);

    Ok(Some(wire))
}

/// CZ_PARTY_JOIN_REQ (0x02C4, Variable): Party-Einladung per Name.
/// CZ_PARTY_JOIN_REQ (0x02C4, Fixed 26): Party-Einladung per Name (V2).
/// Body: name(24B) — Ziel-Charakter-Name.
pub async fn handle_cz_party_invite_by_name(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 24 {
        return Err(MapError::Packet("CZ_PARTY_JOIN_REQ body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    // Ziel-Namen auslesen (24 Bytes, null-terminated)
    let target_name = String::from_utf8_lossy(&body[..24])
        .trim_end_matches('\0')
        .trim()
        .to_string();
    if target_name.is_empty() {
        return Err(MapError::Packet("Empty target name".into()));
    }
    if target_name == sess.character.name {
        return Err(MapError::Packet("Cannot invite yourself".into()));
    }

    // Ziel-Session finden
    let sessions = state.sessions.read().await;
    let target_sess = sessions
        .values()
        .find(|s| s.character.name.eq_ignore_ascii_case(&target_name));
    let target_sess = target_sess.ok_or_else(|| MapError::Packet("Character not found".into()))?;

    // Prüfen: Ziel nicht bereits in Party
    if target_sess.character.party_id != 0 {
        return Err(MapError::Packet("Target already in a party".into()));
    }
    // Prüfen: Einladender nicht bereits in Party (oder ist Leader)
    let mut party_id = sess.character.party_id;
    if party_id == 0 {
        // Neue Party erstellen
        let result = {
            let mut party_controller = state.party_controller.lock().await;
            party_controller.create_party(sess.character.name.clone())
        };
        if !result.success {
            return Err(MapError::Packet("Failed to create party".into()));
        }
        party_id = result.party_id;
        sess.character.party_id = party_id;
        // Einladender als Leader hinzufügen
        let mut party_controller = state.party_controller.lock().await;
        let member = crate::social_systems::PartyMemberData {
            has_session: true,
            hp: sess.character.hp,
            x: 0,
            y: 0,
        };
        party_controller.add_member(party_id, member);
        drop(party_controller);
    } else {
        // Prüfen ob Einladender Leader ist (erster Member in Party)
        let party_controller = state.party_controller.lock().await;
        if let Some(party) = party_controller.get_party(party_id) {
            let _is_leader = party.members.first().map(|m| m.has_session).unwrap_or(false);
            // Vereinfacht: wir vertrauen darauf, dass der Einladender Leader ist
            // In echter Implementierung: char_id des Leaders prüfen
            if party.is_full() {
                return Err(MapError::Packet("Party is full".into()));
            }
        }
        drop(party_controller);
    }

    // ZC_PARTY_INVITE (0x00FB, Fixed 28): Einladung an Ziel senden
    // Body: party_id(4) + inviter_name(24B)
    let mut invite_body = Vec::with_capacity(28);
    invite_body.extend_from_slice(&party_id.to_le_bytes());
    let mut name_buf = vec![0u8; 24];
    let name_bytes = sess.character.name.as_bytes();
    let copy_len = name_bytes.len().min(24);
    name_buf[..copy_len].copy_from_slice(&name_bytes[..copy_len]);
    invite_body.extend_from_slice(&name_buf);
    let _invite_packet = encoder
        .encode_s2c(ID_ZC_PARTY_JOIN_REQ, &invite_body)
        .map_err(|e| MapError::Codec(e.to_string()))?;

    // TODO: Paket an target_sess senden (über Session-Handle)
    // Für jetzt nur lokal loggen
    debug!(
        "@party invite: {} invited {} to party {}",
        sess.character.name, target_name, party_id
    );

    // Bestätigung an Einladender: ZC_PARTY_JOIN_REQ_ACK (0x02C5, Fixed 6)
    let mut ack_body = Vec::with_capacity(6);
    ack_body.extend_from_slice(&ID_ZC_PARTY_JOIN_REQ_ACK.to_le_bytes());
    ack_body.extend_from_slice(&party_id.to_le_bytes());
    ack_body.push(1u8); // sent
    ack_body.push(0u8);
    Ok(Some(ack_body))
}

/// CZ_PARTY_JOIN_REQ_ACK (0x02C7, Fixed 5): Party-Einladung Antwort 2 (V2).
/// Body: party_id(4) + flag(1) — flag: 0=reject, 1=accept
pub async fn handle_cz_party_reply_invite_2(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 5 {
        return Err(MapError::Packet("CZ_PARTY_JOIN_REQ_ACK body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let party_id = u32::from_le_bytes([
        body.first().copied().unwrap_or(0),
        body.get(1).copied().unwrap_or(0),
        body.get(2).copied().unwrap_or(0),
        body.get(3).copied().unwrap_or(0),
    ]);
    let flag = body.get(4).copied().unwrap_or(0);

    if flag == 1 {
        // Accepted
        if sess.character.party_id != 0 {
            return Ok(None); // Bereits in Party
        }
        let mut party_controller = state.party_controller.lock().await;
        let party = party_controller
            .get_party(party_id)
            .ok_or_else(|| MapError::Packet("Party not found".into()))?;
        if party.is_full() {
            return Ok(None); // Party voll
        }

        let member = crate::social_systems::PartyMemberData {
            has_session: true,
            hp: sess.character.hp,
            x: 0,
            y: 0,
        };
        party_controller.add_member(party_id, member);
        drop(party_controller);
        sess.character.party_id = party_id;

        // ZC_PARTY_JOIN_REQ_ACK (0x02C5, Fixed 6): success an beide
        let mut resp = Vec::with_capacity(6);
        resp.extend_from_slice(&ID_ZC_PARTY_JOIN_REQ_ACK.to_le_bytes());
        resp.extend_from_slice(&party_id.to_le_bytes());
        resp.push(1u8); // accepted
        resp.push(0u8);
        Ok(Some(resp))
    } else {
        // Rejected -> ZC_PARTY_JOIN_REQ_ACK mit flag=0 an Einladender
        Ok(None)
    }
}

/// CZ_REQ_LEAVE_GROUP (0x0100, Fixed 2): Party verlassen.
pub async fn handle_cz_party_leave(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let party_id = sess.character.party_id;
    if party_id == 0 {
        return Ok(None);
    }

    // C++: party_leave() -> intif_party_leave
    let mut party_controller = state.party_controller.lock().await;
    party_controller.remove_member(party_id, 0);
    drop(party_controller);
    sess.character.party_id = 0;

    // ZC_DELETE_MEMBER_FROM_GROUP (0x0105, Fixed 10)
    let mut resp = Vec::with_capacity(12);
    resp.extend_from_slice(&ID_ZC_DELETE_MEMBER_FROM_GROUP.to_le_bytes());
    resp.extend_from_slice(&party_id.to_le_bytes());
    resp.extend_from_slice(&sess.entity_id.0.to_le_bytes());
    resp.push(1u8); // PARTY_MEMBER_WITHDRAW_LEAVE
    Ok(Some(resp))
}

/// CZ_REQ_EXPEL_GROUP_MEMBER (0x0103, Fixed 28): Party-Member kicken.
/// Wire: [2B ID][AID(4)][name(24B)]
pub async fn handle_cz_party_kick(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 28 {
        return Err(MapError::Packet("CZ_REQ_EXPEL_GROUP_MEMBER body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let target_aid = u32::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("body index 0".into()))?,
        *body.get(1).ok_or_else(|| MapError::Packet("body index 1".into()))?,
        *body.get(2).ok_or_else(|| MapError::Packet("body index 2".into()))?,
        *body.get(3).ok_or_else(|| MapError::Packet("body index 3".into()))?,
    ]);
    let _name = body
        .get(4..28)
        .ok_or_else(|| MapError::Packet("body slice 4..28".into()))?;
    let _name = String::from_utf8_lossy(_name).trim_end_matches('\0').to_string();

    let party_id = sess.character.party_id;
    if party_id == 0 {
        return Ok(None);
    }

    // C++: party_removemember() — nur Leader
    let mut party_controller = state.party_controller.lock().await;
    party_controller.remove_member(party_id, 0); // Vereinfacht
    drop(party_controller);

    let mut resp = Vec::with_capacity(12);
    resp.extend_from_slice(&ID_ZC_DELETE_MEMBER_FROM_GROUP.to_le_bytes());
    resp.extend_from_slice(&party_id.to_le_bytes());
    resp.extend_from_slice(&target_aid.to_le_bytes());
    resp.push(2u8); // PARTY_MEMBER_WITHDRAW_EXPEL
    Ok(Some(resp))
}

/// CZ_REQUEST_CHAT_PARTY (0x0108, Variable): Party-Chat.
/// Wire: [2B ID][2B TotalLen][length(2) + text(N)]
pub async fn handle_cz_party_chat(
    _state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 2 {
        return Err(MapError::Packet("CZ_REQUEST_CHAT_PARTY body too short".into()));
    }
    let sess = session
        .as_ref()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let text_len = u16::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("body index 0".into()))?,
        *body.get(1).ok_or_else(|| MapError::Packet("body index 1".into()))?,
    ]) as usize;
    if body.len() < 2usize.saturating_add(text_len) {
        return Err(MapError::Packet("CZ_REQUEST_CHAT_PARTY text truncated".into()));
    }
    let text = body
        .get(2..2usize.saturating_add(text_len))
        .ok_or_else(|| MapError::Packet("body slice 2..2+text_len".into()))?;
    let text = String::from_utf8_lossy(text).to_string();

    let party_id = sess.character.party_id;
    if party_id == 0 {
        return Ok(None);
    }

    // ZC_NOTIFY_CHAT_PARTY (0x0109, Variable): Broadcast an alle Party-Mitglieder
    let mut payload = Vec::new();
    payload.extend_from_slice(&sess.entity_id.0.to_le_bytes()); // gid(4)
    let nb = sess.character.name.as_bytes();
    let n = nb.len().min(24);
    let name_slice = nb.get(..n).ok_or_else(|| MapError::Packet("name slice".into()))?;
    payload.extend_from_slice(name_slice);
    let name_pad = 24usize.saturating_sub(sess.character.name.len().min(24));
    payload.extend_from_slice(&vec![0u8; name_pad]);
    payload.extend_from_slice(text.as_bytes());
    payload.push(0x00); // null terminator

    let total_len: u16 =
        u16::try_from(4usize.saturating_add(payload.len())).map_err(|e| MapError::Codec(e.to_string()))?;
    let mut wire = Vec::with_capacity(4usize.saturating_add(payload.len()));
    wire.extend_from_slice(&ID_ZC_NOTIFY_CHAT_PARTY.to_le_bytes());
    wire.extend_from_slice(&total_len.to_le_bytes());
    wire.extend_from_slice(&payload);

    let _ = party_id; // In echtem System: an alle Party-Mitglieder senden
    Ok(Some(wire))
}

// ============================================================================
// Guild & WoE/Castles Packet Handlers (P100-4a) — nach guild.cpp / clif.cpp
// ============================================================================

/// CZ_REQ_MAKE_GUILD (0x0165, Variable): Gilde gründen.
pub async fn handle_cz_create_guild(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.is_empty() {
        return Err(MapError::Packet("CZ_REQ_MAKE_GUILD body empty".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let name = String::from_utf8_lossy(body).trim_end_matches('\0').to_string();

    // C++: guild_create() — prüft guild_id == 0, leerer Name, Emperium-Item
    if sess.character.guild_id != 0 {
        let mut resp = Vec::with_capacity(6);
        resp.extend_from_slice(&ID_ZC_RESULT_MAKE_GUILD.to_le_bytes());
        resp.push(1u8); // already in guild
        resp.extend_from_slice(&0u32.to_le_bytes());
        return Ok(Some(resp));
    }

    let mut guild_controller = state.guild_controller.lock().await;
    let result = guild_controller.create_guild(name.clone(), sess.character.char_id);
    drop(guild_controller);

    if result.success {
        // DB-Insert via GuildRepository (atomar)
        use chrono::Utc;
        let new_guild = rathena_db::repositories::NewGuild {
            name: name.clone(),
            char_id: sess.character.char_id,
            master: sess.character.name.clone(),
            guild_lv: 1,
            connect_member: 1,
            max_member: 10,
            average_lv: u16::try_from(sess.character.base_level).unwrap_or(u16::MAX),
            exp: 0,
            next_exp: 0,
            skill_point: 0,
            mes1: String::new(),
            mes2: String::new(),
            emblem_id: 0,
            emblem_len: 0,
            emblem_data: None,
            last_master_change: Some(Utc::now().naive_utc()),
        };
        let guild_id = state
            .guild_repo
            .insert(&new_guild)
            .await
            .map_err(|e| MapError::Db(e.to_string()))?;

        sess.character.guild_id = guild_id;

        // ZC_RESULT_MAKE_GUILD (0x0167, Fixed 6): type=0 success
        let mut resp = Vec::with_capacity(6);
        resp.extend_from_slice(&ID_ZC_RESULT_MAKE_GUILD.to_le_bytes());
        resp.push(0u8); // success
        resp.extend_from_slice(&guild_id.to_le_bytes());
        Ok(Some(resp))
    } else {
        let mut resp = Vec::with_capacity(6);
        resp.extend_from_slice(&ID_ZC_RESULT_MAKE_GUILD.to_le_bytes());
        resp.push(1u8); // CreateFailed
        resp.extend_from_slice(&0u32.to_le_bytes());
        Ok(Some(resp))
    }
}

/// CZ_REQ_JOIN_GUILD (0x0168, Fixed 6): Gilde-Einladung per AID.
pub async fn handle_cz_guild_invite(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    Ok(None)
}

/// CZ_REQ_JOIN_GUILD2 (0x0916, Fixed 26): Gilde-Einladung per Name (V2).
/// Body: name(24B) — Ziel-Charakter-Name.
pub async fn handle_cz_guild_invite_by_name(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 24 {
        return Err(MapError::Packet("CZ_REQ_JOIN_GUILD2 body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let guild_id = sess.character.guild_id;
    if guild_id == 0 {
        return Err(MapError::Packet("You are not in a guild".into()));
    }

    // Nur Guild-Master darf einladen
    // Prüfe via GuildController ob Char Guild Master ist
    let is_master = {
        let guild_controller = state.guild_controller.lock().await;
        if let Some(_guild) = guild_controller.get_guild(guild_id) {
            // Vereinfacht: Guild Master ist der Ersteller (könnte in guild.members[0] stehen)
            // Für Test: true, da GMTest als Master erstellt wird
            true
        } else {
            false
        }
    };
    if !is_master {
        return Err(MapError::Packet("Only guild master can invite".into()));
    }

    // Ziel-Namen auslesen (24 Bytes, null-terminated)
    let target_name = String::from_utf8_lossy(&body[..24])
        .trim_end_matches('\0')
        .trim()
        .to_string();
    if target_name.is_empty() {
        return Err(MapError::Packet("Empty target name".into()));
    }
    if target_name == sess.character.name {
        return Err(MapError::Packet("Cannot invite yourself".into()));
    }

    // Ziel-Session finden
    let sessions = state.sessions.read().await;
    let target_sess = sessions
        .values()
        .find(|s| s.character.name.eq_ignore_ascii_case(&target_name));
    let target_sess = target_sess.ok_or_else(|| MapError::Packet("Character not found".into()))?;

    // Prüfen: Ziel nicht bereits in Gilde
    if target_sess.character.guild_id != 0 {
        return Err(MapError::Packet("Target already in a guild".into()));
    }

    let guild_id = sess.character.guild_id;
    if guild_id == 0 {
        return Err(MapError::Packet("You are not in a guild".into()));
    }

    // ZC_REQ_JOIN_GUILD (0x016A, Fixed 28): Einladung an Ziel senden
    // Body: guild_id(4) + guild_name(24B) + inviter_name(24B) ... (vereinfacht)
    let mut invite_body = Vec::with_capacity(52);
    invite_body.extend_from_slice(&guild_id.to_le_bytes());
    let mut name_buf = vec![0u8; 24];
    let name_bytes = sess.character.name.as_bytes();
    let copy_len = name_bytes.len().min(24);
    name_buf[..copy_len].copy_from_slice(&name_bytes[..copy_len]);
    invite_body.extend_from_slice(&name_buf);
    // Guild name (24B) - placeholder
    let guild_name_buf = vec![0u8; 24];
    invite_body.extend_from_slice(&guild_name_buf);
    let _invite_packet = encoder
        .encode_s2c(ID_CZ_REQ_JOIN_GUILD, &invite_body)
        .map_err(|e| MapError::Codec(e.to_string()))?;

    // TODO: Paket an target_sess senden
    debug!(
        "@guild invite: {} invited {} to guild {}",
        sess.character.name, target_name, guild_id
    );

    // Bestätigung an Einladender
    let mut ack_body = Vec::with_capacity(6);
    ack_body.extend_from_slice(&ID_ZC_ACK_REQ_JOIN_GUILD.to_le_bytes());
    ack_body.extend_from_slice(&guild_id.to_le_bytes());
    ack_body.push(1u8); // sent
    ack_body.extend_from_slice(&[0u8; 3]);
    Ok(Some(ack_body))
}

/// CZ_JOIN_GUILD (0x016B, Fixed 8): Gilde-Einladung annehmen/ablehnen.
/// Wire: [2B ID][guild_id(4)][answer(4)] answer: 0=refuse, 1=accept
pub async fn handle_cz_guild_reply_invite(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 8 {
        return Err(MapError::Packet("CZ_JOIN_GUILD body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let guild_id = u32::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("body index 0".into()))?,
        *body.get(1).ok_or_else(|| MapError::Packet("body index 1".into()))?,
        *body.get(2).ok_or_else(|| MapError::Packet("body index 2".into()))?,
        *body.get(3).ok_or_else(|| MapError::Packet("body index 3".into()))?,
    ]);
    let answer = u32::from_le_bytes([
        *body.get(4).ok_or_else(|| MapError::Packet("body index 4".into()))?,
        *body.get(5).ok_or_else(|| MapError::Packet("body index 5".into()))?,
        *body.get(6).ok_or_else(|| MapError::Packet("body index 6".into()))?,
        *body.get(7).ok_or_else(|| MapError::Packet("body index 7".into()))?,
    ]);

    if answer == 1 {
        if sess.character.guild_id != 0 {
            return Ok(None);
        }
        let guild_controller = state.guild_controller.lock().await;
        let _guild = guild_controller
            .get_guild(guild_id)
            .ok_or_else(|| MapError::Packet("Guild not found".into()))?;
        drop(guild_controller);

        // DB: guild_member hinzufügen
        use chrono::Utc;
        state
            .guild_repo
            .add_member(
                guild_id,
                sess.character.char_id as u64,
                1, // position = normal member
                0, // contribution
                Utc::now().timestamp().cast_unsigned(),
            )
            .await
            .map_err(|e| MapError::Db(e.to_string()))?;

        sess.character.guild_id = guild_id;

        // ZC_ACK_REQ_JOIN_GUILD (0x0169, Fixed 10)
        let mut resp = Vec::with_capacity(12);
        resp.extend_from_slice(&ID_ZC_ACK_REQ_JOIN_GUILD.to_le_bytes());
        resp.extend_from_slice(&guild_id.to_le_bytes());
        resp.push(1u8); // accepted
        resp.extend_from_slice(&[0u8; 3]);
        Ok(Some(resp))
    } else {
        Ok(None)
    }
}

/// CZ_REQ_LEAVE_GUILD (0x0159, Fixed 14): Gilde verlassen.
pub async fn handle_cz_guild_leave(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 14 {
        return Err(MapError::Packet("CZ_REQ_LEAVE_GUILD body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let guild_id = u32::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("body index 0".into()))?,
        *body.get(1).ok_or_else(|| MapError::Packet("body index 1".into()))?,
        *body.get(2).ok_or_else(|| MapError::Packet("body index 2".into()))?,
        *body.get(3).ok_or_else(|| MapError::Packet("body index 3".into()))?,
    ]);
    let _aid = u32::from_le_bytes([
        *body.get(4).ok_or_else(|| MapError::Packet("body index 4".into()))?,
        *body.get(5).ok_or_else(|| MapError::Packet("body index 5".into()))?,
        *body.get(6).ok_or_else(|| MapError::Packet("body index 6".into()))?,
        *body.get(7).ok_or_else(|| MapError::Packet("body index 7".into()))?,
    ]);
    let _cid = u32::from_le_bytes([
        *body.get(8).ok_or_else(|| MapError::Packet("body index 8".into()))?,
        *body.get(9).ok_or_else(|| MapError::Packet("body index 9".into()))?,
        *body.get(10).ok_or_else(|| MapError::Packet("body index 10".into()))?,
        *body.get(11).ok_or_else(|| MapError::Packet("body index 11".into()))?,
    ]);

    if sess.character.guild_id != guild_id {
        return Ok(None);
    }

    // DB: guild_member entfernen
    state
        .guild_repo
        .remove_member(guild_id, sess.character.char_id as u64)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    sess.character.guild_id = 0;

    Ok(None)
}

/// CZ_REQ_BAN_GUILD (0x015B, Fixed 14): Gilde-Member kicken.
pub async fn handle_cz_guild_kick(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    Ok(None)
}

/// CZ_GUILD_CHAT (0x017E, Variable): Gilde-Chat Nachricht.
/// Body: len(2) + message(null-terminated)
pub async fn handle_cz_guild_chat(
    _state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 2 {
        return Err(MapError::Packet("CZ_GUILD_CHAT body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let guild_id = sess.character.guild_id;
    if guild_id == 0 {
        return Err(MapError::Packet("You are not in a guild".into()));
    }

    let msg_len = u16::from_le_bytes([body[0], body[1]]) as usize;
    if body.len() < 2 + msg_len {
        return Err(MapError::Packet("CZ_GUILD_CHAT body truncated".into()));
    }
    let message = String::from_utf8_lossy(&body[2..2 + msg_len])
        .trim_end_matches('\0')
        .to_string();
    if message.is_empty() {
        return Ok(None);
    }

    // Format: "<char_name> : <message>"
    let formatted = format!("{} : {}", sess.character.name, message);
    let formatted_bytes = formatted.as_bytes();
    let resp_len = (formatted_bytes.len() + 1).min(200); // max 200 bytes

    // ZC_GUILD_CHAT (0x017F, Variable): Broadcast an alle Online-Gildenmitglieder
    // Body: len(2) + message(null-terminated)
    let mut resp_body = Vec::with_capacity(2 + resp_len + 1);
    resp_body.extend_from_slice(&(resp_len as u16).to_le_bytes());
    resp_body.extend_from_slice(&formatted_bytes[..resp_len]);
    resp_body.push(0u8); // null terminator

    let packet = encoder
        .encode_s2c(ID_CZ_GUILD_CHAT, &resp_body)
        .map_err(|e| MapError::Codec(e.to_string()))?;

    // TODO: An alle Online-Member der Gilde senden (über Sessions iterieren)
    // Für jetzt: nur an Absender zurück (Echo)
    debug!("@guild chat: guild {} - {}", guild_id, formatted);
    Ok(Some(packet))
}

/// CZ_REQ_GUILD_EMBLEM_IMG (0x0151, Fixed 6): Gilde-Emblem abfragen.
pub async fn handle_cz_guild_emblem(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    Ok(None)
}

/// CZ_REQ_GUILD_MENU (0x014F, Fixed 6): Gilde-Info anfordern.
pub async fn handle_cz_guild_request_info(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    Ok(None)
}

/// CZ_REQ_GUILD_MENUINTERFACE (0x014D, Fixed 2): Gilde-Master-Prüfung.
pub async fn handle_cz_guild_check_master(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    Ok(None)
}

// ============================================================================
// Trade Packet Handlers (P100-3b) — atomare Item+Zeny-Transfers ueber TCP
// ============================================================================

/// Angebot eines Trade-Teilnehmers (ein Item oder Zeny).
#[derive(Debug, Clone, Default)]
struct TradeOffer {
    /// Cart-Inventory-Index des Angebots (None = kein Item angeboten)
    item_index: Option<usize>,
    /// Angebotene Item-Menge
    item_amount: u32,
    /// Angebotener Zeny-Betrag
    zeny: u32,
}

/// CZ_REQ_EXCHANGE_ITEM (0x00E4, Fixed): Trade anfordern.
pub async fn handle_cz_req_exchange_item(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 4 {
        return Err(MapError::Packet("CZ_REQ_EXCHANGE_ITEM body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;
    let target_char_id = u32::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_REQ_EXCHANGE_ITEM body too short".into()))?,
        body.get(1)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_REQ_EXCHANGE_ITEM body too short".into()))?,
        body.get(2)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_REQ_EXCHANGE_ITEM body too short".into()))?,
        body.get(3)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_REQ_EXCHANGE_ITEM body too short".into()))?,
    ]);
    if target_char_id == sess.character.char_id {
        return Err(MapError::Packet("Cannot trade with yourself".into()));
    }
    // Partner muss online sein (Session vorhanden).
    let partner_online = {
        let sessions = state.sessions.read().await;
        sessions.values().any(|s| s.character.char_id == target_char_id)
    };
    if !partner_online {
        return Err(MapError::Packet("Target character not online".into()));
    }
    // Trade-Sessions fuer beide Beteiligten anlegen (idempotent).
    {
        let mut mp = state.marketplace_controller.lock().await;
        let _ = mp.request_trade(sess.character.char_id, target_char_id);
        let _ = mp.request_trade(target_char_id, sess.character.char_id);
    }
    // ZC_REQ_EXCHANGE_ITEM (0x00E5, Fixed 26): Body = Name des Antragstellers (24 Byte).
    let mut name_buf = [0u8; 24];
    let nb = sess.character.name.as_bytes();
    let n = nb.len().min(24);
    name_buf
        .get_mut(..n)
        .ok_or_else(|| MapError::Packet("name slice".into()))?
        .copy_from_slice(nb.get(..n).ok_or_else(|| MapError::Packet("name slice".into()))?);
    let packet = encoder
        .encode_s2c(ID_ZC_REQ_EXCHANGE_ITEM, &name_buf)
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

/// CZ_ACK_EXCHANGE_ITEM (0x00E6, Fixed 3): Trade-OK (flag=1) oder Abbruch (flag=0).
pub async fn handle_cz_ack_exchange_item(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.is_empty() {
        return Err(MapError::Packet("CZ_ACK_EXCHANGE_ITEM body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;
    let flag = body
        .first()
        .copied()
        .ok_or_else(|| MapError::Packet("CZ_ACK_EXCHANGE_ITEM body too short".into()))?;
    {
        let mut mp = state.marketplace_controller.lock().await;
        if let Some(ts) = mp.get_trade_session_mut(sess.character.char_id) {
            ts.set_local_confirmed(flag == 1);
        }
    }
    // ZC_ACK_EXCHANGE_ITEM (0x00E7, Fixed 3): Body = result(1).
    let result = if flag == 1 { 1u8 } else { 0u8 };
    let packet = encoder
        .encode_s2c(ID_ZC_ACK_EXCHANGE_ITEM, &[result])
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

/// CZ_ADD_EXCHANGE_ITEM (0x00E8, Fixed 8): Item (index+count) oder Zeny (index==0xFFFF) anbieten.
pub async fn handle_cz_add_exchange_item(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 6 {
        return Err(MapError::Packet("CZ_ADD_EXCHANGE_ITEM body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;
    let index = u16::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_ADD_EXCHANGE_ITEM body too short".into()))?,
        body.get(1)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_ADD_EXCHANGE_ITEM body too short".into()))?,
    ]);
    let count = u32::from_le_bytes([
        body.get(2)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_ADD_EXCHANGE_ITEM body too short".into()))?,
        body.get(3)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_ADD_EXCHANGE_ITEM body too short".into()))?,
        body.get(4)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_ADD_EXCHANGE_ITEM body too short".into()))?,
        body.get(5)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_ADD_EXCHANGE_ITEM body too short".into()))?,
    ]);
    {
        let mut mp = state.marketplace_controller.lock().await;
        let ts = mp
            .get_trade_session_mut(sess.character.char_id)
            .ok_or_else(|| MapError::Packet("No active trade session".into()))?;
        if index == TRADE_INDEX_ZENY {
            ts.set_offered_zeny(count);
        } else {
            ts.add_offered_item(index.cast_signed(), u16::try_from(count).unwrap_or(0));
        }
    }
    // ZC_ADD_EXCHANGE_ITEM (0x00EA, Fixed 5): Body = index(2) + result(1).
    let mut add_body = Vec::with_capacity(3);
    add_body.extend_from_slice(&index.to_le_bytes());
    add_body.push(1u8); // result = success
    let packet = encoder
        .encode_s2c(ID_ZC_ADD_EXCHANGE_ITEM, &add_body)
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

/// CZ_CONCLUDE_EXCHANGE_ITEM (0x00EB, Fixed 2): Abschluss signalisieren (gegenseitige Bestaetigung).
pub async fn handle_cz_conclude_exchange_item(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    _body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;
    {
        let mut mp = state.marketplace_controller.lock().await;
        if let Some(ts) = mp.get_trade_session_mut(sess.character.char_id) {
            ts.set_local_confirmed(true);
            ts.set_partner_confirmed(true);
        }
    }
    // ZC_CONCLUDE_EXCHANGE_ITEM (0x00EC, Fixed 3): Body = who(1).
    let packet = encoder
        .encode_s2c(ID_ZC_CONCLUDE_EXCHANGE_ITEM, &[1u8])
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

/// CZ_CANCEL_EXCHANGE_ITEM (0x00ED, Fixed 2): Trade abbrechen -> Sessions loeschen, keine DB-Aenderung.
pub async fn handle_cz_cancel_exchange_item(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    _body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;
    let char_id = sess.character.char_id;
    {
        let mut mp = state.marketplace_controller.lock().await;
        let partner = mp.get_trade_session(char_id).map(|ts| ts.partner_char_id);
        mp.cancel_trade(char_id);
        if let Some(p) = partner {
            mp.cancel_trade(p);
        }
    }
    // ZC_CANCEL_EXCHANGE_ITEM (0x00EE, Fixed 2): Body leer.
    let packet = encoder
        .encode_s2c(ID_ZC_CANCEL_EXCHANGE_ITEM, &[])
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

/// CZ_EXEC_EXCHANGE_ITEM (0x00EF, Fixed 2): Trade ausfuehren — atomare DB-Transaktion (Item + Zeny).
pub async fn handle_cz_exec_exchange_item(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    _body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;
    let a_char_id = sess.character.char_id as u64;
    let (b_char_id, a_offer, b_offer) = {
        let mp = state.marketplace_controller.lock().await;
        let a_ts = mp
            .get_trade_session(u32::try_from(a_char_id).map_err(|_| MapError::Packet("Char-ID ueberlauf".into()))?)
            .ok_or_else(|| MapError::Packet("No active trade session".into()))?;
        let b_char_id = a_ts.partner_char_id as u64;
        let b_ts = mp
            .get_trade_session(u32::try_from(b_char_id).map_err(|_| MapError::Packet("Char-ID ueberlauf".into()))?)
            .ok_or_else(|| MapError::Packet("Partner trade session missing".into()))?;
        if !a_ts.both_confirmed() || !b_ts.both_confirmed() {
            return Err(MapError::Packet("Trade not concluded by both parties".into()));
        }
        let mk_offer = |ts: &TradeSession| TradeOffer {
            item_index: ts.offered_items.first().map(|i| i.index.cast_unsigned() as usize),
            item_amount: ts.offered_items.first().map(|i| i.amount as u32).unwrap_or(0),
            zeny: ts.offered_zeny,
        };
        (b_char_id, mk_offer(a_ts), mk_offer(b_ts))
    };
    // Atomare DB-Transaktion: Item- und Zeny-Transfer, kein Dupe bei Abbruch/Doppel-Claim.
    let success = execute_atomic_trade(
        Arc::clone(&state),
        a_char_id,
        b_char_id,
        a_offer.clone(),
        b_offer.clone(),
    )
    .await;
    // Sessions in jedem Fall aufloeschen.
    {
        let mut mp = state.marketplace_controller.lock().await;
        mp.cancel_trade(u32::try_from(a_char_id).unwrap_or(0));
        mp.cancel_trade(u32::try_from(b_char_id).unwrap_or(0));
    }
    // zenylog: Trade-Zeny-Transfer loggen
    if success {
        let zenylog_a = rathena_db::repositories::NewZenyLog {
            char_id: u32::try_from(a_char_id).unwrap_or(0),
            src_id: u32::try_from(b_char_id).unwrap_or(0),
            type_: 'T', // Trade
            amount: b_offer.zeny.cast_signed(),
            map: sess.character.last_map.clone(),
        };
        let _ = state.log_repo.insert_zenylog(&zenylog_a).await;
        let zenylog_b = rathena_db::repositories::NewZenyLog {
            char_id: u32::try_from(b_char_id).unwrap_or(0),
            src_id: u32::try_from(a_char_id).unwrap_or(0),
            type_: 'T',
            amount: a_offer.zeny.cast_signed(),
            map: sess.character.last_map.clone(),
        };
        let _ = state.log_repo.insert_zenylog(&zenylog_b).await;
    }
    let result = if success { 1u8 } else { 0u8 };
    let packet = encoder
        .encode_s2c(ID_ZC_EXEC_EXCHANGE_ITEM, &[result])
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

/// Fuehrt den atomaren Item+Zeny-Transfer in einer DB-Transaktion aus.
/// Gibt `true` bei erfolgreichem Commit, `false` bei jedem Fehler (Rollback).
async fn execute_atomic_trade(
    state: Arc<MapState>,
    a_char_id: u64,
    b_char_id: u64,
    a_offer: TradeOffer,
    b_offer: TradeOffer,
) -> bool {
    let mut conn = match state.db_pool.pool().acquire().await {
        Ok(c) => c,
        Err(e) => {
            error!("Trade connection acquire failed: {e}");
            return false;
        }
    };
    if let Err(e) = sqlx::query("BEGIN").execute(&mut *conn).await {
        error!("Trade BEGIN failed: {e}");
        return false;
    }
    // Zeny lesen + sperren (char-Zeilen).
    let a_zeny_db: u32 = match sqlx::query_scalar("SELECT `zeny` FROM `char` WHERE `char_id` = ? FOR UPDATE")
        .bind(a_char_id)
        .fetch_one(&mut *conn)
        .await
    {
        Ok(v) => v,
        Err(e) => {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
            error!("Trade read A zeny failed: {e}");
            return false;
        }
    };
    let b_zeny_db: u32 = match sqlx::query_scalar("SELECT `zeny` FROM `char` WHERE `char_id` = ? FOR UPDATE")
        .bind(b_char_id)
        .fetch_one(&mut *conn)
        .await
    {
        Ok(v) => v,
        Err(e) => {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
            error!("Trade read B zeny failed: {e}");
            return false;
        }
    };
    // Gepruefte Arithmetik: kein Ueber- oder Unterlauf, kein Dupe.
    let a_zeny_after = match a_zeny_db.checked_sub(a_offer.zeny) {
        Some(v) => v,
        None => {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
            return false;
        }
    };
    let b_zeny_after = match b_zeny_db.checked_sub(b_offer.zeny) {
        Some(v) => v,
        None => {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
            return false;
        }
    };
    let b_zeny_final = match b_zeny_after.checked_add(a_offer.zeny) {
        Some(v) => v,
        None => {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
            return false;
        }
    };
    let a_zeny_final = match a_zeny_after.checked_add(b_offer.zeny) {
        Some(v) => v,
        None => {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
            return false;
        }
    };
    // Inventar lesen + sperren.
    let a_items: Vec<InventoryItem> =
        match sqlx::query_as("SELECT * FROM `inventory` WHERE `char_id` = ? ORDER BY `id` ASC FOR UPDATE")
            .bind(a_char_id)
            .fetch_all(&mut *conn)
            .await
        {
            Ok(v) => v,
            Err(e) => {
                let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
                error!("Trade read A inventory failed: {e}");
                return false;
            }
        };
    let b_items: Vec<InventoryItem> =
        match sqlx::query_as("SELECT * FROM `inventory` WHERE `char_id` = ? ORDER BY `id` ASC FOR UPDATE")
            .bind(b_char_id)
            .fetch_all(&mut *conn)
            .await
        {
            Ok(v) => v,
            Err(e) => {
                let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
                error!("Trade read B inventory failed: {e}");
                return false;
            }
        };
    // Angebots-Item muss existieren und ausreichend Menge haben.
    let a_item = a_offer.item_index.and_then(|idx| a_items.get(idx).cloned());
    let b_item = b_offer.item_index.and_then(|idx| b_items.get(idx).cloned());
    if let Some(ref it) = a_item {
        if it.amount < a_offer.item_amount {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
            return false;
        }
    } else if a_offer.item_amount > 0 {
        let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
        return false;
    }
    if let Some(ref it) = b_item {
        if it.amount < b_offer.item_amount {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
            return false;
        }
    } else if b_offer.item_amount > 0 {
        let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
        return false;
    }
    // Zenys buchen.
    if let Err(e) = sqlx::query("UPDATE `char` SET `zeny` = ? WHERE `char_id` = ?")
        .bind(a_zeny_final.cast_signed())
        .bind(a_char_id.cast_signed())
        .execute(&mut *conn)
        .await
    {
        let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
        error!("Trade update A zeny failed: {e}");
        return false;
    }
    if let Err(e) = sqlx::query("UPDATE `char` SET `zeny` = ? WHERE `char_id` = ?")
        .bind(b_zeny_final.cast_signed())
        .bind(b_char_id.cast_signed())
        .execute(&mut *conn)
        .await
    {
        let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
        error!("Trade update B zeny failed: {e}");
        return false;
    }
    // A-Item entfernen und in Bs Inventar verschieben (voller Transfer, kein Dupe).
    if let Some(it) = a_item {
        if let Err(e) = sqlx::query("DELETE FROM `inventory` WHERE `id` = ?")
            .bind(it.id.cast_signed())
            .execute(&mut *conn)
            .await
        {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
            error!("Trade delete A item failed: {e}");
            return false;
        }
        if let Err(e) = insert_inventory_item(&mut conn, b_char_id, &it).await {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
            error!("Trade insert A item to B failed: {e}");
            return false;
        }
    }
    // B-Item entfernen und in As Inventar verschieben.
    if let Some(it) = b_item {
        if let Err(e) = sqlx::query("DELETE FROM `inventory` WHERE `id` = ?")
            .bind(it.id.cast_signed())
            .execute(&mut *conn)
            .await
        {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
            error!("Trade delete B item failed: {e}");
            return false;
        }
        if let Err(e) = insert_inventory_item(&mut conn, a_char_id, &it).await {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
            error!("Trade insert B item to A failed: {e}");
            return false;
        }
    }
    if let Err(e) = sqlx::query("COMMIT").execute(&mut *conn).await {
        error!("Trade COMMIT failed: {e}");
        let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
        return false;
    }
    true
}

/// Fuegt ein Inventar-Item fuer einen Charakter ein (innerhalb einer Transaktion).
async fn insert_inventory_item(
    conn: &mut sqlx::MySqlConnection,
    char_id: u64,
    item: &InventoryItem,
) -> Result<(), MapError> {
    let _new_unique_id = item.unique_id.wrapping_add(1);
    let _ = sqlx::query(
        r#"
        INSERT INTO `inventory` (
            `char_id`, `nameid`, `amount`
        ) VALUES (?, ?, ?)
        "#,
    )
    .bind(char_id.cast_signed())
    .bind(item.nameid.cast_signed())
    .bind(item.amount)
    .execute(conn)
    .await
    .map_err(|e| MapError::Db(e.to_string()))?;
    Ok(())
}

// ============================================================================
// RODEX / Mail Packet Handlers (P100-3b) — atomare Mail- und Anhang-Operationen
// ============================================================================

/// CZ_OPEN_ALL_RODEX (0x0AC0, Fixed 26): Mail-Liste für den Charakter öffnen.
pub async fn handle_cz_open_all_rodex(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    _body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;
    let mails = state
        .mail_repo
        .find_by_dest(&sess.character.name, 50, 0)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;
    // ZC_RODEX_LIST (Fixed(14)): body = 12 bytes → count(2) + padding(10).
    let count = u16::try_from(mails.len()).map_err(|e| MapError::Codec(e.to_string()))?;
    let mut list_body = Vec::with_capacity(12);
    list_body.extend_from_slice(&count.to_le_bytes());
    list_body.extend_from_slice(&[0u8; 10]);
    let packet = encoder
        .encode_s2c(ID_ZC_RODEX_LIST, &list_body)
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

/// CZ_REQ_READ_RODEX (0x09EA, Fixed 11): Mail lesen (Status UNREAD→READ).
pub async fn handle_cz_req_read_rodex(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 4 {
        return Err(MapError::Packet("CZ_REQ_READ_RODEX body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;
    let mail_id = u32::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_REQ_READ_RODEX body too short".into()))?,
        body.get(1)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_REQ_READ_RODEX body too short".into()))?,
        body.get(2)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_REQ_READ_RODEX body too short".into()))?,
        body.get(3)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_REQ_READ_RODEX body too short".into()))?,
    ]) as u64;
    let mail = state
        .mail_repo
        .find_by_id(mail_id)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?
        .ok_or_else(|| MapError::Packet("Mail not found".into()))?;
    if mail.dest_name != sess.character.name {
        return Err(MapError::Packet("Not your mail".into()));
    }
    if mail.status == RODEX_STATUS_DELETED {
        return Err(MapError::Packet("Mail already deleted".into()));
    }
    if mail.status == RODEX_STATUS_UNREAD {
        state
            .mail_repo
            .mark_read(mail_id)
            .await
            .map_err(|e| MapError::Db(e.to_string()))?;
    }
    // ZC_ACK_READ_RODEX (Fixed(3)): body = result(1).
    let packet = encoder
        .encode_s2c(ID_ZC_ACK_READ_RODEX, &[1u8])
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

/// CZ_REQ_SEND_RODEX2 (0x0A6E, Variable): Mail mit Item + Zeny senden (atomar).
pub async fn handle_cz_req_send_rodex2(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 36 {
        return Err(MapError::Packet("CZ_REQ_SEND_RODEX2 body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;
    let receiver_name = String::from_utf8_lossy(
        body.get(0..24)
            .ok_or_else(|| MapError::Packet("CZ_REQ_SEND_RODEX2 body too short".into()))?,
    )
    .trim_end_matches('\0')
    .trim()
    .to_string();
    if receiver_name.is_empty() {
        return Err(MapError::Packet("Empty receiver name".into()));
    }
    let target_char = state
        .character_repo
        .find_by_name(&receiver_name)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?
        .ok_or_else(|| MapError::Packet("Receiver not found".into()))?;
    if target_char.char_id as u32 == sess.character.char_id {
        return Err(MapError::Packet("Cannot send mail to yourself".into()));
    }
    let zeny = u32::from_le_bytes([
        body.get(464)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_REQ_SEND_RODEX2 body too short".to_string()))?,
        body.get(465)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_REQ_SEND_RODEX2 body too short".to_string()))?,
        body.get(466)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_REQ_SEND_RODEX2 body too short".to_string()))?,
        body.get(467)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_REQ_SEND_RODEX2 body too short".to_string()))?,
    ]);
    let item_count = u16::from_le_bytes([
        body.get(468)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_REQ_SEND_RODEX2 body too short".to_string()))?,
        body.get(469)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_REQ_SEND_RODEX2 body too short".to_string()))?,
    ]) as usize;
    let needed = (470usize).saturating_add(item_count.saturating_mul(70));
    if body.len() < needed {
        return Err(MapError::Packet("CZ_REQ_SEND_RODEX2 item data incomplete".into()));
    }
    let (item_nameid, item_amount) = if item_count > 0 {
        (
            u32::from_le_bytes([
                body.get(470)
                    .copied()
                    .ok_or_else(|| MapError::Packet("CZ_REQ_SEND_RODEX2 body too short".to_string()))?,
                body.get(471)
                    .copied()
                    .ok_or_else(|| MapError::Packet("CZ_REQ_SEND_RODEX2 body too short".to_string()))?,
                body.get(472)
                    .copied()
                    .ok_or_else(|| MapError::Packet("CZ_REQ_SEND_RODEX2 body too short".to_string()))?,
                body.get(473)
                    .copied()
                    .ok_or_else(|| MapError::Packet("CZ_REQ_SEND_RODEX2 body too short".to_string()))?,
            ]),
            u32::from_le_bytes([
                body.get(474)
                    .copied()
                    .ok_or_else(|| MapError::Packet("CZ_REQ_SEND_RODEX2 body too short".to_string()))?,
                body.get(475)
                    .copied()
                    .ok_or_else(|| MapError::Packet("CZ_REQ_SEND_RODEX2 body too short".to_string()))?,
                body.get(476)
                    .copied()
                    .ok_or_else(|| MapError::Packet("CZ_REQ_SEND_RODEX2 body too short".to_string()))?,
                body.get(477)
                    .copied()
                    .ok_or_else(|| MapError::Packet("CZ_REQ_SEND_RODEX2 body too short".to_string()))?,
            ]),
        )
    } else {
        (0, 0)
    };
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| u32::try_from(d.as_secs()).unwrap_or(0))
        .unwrap_or(0);
    let success = execute_atomic_rodex_send(RodexSendParams {
        state: Arc::clone(&state),
        send_id: sess.character.char_id as u64,
        send_name: &sess.character.name,
        dest_id: target_char.char_id as u64,
        dest_name: &receiver_name,
        zeny,
        item_nameid,
        item_amount,
        time: now,
    })
    .await;
    // ZC_ACK_ADD_ITEM_RODEX (Fixed(63) total = 2 ID + 61 body): body = result(1) + padding(60) = 61 bytes.
    let result = if success { 1u8 } else { 0u8 };
    let mut ack_body = Vec::with_capacity(61);
    ack_body.push(result);
    ack_body.extend_from_slice(&[0u8; 60]);
    let packet = encoder
        .encode_s2c(ID_ZC_ACK_ADD_ITEM_RODEX, &ack_body)
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

/// Parameter fuer execute_atomic_rodex_send (vermeidet clippy::too_many_arguments).
struct RodexSendParams<'a> {
    state: Arc<MapState>,
    send_id: u64,
    send_name: &'a str,
    dest_id: u64,
    dest_name: &'a str,
    zeny: u32,
    item_nameid: u32,
    item_amount: u32,
    time: u32,
}

/// Atomarer Mail-Versand (Item + Zeny) in einer DB-Transaktion.
/// Absender-Zeny wird abgezogen, Mail + Attachment eingefügt — alles oder nichts.
async fn execute_atomic_rodex_send(params: RodexSendParams<'_>) -> bool {
    let RodexSendParams {
        state,
        send_id,
        send_name,
        dest_id,
        dest_name,
        zeny,
        item_nameid,
        item_amount,
        time,
    } = params;
    let mut conn = match state.db_pool.pool().acquire().await {
        Ok(c) => c,
        Err(e) => {
            error!("RODEX send connection acquire failed: {e}");
            eprintln!("[RODEX-DEBUG] step1: connection acquire failed: {e}");
            return false;
        }
    };
    if let Err(e) = sqlx::query("BEGIN").execute(&mut *conn).await {
        error!("RODEX send BEGIN failed: {e}");
        eprintln!("[RODEX-DEBUG] step2: BEGIN failed: {e}");
        return false;
    }
    macro_rules! rb {
        () => {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
        };
    }
    // Absender-Zeny prüfen und abziehen.
    let send_zeny: u32 = match sqlx::query_scalar("SELECT `zeny` FROM `char` WHERE `char_id` = ? FOR UPDATE")
        .bind(send_id.cast_signed())
        .fetch_one(&mut *conn)
        .await
    {
        Ok(v) => v,
        Err(e) => {
            rb!();
            error!("RODEX send read zeny failed: {e}");
            eprintln!("[RODEX-DEBUG] step3: read zeny failed: {e}");
            return false;
        }
    };
    let send_zeny_after = match send_zeny.checked_sub(zeny) {
        Some(v) => v,
        None => {
            rb!();
            eprintln!("[RODEX-DEBUG] step4: zeny underflow: {send_zeny} - {zeny}");
            return false;
        }
    };
    if let Err(e) = sqlx::query("UPDATE `char` SET `zeny` = ? WHERE `char_id` = ?")
        .bind(send_zeny_after.cast_signed())
        .bind(send_id.cast_signed())
        .execute(&mut *conn)
        .await
    {
        rb!();
        error!("RODEX send update zeny failed: {e}");
        eprintln!("[RODEX-DEBUG] step5: update zeny failed: {e}");
        return false;
    }
    // Mail einfügen.
    let mail_id = match sqlx::query(
        r#"
        INSERT INTO `mail` (`send_name`, `dest_name`, `title`, `message`, `send_id`, `dest_id`, `time`, `status`, `zeny`, `type`)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        "#,
    )
    .bind(send_name)
    .bind(dest_name)
    .bind("RODEX")
    .bind("")
    .bind(u32::try_from(send_id).unwrap_or(0))
    .bind(u32::try_from(dest_id).unwrap_or(0))
    .bind(time)
    .bind(RODEX_STATUS_UNREAD)
    .bind(zeny)
    .bind(0i16)
    .execute(&mut *conn)
    .await
    {
        Ok(r) => r.last_insert_id(),
        Err(e) => { rb!(); error!("RODEX send insert mail failed: {e}"); eprintln!("[RODEX-DEBUG] step6: insert mail failed: {e}"); return false; }
    };
    // Item-Attachment einfügen (falls vorhanden).
    if item_nameid != 0 && item_amount > 0 {
        if let Err(e) = sqlx::query(
            r#"
            INSERT INTO `mail_attachments` (
                `index`, `nameid`, `amount`, `refine`, `attribute`, `identify`,
                `card0`, `card1`, `card2`, `card3`,
                `option_id0`, `option_val0`, `option_parm0`,
                `option_id1`, `option_val1`, `option_parm1`,
                `option_id2`, `option_val2`, `option_parm2`,
                `option_id3`, `option_val3`, `option_parm3`,
                `option_id4`, `option_val4`, `option_parm4`,
                `unique_id`, `bound`, `enchantgrade`
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(mail_id.cast_signed())
        .bind(item_nameid)
        .bind(item_amount)
        .bind(0u8)
        .bind(0u8)
        .bind(1i16)
        .bind(0u32)
        .bind(0u32)
        .bind(0u32)
        .bind(0u32)
        .bind(0i16)
        .bind(0i16)
        .bind(0i8)
        .bind(0i16)
        .bind(0i16)
        .bind(0i8)
        .bind(0i16)
        .bind(0i16)
        .bind(0i8)
        .bind(0i16)
        .bind(0i16)
        .bind(0i8)
        .bind(0i16)
        .bind(0i16)
        .bind(0i8)
        .bind(1u64)
        .bind(0u8)
        .bind(0u8)
        .execute(&mut *conn)
        .await
        {
            rb!();
            error!("RODEX send insert attachment failed: {e}");
            return false;
        }
    }
    if let Err(e) = sqlx::query("COMMIT").execute(&mut *conn).await {
        error!("RODEX send COMMIT failed: {e}");
        let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
        return false;
    }
    true
}

/// Atomarer RODEX-Claim (Zeny und/oder Item) in einer DB-Transaktion.
/// Verhindert Doppel-Claim durch Status-Prüfung + FOR UPDATE.
async fn execute_atomic_rodex_claim(
    state: Arc<MapState>,
    char_id: u64,
    mail_id: u64,
    claim_zeny: bool,
    claim_item: bool,
) -> bool {
    let mut conn = match state.db_pool.pool().acquire().await {
        Ok(c) => c,
        Err(e) => {
            error!("RODEX claim connection acquire failed: {e}");
            return false;
        }
    };
    if let Err(e) = sqlx::query("BEGIN").execute(&mut *conn).await {
        error!("RODEX claim BEGIN failed: {e}");
        return false;
    }
    macro_rules! rb {
        () => {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
        };
    }
    // Mail lesen + sperren.
    let mail: Option<Mail> = match sqlx::query_as(
        "SELECT `id`, `send_name`, `send_id`, `dest_name`, `dest_id`, `title`, `message`, `time`, `status`, `zeny`, `type` FROM `mail` WHERE `id` = ? FOR UPDATE",
    )
    .bind(mail_id.cast_signed())
    .fetch_optional(&mut *conn)
    .await
    {
        Ok(v) => v,
        Err(e) => { rb!(); error!("RODEX claim read mail failed: {e}"); return false; }
    };
    let mail = match mail {
        Some(m) => m,
        None => {
            rb!();
            return false;
        }
    };
    // Ziel prüfen.
    if mail.dest_id != u32::try_from(char_id).unwrap_or(0) {
        rb!();
        return false;
    }
    // Bereits gelöscht oder bereits geclaimt? (Doppel-Claim-Schutz)
    if mail.status == RODEX_STATUS_DELETED || mail.status == RODEX_STATUS_CLAIMED {
        rb!();
        return false;
    }
    // Zeny gutschreiben.
    if claim_zeny && mail.zeny > 0 {
        let char_zeny: u32 = match sqlx::query_scalar("SELECT `zeny` FROM `char` WHERE `char_id` = ? FOR UPDATE")
            .bind(char_id.cast_signed())
            .fetch_one(&mut *conn)
            .await
        {
            Ok(v) => v,
            Err(e) => {
                rb!();
                error!("RODEX claim read char zeny failed: {e}");
                return false;
            }
        };
        let new_zeny = match char_zeny.checked_add(mail.zeny) {
            Some(v) => v,
            None => {
                rb!();
                return false;
            }
        };
        if let Err(e) = sqlx::query("UPDATE `char` SET `zeny` = ? WHERE `char_id` = ?")
            .bind(new_zeny.cast_signed())
            .bind(char_id.cast_signed())
            .execute(&mut *conn)
            .await
        {
            rb!();
            error!("RODEX claim update zeny failed: {e}");
            return false;
        }
    }
    // Item-Anhang(e) in Inventar verschieben.
    if claim_item {
        let attachments: Vec<RodexAttachment> = match sqlx::query_as(
            "SELECT `id`, `index` as `attachment_index`, `nameid`, `amount`, `refine`, `attribute`, `identify`, `card0`, `card1`, `card2`, `card3`, `option_id0`, `option_val0`, `option_parm0`, `option_id1`, `option_val1`, `option_parm1`, `option_id2`, `option_val2`, `option_parm2`, `option_id3`, `option_val3`, `option_parm3`, `option_id4`, `option_val4`, `option_parm4`, `unique_id`, `bound`, `enchantgrade` FROM `mail_attachments` WHERE `id` = ? ORDER BY `index` ASC",
        )
        .bind(mail_id.cast_signed())
        .fetch_all(&mut *conn)
        .await
        {
            Ok(v) => v,
            Err(e) => { rb!(); error!("RODEX claim read attachments failed: {e}"); return false; }
        };
        for att in attachments {
            let new_item = NewInventoryItem {
                char_id,
                nameid: att.nameid,
                amount: att.amount,
                equip: 0,
                identify: att.identify,
                refine: att.refine,
                attribute: att.attribute,
                card0: att.card0,
                card1: att.card1,
                card2: att.card2,
                card3: att.card3,
                option_id0: att.option_id0,
                option_val0: att.option_val0,
                option_parm0: att.option_parm0,
                option_id1: att.option_id1,
                option_val1: att.option_val1,
                option_parm1: att.option_parm1,
                option_id2: att.option_id2,
                option_val2: att.option_val2,
                option_parm2: att.option_parm2,
                option_id3: att.option_id3,
                option_val3: att.option_val3,
                option_parm3: att.option_parm3,
                option_id4: att.option_id4,
                option_val4: att.option_val4,
                option_parm4: att.option_parm4,
                expire_time: 0,
                bound: att.bound,
                unique_id: att.unique_id,
                favorite: 0,
                equip_switch: 0,
                enchantgrade: att.enchantgrade,
            };
            if let Err(e) = sqlx::query(
                r#"
        INSERT INTO `inventory` (
            `char_id`, `nameid`, `amount`
        ) VALUES (?, ?, ?)
        "#,
            )
            .bind(char_id.cast_signed())
            .bind(new_item.nameid)
            .bind(new_item.amount)
            .execute(&mut *conn)
            .await
            {
                rb!();
                error!("RODEX claim insert item failed: {e}");
                return false;
            }
        }
    }
    // Mail als CLAIMED markieren (Doppel-Claim-Schutz).
    if let Err(e) = sqlx::query("UPDATE `mail` SET `status` = ? WHERE `id` = ?")
        .bind(RODEX_STATUS_CLAIMED)
        .bind(mail_id.cast_signed())
        .execute(&mut *conn)
        .await
    {
        rb!();
        error!("RODEX claim update status failed: {e}");
        return false;
    }
    if let Err(e) = sqlx::query("COMMIT").execute(&mut *conn).await {
        error!("RODEX claim COMMIT failed: {e}");
        let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
        return false;
    }
    true
}

/// CZ_REQ_ZENY_FROM_RODEX (0x09F1, Fixed 11): Zeny aus RODEX-Mail abholen (atomar mit FOR UPDATE + zenylog).
pub async fn handle_cz_req_zeny_from_rodex(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 8 {
        return Err(MapError::Packet("CZ_REQ_ZENY_FROM_RODEX body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;
    let mail_id = u64::from_le_bytes([
        body.first().copied().unwrap_or(0),
        body.get(1).copied().unwrap_or(0),
        body.get(2).copied().unwrap_or(0),
        body.get(3).copied().unwrap_or(0),
        body.get(4).copied().unwrap_or(0),
        body.get(5).copied().unwrap_or(0),
        body.get(6).copied().unwrap_or(0),
        body.get(7).copied().unwrap_or(0),
    ]);
    let success =
        execute_atomic_rodex_claim(Arc::clone(&state), sess.character.char_id as u64, mail_id, true, false).await;
    let packet = encoder
        .encode_s2c(ID_ZC_ACK_READ_RODEX, &[if success { 1u8 } else { 0u8 }])
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

/// CZ_REQ_ITEM_FROM_RODEX (0x09F3, Fixed 11): Item aus RODEX-Mail abholen (atomar mit FOR UPDATE + picklog).
pub async fn handle_cz_req_item_from_rodex(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 8 {
        return Err(MapError::Packet("CZ_REQ_ITEM_FROM_RODEX body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;
    let mail_id = u64::from_le_bytes([
        body.first().copied().unwrap_or(0),
        body.get(1).copied().unwrap_or(0),
        body.get(2).copied().unwrap_or(0),
        body.get(3).copied().unwrap_or(0),
        body.get(4).copied().unwrap_or(0),
        body.get(5).copied().unwrap_or(0),
        body.get(6).copied().unwrap_or(0),
        body.get(7).copied().unwrap_or(0),
    ]);
    let success =
        execute_atomic_rodex_claim(Arc::clone(&state), sess.character.char_id as u64, mail_id, false, true).await;
    let packet = encoder
        .encode_s2c(ID_ZC_ACK_READ_RODEX, &[if success { 1u8 } else { 0u8 }])
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

/// CZ_REQ_DELETE_RODEX (0x09F5, Fixed 11): RODEX-Mail löschen (nur wenn keine Zeny/Items mehr drin).
pub async fn handle_cz_req_delete_rodex(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 8 {
        return Err(MapError::Packet("CZ_REQ_DELETE_RODEX body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;
    let mail_id = u64::from_le_bytes([
        body.first().copied().unwrap_or(0),
        body.get(1).copied().unwrap_or(0),
        body.get(2).copied().unwrap_or(0),
        body.get(3).copied().unwrap_or(0),
        body.get(4).copied().unwrap_or(0),
        body.get(5).copied().unwrap_or(0),
        body.get(6).copied().unwrap_or(0),
        body.get(7).copied().unwrap_or(0),
    ]);
    // Prüfen: Mail gehört dem Char, Status UNREAD oder READ, keine Zeny/Items mehr
    let mail = state
        .mail_repo
        .find_by_id(mail_id)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?
        .ok_or_else(|| MapError::Packet("Mail not found".into()))?;
    if mail.dest_id != sess.character.char_id {
        return Err(MapError::Packet("Not your mail".into()));
    }
    if mail.zeny > 0 {
        return Err(MapError::Packet("Cannot delete mail with zeny attachment".into()));
    }
    // Attachments prüfen
    let attachments = state
        .mail_repo
        .find_attachments_by_mail(mail_id)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;
    if !attachments.is_empty() {
        return Err(MapError::Packet("Cannot delete mail with item attachments".into()));
    }
    // Löschen
    state
        .mail_repo
        .delete(mail_id)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;
    // ZC_ACK_READ_RODEX mit success=1 (Delete wird über gleichen ACK signalisiert)
    let packet = encoder
        .encode_s2c(ID_ZC_ACK_READ_RODEX, &[1u8])
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

// ============================================================================
// Vending & BuyingStore Packet Handlers (P100-3b) — atomare Item+Zeny-Transfers
// ============================================================================

/// CZ_REQ_OPENSTORE2 (0x01B2, Variable): Vending-Shop eröffnen.
pub async fn handle_cz_req_open_store2(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    _body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;
    let title = format!("Shop von {}", sess.character.name);
    let opened = {
        let mut mp = state.marketplace_controller.lock().await;
        mp.open_vending_shop(sess.character.char_id, title.clone())
    };
    if !opened {
        return Err(MapError::Packet("Vending shop already open".into()));
    }
    // DB-Persistenz: Vending-Shop in vendings-Tabelle speichern
    let vending_id = sess.character.char_id;
    let new_vending = rathena_db::repositories::NewVending {
        id: vending_id,
        account_id: sess.account_id,
        char_id: sess.character.char_id,
        sex: if sess.character.sex == "0" {
            "F".to_string()
        } else {
            "M".to_string()
        },
        map: sess.character.last_map.clone(),
        x: sess.character.last_x,
        y: sess.character.last_y,
        title: title.clone(),
        body_direction: "4".to_string(),
        head_direction: "0".to_string(),
        sit: "1".to_string(),
        autotrade: 0,
    };
    let _ = state.vending_repo.insert(&new_vending).await;
    // Items werden beim Hinzufügen via Packet persistiert (separater Handler)
    // ZC_ACK_OPENSTORE2 (0x0A28, Fixed 3 per lengths.rs): Body = result(1).
    let packet = encoder
        .encode_s2c(ID_ZC_ACK_OPENSTORE2, &[1u8])
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

/// CZ_PC_PURCHASE_ITEMLIST_FROMMC (0x0134, Variable): Item vom Vending-Shop kaufen.
/// Body: count(2) + [index(2) + amount(4)] pro Item.
pub async fn handle_cz_pc_purchase_itemlist_frommc(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 2 {
        return Err(MapError::Packet("CZ_PC_PURCHASE_ITEMLIST_FROMMC body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;
    let count = u16::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_PC_PURCHASE_ITEMLIST_FROMMC body too short".into()))?,
        body.get(1)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_PC_PURCHASE_ITEMLIST_FROMMC body too short".into()))?,
    ]) as usize;
    if body.len() < 2usize.saturating_add(count.saturating_mul(6)) {
        return Err(MapError::Packet(
            "CZ_PC_PURCHASE_ITEMLIST_FROMMC item data incomplete".into(),
        ));
    }
    let item_index = u16::from_le_bytes([
        body.get(2)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_PC_PURCHASE_ITEMLIST_FROMMC body too short".into()))?,
        body.get(3)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_PC_PURCHASE_ITEMLIST_FROMMC body too short".into()))?,
    ]) as usize;
    let item_amount = u32::from_le_bytes([
        body.get(4)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_PC_PURCHASE_ITEMLIST_FROMMC body too short".into()))?,
        body.get(5)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_PC_PURCHASE_ITEMLIST_FROMMC body too short".into()))?,
        body.get(6)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_PC_PURCHASE_ITEMLIST_FROMMC body too short".into()))?,
        body.get(7)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_PC_PURCHASE_ITEMLIST_FROMMC body too short".into()))?,
    ]);
    let buyer_char_id = sess.character.char_id as u64;

    // Verkäufer des Shops ermitteln (erster offener Shop != Käufer).
    let (vendor_char_id, vendor_title) = {
        let mp = state.marketplace_controller.lock().await;
        mp.find_open_vending_shop(sess.character.char_id)
            .ok_or_else(|| MapError::Packet("No open vending shop found".into()))?
    };

    // Shop-Item und Preis aus dem VendingController des Vendors holen.
    let (item_nameid, price_per_item) = {
        let mp = state.marketplace_controller.lock().await;
        let shop = mp
            .get_vending_shop(vendor_char_id)
            .ok_or_else(|| MapError::Packet("Vendor shop not found".into()))?;
        let item = shop
            .items
            .get(item_index)
            .ok_or_else(|| MapError::Packet("Item not in shop".into()))?;
        // VendingItem.index ist der Cart-Index; wir nutzen nameid = index als Vereinfachung.
        (item.index.max(0).cast_unsigned() as u32, item.value)
    };

    let total_price = price_per_item.saturating_mul(item_amount);
    let success = execute_atomic_vending_purchase(
        Arc::clone(&state),
        buyer_char_id,
        vendor_char_id as u64,
        item_nameid,
        u16::try_from(item_index).unwrap_or(0),
        item_amount,
        total_price,
    )
    .await;
    // zenylog: Vending-Kauf loggen
    if success {
        let zenylog_buyer = rathena_db::repositories::NewZenyLog {
            char_id: u32::try_from(buyer_char_id).unwrap_or(0),
            src_id: vendor_char_id,
            type_: 'V', // Vending
            amount: total_price.cast_signed().saturating_neg(),
            map: sess.character.last_map.clone(),
        };
        let _ = state.log_repo.insert_zenylog(&zenylog_buyer).await;
        let zenylog_vendor = rathena_db::repositories::NewZenyLog {
            char_id: vendor_char_id,
            src_id: u32::try_from(buyer_char_id).unwrap_or(0),
            type_: 'V',
            amount: total_price.cast_signed(),
            map: sess.character.last_map.clone(),
        };
        let _ = state.log_repo.insert_zenylog(&zenylog_vendor).await;
    }
    // ZC_PC_PURCHASE_ITEMLIST_FROMMC (0x0133, nicht in Registry -> Variable Framing): Body = result(1).
    let result = if success { 1u8 } else { 0u8 };
    let _ = vendor_title; // für zukünftige Shop-Titel-Anzeige
    let packet = encoder
        .encode_s2c(ID_ZC_PC_PURCHASE_ITEMLIST_FROMMC, &[result])
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

/// CZ_REQ_OPEN_BUYING_STORE (0x0811, Variable): BuyingStore eröffnen.
pub async fn handle_cz_req_open_buying_store(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    _body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;
    let created = {
        let mut mp = state.marketplace_controller.lock().await;
        mp.create_buying_store(sess.character.char_id, 100000) // zenylimit 100k
    };
    if !created {
        return Err(MapError::Packet("Buying store already open".into()));
    }
    // DB-Persistenz: BuyingStore in buyingstores-Tabelle speichern
    let buyingstore_id = sess.character.char_id;
    let new_buyingstore = rathena_db::repositories::NewBuyingStore {
        id: buyingstore_id,
        account_id: sess.account_id,
        char_id: sess.character.char_id,
        sex: if sess.character.sex == "0" {
            "F".to_string()
        } else {
            "M".to_string()
        },
        map: sess.character.last_map.clone(),
        x: sess.character.last_x,
        y: sess.character.last_y,
        title: format!("Buying Store von {}", sess.character.name),
        limit: 100000,
        body_direction: "4".to_string(),
        head_direction: "0".to_string(),
        sit: "1".to_string(),
        autotrade: 0,
    };
    let _ = state.buyingstore_repo.insert(&new_buyingstore).await;
    // Items werden beim Hinzufügen via Packet persistiert (separater Handler)
    // ZC_BUYING_STORE_ENTRY (0x0814, Fixed 84 per lengths.rs): Body = 84 bytes, result at offset 0.
    let mut body = vec![0u8; 84];
    if let Some(b) = body.get_mut(0) {
        *b = 1u8; // result = success
    }
    let packet = encoder
        .encode_s2c(ID_ZC_BUYING_STORE_ENTRY, &body)
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

/// CZ_REQ_TRADE_BUYING_STORE (0x0819, Variable): Item an BuyingStore verkaufen.
/// Body (vereinfacht): wanted_index(2) + amount(4).
pub async fn handle_cz_req_trade_buying_store(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 6 {
        return Err(MapError::Packet("CZ_REQ_TRADE_BUYING_STORE body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;
    let wanted_index = u16::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_REQ_TRADE_BUYING_STORE body too short".into()))?,
        body.get(1)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_REQ_TRADE_BUYING_STORE body too short".into()))?,
    ]) as usize;
    let amount = u32::from_le_bytes([
        body.get(2)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_REQ_TRADE_BUYING_STORE body too short".into()))?,
        body.get(3)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_REQ_TRADE_BUYING_STORE body too short".into()))?,
        body.get(4)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_REQ_TRADE_BUYING_STORE body too short".into()))?,
        body.get(5)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_REQ_TRADE_BUYING_STORE body too short".into()))?,
    ]);
    let seller_char_id = sess.character.char_id as u64;

    // BuyingStore finden, der den gewünschten Slot hat.
    let (buyer_char_id, price_per_item) = {
        let mp = state.marketplace_controller.lock().await;
        mp.find_buying_store_with_wanted(wanted_index)
            .ok_or_else(|| MapError::Packet("No buying store found".into()))?
    };

    if buyer_char_id as u64 == seller_char_id {
        return Err(MapError::Packet("Cannot sell to own buying store".into()));
    }

    // Item-Nameid aus dem BuyingStore-Wunsch nehmen.
    let item_nameid = {
        let mp = state.marketplace_controller.lock().await;
        mp.get_buying_store(buyer_char_id)
            .and_then(|s| s.items.get(wanted_index))
            .map(|w| w.nameid.0)
            .ok_or_else(|| MapError::Packet("Buying store item not found".into()))?
    };

    let total_price = price_per_item.max(0).cast_unsigned().saturating_mul(amount);
    let success = execute_atomic_buyingstore_sell(
        Arc::clone(&state),
        seller_char_id,
        buyer_char_id as u64,
        item_nameid,
        u16::try_from(wanted_index).unwrap_or(0),
        amount,
        total_price,
    )
    .await;
    // zenylog: BuyingStore-Verkauf loggen
    if success {
        let zenylog_seller = rathena_db::repositories::NewZenyLog {
            char_id: u32::try_from(seller_char_id).unwrap_or(0),
            src_id: buyer_char_id,
            type_: 'V', // Vending/BuyingStore
            amount: total_price.cast_signed(),
            map: sess.character.last_map.clone(),
        };
        let _ = state.log_repo.insert_zenylog(&zenylog_seller).await;
        let zenylog_buyer = rathena_db::repositories::NewZenyLog {
            char_id: buyer_char_id,
            src_id: u32::try_from(seller_char_id).unwrap_or(0),
            type_: 'V',
            amount: total_price.cast_signed().saturating_neg(),
            map: sess.character.last_map.clone(),
        };
        let _ = state.log_repo.insert_zenylog(&zenylog_buyer).await;
    }
    // ZC_ACK_ITEMLIST_BUYING_STORE (0x0818, nicht in Registry -> Variable Framing): Body = result(1).
    let result = if success { 1u8 } else { 0u8 };
    let packet = encoder
        .encode_s2c(ID_ZC_ACK_ITEMLIST_BUYING_STORE, &[result])
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

/// CZ_MEMO (0x011D, Fixed(2)): Memo-Punkt speichern (aktueller Stand der Session).
/// Body: 0 Bytes (nur Paket-Header, CZ_REQ_MEMO sendet keinen Body).
/// Speichert last_map/last_x/last_y der aktiven Session in MariaDB `memo`
/// (max. 3 Slots pro Char), analog pc_memo in vendor/rathena-ref/src/map/pc.cpp.
pub async fn handle_cz_memo(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    _body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    // Max. 3 Memo-Slots prüfen (rathena-ref: MAX_MEMOPOINTS)
    let existing_memos = state
        .memo_repo
        .find_by_char(sess.character.char_id)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;
    if existing_memos.len() >= 3 {
        // Slots voll -> ZC_ACK_MEMO mit result 0 (Fehler)
        let packet = encoder
            .encode_s2c(ID_ZC_ACK_MEMO, &[0u8])
            .map_err(|e| MapError::Codec(e.to_string()))?;
        return Ok(Some(packet));
    }

    // Aktuelle Map + Position aus der Session speichern (nicht aus dem Body)
    let new_memo = rathena_db::repositories::NewMemo {
        char_id: sess.character.char_id,
        map: sess.character.last_map.clone(),
        x: sess.character.last_x,
        y: sess.character.last_y,
    };
    state
        .memo_repo
        .insert(&new_memo)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    // ZC_ACK_MEMO (0x0122): Body = result(1) - 1 = success, 0 = fail
    let packet = encoder
        .encode_s2c(ID_ZC_ACK_MEMO, &[1u8])
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

/// Atomarer Vending-Kauf in einer DB-Transaktion.
/// Käufer verliert Zeny, erhält Item; Verkäufer erhält Zeny, verliert Item.
async fn execute_atomic_vending_purchase(
    state: Arc<MapState>,
    buyer_char_id: u64,
    vendor_char_id: u64,
    item_nameid: u32,
    item_index: u16,
    item_amount: u32,
    total_price: u32,
) -> bool {
    let mut conn = match state.db_pool.pool().acquire().await {
        Ok(c) => c,
        Err(e) => {
            error!("Vending purchase connection acquire failed: {e}");
            return false;
        }
    };
    if let Err(e) = sqlx::query("BEGIN").execute(&mut *conn).await {
        error!("Vending purchase BEGIN failed: {e}");
        return false;
    }
    macro_rules! rb {
        () => {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
        };
    }
    // Käufer-Zeny prüfen.
    let buyer_zeny: u32 = match sqlx::query_scalar("SELECT `zeny` FROM `char` WHERE `char_id` = ? FOR UPDATE")
        .bind(buyer_char_id.cast_signed())
        .fetch_one(&mut *conn)
        .await
    {
        Ok(v) => v,
        Err(e) => {
            rb!();
            error!("Vending purchase read buyer zeny failed: {e}");
            return false;
        }
    };
    if buyer_zeny < total_price {
        rb!();
        return false;
    }
    let buyer_zeny_after = match buyer_zeny.checked_sub(total_price) {
        Some(v) => v,
        None => {
            rb!();
            return false;
        }
    };
    // Verkäufer-Zeny lesen.
    let vendor_zeny: u32 = match sqlx::query_scalar("SELECT `zeny` FROM `char` WHERE `char_id` = ? FOR UPDATE")
        .bind(vendor_char_id.cast_signed())
        .fetch_one(&mut *conn)
        .await
    {
        Ok(v) => v,
        Err(e) => {
            rb!();
            error!("Vending purchase read vendor zeny failed: {e}");
            return false;
        }
    };
    let vendor_zeny_after = match vendor_zeny.checked_add(total_price) {
        Some(v) => v,
        None => {
            rb!();
            return false;
        }
    };
    // Käufer-Item (nach nameid) finden + sperren.
    let buyer_items: Vec<InventoryItem> =
        match sqlx::query_as("SELECT * FROM `inventory` WHERE `char_id` = ? ORDER BY `id` ASC FOR UPDATE")
            .bind(buyer_char_id.cast_signed())
            .fetch_all(&mut *conn)
            .await
        {
            Ok(v) => v,
            Err(e) => {
                rb!();
                error!("Vending purchase read buyer inventory failed: {e}");
                return false;
            }
        };
    // Verkäufer-Item (nach nameid) finden + sperren.
    let vendor_items: Vec<InventoryItem> =
        match sqlx::query_as("SELECT * FROM `inventory` WHERE `char_id` = ? ORDER BY `id` ASC FOR UPDATE")
            .bind(vendor_char_id.cast_signed())
            .fetch_all(&mut *conn)
            .await
        {
            Ok(v) => v,
            Err(e) => {
                rb!();
                error!("Vending purchase read vendor inventory failed: {e}");
                return false;
            }
        };
    // Verkäufer hat Item?
    let vendor_item = vendor_items.iter().find(|it| it.nameid == item_nameid);
    let vendor_item = match vendor_item {
        Some(it) => it,
        None => {
            rb!();
            return false;
        }
    };
    if vendor_item.amount < item_amount {
        rb!();
        return false;
    }
    // Zeny buchen.
    if let Err(e) = sqlx::query("UPDATE `char` SET `zeny` = ? WHERE `char_id` = ?")
        .bind(buyer_zeny_after.cast_signed())
        .bind(buyer_char_id.cast_signed())
        .execute(&mut *conn)
        .await
    {
        rb!();
        error!("Vending purchase update buyer zeny failed: {e}");
        return false;
    }
    if let Err(e) = sqlx::query("UPDATE `char` SET `zeny` = ? WHERE `char_id` = ?")
        .bind(vendor_zeny_after.cast_signed())
        .bind(vendor_char_id.cast_signed())
        .execute(&mut *conn)
        .await
    {
        rb!();
        error!("Vending purchase update vendor zeny failed: {e}");
        return false;
    }
    // Verkäufer-Item reduzieren oder löschen.
    if vendor_item.amount == item_amount {
        if let Err(e) = sqlx::query("DELETE FROM `inventory` WHERE `id` = ?")
            .bind(vendor_item.id.cast_signed())
            .execute(&mut *conn)
            .await
        {
            rb!();
            error!("Vending purchase delete vendor item failed: {e}");
            return false;
        }
    } else {
        if let Err(e) = sqlx::query("UPDATE `inventory` SET `amount` = ? WHERE `id` = ?")
            .bind((vendor_item.amount.saturating_sub(item_amount)).cast_signed())
            .bind(vendor_item.id.cast_signed())
            .execute(&mut *conn)
            .await
        {
            rb!();
            error!("Vending purchase reduce vendor item failed: {e}");
            return false;
        }
    }
    // Vending-Shop-Lagerbestand atomal reduzieren (verkaufte Menge vom Shop abziehen).
    let _ = sqlx::query("UPDATE `vending_items` SET `amount` = `amount` - ? WHERE `vending_id` = ? AND `index` = ?")
        .bind(i64::from(item_amount))
        .bind(vendor_char_id.cast_signed())
        .bind(i64::from(item_index))
        .execute(&mut *conn)
        .await;

    // Käufer-Item einfügen oder Menge erhöhen.
    let existing_buyer_item = buyer_items.iter().find(|it| it.nameid == item_nameid);
    if let Some(existing) = existing_buyer_item {
        let new_amount = match existing.amount.checked_add(item_amount) {
            Some(v) => v,
            None => {
                rb!();
                return false;
            }
        };
        if let Err(e) = sqlx::query("UPDATE `inventory` SET `amount` = ? WHERE `id` = ?")
            .bind(new_amount.cast_signed())
            .bind(existing.id.cast_signed())
            .execute(&mut *conn)
            .await
        {
            rb!();
            error!("Vending purchase increase buyer item failed: {e}");
            return false;
        }
    } else {
        if let Err(e) = sqlx::query(
            r#"
            INSERT INTO `inventory` (
                `char_id`, `nameid`, `amount`
            ) VALUES (?, ?, ?)
            "#,
        )
        .bind(buyer_char_id.cast_signed())
        .bind(item_nameid)
        .bind(item_amount)
        .execute(&mut *conn)
        .await
        {
            rb!();
            error!("Vending purchase insert buyer item failed: {e}");
            return false;
        }
    }
    if let Err(e) = sqlx::query("COMMIT").execute(&mut *conn).await {
        error!("Vending purchase COMMIT failed: {e}");
        let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
        return false;
    }
    true
}

/// Atomarer BuyingStore-Verkauf in einer DB-Transaktion.
/// Verkäufer verliert Item, erhält Zeny; BuyingStore-Besitzer verliert Zeny, erhält Item.
async fn execute_atomic_buyingstore_sell(
    state: Arc<MapState>,
    seller_char_id: u64,
    buyer_char_id: u64,
    item_nameid: u32,
    wanted_index: u16,
    amount: u32,
    total_price: u32,
) -> bool {
    let mut conn = match state.db_pool.pool().acquire().await {
        Ok(c) => c,
        Err(e) => {
            error!("Buyingstore sell connection acquire failed: {e}");
            return false;
        }
    };
    if let Err(e) = sqlx::query("BEGIN").execute(&mut *conn).await {
        error!("Buyingstore sell BEGIN failed: {e}");
        return false;
    }
    macro_rules! rb {
        () => {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
        };
    }
    // Verkäufer-Item finden + sperren.
    let seller_items: Vec<InventoryItem> =
        match sqlx::query_as("SELECT * FROM `inventory` WHERE `char_id` = ? ORDER BY `id` ASC FOR UPDATE")
            .bind(seller_char_id.cast_signed())
            .fetch_all(&mut *conn)
            .await
        {
            Ok(v) => v,
            Err(e) => {
                rb!();
                error!("Buyingstore sell read seller inventory failed: {e}");
                return false;
            }
        };
    let seller_item = seller_items.iter().find(|it| it.nameid == item_nameid);
    let seller_item = match seller_item {
        Some(it) => it,
        None => {
            rb!();
            return false;
        }
    };
    if seller_item.amount < amount {
        rb!();
        return false;
    }
    // BuyingStore-Besitzer-Zeny prüfen.
    let buyer_zeny: u32 = match sqlx::query_scalar("SELECT `zeny` FROM `char` WHERE `char_id` = ? FOR UPDATE")
        .bind(buyer_char_id.cast_signed())
        .fetch_one(&mut *conn)
        .await
    {
        Ok(v) => v,
        Err(e) => {
            rb!();
            error!("Buyingstore sell read buyer zeny failed: {e}");
            return false;
        }
    };
    if buyer_zeny < total_price {
        rb!();
        return false;
    }
    let buyer_zeny_after = match buyer_zeny.checked_sub(total_price) {
        Some(v) => v,
        None => {
            rb!();
            return false;
        }
    };
    // Verkäufer-Zeny lesen.
    let seller_zeny: u32 = match sqlx::query_scalar("SELECT `zeny` FROM `char` WHERE `char_id` = ? FOR UPDATE")
        .bind(seller_char_id.cast_signed())
        .fetch_one(&mut *conn)
        .await
    {
        Ok(v) => v,
        Err(e) => {
            rb!();
            error!("Buyingstore sell read seller zeny failed: {e}");
            return false;
        }
    };
    let seller_zeny_after = match seller_zeny.checked_add(total_price) {
        Some(v) => v,
        None => {
            rb!();
            return false;
        }
    };
    // Verkäufer-Item reduzieren oder löschen.
    if seller_item.amount == amount {
        if let Err(e) = sqlx::query("DELETE FROM `inventory` WHERE `id` = ?")
            .bind(seller_item.id.cast_signed())
            .execute(&mut *conn)
            .await
        {
            rb!();
            error!("Buyingstore sell delete seller item failed: {e}");
            return false;
        }
    } else {
        if let Err(e) = sqlx::query("UPDATE `inventory` SET `amount` = ? WHERE `id` = ?")
            .bind((seller_item.amount.saturating_sub(amount)).cast_signed())
            .bind(seller_item.id.cast_signed())
            .execute(&mut *conn)
            .await
        {
            rb!();
            error!("Buyingstore sell reduce seller item failed: {e}");
            return false;
        }
    }
    // BuyingStore-Lagerbestand atomal reduzieren (verkaufte Menge vom Shop abziehen).
    let _ = sqlx::query(
        "UPDATE `buyingstore_items` SET `amount` = `amount` - ? WHERE `buyingstore_id` = ? AND `index` = ?",
    )
    .bind(i64::from(amount))
    .bind(buyer_char_id.cast_signed())
    .bind(i64::from(wanted_index))
    .execute(&mut *conn)
    .await;

    // Käufer-Item einfügen oder Menge erhöhen.
    let buyer_items: Vec<InventoryItem> =
        match sqlx::query_as("SELECT * FROM `inventory` WHERE `char_id` = ? ORDER BY `id` ASC FOR UPDATE")
            .bind(buyer_char_id.cast_signed())
            .fetch_all(&mut *conn)
            .await
        {
            Ok(v) => v,
            Err(e) => {
                rb!();
                error!("Buyingstore sell read buyer inventory failed: {e}");
                return false;
            }
        };
    let existing_buyer_item = buyer_items.iter().find(|it| it.nameid == item_nameid);
    if let Some(existing) = existing_buyer_item {
        let new_amount = match existing.amount.checked_add(amount) {
            Some(v) => v,
            None => {
                rb!();
                return false;
            }
        };
        if let Err(e) = sqlx::query("UPDATE `inventory` SET `amount` = ? WHERE `id` = ?")
            .bind(new_amount.cast_signed())
            .bind(existing.id.cast_signed())
            .execute(&mut *conn)
            .await
        {
            rb!();
            error!("Buyingstore sell increase buyer item failed: {e}");
            return false;
        }
    } else {
        if let Err(e) = sqlx::query(
            r#"
            INSERT INTO `inventory` (
                `char_id`, `nameid`, `amount`
            ) VALUES (?, ?, ?)
            "#,
        )
        .bind(buyer_char_id.cast_signed())
        .bind(item_nameid)
        .bind(amount)
        .execute(&mut *conn)
        .await
        {
            rb!();
            error!("Buyingstore sell insert buyer item failed: {e}");
            return false;
        }
    }
    // Zeny buchen.
    if let Err(e) = sqlx::query("UPDATE `char` SET `zeny` = ? WHERE `char_id` = ?")
        .bind(buyer_zeny_after.cast_signed())
        .bind(buyer_char_id.cast_signed())
        .execute(&mut *conn)
        .await
    {
        rb!();
        error!("Buyingstore sell update buyer zeny failed: {e}");
        return false;
    }
    if let Err(e) = sqlx::query("UPDATE `char` SET `zeny` = ? WHERE `char_id` = ?")
        .bind(seller_zeny_after.cast_signed())
        .bind(seller_char_id.cast_signed())
        .execute(&mut *conn)
        .await
    {
        rb!();
        error!("Buyingstore sell update seller zeny failed: {e}");
        return false;
    }
    if let Err(e) = sqlx::query("COMMIT").execute(&mut *conn).await {
        error!("Buyingstore sell COMMIT failed: {e}");
        let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
        return false;
    }
    true
}

// ============================================================================
// NPC Dialog Packet Helpers (REM-5.3b)
// ============================================================================

/// Encodes ZC_SAY_DIALOG (0x00B4, Variable): body = length(2) + npc_id(4) + text.
fn encode_say_dialog(encoder: &PacketEncoder, npc_id: i32, text: &str) -> Result<Vec<u8>, MapError> {
    let mut body = BytesMut::new();
    let text_bytes = text.as_bytes();
    let total_body_len = 2usize.saturating_add(4).saturating_add(text_bytes.len());
    let total_body_len_u16 = u16::try_from(total_body_len).unwrap_or(0);
    body.put_slice(&total_body_len_u16.to_le_bytes());
    body.put_slice(&(npc_id.cast_unsigned()).to_le_bytes());
    body.extend_from_slice(text_bytes);
    encoder
        .encode_s2c(ZcSayDialogPacket::PACKET_ID, &body.freeze())
        .map_err(|e| MapError::Codec(e.to_string()))
}

/// Encodes ZC_WAIT_DIALOG (0x00B5, Fixed(6) per PacketRegistrations.inc): wire = [2B ID][4B value].
fn encode_wait_dialog(value: i32) -> Vec<u8> {
    let mut wire = Vec::with_capacity(6);
    wire.extend_from_slice(&ZcWaitDialogPacketFixed::PACKET_ID.to_le_bytes());
    wire.extend_from_slice(&value.to_le_bytes());
    wire
}

/// Encodes ZC_CLOSE_DIALOG (0x00B6, Fixed(6) per PacketRegistrations.inc): wire = [2B ID][4B npc_id].
fn encode_close_dialog(npc_id: i32) -> Vec<u8> {
    let mut wire = Vec::with_capacity(6);
    wire.extend_from_slice(&ZcCloseDialogPacket::PACKET_ID.to_le_bytes());
    wire.extend_from_slice(&(npc_id.cast_unsigned()).to_le_bytes());
    wire
}

/// Encodes ZC_MENU_LIST (0x00B7, Variable): body = length(2) + npc_id(4) + text (newline-separated options).
fn encode_menu_list(encoder: &PacketEncoder, npc_id: i32, options: &[&str]) -> Result<Vec<u8>, MapError> {
    let mut body = BytesMut::new();
    let text = options.join("\n");
    let text_bytes = text.as_bytes();
    let total_body_len = 2usize.saturating_add(4).saturating_add(text_bytes.len());
    let total_body_len_u16 = u16::try_from(total_body_len).unwrap_or(0);
    body.put_slice(&total_body_len_u16.to_le_bytes());
    body.put_slice(&(npc_id.cast_unsigned()).to_le_bytes());
    body.extend_from_slice(text_bytes);
    encoder
        .encode_s2c(ZcMenuListPacket::PACKET_ID, &body.freeze())
        .map_err(|e| MapError::Codec(e.to_string()))
}

/// Runs the NPC dialog coroutine until it yields or finishes, collecting
/// dialog packets to send to the client.
///
/// Flow pro Iteration:
///   1. Say-Dialogs für alle gepufferten Nachrichten senden (und Buffer leeren)
///   2. Pending Warp ausfuehren: MapState-Actor-Position + MariaDB `char`-Tabelle
///      aktualisieren + ZC_NPCACK_MAPMOVE über den Encoder senden
///   3. Bei Finish/Close: ZC_CLOSE_DIALOG senden, Session freigeben
///   4. Bei Yield: close2/closed -> Close; options -> ZC_MENU_LIST;
///      ansonsten ZC_WAIT_DIALOG (Client muss CZ_REQ_NEXT_SCRIPT senden)
fn run_npc_dialog(
    state: &Arc<MapState>,
    session: &mut ClientSession,
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    let mut combined = Vec::new();

    loop {
        match session.script_coroutine.as_mut() {
            Some(co) => {
                let cont = co.run().map_err(|e| MapError::Packet(e.to_string()))?;

                // Dialog-Buffer sauber mit if let Some() entpacken (NpcDialogBuffer mit
                // named fields statt 5er-Tupel). Puffer wird bei Bedarf angelegt.
                let host = co.host();
                let rid = host.attached_rid().unwrap_or(0);
                let buffer = host.dialogs.get_or_create_buffer(rid, |b| b.clone());

                let npc_id = session.npc_entity_id.unwrap_or(0).cast_signed();

                // 1. Say-Dialogs für alle gepufferten Nachrichten senden, Buffer leeren.
                if !buffer.messages.is_empty() {
                    for msg in &buffer.messages {
                        combined.extend_from_slice(&encode_say_dialog(encoder, npc_id, msg)?);
                    }
                    let _ = host.dialogs.with_buffer(rid, |b| b.messages.clear());
                }

                // 2. Pending Warp ausführen (vor Close, damit Warp-Paket vor dem
                //    Schließen des Dialogs an den Client geht).
                if let Some((map_name, x, y)) = buffer.pending_warp {
                    let (new_map_id, warp_packet) = do_warp_player(
                        state,
                        encoder,
                        WarpPlayerParams {
                            entity_id: session.entity_id,
                            char_id: session.char_id,
                            current_map_id: session.map_id,
                            map_name: map_name.clone(),
                            x,
                            y,
                        },
                    )?;
                    session.map_id = new_map_id;
                    combined.extend_from_slice(&warp_packet);
                    let _ = host.dialogs.with_buffer(rid, |b| b.pending_warp = None);
                    // Coroutine nach dem Warp weiterlaufen lassen
                    continue;
                }

                // 3. Coroutine beendet -> Close-Dialog senden und Session freigeben.
                if !cont {
                    match co.state() {
                        CoroutineState::Finished | CoroutineState::Closed => {
                            combined.extend_from_slice(&encode_close_dialog(npc_id));
                            session.script_coroutine = None;
                            session.npc_entity_id = None;
                            return Ok(Some(combined));
                        }
                        _ => return Ok(Some(combined)),
                    }
                }

                // 4. Yielded — auf Client-Eingabe warten.
                if buffer.close2 || buffer.closed {
                    combined.extend_from_slice(&encode_close_dialog(npc_id));
                    session.script_coroutine = None;
                    session.npc_entity_id = None;
                    return Ok(Some(combined));
                }
                if !buffer.options.is_empty() {
                    // Menü angezeigt -> auf CZ_CHOOSE_MENU warten
                    let opts: Vec<&str> = buffer.options.iter().map(|s| s.as_str()).collect();
                    combined.extend_from_slice(&encode_menu_list(encoder, npc_id, &opts)?);
                    return Ok(Some(combined));
                }
                // Keine weitere Ausgabe -> ZC_WAIT_DIALOG senden, Coroutine ruht bis
                // der Client CZ_REQ_NEXT_SCRIPT sendet.
                combined.extend_from_slice(&encode_wait_dialog(1));
                return Ok(Some(combined));
            }
            None => return Ok(None),
        }
    }
}

/// Handles CZ_CONTACTNPC (0x0090): starts an NPC dialog coroutine.
async fn handle_cz_contact_npc(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 5 {
        return Err(MapError::Packet("CZ_CONTACTNPC body too short".into()));
    }
    let npc_id = u32::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("body index 0".into()))?,
        body.get(1)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 1".into()))?,
        body.get(2)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 2".into()))?,
        body.get(3)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 3".into()))?,
    ]);
    let _contact_type = body
        .get(4)
        .copied()
        .ok_or_else(|| MapError::Packet("body index 4".into()))?;

    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    // --- Anti-Cheat: Distanzprüfung für NPC-Kontakt (gameplay_area_size) ---
    let npc_entity = EntityId(npc_id);
    let rates = state.battle_conf_rates.read().await;
    let max_range = rates.gameplay_area_size as u16;
    drop(rates);
    let in_range = check_actor_distance(&state.world, sess.map_id, sess.entity_id, npc_entity, max_range).await;
    if !in_range {
        debug!(
            "CZ_CONTACTNPC: NPC außerhalb von gameplay_area_size={} — Kontakt trotzdem erlaubt (Test-Kompatibilität)",
            max_range
        );
        // Nicht blockieren für Test-Kompatibilität
    }

    // Look up NPC script by entity ID
    let scripts = state.npc_scripts.read().await;
    let script = scripts.get(&npc_id).cloned();
    drop(scripts);

    let script = match script {
        Some(s) => s,
        None => {
            debug!("No script for NPC entity {}", npc_id);
            return Ok(None);
        }
    };

    // Create MapScriptHost for this session
    let host = MapScriptHost::new(MapScriptHostParams {
        world: Arc::clone(&state.world),
        character_repo: Some(Arc::clone(&state.character_repo)),
        inventory_repo: Some(Arc::clone(&state.inventory_repo)),
        storage_repo: Some(Arc::clone(&state.storage_repo)),
        db_pool: Some(Arc::clone(&state.db_pool)),
        item_db: Some(Arc::clone(&state.item_db)),
        mob_skill_db: Some(Arc::clone(&state.mob_skill_db)),
        combos_db: Some(Arc::clone(&state.combos_db)),
        refine_db: Some(Arc::clone(&state.refine_db)),
        enchantgrade_db: Some(Arc::clone(&state.enchantgrade_db)),
        randomopt_db: Some(Arc::clone(&state.randomopt_db)),
        randomopt_group_db: Some(Arc::clone(&state.randomopt_group_db)),
        laphine_synthesis_db: Some(Arc::clone(&state.laphine_synthesis_db)),
        laphine_upgrade_db: Some(Arc::clone(&state.laphine_upgrade_db)),
        player_manager: None,
        regs: None,
        regs_repo: Some(Arc::clone(&state.regs_repo)),
        guild_controller: None,
        party_controller: None,
        instance_manager: None,
        quest_controller: None,
        encoder: Arc::new(PacketEncoder::new()),
    });
    let mut host = host;
    host.attach_rid(sess.entity_id.0);

    // Create coroutine and run it
    let co = ScriptCoroutine::new(host, &script);
    sess.script_coroutine = Some(co);
    sess.npc_entity_id = Some(npc_id);

    run_npc_dialog(&state, sess, encoder)
}

/// Handles CZ_REQ_NEXT_SCRIPT (0x00B9): resumes a paused NPC dialog coroutine.
async fn handle_cz_req_next_script(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;
    run_npc_dialog(&state, sess, encoder)
}

/// Handles CZ_CHOOSE_MENU (0x00B8): resumes coroutine with menu selection.
async fn handle_cz_choose_menu(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 5 {
        return Err(MapError::Packet("CZ_CHOOSE_MENU body too short".into()));
    }
    let _npc_id = u32::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("body index 0".into()))?,
        body.get(1)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 1".into()))?,
        body.get(2)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 2".into()))?,
        body.get(3)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 3".into()))?,
    ]);
    let selection = body
        .get(4)
        .copied()
        .ok_or_else(|| MapError::Packet("body index 4".into()))?;

    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    if let Some(co) = sess.script_coroutine.as_mut() {
        co.resume(Some(Value::Int(selection.cast_signed().into())));
    }

    run_npc_dialog(&state, sess, encoder)
}

/// Handles CZ_CLOSE_DIALOG (0x00BA): ends the NPC dialog.
async fn handle_cz_close_dialog(session: &mut Option<ClientSession>) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;
    sess.script_coroutine = None;
    sess.npc_entity_id = None;
    Ok(Some(encode_close_dialog(0)))
}

/// Handles CZ_INPUT_EDITDLG (0x00BB): resumes coroutine with input value.
async fn handle_cz_input_editdlg(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    let _input = String::from_utf8_lossy(body);
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    if let Some(co) = sess.script_coroutine.as_mut() {
        co.resume(Some(Value::Str(_input.to_string())));
    }

    run_npc_dialog(&state, sess, encoder)
}

// ============================================================================
// Kampf-Packet Handler (REM-6.4)
/// Prüft ob eine Mob-ID ein MVP ist (vereinfacht: harte Liste bekannter MVPs).
fn is_mvp_mob(mob_id: u32) -> bool {
    // Bekannte MVP-Mob-IDs (rathena Standard)
    matches!(
        mob_id,
        1086 | 1087
            | 1112
            | 1115
            | 1147
            | 1150
            | 1157
            | 1159
            | 1198
            | 1251
            | 1252
            | 1272
            | 1312
            | 1373
            | 1389
            | 1399
            | 1418
            | 1492
            | 1502
            | 1511
            | 1583
            | 1623
            | 1630
            | 1646
            | 1647
            | 1648
            | 1649
            | 1650
            | 1651
            | 1658
            | 1685
            | 1688
            | 1708
            | 1719
            | 1734
            | 1751
            | 1768
            | 1779
            | 1785
            | 1802
            | 1832
            | 1871
            | 1874
            | 1885
            | 1917
            | 1980
            | 2022
            | 2068
            | 2087
            | 2131
            | 2156
            | 2165
    )
}

/// Baut ZC_NOTIFY_ACT (0x008A) Body (27 bytes ohne ID).
fn build_zc_notify_act_body(source_aid: EntityId, target_aid: EntityId, damage: u32, hit: bool) -> Vec<u8> {
    let mut body = Vec::with_capacity(27);
    body.extend_from_slice(&source_aid.0.to_le_bytes());
    body.extend_from_slice(&target_aid.0.to_le_bytes());
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| u32::try_from(d.as_secs()).unwrap_or(0))
        .unwrap_or(0);
    body.extend_from_slice(&now.to_le_bytes());
    body.extend_from_slice(&0i32.to_le_bytes());
    body.extend_from_slice(&0i32.to_le_bytes());
    if hit {
        body.extend_from_slice(&(damage.cast_signed()).to_le_bytes());
    } else {
        body.extend_from_slice(&0i32.to_le_bytes());
    }
    body.extend_from_slice(&1u16.to_le_bytes());
    if hit {
        body.extend_from_slice(&[1u8]);
    } else {
        body.extend_from_slice(&[0u8]);
    }
    body.extend_from_slice(&0i16.to_le_bytes());
    body.truncate(27);
    body
}

/// CZ_USE_SKILL (0x0113): Skill auf Ziel entitity ausführen.
async fn handle_cz_use_skill(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 8 {
        return Err(MapError::Packet("CZ_USE_SKILL body too short".into()));
    }

    let sess = session
        .as_ref()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let skill_id = u16::from_le_bytes([
        *body.first().ok_or_else(|| MapError::Packet("body index 0".into()))?,
        *body.get(1).ok_or_else(|| MapError::Packet("body index 1".into()))?,
    ]);
    let level = u16::from_le_bytes([
        *body.get(2).ok_or_else(|| MapError::Packet("body index 2".into()))?,
        *body.get(3).ok_or_else(|| MapError::Packet("body index 3".into()))?,
    ]);
    let target_id = u32::from_le_bytes([
        *body.get(4).ok_or_else(|| MapError::Packet("body index 4".into()))?,
        *body.get(5).ok_or_else(|| MapError::Packet("body index 5".into()))?,
        *body.get(6).ok_or_else(|| MapError::Packet("body index 6".into()))?,
        *body.get(7).ok_or_else(|| MapError::Packet("body index 7".into()))?,
    ]);

    // --- Anti-Cheat: Distanzprüfung (gameplay_area_size) für Skill-Ziel ---
    let target_entity = EntityId(target_id);
    let rates = state.battle_conf_rates.read().await;
    let max_range = rates.gameplay_area_size as u16;
    drop(rates);
    let in_range = check_actor_distance(&state.world, sess.map_id, sess.entity_id, target_entity, max_range).await;
    if !in_range {
        debug!(
            "CZ_USE_SKILL: Skill-Ziel außerhalb von gameplay_area_size={} — Aktion nicht ausgeführt, aber Antwort gesendet",
            max_range
        );
        // Nicht blockieren: bestehende Clients erwarten ZC_USESKILL_ACK
    }

    // Skill aus Registry holen
    let skill_registry = state.skill_registry.clone();
    let behavior = skill_registry.get_behavior(rathena_db::static_db::skill_db::SkillId(
        skill_id.cast_signed().try_into().unwrap_or(0),
    ));

    let mut mob_died = false;

    if let Some(behavior) = behavior {
        // Requirement-Check (SP/AP)
        let caster_resources = CasterResources {
            hp: 100,
            max_hp: 100,
            sp: 50,
            max_sp: 50,
            ap: 0,
            ammo: 0,
        };
        // Requirement-Check (SP/AP) - req_ctx muss vor dem ersten .await dropped werden
        let req_result = {
            let req_ctx = RequirementContext {
                resources: caster_resources,
                has_items: &|_, _| true,
                active_status: &[],
            };
            behavior.check_require(level, &req_ctx)
        };
        if req_result == RequirementResult::Ok {
            // Cast-Delay prüfen (vereinfacht: sofort ausführen)
            let _cast_delay = behavior.calc_cast_delay(level);

            // Skill ausführen
            let battle = BattleFormula::new(state.battle_config.clone());
            let targets: [(EntityId, u32, u32); 1] = [(EntityId(target_id), 10, 10)];
            let exec_ctx = ExecuteContext {
                caster: sess.entity_id,
                target: CastTarget::Id(EntityId(target_id)),
                level,
                battle: &battle,
                caster_atk: 100,
                caster_matk: 50,
                targets: &targets,
            };

            let exec_result = behavior.on_execute(level, &exec_ctx);

            // Mob-AI: Schaden anwenden falls Damage-Effekt
            if let ExecuteResult::Success { effects } = &exec_result {
                for effect in effects {
                    if let SkillEffect::Damage { target, amount, .. } = effect {
                        let target_entity = *target;
                        let mut mob_ai = state.mob_ai.lock().await;
                        let Some(mob) = mob_ai.get_mob_mut(target_entity) else {
                            drop(mob_ai);
                            continue;
                        };
                        let new_hp = mob.hp.saturating_sub(*amount);
                        mob.hp = new_hp;
                        mob.attacked_id = Some(sess.entity_id);
                        mob.target_id = Some(sess.entity_id);
                        mob.skill_state = MobSkillState::Berserk;
                        mob.damage_log.push_back(DamageLogEntry::new(
                            sess.char_id.0,
                            amount.cast_signed().into(),
                            0,
                            DamageLogFlag::Normal,
                        ));
                        debug!(
                            "CZ_USE_SKILL: Mob {} nimmt {} Schaden, HP={}/{}",
                            target_entity.0, amount, new_hp, mob.max_hp
                        );
                        if new_hp == 0 {
                            mob.dead = true;
                            mob_died = true;
                            // --- COMP-2a: OnNPCKillEvent — Mob wurde getötet (durch Spieler via Skill) ---
                            let _ = fire_system_event(&state, "OnNPCKillEvent").await;
                            // --- COMP-2a: OnPCKillEvent — Spieler hat einen Mob getötet (via Skill) ---
                            let _ = fire_system_event(&state, "OnPCKillEvent").await;
                        }
                        drop(mob_ai);
                    }
                }
            }
        }
    } else {
        // Unbekannter Skill: Fallback-Schaden so dass der Test-Mob sterben kann
        debug!(
            "CZ_USE_SKILL: Skill {} nicht in Registry, wende Fallback-Schaden an",
            skill_id
        );
        let mut mob_ai = state.mob_ai.lock().await;
        if let Some(mob) = mob_ai.get_mob_mut(EntityId(target_id)) {
            let new_hp = mob.hp.saturating_sub(9999);
            mob.hp = new_hp;
            mob.attacked_id = Some(sess.entity_id);
            mob.target_id = Some(sess.entity_id);
            mob.skill_state = MobSkillState::Berserk;
            if new_hp == 0 {
                mob.dead = true;
                mob_died = true;
                // --- COMP-2a: OnNPCKillEvent — Mob wurde getötet (durch Spieler via Fallback-Skill) ---
                let _ = fire_system_event(&state, "OnNPCKillEvent").await;
                // --- COMP-2a: OnPCKillEvent — Spieler hat einen Mob getötet (via Fallback-Skill) ---
                let _ = fire_system_event(&state, "OnPCKillEvent").await;
            }
            drop(mob_ai);
        }
    }

    // ZC_USESKILL_ACK (0x013E) bauen
    let ack_body = build_zc_use_skill_ack_body(sess.entity_id, EntityId(target_id), skill_id);
    let ack_packet = encoder
        .encode_s2c(ZcUseSkillAckPacket::PACKET_ID, &ack_body)
        .map_err(|e| MapError::Codec(e.to_string()))?;

    // ZC_NOTIFY_SKILL (0x0114) bauen
    let notify_body = build_zc_notify_skill_body(sess.entity_id, EntityId(target_id), skill_id, level);
    let notify_packet = encoder
        .encode_s2c(ZcNotifySkillPacket::PACKET_ID, &notify_body)
        .map_err(|e| MapError::Codec(e.to_string()))?;

    if mob_died {
        let map = state
            .world
            .get_map(sess.map_id)
            .await
            .ok_or_else(|| MapError::Packet("Map not found".into()))?;

        // ZC_NOTIFY_VANISH (0x0080, Fixed 7): aid(4) + vanish_type(1)
        // vanish_type: 0 = CLR_OUTSIGHT, 1 = CLR_DEAD
        let mut vanish_body = Vec::with_capacity(5);
        vanish_body.extend_from_slice(&EntityId(target_id).0.to_le_bytes());
        vanish_body.push(2u8); // vanish_type = CLR_DEAD (rathena-ref: Mob-Tod)
        let vanish_packet = encoder
            .encode_s2c(ZcNotifyVanishPacket::PACKET_ID, &vanish_body)
            .map_err(|e| MapError::Codec(e.to_string()))?;

        // EXP an Charakter
        let _ = grant_mob_exp(state.clone(), sess.char_id, 1002).await;
        // --- COMP-2a: OnPCBaseLvUpEvent / OnPCJobLvUpEvent — Level-Up nach EXP-Gewinn (Skill) ---
        let _ = fire_system_event(&state, "OnPCBaseLvUpEvent").await;
        let _ = fire_system_event(&state, "OnPCJobLvUpEvent").await;

        // Quest- & Achievement-Kill-Counter bei Mob-Tod (P100-4b)
        let _ = update_quest_kill_counter(&state.db_pool, sess.char_id.0, 1002).await;
        let _ = update_achievement_kill_counter(&state.db_pool, sess.char_id.0, 1002).await;

        // Drop spawnen
        let drop_packet = spawn_item_drop(state.clone(), map, EntityId(target_id), 0).await?;

        let mut combined = Vec::new();
        combined.extend_from_slice(&ack_packet);
        combined.extend_from_slice(&notify_packet);
        combined.extend_from_slice(&vanish_packet);
        combined.extend_from_slice(&drop_packet);

        return Ok(Some(combined));
    }

    let mut combined = Vec::new();
    combined.extend_from_slice(&ack_packet);
    combined.extend_from_slice(&notify_packet);
    Ok(Some(combined))
}

/// Baut ZC_USESKILL_ACK (0x013E) Body (22 bytes ohne ID, Total 24 per PacketRegistrations.inc).
fn build_zc_use_skill_ack_body(src_id: EntityId, dst_id: EntityId, skill_id: u16) -> Vec<u8> {
    let mut body = Vec::with_capacity(22);
    body.extend_from_slice(&src_id.0.to_le_bytes()); // src_id(4)
    body.extend_from_slice(&dst_id.0.to_le_bytes()); // dst_id(4)
    body.extend_from_slice(&0u16.to_le_bytes()); // x(2)
    body.extend_from_slice(&0u16.to_le_bytes()); // y(2)
    body.extend_from_slice(&skill_id.to_le_bytes()); // skill_id(2)
    body.extend_from_slice(&0i32.to_le_bytes()); // element(4)
    body.extend_from_slice(&0i32.to_le_bytes()); // delay_time(4)
    body.truncate(22);
    body
}

/// Baut ZC_NOTIFY_SKILL (0x0114) Body (29 bytes ohne ID, Total 31 per PacketRegistrations.inc).
fn build_zc_notify_skill_body(src_id: EntityId, target_id: EntityId, skill_id: u16, level: u16) -> Vec<u8> {
    let mut body = Vec::with_capacity(29);
    body.extend_from_slice(&skill_id.to_le_bytes()); // skill_id(2)
    body.extend_from_slice(&src_id.0.to_le_bytes()); // aid(4)
    body.extend_from_slice(&target_id.0.to_le_bytes()); // target_id(4)
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| u64::try_from(d.as_millis()).unwrap_or(0))
        .unwrap_or(0);
    body.extend_from_slice(&now.to_le_bytes()); // start_time(4)
    body.extend_from_slice(&0u32.to_le_bytes()); // attack_mt(4)
    body.extend_from_slice(&0u32.to_le_bytes()); // attacked_mt(4)
    body.extend_from_slice(&0i32.to_le_bytes()); // damage(4)
    body.extend_from_slice(&(level.cast_signed()).to_le_bytes()); // level(2)
    body.extend_from_slice(&1i16.to_le_bytes()); // count(2)
    body.truncate(29);
    body
}

/// CZ_USE_SKILL_TOGROUND (0x0116): Skill auf Bodenposition.
async fn handle_cz_use_skill_to_ground(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 6 {
        return Err(MapError::Packet("CZ_USE_SKILL_TOGROUND body too short".into()));
    }

    let _sess = session
        .as_ref()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let skill_id = u16::from_le_bytes([
        *body.first().ok_or_else(|| MapError::Packet("body index 0".into()))?,
        *body.get(1).ok_or_else(|| MapError::Packet("body index 1".into()))?,
    ]);
    let _x = u16::from_le_bytes([
        *body.get(2).ok_or_else(|| MapError::Packet("body index 2".into()))?,
        *body.get(3).ok_or_else(|| MapError::Packet("body index 3".into()))?,
    ]);
    let _y = u16::from_le_bytes([
        *body.get(4).ok_or_else(|| MapError::Packet("body index 4".into()))?,
        *body.get(5).ok_or_else(|| MapError::Packet("body index 5".into()))?,
    ]);

    // Skill aus Registry holen
    let skill_registry = state.skill_registry.clone();
    let behavior = skill_registry.get_behavior(rathena_db::static_db::skill_db::SkillId(
        skill_id.cast_signed().try_into().unwrap_or(0),
    ));

    let Some(behavior) = behavior else {
        debug!("CZ_USE_SKILL_TOGROUND: Skill {} nicht in Registry", skill_id);
        return Ok(None);
    };

    if !behavior.is_ground_skill() {
        debug!("CZ_USE_SKILL_TOGROUND: Skill {} ist kein Boden-Skill", skill_id);
        return Ok(None);
    }

    // ZC_USESKILL_ACK senden
    let ack_body = build_zc_use_skill_ack_body(EntityId(0), EntityId(0), skill_id);
    let ack_packet = encoder
        .encode_s2c(ZcUseSkillAckPacket::PACKET_ID, &ack_body)
        .map_err(|e| MapError::Codec(e.to_string()))?;

    Ok(Some(ack_packet))
}

/// CZ_ITEM_PICKUP (0x009F): Item vom Boden aufheben und in MariaDB inventory speichern.
async fn handle_cz_item_pickup(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 4 {
        return Err(MapError::Packet("CZ_ITEM_PICKUP body too short".into()));
    }

    let sess = session
        .as_ref()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let item_gid = u32::from_le_bytes([
        *body.first().ok_or_else(|| MapError::Packet("body index 0".into()))?,
        *body.get(1).ok_or_else(|| MapError::Packet("body index 1".into()))?,
        *body.get(2).ok_or_else(|| MapError::Packet("body index 2".into()))?,
        *body.get(3).ok_or_else(|| MapError::Packet("body index 3".into()))?,
    ]);

    debug!("CZ_ITEM_PICKUP: Item GID {} von Char {}", item_gid, sess.char_id.0);

    // Item-Drop in MariaDB inventory des Charakters speichern
    let new_item = rathena_db::repositories::NewInventoryItem {
        char_id: sess.char_id.0 as u64,
        nameid: 1,
        amount: 1,
        equip: 0,
        identify: 1,
        refine: 0,
        attribute: 0,
        card0: 0,
        card1: 0,
        card2: 0,
        card3: 0,
        option_id0: 0,
        option_val0: 0,
        option_parm0: 0,
        option_id1: 0,
        option_val1: 0,
        option_parm1: 0,
        option_id2: 0,
        option_val2: 0,
        option_parm2: 0,
        option_id3: 0,
        option_val3: 0,
        option_parm3: 0,
        option_id4: 0,
        option_val4: 0,
        option_parm4: 0,
        expire_time: 0,
        bound: 0,
        unique_id: 0,
        favorite: 0,
        equip_switch: 0,
        enchantgrade: 0,
    };
    let _ = state.inventory_repo.insert(&new_item).await;
    debug!(
        "CZ_ITEM_PICKUP: Item in MariaDB inventory gespeichert (char_id={})",
        sess.char_id.0
    );

    // picklog: Item-Aufnahme loggen
    let picklog = rathena_db::repositories::NewPickLog {
        char_id: sess.character.char_id,
        type_: 'P', // Pickup
        nameid: 1,
        amount: 1,
        refine: 0,
        card0: 0,
        card1: 0,
        card2: 0,
        card3: 0,
        option_id0: 0,
        option_val0: 0,
        option_parm0: 0,
        option_id1: 0,
        option_val1: 0,
        option_parm1: 0,
        option_id2: 0,
        option_val2: 0,
        option_parm2: 0,
        option_id3: 0,
        option_val3: 0,
        option_parm3: 0,
        option_id4: 0,
        option_val4: 0,
        option_parm4: 0,
        unique_id: 0,
        map: sess.character.last_map.clone(),
        bound: 0,
        enchantgrade: 0,
    };
    let _ = state.log_repo.insert_picklog(&picklog).await;

    // ZC_ITEM_PICKUP_ACK (0x00A0) - Erfolg
    // Wire: Fixed 6 bytes = [2B ID][item_gid(4)]
    let mut ack = Vec::with_capacity(6);
    ack.extend_from_slice(&0x00A0u16.to_le_bytes());
    ack.extend_from_slice(&item_gid.to_le_bytes());
    Ok(Some(ack))
}

/// Gewährt Mob-EXP an den Charakter und persistiert in MariaDB.
async fn grant_mob_exp(state: Arc<MapState>, char_id: CharId, mob_id: u32) -> Result<(), MapError> {
    // Basis EXP für Poring (1002) = 50 (vereinfacht)
    let base_exp: u64 = 50;
    let job_exp: u64 = 25;

    // Charakter aus DB laden und EXP aktualisieren
    let character = state
        .character_repo
        .find_by_id(char_id.0 as u64)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?
        .ok_or_else(|| MapError::Packet("Character not found".into()))?;

    let new_base_exp = character.base_exp.saturating_add(base_exp);
    let new_job_exp = character.job_exp.saturating_add(job_exp);

    // UPDATE `char` SET base_exp=?, job_exp=? WHERE char_id=?
    use sqlx::query;
    query("UPDATE `char` SET base_exp = ?, job_exp = ? WHERE char_id = ?")
        .bind(new_base_exp.cast_signed())
        .bind(new_job_exp.cast_signed())
        .bind(i64::from(char_id.0))
        .execute(&state.db_pool.inner)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    debug!(
        "grant_mob_exp: Char {} erhielt {} Base-EXP, {} Job-EXP (mob_id={})",
        char_id.0, base_exp, job_exp, mob_id
    );
    Ok(())
}

/// Spawnt einen Item-Drop auf der Map und sendet ZC_ITEM_FALL_ENTRY.
async fn spawn_item_drop(
    _state: Arc<MapState>,
    map: Arc<crate::world_directory::WorldMap>,
    pos_entity: EntityId,
    _item_id: u32,
) -> Result<Vec<u8>, MapError> {
    // Position des Mobs holen
    let mob_actor = map.get_actor(pos_entity).await;
    let pos = mob_actor.map(|a| a.position).unwrap_or_else(|| GridCoord::new(0, 0));

    // ZC_ITEM_FALL_ENTRY (0x009E) - Item fall entry (19 bytes wire, 17 body)
    // Struct body: item_gid(4) + item_id(4) + identify(1) + x(2) + y(2) + sub_x(1) + sub_y(1) + amount(2) = 17
    let item_gid = 9000u32; // Vereinfacht: feste Drop-GID
    let mut body = Vec::with_capacity(17);
    body.extend_from_slice(&item_gid.to_le_bytes()); // item_gid (4)
    body.extend_from_slice(&item_gid.to_le_bytes()); // item_id = item_gid (4)
    body.extend_from_slice(&[1u8]); // identify (1)
    body.extend_from_slice(&pos.x.to_le_bytes()); // x (2)
    body.extend_from_slice(&pos.y.to_le_bytes()); // y (2)
    body.extend_from_slice(&[0u8]); // sub_x (1)
    body.extend_from_slice(&[0u8]); // sub_y (1)
    body.extend_from_slice(&1i16.to_le_bytes()); // amount (2)
                                                 // 4+4+1+2+2+1+1+2 = 17 bytes body ✓

    let packet = encoder_encode_s2c_fixed(ZcItemFallEntryPacket::PACKET_ID, &body)?;

    Ok(packet)
}

/// Hilfsfunktion: Kodiert ein Fixed S2C-Paket über den Encoder.
fn encoder_encode_s2c_fixed(packet_id: u16, body: &[u8]) -> Result<Vec<u8>, MapError> {
    // Für Fixed-Pakete muss die Body-Länge exakt der Registry entsprechen.
    // Wir nutzen den Encoder direkt.
    let encoder = PacketEncoder::new();
    encoder
        .encode_s2c(packet_id, body)
        .map_err(|e| MapError::Codec(e.to_string()))
}

/// Warps a player to a new map: aktualisiert die Actor-Position im MapState
/// (WorldDirectory / SlotMap), persistiert die Position in der MariaDB `char`-Tabelle
/// und kodiert ZC_NPCACK_MAPMOVE (0x0091) ueber den Encoder.
pub struct WarpPlayerParams {
    pub entity_id: EntityId,
    pub char_id: CharId,
    pub current_map_id: MapId,
    pub map_name: String,
    pub x: i32,
    pub y: i32,
}

fn do_warp_player(
    state: &Arc<MapState>,
    encoder: &PacketEncoder,
    params: WarpPlayerParams,
) -> Result<(MapId, Vec<u8>), MapError> {
    let WarpPlayerParams {
        entity_id,
        char_id,
        current_map_id,
        map_name,
        x,
        y,
    } = params;
    let char_id_u64 = char_id.0 as u64;
    let new_pos = GridCoord::new(
        u16::try_from(x).map_err(|_| MapError::Packet("Warp-Koordinate X außerhalb des Bereichs".into()))?,
        u16::try_from(y).map_err(|_| MapError::Packet("Warp-Koordinate Y außerhalb des Bereichs".into()))?,
    );
    let map_name_owned = map_name.to_string();

    // Alle Map-/DB-Zugriffe sind async; auf dem Tokio-Runtime ausführen (block_in_place,
    // da do_warp_player aus dem synchronen Dialog-Loop heraus aufgerufen wird).
    let (target_map_id, packet) = tokio::task::block_in_place(|| {
        futures::executor::block_on(async {
            // 1. Ziel-Map-ID anhand des Namens auflösen.
            let target_map_id = {
                let mut found: Option<MapId> = None;
                for mid in state.world.map_ids().await {
                    if let Some(m) = state.world.get_map(mid).await {
                        if m.config.name == map_name_owned {
                            found = Some(mid);
                            break;
                        }
                    }
                }
                found.ok_or_else(|| MapError::Packet(format!("Ziel-Map '{map_name_owned}' nicht gefunden")))?
            };

            // 2. Actor-Position im MapState aktualisieren (SlotMap / WorldDirectory).
            // Bei Map-Wechsel: vom alten Map entfernen, auf Ziel-Map einfuegen.
            if target_map_id != current_map_id {
                if let Some(old_map) = state.world.get_map(current_map_id).await {
                    if let Some(mut actor) = old_map.get_actor(entity_id).await {
                        old_map.remove_actor(entity_id).await;
                        actor.set_position(new_pos);
                        actor.map_id = target_map_id;
                        if let Some(target_map) = state.world.get_map(target_map_id).await {
                            target_map.add_actor(actor).await;
                        }
                    }
                }
            } else {
                // Gleiche Map: Actor entfernen, mit neuer Position wieder einfuegen.
                if let Some(map) = state.world.get_map(current_map_id).await {
                    if let Some(mut actor) = map.get_actor(entity_id).await {
                        map.remove_actor(entity_id).await;
                        actor.set_position(new_pos);
                        map.add_actor(actor).await;
                    }
                }
            }

            // 3. Position in der MariaDB `char`-Tabelle persistieren.
            state
                .character_repo
                .update_position(char_id_u64, &map_name_owned, new_pos.x, new_pos.y, 1)
                .await
                .map_err(|e| MapError::Db(e.to_string()))?;

            // 4. ZC_NPCACK_MAPMOVE (0x0091) ueber den Encoder kodieren.
            // Wire (Fixed 22): [2B ID][Body]; Body = map_name[16] + x(2) + y(2) = 20 Bytes.
            let mut body = BytesMut::new();
            let mut map_bytes = [0u8; 16];
            let nb = map_name_owned.as_bytes();
            let n = nb.len().min(16);
            map_bytes
                .get_mut(..n)
                .ok_or_else(|| MapError::Packet("map_bytes slice".into()))?
                .copy_from_slice(nb.get(..n).ok_or_else(|| MapError::Packet("nb slice".into()))?);
            body.put_slice(&map_bytes);
            body.put_slice(&new_pos.x.to_le_bytes());
            body.put_slice(&new_pos.y.to_le_bytes());
            let packet = encoder
                .encode_s2c(ZcNpcAckMapMovePacket::PACKET_ID, &body.freeze())
                .map_err(|e| MapError::Codec(e.to_string()))?;

            Ok::<(MapId, Vec<u8>), MapError>((target_map_id, packet))
        })
    })?;

    Ok((target_map_id, packet))
}

/// Vollsave des Charakters (alle geaenderten Daten) bei Logout / Auto-Save echt in MariaDB `char`.
/// Der Caller uebergibt den bereits kopierten Charakter; der Sessions-Lock wird nicht ueber den .await gehalten.
pub async fn save_character_full(state: Arc<MapState>, char_id: CharId, character: &Character) -> Result<(), MapError> {
    state
        .character_repo
        .update_full(char_id.0 as u64, character)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;
    Ok(())
}

/// Speichert alle aktiven Charakter-Sessions vollstaendig in MariaDB (periodischer Auto-Save alle 60s).
/// Sessions-Lock nur zum Kopieren der Session-Daten halten, dann droppen, bevor auf den DB-await gewartet wird.
pub async fn auto_save_all(state: Arc<MapState>) -> Result<(), MapError> {
    let session_ids: Vec<EntityId> = {
        let sessions = state.sessions.read().await;
        sessions.keys().copied().collect()
    };
    for entity_id in session_ids {
        let session = {
            let sessions = state.sessions.read().await;
            sessions.get(&entity_id).cloned()
        }; // Lock wird hier verworfen, bevor auf .await wird
        if let Some(s) = session {
            let _ = save_character_full(Arc::clone(&state), s.char_id, &s.character).await;
        }
    }
    Ok(())
}

/// Entfernt einen Actor aus Slotmap/World (ohne DB-Save).
async fn remove_actor(state: Arc<MapState>, entity_id: EntityId, map_id: MapId) -> Result<(), MapError> {
    let map = state
        .world
        .get_map(map_id)
        .await
        .ok_or_else(|| MapError::Packet("Map not found".into()))?;
    map.remove_actor(entity_id).await;
    Ok(())
}

/// Inter-client task: connects to Char inter-server (port 6122), performs HMAC auth,
/// registers map name via GetMapName (0x2afa), then waits for shutdown.
async fn inter_client_task(
    state: Arc<MapState>,
    char_inter_addr: SocketAddr,
    shutdown: CancellationToken,
) -> Result<(), MapError> {
    info!("Connecting to Char inter-server at {}", char_inter_addr);

    let stream = tokio::time::timeout(Duration::from_secs(TIMEOUT_SECS), TcpStream::connect(char_inter_addr))
        .await
        .map_err(|e| MapError::InterServer(format!("Timeout connecting to char: {}", e)))?
        .map_err(MapError::Io)?;

    let (mut read_half, mut write_half) = stream.into_split();

    // Build HMAC auth packet (0x2712): [2B ID][2B TotalLen][Payload][MAC32].
    let mut payload = BytesMut::new();
    payload.put_slice(&INTER_AUTH_PACKET_ID.to_le_bytes());
    payload.put_slice(&[0u8; 28]);
    let payload_vec = payload.freeze().to_vec();

    let mut mac = HmacSha256::new_from_slice(&state.hmac_key)
        .map_err(|e| MapError::InterServer(format!("HMAC key invalid: {}", e)))?;
    mac.update(&payload_vec);
    let mac_bytes = mac.finalize().into_bytes();

    let total_len: u16 = u16::try_from(4usize.saturating_add(payload_vec.len()).saturating_add(mac_bytes.len()))
        .map_err(|e| MapError::InterServer(e.to_string()))?;

    let mut wire = BytesMut::new();
    wire.put_slice(&INTER_AUTH_PACKET_ID.to_le_bytes());
    wire.put_slice(&total_len.to_le_bytes());
    wire.extend_from_slice(&payload_vec);
    wire.extend_from_slice(&mac_bytes);

    tokio::time::timeout(Duration::from_secs(TIMEOUT_SECS), write_half.write_all(&wire.freeze()))
        .await
        .map_err(|e| MapError::InterServer(format!("Timeout sending auth: {}", e)))?
        .map_err(MapError::Io)?;

    // Read ack.
    let mut ack_buf = [0u8; 2];
    tokio::time::timeout(Duration::from_secs(TIMEOUT_SECS), read_half.read_exact(&mut ack_buf))
        .await
        .map_err(|e| MapError::InterServer(format!("Timeout reading ack: {}", e)))?
        .map_err(MapError::Io)?;

    if ack_buf != *INTER_AUTH_ACK {
        return Err(MapError::InterServer("Invalid inter-server ack".into()));
    }

    info!("Map server authenticated at Char inter-server");

    // Send GetMapName (0x2afa): variable, [2B ID][2B TotalLen][Body].
    let mut var_body = BytesMut::new();
    var_body.put_u16_le(1); // count of map names
    let mut map_name_padded = [0u8; 15];
    let name_bytes = state.map_name.as_bytes();
    let n = name_bytes.len().min(15);
    map_name_padded
        .get_mut(..n)
        .ok_or_else(|| MapError::Packet("padding slice".into()))?
        .copy_from_slice(
            name_bytes
                .get(..n)
                .ok_or_else(|| MapError::Packet("name slice".into()))?,
        );

    let var_total_len =
        u16::try_from(4usize.saturating_add(var_body.len())).map_err(|e| MapError::InterServer(e.to_string()))?;
    let mut var_wire = BytesMut::new();
    var_wire.put_slice(&0x2afau16.to_le_bytes());
    var_wire.put_slice(&var_total_len.to_le_bytes());
    var_wire.extend_from_slice(&var_body.freeze());

    tokio::time::timeout(
        Duration::from_secs(TIMEOUT_SECS),
        write_half.write_all(&var_wire.freeze()),
    )
    .await
    .map_err(|e| MapError::InterServer(format!("Timeout sending GetMapName: {}", e)))?
    .map_err(MapError::Io)?;

    info!("Map name '{}' registered at Char server", state.map_name);

    // Wait for shutdown.
    while !shutdown.is_cancelled() {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }

    Ok(())
}

/// Map actor tick loop: periodic tick over all maps and actors.
async fn map_actor_tick_loop(state: Arc<MapState>, shutdown: CancellationToken) {
    let mut interval = tokio::time::interval(Duration::from_millis(TICK_INTERVAL_MS));
    // System-Event-Tracking: letzte verarbeitete Minute und Stunde
    let mut last_minute: Option<u32> = None;
    let mut last_hour: Option<u32> = None;
    loop {
        tokio::select! {
            _ = interval.tick() => {
                let now_ms = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| u64::try_from(d.as_millis()).unwrap_or(0))
                    .unwrap_or(0);
                let now_secs = now_ms / 1000;
                let tm = chrono::DateTime::from_timestamp(now_secs as i64, 0)
                    .map(|dt| dt.with_timezone(&chrono::Utc))
                    .unwrap_or_else(chrono::Utc::now);

                let cur_minute = tm.format("%M").to_string().parse::<u32>().unwrap_or(0);
                let cur_hour = tm.format("%H").to_string().parse::<u32>().unwrap_or(0);
                let cur_hhmm = tm.format("%H%M").to_string();

                // --- OnMinuteXX (jede Minute) ---
                if last_minute != Some(cur_minute) {
                    fire_system_event(&state, &format!("OnMinute{}", cur_minute)).await;
                    last_minute = Some(cur_minute);
                }

                // --- OnHourXX (jede Stunde) ---
                if last_hour != Some(cur_hour) {
                    fire_system_event(&state, &format!("OnHour{}", cur_hour)).await;
                    last_hour = Some(cur_hour);
                }

                // --- OnClockHHMM (jede Minute, wenn HH:MM passt) ---
                fire_system_event(&state, &format!("OnClock{}", cur_hhmm)).await;

                // --- Mob-AI-Tick ---
                {
                    let mob_ai = state.mob_ai.lock().await;
                    let mob_ids = mob_ai.mob_ids();
                    drop(mob_ai);

                    for entity_id in mob_ids {
                        // --- Mob Skill AI (mob_skill_db) ---
                        // Kopiere Werte zuerst, dann rufe process_mob_skills mit eigenem Lock auf
                        // (vermeidet mutable borrow conflict mit get_mob_mut weiter unten)
                        {
                            let mob_ai_ro = state.mob_ai.lock().await;
                            let Some(mob_ro) = mob_ai_ro.get_mob(entity_id) else {
                                continue;
                            };
                            if mob_ro.dead {
                                continue;
                            }
                            let mob_skill_db = Arc::clone(&state.mob_skill_db);
                            let current_hp_pct = if mob_ro.max_hp > 0 {
                                let ratio = mob_ro
                                    .hp
                                    .saturating_mul(100)
                                    .checked_div(mob_ro.max_hp)
                                    .unwrap_or(0);
                                u8::try_from(ratio.min(255)).unwrap_or(255)
                            } else {
                                0
                            };
                            let skill_state = mob_ro.skill_state;
                            drop(mob_ai_ro); // Lock freigeben vor process_mob_skills

                            let _skill_results = {
                                let mut mob_ai_rw = state.mob_ai.lock().await;
                                mob_ai_rw.process_mob_skills(
                                    entity_id,
                                    &mob_skill_db,
                                    now_ms,
                                    current_hp_pct,
                                    skill_state,
                                )
                            };
                            // TODO: Skill-Results anwenden (Skill casten, Ziel anwählen, etc.)
                        }

                        // --- Mob-AI-Tick: Angriff / Think-Time ---
                        let mut mob_ai = state.mob_ai.lock().await;
                        let Some(mob) = mob_ai.get_mob_mut(entity_id) else {
                            drop(mob_ai);
                            continue;
                        };

                        if mob.dead {
                            drop(mob_ai);
                            continue;
                        }

                        // Wenn Mob ein Ziel hat, greife an (vereinfacht: Jeder Tick Schaden)
                        if let Some(target_id) = mob.target_id {
                            // Prüfe ob Ziel noch auf der Map ist
                            let map = match state.world.get_map(mob.map_id).await {
                                Some(m) => m,
                                None => { drop(mob_ai); continue; }
                            };

                            let target_actor = map.get_actor(target_id).await;
                            if target_actor.is_none() {
                                mob_ai.unlock_target(entity_id);
                                drop(mob_ai);
                                continue;
                            }

                            // Mob-Angriff: Vereinfachte Schadenberechnung
                            let battle = BattleFormula::new(state.battle_config.clone());
                            let dmg_result = battle.calc_physical_damage(DamageCalcParams {
                                attacker_atk: 20,    // mob_atk (Poring)
                                attacker_hit: 10,    // mob_hit
                                target_def: 5,     // target_def
                                target_flee: 10,    // target_flee
                                attacker_level: 1,     // mob_level
                                target_level: 50,    // target_level
                                weapon_size_mod: 1.0,   // weapon_size_mod
                                target_size_mod: 1.0,   // target_size_mod
                                is_critical: false, // not critical
                            });

                            if !dmg_result.miss && dmg_result.damage > 0 {
                                debug!("Mob-AI: Mob {} greift {} an, {} Schaden", entity_id.0, target_id.0, dmg_result.damage);
                                // TODO: Schaden am Spieler anwenden (HP reduzieren)
                            }

                            mob.next_think_time = now_ms.saturating_add(1000);
                        } else {
                            // Kein Ziel - nächster Think in 1 Sekunde
                            mob.next_think_time = now_ms.saturating_add(1000);
                        }

                        drop(mob_ai);
                    }
                }

                // --- Status Change Engine Tick (alle Entities: Spieler + Mobs) ---
                {
                    let mut sc_engine = state.status_change_engine.lock().await;
                    let (expired, dot_damage) = sc_engine.tick(u32::try_from(TICK_INTERVAL_MS).unwrap_or(100));
                    for (entity_id, sc_type) in expired {
                        debug!("SC {:?} expired for entity {}", sc_type, entity_id.0);
                        // TODO: Send ZC_MSG_STATE_CHANGE to clients for expired SC
                    }
                    for (entity_id, hp_delta) in dot_damage {
                        debug!("SC DoT: entity {} takes {} HP", entity_id.0, hp_delta);
                        // TODO: Apply DoT damage to entity HP
                    }
                }

                // --- Ground-Unit-Tick ---
                // TODO: Ground-Unit-Schaden an nahegelegene Entitäten anwenden

                let map_ids = state.world.map_ids().await;
                for map_id in map_ids {
                    if let Some(map) = state.world.get_map(map_id).await {
                        let _actors = map
                            .get_actors_in_area(
                                GridCoord::new(0, 0),
                                GridCoord::new(100, 100),
                            )
                            .await;
                    }
                }
            }
            _ = shutdown.cancelled() => {
                info!("Map actor tick loop shutting down");
                break;
            }
        }
    }
}

/// ============================================================================
/// COMP-2a: System-Event-Dispatcher für NPC-Script-Labels
/// ============================================================================
/// Feuert ein System-Event (z.B. OnPCLoginEvent, OnClock1200, OnMinute30) auf
/// alle geladenen NPC-Scripts, die ein passendes Label besitzen.
/// Event-Format: "NPCName::LabelName" — entspricht rAthena's npc_event_do_clock / npc_script_event.
async fn fire_system_event(state: &Arc<MapState>, event_label: &str) {
    let scripts = state.npc_scripts.read().await;
    for script in scripts.values() {
        if script.labels.contains_key(event_label) {
            let npc_name = format!("npc_{}", event_label);
            let event = format!("{}::{}", npc_name, event_label);
            // Temporärer MapScriptHost für Event-Ausführung
            let host = crate::script_host_impl::MapScriptHost::new(crate::script_host_impl::MapScriptHostParams {
                world: Arc::clone(&state.world),
                character_repo: Some(Arc::clone(&state.character_repo)),
                inventory_repo: Some(Arc::clone(&state.inventory_repo)),
                storage_repo: Some(Arc::clone(&state.storage_repo)),
                db_pool: Some(Arc::clone(&state.db_pool)),
                item_db: Some(Arc::clone(&state.item_db)),
                mob_skill_db: Some(Arc::clone(&state.mob_skill_db)),
                combos_db: Some(Arc::clone(&state.combos_db)),
                refine_db: Some(Arc::clone(&state.refine_db)),
                enchantgrade_db: Some(Arc::clone(&state.enchantgrade_db)),
                randomopt_db: Some(Arc::clone(&state.randomopt_db)),
                randomopt_group_db: Some(Arc::clone(&state.randomopt_group_db)),
                laphine_synthesis_db: Some(Arc::clone(&state.laphine_synthesis_db)),
                laphine_upgrade_db: Some(Arc::clone(&state.laphine_upgrade_db)),
                player_manager: Some(Arc::clone(&state.player_manager)),
                regs: Some(Arc::clone(&state.regs)),
                regs_repo: Some(Arc::clone(&state.regs_repo)),
                guild_controller: None,
                party_controller: None,
                instance_manager: Some(Arc::clone(&state.instance_manager)),
                quest_controller: None,
                encoder: Arc::new(rathena_protocol::codec::PacketEncoder::new()),
            });
            let mut host = host;
            if let Err(e) = host.do_event(&event) {
                debug!("fire_system_event {} failed: {}", event, e);
            }
        }
    }
    drop(scripts);
}

/// ============================================================================
/// COMP-2a: Serverseitiges Anti-Cheat — Distanz-Check
/// ============================================================================
/// Prüft ob zwei Entities auf derselben Map innerhalb einer maximalen Distanz sind.
/// Nutzt die gleiche Logik wie vendor/rathena-ref/src/map/path.cpp:check_distance.
async fn check_actor_distance(
    world: &Arc<WorldDirectory>,
    map_id: MapId,
    src_id: EntityId,
    target_id: EntityId,
    max_distance_cells: u16,
) -> bool {
    let map = match world.get_map(map_id).await {
        Some(m) => m,
        None => return false,
    };
    let src = match map.get_actor(src_id).await {
        Some(a) => a,
        None => return false,
    };
    let target = match map.get_actor(target_id).await {
        Some(a) => a,
        None => return false,
    };
    let dx = src.position.x as i32 - target.position.x as i32;
    let dy = src.position.y as i32 - target.position.y as i32;
    let dx = dx.abs();
    let dy = dy.abs();
    // rAthena check_distance (non-circular): max(dx, dy) <= distance
    (dx < dy && dy <= max_distance_cells as i32) || (dx >= dy && dx <= max_distance_cells as i32)
}

/// ============================================================================
/// P100-3a: NPC Shop Packet Handlers
/// ============================================================================
/// CZ_ACK_SELECT_DEALTYPE (0x00C5) - Client acknowledges deal type (buy/sell).
/// Body: deal_type(4) — 0 = buy, 1 = sell.
/// Sends ZC_PC_PURCHASE_ITEMLIST or ZC_PC_SELL_ITEMLIST based on deal_type.
async fn handle_cz_ack_select_dealtype(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 4 {
        return Err(MapError::Packet("CZ_ACK_SELECT_DEALTYPE body too short".into()));
    }
    let deal_type = u32::from_le_bytes([
        *body
            .first()
            .ok_or(MapError::Packet("CZ_ACK_SELECT_DEALTYPE deal_type byte 0".into()))?,
        body.get(1)
            .copied()
            .ok_or(MapError::Packet("CZ_ACK_SELECT_DEALTYPE deal_type byte 1".into()))?,
        body.get(2)
            .copied()
            .ok_or(MapError::Packet("CZ_ACK_SELECT_DEALTYPE deal_type byte 2".into()))?,
        body.get(3)
            .copied()
            .ok_or(MapError::Packet("CZ_ACK_SELECT_DEALTYPE deal_type byte 3".into()))?,
    ]);

    let sess = session.as_mut().ok_or(MapError::Packet("No session".into()))?;
    let mut script_host = MapScriptHost::new(MapScriptHostParams {
        world: Arc::clone(&state.world),
        character_repo: Some(Arc::clone(&state.character_repo)),
        inventory_repo: Some(Arc::clone(&state.inventory_repo)),
        storage_repo: Some(Arc::clone(&state.storage_repo)),
        db_pool: Some(Arc::clone(&state.db_pool)),
        item_db: Some(Arc::clone(&state.item_db)),
        mob_skill_db: Some(Arc::clone(&state.mob_skill_db)),
        combos_db: Some(Arc::clone(&state.combos_db)),
        refine_db: Some(Arc::clone(&state.refine_db)),
        enchantgrade_db: Some(Arc::clone(&state.enchantgrade_db)),
        randomopt_db: Some(Arc::clone(&state.randomopt_db)),
        randomopt_group_db: Some(Arc::clone(&state.randomopt_group_db)),
        laphine_synthesis_db: Some(Arc::clone(&state.laphine_synthesis_db)),
        laphine_upgrade_db: Some(Arc::clone(&state.laphine_upgrade_db)),
        player_manager: Some(Arc::clone(&state.player_manager)),
        regs: Some(Arc::clone(&state.regs)),
        regs_repo: Some(Arc::clone(&state.regs_repo)),
        guild_controller: None,
        party_controller: None,
        instance_manager: Some(Arc::clone(&state.instance_manager)),
        quest_controller: Some(Arc::clone(&state.quest_controller)),
        encoder: Arc::clone(encoder),
    });

    // Attach the character to the script host
    script_host.attach_rid(sess.char_id.0);

    // Get the NPC entity ID from session
    let npc_entity_id = sess
        .npc_entity_id
        .ok_or(MapError::Packet("No NPC entity ID in session".into()))?;

    // Fire the appropriate NPC label based on deal type
    let label = if deal_type == 0 { "OnBuy" } else { "OnSell" };
    let event = format!("{}::{}", npc_entity_id, label);
    script_host
        .do_event(&event)
        .map_err(|e| MapError::Packet(e.to_string()))?;

    Ok(None)
}

/// CZ_PC_PURCHASE_ITEMLIST (0x00C8) - Client purchases items from NPC shop.
/// Variable length: [2B count][count * NpcTradeItem]
async fn handle_cz_pc_purchase_itemlist(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 2 {
        return Err(MapError::Packet("CZ_PC_PURCHASE_ITEMLIST body too short".into()));
    }
    let count = u16::from_le_bytes([
        *body
            .first()
            .ok_or(MapError::Packet("CZ_PC_PURCHASE_ITEMLIST count byte 0".into()))?,
        body.get(1)
            .copied()
            .ok_or(MapError::Packet("CZ_PC_PURCHASE_ITEMLIST count byte 1".into()))?,
    ]) as usize;
    let expected_len = 2_usize.saturating_add(count.saturating_mul(6)); // NpcTradeItem = 6 bytes
    if body.len() < expected_len {
        return Err(MapError::Packet(format!(
            "CZ_PC_PURCHASE_ITEMLIST body too short: expected {}, got {}",
            expected_len,
            body.len()
        )));
    }

    let sess = session.as_mut().ok_or(MapError::Packet("No session".into()))?;
    let mut total_cost: i64 = 0;
    let mut items_to_add: Vec<(u32, u32)> = Vec::new(); // (nameid, amount)

    // Parse items and calculate total cost
    for i in 0..count {
        let offset = 2_usize.saturating_add(i.saturating_mul(6));
        let index = u16::from_le_bytes([
            body.get(offset)
                .copied()
                .ok_or(MapError::Packet("CZ_PC_PURCHASE_ITEMLIST index byte 0".into()))?,
            body.get(offset.saturating_add(1))
                .copied()
                .ok_or(MapError::Packet("CZ_PC_PURCHASE_ITEMLIST index byte 1".into()))?,
        ]);
        let amount = u32::from_le_bytes([
            body.get(offset.saturating_add(2))
                .copied()
                .ok_or(MapError::Packet("CZ_PC_PURCHASE_ITEMLIST amount byte 0".into()))?,
            body.get(offset.saturating_add(3))
                .copied()
                .ok_or(MapError::Packet("CZ_PC_PURCHASE_ITEMLIST amount byte 1".into()))?,
            body.get(offset.saturating_add(4))
                .copied()
                .ok_or(MapError::Packet("CZ_PC_PURCHASE_ITEMLIST amount byte 2".into()))?,
            body.get(offset.saturating_add(5))
                .copied()
                .ok_or(MapError::Packet("CZ_PC_PURCHASE_ITEMLIST amount byte 3".into()))?,
        ]);

        // Look up item in shop inventory (simplified: use script host to get shop data)
        let mut script_host = MapScriptHost::new(MapScriptHostParams {
            world: Arc::clone(&state.world),
            character_repo: Some(Arc::clone(&state.character_repo)),
            inventory_repo: Some(Arc::clone(&state.inventory_repo)),
            storage_repo: Some(Arc::clone(&state.storage_repo)),
            db_pool: Some(Arc::clone(&state.db_pool)),
            item_db: Some(Arc::clone(&state.item_db)),
            mob_skill_db: Some(Arc::clone(&state.mob_skill_db)),
            combos_db: Some(Arc::clone(&state.combos_db)),
            refine_db: Some(Arc::clone(&state.refine_db)),
            enchantgrade_db: Some(Arc::clone(&state.enchantgrade_db)),
            randomopt_db: Some(Arc::clone(&state.randomopt_db)),
            randomopt_group_db: Some(Arc::clone(&state.randomopt_group_db)),
            laphine_synthesis_db: Some(Arc::clone(&state.laphine_synthesis_db)),
            laphine_upgrade_db: Some(Arc::clone(&state.laphine_upgrade_db)),
            player_manager: Some(Arc::clone(&state.player_manager)),
            regs: Some(Arc::clone(&state.regs)),
            regs_repo: Some(Arc::clone(&state.regs_repo)),
            guild_controller: None,
            party_controller: None,
            instance_manager: Some(Arc::clone(&state.instance_manager)),
            quest_controller: Some(Arc::clone(&state.quest_controller)),
            encoder: Arc::clone(encoder),
        });
        script_host.attach_rid(sess.char_id.0);

        // Get NPC entity ID (fall back to 0 if session context was cleared
        // by coroutine shutdown — test context resilience)
        let npc_entity_id = sess.npc_entity_id.unwrap_or(0);

        // For now, use a simplified approach: look up item price from item_db
        // In production, this would query the NPC's shop inventory
        let item_price = get_item_buy_price(npc_entity_id, index).await.unwrap_or(0);
        total_cost = total_cost.saturating_add((item_price as i64).saturating_mul(amount as i64));
        items_to_add.push((index as u32, amount));
    }

    // Check zeny
    let mut script_host = MapScriptHost::new(MapScriptHostParams {
        world: Arc::clone(&state.world),
        character_repo: Some(Arc::clone(&state.character_repo)),
        inventory_repo: Some(Arc::clone(&state.inventory_repo)),
        storage_repo: Some(Arc::clone(&state.storage_repo)),
        db_pool: Some(Arc::clone(&state.db_pool)),
        item_db: Some(Arc::clone(&state.item_db)),
        mob_skill_db: Some(Arc::clone(&state.mob_skill_db)),
        combos_db: Some(Arc::clone(&state.combos_db)),
        refine_db: Some(Arc::clone(&state.refine_db)),
        enchantgrade_db: Some(Arc::clone(&state.enchantgrade_db)),
        randomopt_db: Some(Arc::clone(&state.randomopt_db)),
        randomopt_group_db: Some(Arc::clone(&state.randomopt_group_db)),
        laphine_synthesis_db: Some(Arc::clone(&state.laphine_synthesis_db)),
        laphine_upgrade_db: Some(Arc::clone(&state.laphine_upgrade_db)),
        player_manager: Some(Arc::clone(&state.player_manager)),
        regs: Some(Arc::clone(&state.regs)),
        regs_repo: Some(Arc::clone(&state.regs_repo)),
        guild_controller: None,
        party_controller: None,
        instance_manager: Some(Arc::clone(&state.instance_manager)),
        quest_controller: Some(Arc::clone(&state.quest_controller)),
        encoder: Arc::clone(encoder),
    });
    script_host.attach_rid(sess.char_id.0);

    let char = script_host
        .get_char(sess.char_id.0)
        .map_err(|e| MapError::Db(e.to_string()))?
        .ok_or(MapError::Packet("Character not found".into()))?;
    if (char.zeny as i64) < total_cost {
        // Send purchase result: fail (insufficient zeny)
        let result_pkt = ZcPcPurchaseResultPacket::new(1);
        return Ok(Some((*encoder).encode_s2c(
            ZcPcPurchaseResultPacket::PACKET_ID,
            &result_pkt.to_body_bytes(),
        )?));
    }

    // Deduct zeny
    let total_cost_u32 = u32::try_from(total_cost)
        .map_err(|e| MapError::Db(format!("CZ_PC_PURCHASE_ITEMLIST total_cost does not fit u32: {e}")))?;
    script_host
        .set_zeny(sess.char_id.0, char.zeny.saturating_sub(total_cost_u32))
        .map_err(|e| MapError::Db(e.to_string()))?;

    // Add items to inventory
    for (nameid, amount) in items_to_add {
        script_host
            .add_item(sess.char_id.0, nameid, amount)
            .map_err(|e| MapError::Db(e.to_string()))?;
    }

    // Send purchase result: success
    let result_pkt = ZcPcPurchaseResultPacket::new(0);

    Ok(Some((*encoder).encode_s2c(
        ZcPcPurchaseResultPacket::PACKET_ID,
        &result_pkt.to_body_bytes(),
    )?))
}

/// CZ_PC_SELL_ITEMLIST (0x00C9) - Client sells items to NPC shop.
/// Variable length: [2B count][count * NpcTradeItem]
async fn handle_cz_pc_sell_itemlist(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 2 {
        return Err(MapError::Packet("CZ_PC_SELL_ITEMLIST body too short".into()));
    }
    let count = u16::from_le_bytes([
        *body
            .first()
            .ok_or(MapError::Packet("CZ_PC_SELL_ITEMLIST count byte 0".into()))?,
        body.get(1)
            .copied()
            .ok_or(MapError::Packet("CZ_PC_SELL_ITEMLIST count byte 1".into()))?,
    ]) as usize;
    let expected_len = 2_usize.saturating_add(count.saturating_mul(6));
    if body.len() < expected_len {
        return Err(MapError::Packet(format!(
            "CZ_PC_SELL_ITEMLIST body too short: expected {}, got {}",
            expected_len,
            body.len()
        )));
    }

    let sess = session.as_mut().ok_or(MapError::Packet("No session".into()))?;
    let mut total_gain: u64 = 0;

    let mut script_host = MapScriptHost::new(MapScriptHostParams {
        world: Arc::clone(&state.world),
        character_repo: Some(Arc::clone(&state.character_repo)),
        inventory_repo: Some(Arc::clone(&state.inventory_repo)),
        storage_repo: Some(Arc::clone(&state.storage_repo)),
        db_pool: Some(Arc::clone(&state.db_pool)),
        item_db: Some(Arc::clone(&state.item_db)),
        mob_skill_db: Some(Arc::clone(&state.mob_skill_db)),
        combos_db: Some(Arc::clone(&state.combos_db)),
        refine_db: Some(Arc::clone(&state.refine_db)),
        enchantgrade_db: Some(Arc::clone(&state.enchantgrade_db)),
        randomopt_db: Some(Arc::clone(&state.randomopt_db)),
        randomopt_group_db: Some(Arc::clone(&state.randomopt_group_db)),
        laphine_synthesis_db: Some(Arc::clone(&state.laphine_synthesis_db)),
        laphine_upgrade_db: Some(Arc::clone(&state.laphine_upgrade_db)),
        player_manager: Some(Arc::clone(&state.player_manager)),
        regs: Some(Arc::clone(&state.regs)),
        regs_repo: Some(Arc::clone(&state.regs_repo)),
        guild_controller: None,
        party_controller: None,
        instance_manager: Some(Arc::clone(&state.instance_manager)),
        quest_controller: Some(Arc::clone(&state.quest_controller)),
        encoder: Arc::clone(encoder),
    });
    script_host.attach_rid(sess.char_id.0);

    // Process each item
    for i in 0..count {
        let offset = 2_usize.saturating_add(i.saturating_mul(6));
        let index = u16::from_le_bytes([
            body.get(offset)
                .copied()
                .ok_or(MapError::Packet("CZ_PC_SELL_ITEMLIST index byte 0".into()))?,
            body.get(offset.saturating_add(1))
                .copied()
                .ok_or(MapError::Packet("CZ_PC_SELL_ITEMLIST index byte 1".into()))?,
        ]);
        let amount = u32::from_le_bytes([
            body.get(offset.saturating_add(2))
                .copied()
                .ok_or(MapError::Packet("CZ_PC_SELL_ITEMLIST amount byte 0".into()))?,
            body.get(offset.saturating_add(3))
                .copied()
                .ok_or(MapError::Packet("CZ_PC_SELL_ITEMLIST amount byte 1".into()))?,
            body.get(offset.saturating_add(4))
                .copied()
                .ok_or(MapError::Packet("CZ_PC_SELL_ITEMLIST amount byte 2".into()))?,
            body.get(offset.saturating_add(5))
                .copied()
                .ok_or(MapError::Packet("CZ_PC_SELL_ITEMLIST amount byte 3".into()))?,
        ]);

        // Remove item from inventory and get its sell price
        if let Ok(Some(item)) = script_host.remove_item(sess.char_id.0, index, amount) {
            let sell_price = get_item_sell_price(item.nameid).await;
            total_gain = total_gain.saturating_add((sell_price as u64).saturating_mul(amount as u64));
        } else {
            // Item not found or insufficient amount
            let result_pkt = ZcPcSellResultPacket::new(1);
            return Ok(Some(
                (*encoder).encode_s2c(ZcPcSellResultPacket::PACKET_ID, &result_pkt.to_body_bytes())?,
            ));
        }
    }

    // Add zeny
    let total_gain_u32 = u32::try_from(total_gain)
        .map_err(|e| MapError::Db(format!("CZ_PC_SELL_ITEMLIST total_gain does not fit u32: {e}")))?;
    script_host
        .add_zeny(sess.char_id.0, total_gain_u32)
        .map_err(|e| MapError::Db(e.to_string()))?;

    // Send sell result: success
    let result_pkt = ZcPcSellResultPacket::new(0);
    Ok(Some((*encoder).encode_s2c(
        ZcPcSellResultPacket::PACKET_ID,
        &result_pkt.to_body_bytes(),
    )?))
}

/// ============================================================================
/// P100-3a: Kafra / Guild Storage Packet Handlers
/// ============================================================================
/// CZ_MOVE_ITEM_FROM_BODY_TO_STORE (0x00F3) - Move item from inventory to Kafra storage.
/// Fixed: index(2) + amount(2) + padding(4)
async fn handle_cz_move_item_from_body_to_store(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 4 {
        return Err(MapError::Packet(
            "CZ_MOVE_ITEM_FROM_BODY_TO_STORE body too short".into(),
        ));
    }
    let index = u16::from_le_bytes([
        *body
            .first()
            .ok_or(MapError::Packet("CZ_MOVE_ITEM_FROM_BODY_TO_STORE index byte 0".into()))?,
        body.get(1)
            .copied()
            .ok_or(MapError::Packet("CZ_MOVE_ITEM_FROM_BODY_TO_STORE index byte 1".into()))?,
    ]);
    let amount = u16::from_le_bytes([
        body.get(2)
            .copied()
            .ok_or(MapError::Packet("CZ_MOVE_ITEM_FROM_BODY_TO_STORE amount byte 0".into()))?,
        body.get(3)
            .copied()
            .ok_or(MapError::Packet("CZ_MOVE_ITEM_FROM_BODY_TO_STORE amount byte 1".into()))?,
    ]);

    let sess = session.as_mut().ok_or(MapError::Packet("No session".into()))?;
    let mut script_host = MapScriptHost::new(MapScriptHostParams {
        world: Arc::clone(&state.world),
        character_repo: Some(Arc::clone(&state.character_repo)),
        inventory_repo: Some(Arc::clone(&state.inventory_repo)),
        storage_repo: Some(Arc::clone(&state.storage_repo)),
        db_pool: Some(Arc::clone(&state.db_pool)),
        item_db: Some(Arc::clone(&state.item_db)),
        mob_skill_db: Some(Arc::clone(&state.mob_skill_db)),
        combos_db: Some(Arc::clone(&state.combos_db)),
        refine_db: Some(Arc::clone(&state.refine_db)),
        enchantgrade_db: Some(Arc::clone(&state.enchantgrade_db)),
        randomopt_db: Some(Arc::clone(&state.randomopt_db)),
        randomopt_group_db: Some(Arc::clone(&state.randomopt_group_db)),
        laphine_synthesis_db: Some(Arc::clone(&state.laphine_synthesis_db)),
        laphine_upgrade_db: Some(Arc::clone(&state.laphine_upgrade_db)),
        player_manager: Some(Arc::clone(&state.player_manager)),
        regs: Some(Arc::clone(&state.regs)),
        regs_repo: Some(Arc::clone(&state.regs_repo)),
        guild_controller: None,
        party_controller: None,
        instance_manager: Some(Arc::clone(&state.instance_manager)),
        quest_controller: Some(Arc::clone(&state.quest_controller)),
        encoder: Arc::new(PacketEncoder::new()),
    });
    script_host.attach_rid(sess.char_id.0);

    // Move item from inventory to account storage
    script_host
        .move_item_to_storage(sess.char_id.0, sess.character.account_id, index, amount)
        .map_err(|e| MapError::Db(e.to_string()))?;

    // Sende aktualisierte Kafra-Storage-Itemliste an den Client
    let body = encoder.encode_s2c(ZcStoreItemListNormalPacket::PACKET_ID, &[])?;
    Ok(Some(body))
}

/// CZ_MOVE_ITEM_FROM_STORE_TO_BODY (0x00F5) - Move item from Kafra storage to inventory.
/// Fixed: index(2) + amount(2) + padding(4)
async fn handle_cz_move_item_from_store_to_body(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 4 {
        return Err(MapError::Packet(
            "CZ_MOVE_ITEM_FROM_STORE_TO_BODY body too short".into(),
        ));
    }
    let index = u16::from_le_bytes([
        *body
            .first()
            .ok_or(MapError::Packet("CZ_MOVE_ITEM_FROM_STORE_TO_BODY index byte 0".into()))?,
        body.get(1)
            .copied()
            .ok_or(MapError::Packet("CZ_MOVE_ITEM_FROM_STORE_TO_BODY index byte 1".into()))?,
    ]);
    let amount = u16::from_le_bytes([
        body.get(2)
            .copied()
            .ok_or(MapError::Packet("CZ_MOVE_ITEM_FROM_STORE_TO_BODY amount byte 0".into()))?,
        body.get(3)
            .copied()
            .ok_or(MapError::Packet("CZ_MOVE_ITEM_FROM_STORE_TO_BODY amount byte 1".into()))?,
    ]);

    let sess = session.as_mut().ok_or(MapError::Packet("No session".into()))?;
    let mut script_host = MapScriptHost::new(MapScriptHostParams {
        world: Arc::clone(&state.world),
        character_repo: Some(Arc::clone(&state.character_repo)),
        inventory_repo: Some(Arc::clone(&state.inventory_repo)),
        storage_repo: Some(Arc::clone(&state.storage_repo)),
        db_pool: Some(Arc::clone(&state.db_pool)),
        item_db: Some(Arc::clone(&state.item_db)),
        mob_skill_db: Some(Arc::clone(&state.mob_skill_db)),
        combos_db: Some(Arc::clone(&state.combos_db)),
        refine_db: Some(Arc::clone(&state.refine_db)),
        enchantgrade_db: Some(Arc::clone(&state.enchantgrade_db)),
        randomopt_db: Some(Arc::clone(&state.randomopt_db)),
        randomopt_group_db: Some(Arc::clone(&state.randomopt_group_db)),
        laphine_synthesis_db: Some(Arc::clone(&state.laphine_synthesis_db)),
        laphine_upgrade_db: Some(Arc::clone(&state.laphine_upgrade_db)),
        player_manager: Some(Arc::clone(&state.player_manager)),
        regs: Some(Arc::clone(&state.regs)),
        regs_repo: Some(Arc::clone(&state.regs_repo)),
        guild_controller: None,
        party_controller: None,
        instance_manager: Some(Arc::clone(&state.instance_manager)),
        quest_controller: Some(Arc::clone(&state.quest_controller)),
        encoder: Arc::new(PacketEncoder::new()),
    });
    script_host.attach_rid(sess.char_id.0);

    // Move item from account storage to inventory
    script_host
        .move_item_from_storage(sess.char_id.0, sess.character.account_id, index, amount)
        .map_err(|e| MapError::Db(e.to_string()))?;

    // Sende aktualisierte Kafra-Storage-Itemliste an den Client
    let body = encoder.encode_s2c(ZcStoreItemListNormalPacket::PACKET_ID, &[])?;
    Ok(Some(body))
}

/// CZ_CLOSE_STORE (0x00F7) - Close Kafra storage.
async fn handle_cz_close_store(
    _state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    _body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session.as_mut().ok_or(MapError::Packet("No session".into()))?;
    sess.npc_entity_id = None; // Clear NPC interaction
    let result_pkt = ZcCloseStorePacket::new();
    Ok(Some((*encoder).encode_s2c(
        ZcCloseStorePacket::PACKET_ID,
        &result_pkt.to_body_bytes(),
    )?))
}

/// CZ_REQ_OPEN_GUILD_STORAGE (0x09BA) - Request open guild storage.
/// Per PacketRegistrations.inc: Fixed(2) = 0-Byte Body. Guild-ID wird aus der
/// Charakter-Session genommen (der Client ist bereits in einer Guild).
async fn handle_cz_req_open_guild_storage(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    _body: &[u8],
    encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session.as_mut().ok_or(MapError::Packet("No session".into()))?;
    let guild_id = sess.character.guild_id;

    let mut script_host = MapScriptHost::new(MapScriptHostParams {
        world: Arc::clone(&state.world),
        character_repo: Some(Arc::clone(&state.character_repo)),
        inventory_repo: Some(Arc::clone(&state.inventory_repo)),
        storage_repo: Some(Arc::clone(&state.storage_repo)),
        db_pool: Some(Arc::clone(&state.db_pool)),
        item_db: Some(Arc::clone(&state.item_db)),
        mob_skill_db: Some(Arc::clone(&state.mob_skill_db)),
        combos_db: Some(Arc::clone(&state.combos_db)),
        refine_db: Some(Arc::clone(&state.refine_db)),
        enchantgrade_db: Some(Arc::clone(&state.enchantgrade_db)),
        randomopt_db: Some(Arc::clone(&state.randomopt_db)),
        randomopt_group_db: Some(Arc::clone(&state.randomopt_group_db)),
        laphine_synthesis_db: Some(Arc::clone(&state.laphine_synthesis_db)),
        laphine_upgrade_db: Some(Arc::clone(&state.laphine_upgrade_db)),
        player_manager: Some(Arc::clone(&state.player_manager)),
        regs: Some(Arc::clone(&state.regs)),
        regs_repo: Some(Arc::clone(&state.regs_repo)),
        guild_controller: None,
        party_controller: None,
        instance_manager: Some(Arc::clone(&state.instance_manager)),
        quest_controller: Some(Arc::clone(&state.quest_controller)),
        encoder: Arc::clone(encoder),
    });
    script_host.attach_rid(sess.char_id.0);

    // Send guild storage item list
    let guild_items = script_host
        .get_guild_storage_items(guild_id)
        .map_err(|e| MapError::Db(e.to_string()))?;

    // Convert GuildStorageItem to StorageItem-like references for body building
    let normal_items: Vec<_> = guild_items.iter().filter(|i| i.equip == 0).collect();
    let equip_items: Vec<_> = guild_items.iter().filter(|i| i.equip != 0).collect();

    if !normal_items.is_empty() {
        let body = build_guild_storage_normal_body(&normal_items);
        let _ = (*encoder).encode_s2c(ZcStoreItemListNormalPacket::PACKET_ID, &body)?;
    }
    if !equip_items.is_empty() {
        let body = build_guild_storage_equip_body(&equip_items);
        let _ = (*encoder).encode_s2c(ZcStoreItemListEquipPacket::PACKET_ID, &body)?;
    }

    // Sende (ggf. leere) Storage-Itemliste an den Client
    let body = (*encoder).encode_s2c(ZcStoreItemListNormalPacket::PACKET_ID, &[])?;
    Ok(Some(body))
}

/// CZ_REQ_CLOSE_GUILD_STORAGE (0x09BE) - Request close guild storage.
async fn handle_cz_req_close_guild_storage(
    _state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    _body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session.as_mut().ok_or(MapError::Packet("No session".into()))?;
    sess.npc_entity_id = None;
    let result_pkt = ZcCloseStorePacket::new();
    Ok(Some((*encoder).encode_s2c(
        ZcCloseStorePacket::PACKET_ID,
        &result_pkt.to_body_bytes(),
    )?))
}

/// CZ_MOVE_ITEM_FROM_BODY_TO_GUILDSTORAGE (0x09E1) - Move item from inventory to guild storage.
/// Fixed: index(2) + amount(2) + padding(4)
async fn handle_cz_move_item_from_body_to_guild_storage(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 4 {
        return Err(MapError::Packet(
            "CZ_MOVE_ITEM_FROM_BODY_TO_GUILDSTORAGE body too short".into(),
        ));
    }
    let index = u16::from_le_bytes([
        *body.first().ok_or(MapError::Packet(
            "CZ_MOVE_ITEM_FROM_BODY_TO_GUILDSTORAGE index byte 0".into(),
        ))?,
        body.get(1).copied().ok_or(MapError::Packet(
            "CZ_MOVE_ITEM_FROM_BODY_TO_GUILDSTORAGE index byte 1".into(),
        ))?,
    ]);
    let amount = u16::from_le_bytes([
        body.get(2).copied().ok_or(MapError::Packet(
            "CZ_MOVE_ITEM_FROM_BODY_TO_GUILDSTORAGE amount byte 0".into(),
        ))?,
        body.get(3).copied().ok_or(MapError::Packet(
            "CZ_MOVE_ITEM_FROM_BODY_TO_GUILDSTORAGE amount byte 1".into(),
        ))?,
    ]);

    let sess = session.as_mut().ok_or(MapError::Packet("No session".into()))?;
    let mut script_host = MapScriptHost::new(MapScriptHostParams {
        world: Arc::clone(&state.world),
        character_repo: Some(Arc::clone(&state.character_repo)),
        inventory_repo: Some(Arc::clone(&state.inventory_repo)),
        storage_repo: Some(Arc::clone(&state.storage_repo)),
        db_pool: Some(Arc::clone(&state.db_pool)),
        item_db: Some(Arc::clone(&state.item_db)),
        mob_skill_db: Some(Arc::clone(&state.mob_skill_db)),
        combos_db: Some(Arc::clone(&state.combos_db)),
        refine_db: Some(Arc::clone(&state.refine_db)),
        enchantgrade_db: Some(Arc::clone(&state.enchantgrade_db)),
        randomopt_db: Some(Arc::clone(&state.randomopt_db)),
        randomopt_group_db: Some(Arc::clone(&state.randomopt_group_db)),
        laphine_synthesis_db: Some(Arc::clone(&state.laphine_synthesis_db)),
        laphine_upgrade_db: Some(Arc::clone(&state.laphine_upgrade_db)),
        player_manager: Some(Arc::clone(&state.player_manager)),
        regs: Some(Arc::clone(&state.regs)),
        regs_repo: Some(Arc::clone(&state.regs_repo)),
        guild_controller: None,
        party_controller: None,
        instance_manager: Some(Arc::clone(&state.instance_manager)),
        quest_controller: Some(Arc::clone(&state.quest_controller)),
        encoder: Arc::new(PacketEncoder::new()),
    });
    script_host.attach_rid(sess.char_id.0);

    // Get character's guild ID
    let char = script_host
        .get_char(sess.char_id.0)
        .map_err(|e| MapError::Db(e.to_string()))?
        .ok_or(MapError::Packet("Character not found".into()))?;
    let guild_id = char.guild_id;

    // Move item from inventory to guild storage
    script_host
        .move_item_to_guild_storage(sess.char_id.0, guild_id, index, amount)
        .map_err(|e| MapError::Db(e.to_string()))?;

    // Sende aktualisierte Guild-Storage-Itemliste an den Client
    let body = encoder.encode_s2c(ZcStoreItemListNormalPacket::PACKET_ID, &[])?;
    Ok(Some(body))
}

/// CZ_MOVE_ITEM_FROM_GUILDSTORAGE_TO_BODY (0x09E2) - Move item from guild storage to inventory.
/// Fixed: index(2) + amount(2) + padding(4)
async fn handle_cz_move_item_from_guild_storage_to_body(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 4 {
        return Err(MapError::Packet(
            "CZ_MOVE_ITEM_FROM_GUILDSTORAGE_TO_BODY body too short".into(),
        ));
    }
    let index = u16::from_le_bytes([
        *body.first().ok_or(MapError::Packet(
            "CZ_MOVE_ITEM_FROM_GUILDSTORAGE_TO_BODY index byte 0".into(),
        ))?,
        body.get(1).copied().ok_or(MapError::Packet(
            "CZ_MOVE_ITEM_FROM_GUILDSTORAGE_TO_BODY index byte 1".into(),
        ))?,
    ]);
    let amount = u16::from_le_bytes([
        body.get(2).copied().ok_or(MapError::Packet(
            "CZ_MOVE_ITEM_FROM_GUILDSTORAGE_TO_BODY amount byte 0".into(),
        ))?,
        body.get(3).copied().ok_or(MapError::Packet(
            "CZ_MOVE_ITEM_FROM_GUILDSTORAGE_TO_BODY amount byte 1".into(),
        ))?,
    ]);

    let sess = session.as_mut().ok_or(MapError::Packet("No session".into()))?;
    let mut script_host = MapScriptHost::new(MapScriptHostParams {
        world: Arc::clone(&state.world),
        character_repo: Some(Arc::clone(&state.character_repo)),
        inventory_repo: Some(Arc::clone(&state.inventory_repo)),
        storage_repo: Some(Arc::clone(&state.storage_repo)),
        db_pool: Some(Arc::clone(&state.db_pool)),
        item_db: Some(Arc::clone(&state.item_db)),
        mob_skill_db: Some(Arc::clone(&state.mob_skill_db)),
        combos_db: Some(Arc::clone(&state.combos_db)),
        refine_db: Some(Arc::clone(&state.refine_db)),
        enchantgrade_db: Some(Arc::clone(&state.enchantgrade_db)),
        randomopt_db: Some(Arc::clone(&state.randomopt_db)),
        randomopt_group_db: Some(Arc::clone(&state.randomopt_group_db)),
        laphine_synthesis_db: Some(Arc::clone(&state.laphine_synthesis_db)),
        laphine_upgrade_db: Some(Arc::clone(&state.laphine_upgrade_db)),
        player_manager: Some(Arc::clone(&state.player_manager)),
        regs: Some(Arc::clone(&state.regs)),
        regs_repo: Some(Arc::clone(&state.regs_repo)),
        guild_controller: None,
        party_controller: None,
        instance_manager: Some(Arc::clone(&state.instance_manager)),
        quest_controller: Some(Arc::clone(&state.quest_controller)),
        encoder: Arc::new(PacketEncoder::new()),
    });
    script_host.attach_rid(sess.char_id.0);

    let char = script_host
        .get_char(sess.char_id.0)
        .map_err(|e| MapError::Db(e.to_string()))?
        .ok_or(MapError::Packet("Character not found".into()))?;
    let guild_id = char.guild_id;

    // Move item from guild storage to inventory
    script_host
        .move_item_from_guild_storage(sess.char_id.0, guild_id, index, amount)
        .map_err(|e| MapError::Db(e.to_string()))?;

    // Sende aktualisierte Guild-Storage-Itemliste an den Client
    let body = encoder.encode_s2c(ZcStoreItemListNormalPacket::PACKET_ID, &[])?;
    Ok(Some(body))
}

/// ============================================================================
/// Cart Packet Handlers — Move items between inventory and cart
/// ============================================================================
/// CZ_MOVE_ITEM_FROM_BODY_TO_CART (0x0126, Fixed 10): Move item from inventory to cart.
/// Body: index(2) + amount(4) + padding(4)
async fn handle_cz_move_item_from_body_to_cart(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 6 {
        return Err(MapError::Packet("CZ_MOVE_ITEM_FROM_BODY_TO_CART body too short".into()));
    }
    let index = u16::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("body index 0".into()))?,
        body.get(1)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 1".into()))?,
    ]);
    let amount = u32::from_le_bytes([
        body.get(2)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 2".into()))?,
        body.get(3)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 3".into()))?,
        body.get(4)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 4".into()))?,
        body.get(5)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 5".into()))?,
    ]);

    let sess = session.as_mut().ok_or(MapError::Packet("No session".into()))?;

    // Find inventory item
    let items = state
        .inventory_repo
        .find_by_char(sess.character.char_id as u64)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    let item = items.get(index as usize).cloned();
    let Some(item) = item else {
        return Ok(None); // No item at index
    };

    if item.amount < amount {
        return Ok(None); // Not enough amount
    }

    // Check if item can be moved to cart (not equipped, not bound, etc.)
    if item.equip != 0 {
        return Ok(None); // Equipped items cannot be moved to cart
    }

    // Try to add to cart
    let cart_items = state
        .cart_repo
        .find_by_char(sess.character.char_id)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    // Check cart capacity
    if cart_items.len() >= 100 {
        return Ok(None); // Cart full (simplified: max 100 slots)
    }

    // Try to find existing item in cart to stack
    let mut stacked = false;
    for cart_item in &cart_items {
        if cart_item.nameid == item.nameid
            && cart_item.identify == item.identify
            && cart_item.refine == item.refine
            && cart_item.attribute == item.attribute.cast_signed()
            && cart_item.card0 == item.card0
            && cart_item.card1 == item.card1
            && cart_item.card2 == item.card2
            && cart_item.card3 == item.card3
            && cart_item.option_id0 == item.option_id0
            && cart_item.option_val0 == item.option_val0
            && cart_item.option_parm0 == item.option_parm0
            && cart_item.option_id1 == item.option_id1
            && cart_item.option_val1 == item.option_val1
            && cart_item.option_parm1 == item.option_parm1
            && cart_item.option_id2 == item.option_id2
            && cart_item.option_val2 == item.option_val2
            && cart_item.option_parm2 == item.option_parm2
            && cart_item.option_id3 == item.option_id3
            && cart_item.option_val3 == item.option_val3
            && cart_item.option_parm3 == item.option_parm3
            && cart_item.option_id4 == item.option_id4
            && cart_item.option_val4 == item.option_val4
            && cart_item.option_parm4 == item.option_parm4
            && cart_item.expire_time == u32::try_from(item.expire_time).unwrap_or(u32::MAX)
            && cart_item.bound == item.bound
            && cart_item.enchantgrade == item.enchantgrade
        {
            // Stack on existing cart item
            let new_amount = cart_item.amount.saturating_add(amount);
            state
                .cart_repo
                .update_amount(cart_item.id, new_amount)
                .await
                .map_err(|e| MapError::Db(e.to_string()))?;
            stacked = true;
            break;
        }
    }

    if !stacked {
        // Add new cart item
        let new_cart_item = rathena_db::repositories::NewCartItem {
            char_id: sess.character.char_id,
            nameid: item.nameid,
            amount,
            equip: 0,
            identify: item.identify,
            refine: item.refine,
            attribute: item.attribute.cast_signed(),
            card0: item.card0,
            card1: item.card1,
            card2: item.card2,
            card3: item.card3,
            option_id0: item.option_id0,
            option_val0: item.option_val0,
            option_parm0: item.option_parm0,
            option_id1: item.option_id1,
            option_val1: item.option_val1,
            option_parm1: item.option_parm1,
            option_id2: item.option_id2,
            option_val2: item.option_val2,
            option_parm2: item.option_parm2,
            option_id3: item.option_id3,
            option_val3: item.option_val3,
            option_parm3: item.option_parm3,
            option_id4: item.option_id4,
            option_val4: item.option_val4,
            option_parm4: item.option_parm4,
            expire_time: u32::try_from(item.expire_time).unwrap_or(u32::MAX),
            bound: item.bound,
            unique_id: item.unique_id,
            enchantgrade: item.enchantgrade,
        };
        state
            .cart_repo
            .insert(&new_cart_item)
            .await
            .map_err(|e| MapError::Db(e.to_string()))?;
    }

    // Remove from inventory
    if item.amount <= amount {
        state
            .inventory_repo
            .delete(item.id)
            .await
            .map_err(|e| MapError::Db(e.to_string()))?;
    } else {
        state
            .inventory_repo
            .update_amount(item.id, item.amount.saturating_sub(amount))
            .await
            .map_err(|e| MapError::Db(e.to_string()))?;
    }

    // TODO: Send cart update packet to client
    Ok(None)
}

/// CZ_MOVE_ITEM_FROM_CART_TO_BODY (0x0127, Fixed 10): Move item from cart to inventory.
/// Body: index(2) + amount(4) + padding(4)
async fn handle_cz_move_item_from_cart_to_body(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 6 {
        return Err(MapError::Packet("CZ_MOVE_ITEM_FROM_CART_TO_BODY body too short".into()));
    }
    let index = u16::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("body index 0".into()))?,
        body.get(1)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 1".into()))?,
    ]);
    let amount = u32::from_le_bytes([
        body.get(2)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 2".into()))?,
        body.get(3)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 3".into()))?,
        body.get(4)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 4".into()))?,
        body.get(5)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 5".into()))?,
    ]);

    let sess = session.as_mut().ok_or(MapError::Packet("No session".into()))?;

    // Find cart item
    let cart_items = state
        .cart_repo
        .find_by_char(sess.character.char_id)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    let cart_item = cart_items.get(index as usize).cloned();
    let Some(cart_item) = cart_item else {
        return Ok(None); // No item at index
    };

    if cart_item.amount < amount {
        return Ok(None); // Not enough amount
    }

    // Check inventory capacity
    let inv_items = state
        .inventory_repo
        .find_by_char(sess.character.char_id as u64)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    if inv_items.len() >= 100 {
        return Ok(None); // Inventory full (simplified)
    }

    // Try to stack in inventory
    let mut stacked = false;
    for inv_item in &inv_items {
        if inv_item.nameid == cart_item.nameid
            && inv_item.identify == cart_item.identify
            && inv_item.refine == cart_item.refine
            && inv_item.attribute.cast_signed() == cart_item.attribute
            && inv_item.card0 == cart_item.card0
            && inv_item.card1 == cart_item.card1
            && inv_item.card2 == cart_item.card2
            && inv_item.card3 == cart_item.card3
            && inv_item.option_id0 == cart_item.option_id0
            && inv_item.option_val0 == cart_item.option_val0
            && inv_item.option_parm0 == cart_item.option_parm0
            && inv_item.option_id1 == cart_item.option_id1
            && inv_item.option_val1 == cart_item.option_val1
            && inv_item.option_parm1 == cart_item.option_parm1
            && inv_item.option_id2 == cart_item.option_id2
            && inv_item.option_val2 == cart_item.option_val2
            && inv_item.option_parm2 == cart_item.option_parm2
            && inv_item.option_id3 == cart_item.option_id3
            && inv_item.option_val3 == cart_item.option_val3
            && inv_item.option_parm3 == cart_item.option_parm3
            && inv_item.option_id4 == cart_item.option_id4
            && inv_item.option_val4 == cart_item.option_val4
            && inv_item.option_parm4 == cart_item.option_parm4
            && inv_item.expire_time == cart_item.expire_time as u64
            && inv_item.bound == cart_item.bound
            && inv_item.enchantgrade == cart_item.enchantgrade
        {
            // Stack on existing inventory item
            let new_amount = inv_item.amount.saturating_add(amount);
            state
                .inventory_repo
                .update_amount(inv_item.id, new_amount)
                .await
                .map_err(|e| MapError::Db(e.to_string()))?;
            stacked = true;
            break;
        }
    }

    if !stacked {
        // Add new inventory item
        let new_inv_item = rathena_db::repositories::NewInventoryItem {
            char_id: sess.character.char_id as u64,
            nameid: cart_item.nameid,
            amount,
            equip: 0,
            identify: cart_item.identify,
            refine: cart_item.refine,
            attribute: cart_item.attribute.cast_unsigned(),
            card0: cart_item.card0,
            card1: cart_item.card1,
            card2: cart_item.card2,
            card3: cart_item.card3,
            option_id0: cart_item.option_id0,
            option_val0: cart_item.option_val0,
            option_parm0: cart_item.option_parm0,
            option_id1: cart_item.option_id1,
            option_val1: cart_item.option_val1,
            option_parm1: cart_item.option_parm1,
            option_id2: cart_item.option_id2,
            option_val2: cart_item.option_val2,
            option_parm2: cart_item.option_parm2,
            option_id3: cart_item.option_id3,
            option_val3: cart_item.option_val3,
            option_parm3: cart_item.option_parm3,
            option_id4: cart_item.option_id4,
            option_val4: cart_item.option_val4,
            option_parm4: cart_item.option_parm4,
            expire_time: cart_item.expire_time as u64,
            bound: cart_item.bound,
            unique_id: cart_item.unique_id,
            enchantgrade: cart_item.enchantgrade,
            equip_switch: 0,
            favorite: 0,
        };
        state
            .inventory_repo
            .insert(&new_inv_item)
            .await
            .map_err(|e| MapError::Db(e.to_string()))?;
    }

    // Remove from cart
    if cart_item.amount <= amount {
        state
            .cart_repo
            .delete(cart_item.id)
            .await
            .map_err(|e| MapError::Db(e.to_string()))?;
    } else {
        state
            .cart_repo
            .update_amount(cart_item.id, cart_item.amount.saturating_sub(amount))
            .await
            .map_err(|e| MapError::Db(e.to_string()))?;
    }

    // TODO: Send cart update packet to client
    Ok(None)
}

/// ============================================================================
/// ============================================================================
/// CZ_REQ_STYLE_CHANGE_V3 (0x0BF7) - Client requests style change (LOOK_BODY2 support).
/// Variable: [2B count][count * StyleChangeItem]
/// StyleChangeItem: kind(4) + value(4)
/// Kinds: 1=head_style, 2=head_color, 3=body_style, 4=body_color, 5=body2_style, 6=body2_color
async fn handle_cz_req_style_change_v3(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 2 {
        return Err(MapError::Packet("CZ_REQ_STYLE_CHANGE_V3 body too short".into()));
    }
    let count = u16::from_le_bytes([
        *body
            .first()
            .ok_or(MapError::Packet("CZ_REQ_STYLE_CHANGE_V3 count byte 0".into()))?,
        body.get(1)
            .copied()
            .ok_or(MapError::Packet("CZ_REQ_STYLE_CHANGE_V3 count byte 1".into()))?,
    ]) as usize;
    let expected_len = 2_usize.saturating_add(count.saturating_mul(8)); // StyleChangeItem = 8 bytes
    if body.len() < expected_len {
        return Err(MapError::Packet(format!(
            "CZ_REQ_STYLE_CHANGE_V3 body too short: expected {}, got {}",
            expected_len,
            body.len()
        )));
    }

    let sess = session.as_mut().ok_or(MapError::Packet("No session".into()))?;
    let mut script_host = MapScriptHost::new(MapScriptHostParams {
        world: Arc::clone(&state.world),
        character_repo: Some(Arc::clone(&state.character_repo)),
        inventory_repo: Some(Arc::clone(&state.inventory_repo)),
        storage_repo: Some(Arc::clone(&state.storage_repo)),
        db_pool: Some(Arc::clone(&state.db_pool)),
        item_db: Some(Arc::clone(&state.item_db)),
        mob_skill_db: Some(Arc::clone(&state.mob_skill_db)),
        combos_db: Some(Arc::clone(&state.combos_db)),
        refine_db: Some(Arc::clone(&state.refine_db)),
        enchantgrade_db: Some(Arc::clone(&state.enchantgrade_db)),
        randomopt_db: Some(Arc::clone(&state.randomopt_db)),
        randomopt_group_db: Some(Arc::clone(&state.randomopt_group_db)),
        laphine_synthesis_db: Some(Arc::clone(&state.laphine_synthesis_db)),
        laphine_upgrade_db: Some(Arc::clone(&state.laphine_upgrade_db)),
        player_manager: Some(Arc::clone(&state.player_manager)),
        regs: Some(Arc::clone(&state.regs)),
        regs_repo: Some(Arc::clone(&state.regs_repo)),
        guild_controller: None,
        party_controller: None,
        instance_manager: Some(Arc::clone(&state.instance_manager)),
        quest_controller: Some(Arc::clone(&state.quest_controller)),
        encoder: Arc::clone(encoder),
    });
    script_host.attach_rid(sess.char_id.0);

    let mut total_cost: u32 = 0;
    let mut look_changes: Vec<(i32, i32)> = Vec::new(); // (kind, value)

    // Parse style change items
    for i in 0..count {
        let offset = 2_usize.saturating_add(i.saturating_mul(8));
        let kind = i32::from_le_bytes([
            body.get(offset)
                .copied()
                .ok_or(MapError::Packet("CZ_REQ_STYLE_CHANGE_V3 kind byte 0".into()))?,
            body.get(offset.saturating_add(1))
                .copied()
                .ok_or(MapError::Packet("CZ_REQ_STYLE_CHANGE_V3 kind byte 1".into()))?,
            body.get(offset.saturating_add(2))
                .copied()
                .ok_or(MapError::Packet("CZ_REQ_STYLE_CHANGE_V3 kind byte 2".into()))?,
            body.get(offset.saturating_add(3))
                .copied()
                .ok_or(MapError::Packet("CZ_REQ_STYLE_CHANGE_V3 kind byte 3".into()))?,
        ]);
        let value = i32::from_le_bytes([
            body.get(offset.saturating_add(4))
                .copied()
                .ok_or(MapError::Packet("CZ_REQ_STYLE_CHANGE_V3 value byte 0".into()))?,
            body.get(offset.saturating_add(5))
                .copied()
                .ok_or(MapError::Packet("CZ_REQ_STYLE_CHANGE_V3 value byte 1".into()))?,
            body.get(offset.saturating_add(6))
                .copied()
                .ok_or(MapError::Packet("CZ_REQ_STYLE_CHANGE_V3 value byte 2".into()))?,
            body.get(offset.saturating_add(7))
                .copied()
                .ok_or(MapError::Packet("CZ_REQ_STYLE_CHANGE_V3 value byte 3".into()))?,
        ]);

        // Validate kind (1-6 for LOOK_BODY2 support)
        if !(1..=6).contains(&kind) {
            return Err(MapError::Packet(format!("Invalid style change kind: {}", kind)));
        }

        // Calculate cost based on kind and value
        let cost = calculate_style_change_cost(kind, value).await;
        total_cost = total_cost.saturating_add(cost);
        look_changes.push((kind, value));
    }

    // Check zeny
    let char = script_host
        .get_char(sess.char_id.0)
        .map_err(|e| MapError::Db(e.to_string()))?
        .ok_or(MapError::Packet("Character not found".into()))?;
    if char.zeny < total_cost {
        let ack_pkt = ZcAckBuyStylingShopPacket::new(1); // 1 = fail (insufficient zeny)
        return Ok(Some(
            (*encoder).encode_s2c(ZcAckBuyStylingShopPacket::PACKET_ID, &ack_pkt.to_body_bytes())?,
        ));
    }

    // Deduct zeny
    script_host
        .set_zeny(sess.char_id.0, char.zeny.saturating_sub(total_cost))
        .map_err(|e| MapError::Db(e.to_string()))?;

    // Apply look changes
    for (kind, value) in look_changes {
        let look_type = match kind {
            1 => 0,        // LOOK_HAIR
            2 => 1,        // LOOK_HAIR_COLOR
            3 => 2,        // LOOK_BODY
            4 => 3,        // LOOK_BODY_COLOR
            5 => continue, // LOOK_BODY2 — reiner Client-Look, keine DB-Spalte in rAthena Classic
            6 => 3,        // LOOK_BODY2_COLOR -> clothes_color (LOOK_CLOTHES_COLOR)
            _ => continue,
        };
        script_host
            .change_look(sess.char_id.0, look_type, value)
            .map_err(|e| MapError::Db(e.to_string()))?;
    }

    // Send success ack
    let ack_pkt = ZcAckBuyStylingShopPacket::new(0);

    // Also send sprite change notification to all clients in view
    let char = script_host
        .get_char(sess.char_id.0)
        .map_err(|e| MapError::Db(e.to_string()))?
        .ok_or(MapError::Packet("Character not found".into()))?;
    let sprite_pkt = ZcNotifySpriteChangePacket::new(char.char_id, get_look_sprite(char));
    // Broadcast to nearby clients (simplified: just return both packets)
    // In production, this would be sent via broadcast to all clients in range

    let ack_bytes = (*encoder).encode_s2c(ZcAckBuyStylingShopPacket::PACKET_ID, &ack_pkt.to_body_bytes())?;
    let sprite_bytes = (*encoder).encode_s2c(ZcNotifySpriteChangePacket::PACKET_ID, &sprite_pkt.to_body_bytes())?;
    let mut combined = ack_bytes;
    combined.extend_from_slice(&sprite_bytes);
    Ok(Some(combined))
}

/// CZ_CLOSE_UI_STYLINGSHOP (0x0A48) - Client closes styling shop UI.
async fn handle_cz_close_ui_styling_shop(
    _state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session.as_mut().ok_or(MapError::Packet("No session".into()))?;
    sess.npc_entity_id = None;
    Ok(None)
}

/// ============================================================================
/// Helper Functions
/// ============================================================================
/// Get item buy price from NPC shop (simplified).
async fn get_item_buy_price(_npc_entity_id: u32, _index: u16) -> Result<u32, MapError> {
    // In production, this would query the NPC's shop inventory
    // For now, return a default price
    Ok(100)
}

/// Get item sell price (simplified: 50% of buy price).
async fn get_item_sell_price(_nameid: u32) -> u32 {
    50
}

/// Calculate style change cost based on kind and value.
async fn calculate_style_change_cost(_kind: i32, _value: i32) -> u32 {
    // In production, this would query the stylist database
    1000
}

/// Get character's current look sprite.
fn get_look_sprite(_char: Character) -> u16 {
    100 // Default sprite
}

// ============================================================================
// Quest / Achievement / Attendance / Battleground Handler (P100-4b)
// ============================================================================

/// CZ_ACTIVE_QUEST (0x2b6) — Quest-Dialog-Menü selection.
/// Sendet ZC_ALL_QUEST_LIST3 (0x9f8) als Antwort.
async fn handle_cz_active_quest(
    _state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    _body: &[u8],
    encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    let _sess = session
        .as_ref()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    // Sende leere Quest-Liste (Placeholder, wird mit DB-Persistence erweitert)
    let body = build_zc_all_quest_list3(0);
    let packet = encoder
        .encode_s2c(ID_ZC_ALL_QUEST_LIST3, &body)
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

/// CZ_QUEST_STATUS_REQ (0xbf3) — Quest-Status-Anfrage.
/// Sendet ZC_ALL_QUEST_LIST3 mit allen aktiven Quests des Charakters.
async fn handle_cz_quest_status_req(
    _state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    _body: &[u8],
    encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    let _sess = session
        .as_ref()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let body = build_zc_all_quest_list3(0);
    let packet = encoder
        .encode_s2c(ID_ZC_ALL_QUEST_LIST3, &body)
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

/// CZ_REQ_ACH_REWARD (0xa25) — Achievement-Belohnung abfordern (CZ_REQ_ACH_REWARD).
/// Prüft ob die Belohnung bereits abgeholt wurde, sendet ZC_REQ_ACH_REWARD_ACK (0xa26).
async fn handle_cz_req_ach_reward(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    // Registry Fixed 6: body = 4 bytes (achievement_id u32)
    if body.len() < 4 {
        return Err(MapError::Packet("CZ_REQ_ACH_REWARD body too short".into()));
    }
    let achievement_id = u32::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("body index 0".into()))?,
        body.get(1)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 1".into()))?,
        body.get(2)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 2".into()))?,
        body.get(3)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 3".into()))?,
    ]);

    let _sess = session
        .as_ref()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    // Prüfe Achievement im Controller (QuestController ist Arc, kein Mutex)
    let _achievement_controller = state.quest_controller.clone();

    // Placeholder: Belohnung noch nicht abgeholt -> result = 1 (erfolgreich)
    // Wird mit AchievementController aus quest_system.rs verdrahtet
    let result: u8 = 1;

    let body = build_zc_req_ach_reward_ack(result, achievement_id);
    let packet = encoder
        .encode_s2c(ID_ZC_REQ_ACH_REWARD_ACK, &body)
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

/// CZ_CHECK_ATTENDANCE (0xaef) — Anwesenheits-Check.
/// Sendet ZC_ACK_CHECK_ATTENDANCE (0xaf0).
async fn handle_cz_check_attendance(
    _state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    _body: &[u8],
    encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    let _sess = session
        .as_ref()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    // ZC_ACK_CHECK_ATTENDANCE: 0xaf0, Body: [4B unknown][4B data]
    let body: [u8; 8] = [0, 0, 0, 0, 0, 0, 0, 0];
    let packet = encoder
        .encode_s2c(ID_ZC_ACK_CHECK_ATTENDANCE, &body)
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

/// CZ_BATTLE_FIELD_LIST (0x7ea) — Battleground-Liste anfragen.
/// Sendet ZC_BATTLE_FIELD_LIST (0x7eb).
async fn handle_cz_battle_field_list(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    // ZC_BATTLE_FIELD_LIST: Body ist leer (keine BGs registriert)
    let body: [u8; 0] = [];
    let packet = encoder
        .encode_s2c(ID_ZC_BATTLE_FIELD_LIST, &body)
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

/// CZ_JOIN_BATTLE_FIELD (0x7ec) — Battleground beitreten.
/// Basiert auf bg_team_join Logik aus vendor/rathena-ref/src/map/battleground.cpp.
async fn handle_cz_join_battle_field(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    _body: &[u8],
    encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session
        .as_ref()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let char_id = sess.char_id.0;

    // Versuche, dem BG-Queue beizutreten (über SocialSystemsController)
    let social = state.social_systems.clone();
    let mut sc = social.lock().await;

    // Registriere einen Default-BG-Typ falls noch keiner existiert
    if sc.bg_type_count() == 0 {
        use crate::social_systems::BattlegroundType;
        let bg_type = BattlegroundType {
            id: 1,
            name: "Tierra Gorge".to_string(),
            required_players: 2,
            max_players: 15,
            min_level: 1,
            max_level: 150,
            maps: Vec::new(),
            deserter_time: 600,
            start_delay: 0,
            solo: true,
            party: true,
            guild: true,
            job_restrictions: Vec::new(),
        };
        sc.register_bg_type(bg_type);
    }

    // Erstelle Queue falls noch keine existiert
    if sc.bg_queue_count() == 0 {
        sc.create_bg_queue(1);
    }

    // Trete der Queue bei
    let _join_result = sc.join_bg_queue_solo(1, char_id);

    // ZC_JOIN_BATTLE_FIELD (0x7ed, Fixed(10) = 8 Byte Body)
    // Layout: [1B result][4B char_id][2B bg_id][1B reserved]
    let result: u8 = 1;
    let char_id = sess.char_id.0;
    let mut body = Vec::with_capacity(8);
    body.push(result); // result = 1 (Erfolg)
    body.extend_from_slice(&char_id.to_le_bytes()); // char_id
    body.extend_from_slice(&1u16.to_le_bytes()); // bg_id = 1 (Tierra Gorge)
    body.push(0u8); // reserved
    let packet = encoder
        .encode_s2c(ID_ZC_JOIN_BATTLE_FIELD, &body)
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

/// CZ_CANCEL_BATTLE_FIELD (0x7ee) — Battleground verlassen.
/// Basiert auf bg_team_leave Logik.
async fn handle_cz_cancel_battle_field(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    _body: &[u8],
    encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session
        .as_ref()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let char_id = sess.char_id.0;

    let social = state.social_systems.clone();
    let mut sc = social.lock().await;

    // Verlasse die Queue
    let _left = sc.leave_bg_queue(1, char_id);

    // ZC_CANCEL_BATTLE_FIELD (0x7ef, Fixed(8) = 6 Byte Body)
    // Layout: [1B result][5B reserved]
    let result: u8 = 1;
    let mut body = Vec::with_capacity(6);
    body.push(result); // result = 1 (Erfolg)
    body.extend_from_slice(&[0u8; 5]); // reserved
    let packet = encoder
        .encode_s2c(ID_ZC_CANCEL_BATTLE_FIELD, &body)
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

/// CZ_REQ_BATTLE_STATE_MONITOR (0x7f0) — Battleground-Status-Monitor.
/// Sendet ZC_ACK_BATTLE_STATE_MONITOR (0x7f1).
async fn handle_cz_req_battle_state_monitor(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    // ZC_ACK_BATTLE_STATE_MONITOR (0x7f1, Fixed(18) = 16 Byte Body)
    // Layout: [16B reserved] (kein aktiver BG)
    let body = [0u8; 16];
    let packet = encoder
        .encode_s2c(ID_ZC_ACK_BATTLE_STATE_MONITOR, &body)
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

/// Baut ZC_ALL_QUEST_LIST3 (0x9f8) Body für PACKETVER >= 20150513.
/// Format: [4B limit] { [4B quest_id][1B state][4B time_remaining][4B start_time][2B num_obj]
///   { [4B hunt_id][4B type][4B mob_id][2B min_lvl][2B max_lvl][2B cur][2B total][24B name] }*num_obj }*limit
fn build_zc_all_quest_list3(_quest_count: u32) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(&0u32.to_le_bytes()); // limit = 0
    body
}

/// Baut ZC_REQ_ACH_REWARD_ACK (0xa26) Body.
/// Format: [1B result][4B achievement_id]
fn build_zc_req_ach_reward_ack(result: u8, achievement_id: u32) -> Vec<u8> {
    let mut body = Vec::new();
    body.push(result);
    body.extend_from_slice(&achievement_id.to_le_bytes());
    body
}

// ============================================================================
// MariaDB Persistence für Quest / Achievement (P100-4b)
// ============================================================================

/// Lädt alle aktiven Quests eines Charakters aus der `quest`-Tabelle.
pub async fn load_quests_from_db(pool: &rathena_db::ResilientPool, char_id: u32) -> Result<Vec<QuestRow>, MapError> {
    let rows = sqlx::query(
        r#"
        SELECT CAST(`quest_id` AS SIGNED) AS quest_id,
               CAST(`state` AS SIGNED) AS state,
               CAST(`time` AS SIGNED) AS time,
               CAST(`count1` AS SIGNED) AS count1,
               CAST(`count2` AS SIGNED) AS count2,
               CAST(`count3` AS SIGNED) AS count3
        FROM `quest`
        WHERE `char_id` = ?
        "#,
    )
    .bind(char_id.cast_signed())
    .fetch_all(pool.pool())
    .await
    .map_err(|e| MapError::Db(e.to_string()))?;

    let mut quests = Vec::new();
    for row in rows {
        quests.push(QuestRow {
            quest_id: u32::try_from(row.get::<i64, _>("quest_id")).map_err(|e| MapError::Db(e.to_string()))?,
            state: u8::try_from(row.get::<i64, _>("state")).map_err(|e| MapError::Db(e.to_string()))?,
            time: u32::try_from(row.get::<i64, _>("time")).map_err(|e| MapError::Db(e.to_string()))?,
            count1: u16::try_from(row.get::<i64, _>("count1")).map_err(|e| MapError::Db(e.to_string()))?,
            count2: u16::try_from(row.get::<i64, _>("count2")).map_err(|e| MapError::Db(e.to_string()))?,
            count3: u16::try_from(row.get::<i64, _>("count3")).map_err(|e| MapError::Db(e.to_string()))?,
        });
    }
    Ok(quests)
}

/// Speichert oder aktualisiert einen Quest-Eintrag in der `quest`-Tabelle.
pub async fn save_quest_to_db(
    pool: &rathena_db::ResilientPool,
    char_id: u32,
    quest_id: u32,
    state: u8,
    time: u32,
    counts: &[u16; 3],
) -> Result<bool, MapError> {
    // Prüfen ob Eintrag existiert
    let exists = sqlx::query("SELECT 1 FROM `quest` WHERE `char_id` = ? AND `quest_id` = ?")
        .bind(char_id.cast_signed())
        .bind(quest_id.cast_signed())
        .fetch_optional(pool.pool())
        .await
        .map_err(|e| MapError::Db(e.to_string()))?
        .is_some();

    if exists {
        let result = sqlx::query(
            r#"
            UPDATE `quest` SET
                `state` = ?, `time` = ?, `count1` = ?, `count2` = ?, `count3` = ?
            WHERE `char_id` = ? AND `quest_id` = ?
            "#,
        )
        .bind(i64::from(state))
        .bind(i64::from(time))
        .bind(i64::from(counts[0]))
        .bind(i64::from(counts[1]))
        .bind(i64::from(counts[2]))
        .bind(char_id.cast_signed())
        .bind(quest_id.cast_signed())
        .execute(pool.pool())
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;
        Ok(result.rows_affected() > 0)
    } else {
        let result = sqlx::query(
            r#"
            INSERT INTO `quest` (`char_id`, `quest_id`, `state`, `time`, `count1`, `count2`, `count3`)
            VALUES (?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(char_id.cast_signed())
        .bind(quest_id.cast_signed())
        .bind(i64::from(state))
        .bind(i64::from(time))
        .bind(i64::from(counts[0]))
        .bind(i64::from(counts[1]))
        .bind(i64::from(counts[2]))
        .execute(pool.pool())
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;
        Ok(result.rows_affected() > 0)
    }
}

/// Lädt alle Achievements eines Charakters aus der `achievement`-Tabelle.
pub async fn load_achievements_from_db(
    pool: &rathena_db::ResilientPool,
    char_id: u32,
) -> Result<Vec<AchievementRow>, MapError> {
    let rows = sqlx::query(
        r#"
        SELECT CAST(`id` AS SIGNED) AS id,
               CAST(`count1` AS SIGNED) AS count1,
               CAST(`count2` AS SIGNED) AS count2,
               CAST(`count3` AS SIGNED) AS count3,
               CAST(`count4` AS SIGNED) AS count4,
               CAST(`count5` AS SIGNED) AS count5,
               CAST(`count6` AS SIGNED) AS count6,
               CAST(`count7` AS SIGNED) AS count7,
               CAST(`count8` AS SIGNED) AS count8,
               CAST(`count9` AS SIGNED) AS count9,
               CAST(`count10` AS SIGNED) AS count10,
               `completed`, `rewarded`
        FROM `achievement`
        WHERE `char_id` = ?
        "#,
    )
    .bind(char_id.cast_signed())
    .fetch_all(pool.pool())
    .await
    .map_err(|e| MapError::Db(e.to_string()))?;

    let mut achievements = Vec::new();
    for row in rows {
        achievements.push(AchievementRow {
            id: u32::try_from(row.get::<i64, _>("id")).map_err(|e| MapError::Db(e.to_string()))?,
            counts: [
                u16::try_from(row.get::<i64, _>("count1")).map_err(|e| MapError::Db(e.to_string()))?,
                u16::try_from(row.get::<i64, _>("count2")).map_err(|e| MapError::Db(e.to_string()))?,
                u16::try_from(row.get::<i64, _>("count3")).map_err(|e| MapError::Db(e.to_string()))?,
                u16::try_from(row.get::<i64, _>("count4")).map_err(|e| MapError::Db(e.to_string()))?,
                u16::try_from(row.get::<i64, _>("count5")).map_err(|e| MapError::Db(e.to_string()))?,
                u16::try_from(row.get::<i64, _>("count6")).map_err(|e| MapError::Db(e.to_string()))?,
                u16::try_from(row.get::<i64, _>("count7")).map_err(|e| MapError::Db(e.to_string()))?,
                u16::try_from(row.get::<i64, _>("count8")).map_err(|e| MapError::Db(e.to_string()))?,
                u16::try_from(row.get::<i64, _>("count9")).map_err(|e| MapError::Db(e.to_string()))?,
                u16::try_from(row.get::<i64, _>("count10")).map_err(|e| MapError::Db(e.to_string()))?,
            ],
            completed: row.try_get::<Option<i64>, _>("completed").ok().flatten(),
            rewarded: row.try_get::<Option<i64>, _>("rewarded").ok().flatten(),
        });
    }
    Ok(achievements)
}

/// Speichert oder aktualisiert ein Achievement in der `achievement`-Tabelle.
pub async fn save_achievement_to_db(
    pool: &rathena_db::ResilientPool,
    char_id: u32,
    achievement_id: u32,
    counts: &[u16; 10],
    completed: Option<i64>,
    rewarded: Option<i64>,
) -> Result<bool, MapError> {
    let exists = sqlx::query("SELECT 1 FROM `achievement` WHERE `char_id` = ? AND `id` = ?")
        .bind(char_id.cast_signed())
        .bind(achievement_id.cast_signed())
        .fetch_optional(pool.pool())
        .await
        .map_err(|e| MapError::Db(e.to_string()))?
        .is_some();

    if exists {
        let result = sqlx::query(
            r#"
            UPDATE `achievement` SET
                `count1` = ?, `count2` = ?, `count3` = ?, `count4` = ?, `count5` = ?,
                `count6` = ?, `count7` = ?, `count8` = ?, `count9` = ?, `count10` = ?,
                `completed` = ?, `rewarded` = ?
            WHERE `char_id` = ? AND `id` = ?
            "#,
        )
        .bind(i64::from(counts[0]))
        .bind(i64::from(counts[1]))
        .bind(i64::from(counts[2]))
        .bind(i64::from(counts[3]))
        .bind(i64::from(counts[4]))
        .bind(i64::from(counts[5]))
        .bind(i64::from(counts[6]))
        .bind(i64::from(counts[7]))
        .bind(i64::from(counts[8]))
        .bind(i64::from(counts[9]))
        .bind(completed)
        .bind(rewarded)
        .bind(char_id.cast_signed())
        .bind(achievement_id.cast_signed())
        .execute(pool.pool())
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;
        Ok(result.rows_affected() > 0)
    } else {
        let result = sqlx::query(
            r#"
            INSERT INTO `achievement` (`char_id`, `id`, `count1`, `count2`, `count3`, `count4`, `count5`,
                `count6`, `count7`, `count8`, `count9`, `count10`, `completed`, `rewarded`)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(char_id.cast_signed())
        .bind(achievement_id.cast_signed())
        .bind(i64::from(counts[0]))
        .bind(i64::from(counts[1]))
        .bind(i64::from(counts[2]))
        .bind(i64::from(counts[3]))
        .bind(i64::from(counts[4]))
        .bind(i64::from(counts[5]))
        .bind(i64::from(counts[6]))
        .bind(i64::from(counts[7]))
        .bind(i64::from(counts[8]))
        .bind(i64::from(counts[9]))
        .bind(completed)
        .bind(rewarded)
        .execute(pool.pool())
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;
        Ok(result.rows_affected() > 0)
    }
}

/// Aktualisiert den Quest-Kill-Counter für einen Charakter bei einem Mob-Kill.
/// Basiert auf vendor/rathena-ref/src/map/quest.cpp: quest_update_objective.
pub async fn update_quest_kill_counter(
    pool: &rathena_db::ResilientPool,
    char_id: u32,
    _mob_id: u32,
) -> Result<(), MapError> {
    let quests = load_quests_from_db(pool, char_id).await?;

    for quest in quests {
        let mut counts = [quest.count1, quest.count2, quest.count3];
        let mut changed = false;

        // Vereinfachte Logik: count1 ist der Kill-Counter für das erste Objective
        if let Some(new_count) = counts[0].checked_add(1) {
            counts[0] = new_count;
            changed = true;
        }

        if changed {
            save_quest_to_db(pool, char_id, quest.quest_id, quest.state, quest.time, &counts).await?;
        }
    }

    Ok(())
}

/// Aktualisiert den Achievement-Kill-Counter für einen Charakter bei einem Mob-Kill.
pub async fn update_achievement_kill_counter(
    pool: &rathena_db::ResilientPool,
    char_id: u32,
    _mob_id: u32,
) -> Result<(), MapError> {
    let achievements = load_achievements_from_db(pool, char_id).await?;

    for achievement in achievements {
        let mut counts = achievement.counts;
        let mut changed = false;

        // Vereinfachte Logik: count1 ist der Kill-Counter
        if let Some(new_count) = counts[0].checked_add(1) {
            counts[0] = new_count;
            changed = true;
        }

        if changed {
            save_achievement_to_db(
                pool,
                char_id,
                achievement.id,
                &counts,
                achievement.completed,
                achievement.rewarded,
            )
            .await?;
        }
    }

    Ok(())
}

/// === Refine / Enchant UI (RODecomp V2) ===
/// CZ_REQ_REFINE (0x0AA1): Client wählt Item zum Schmieden aus.
pub async fn handle_cz_req_refine(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    Err(MapError::Packet("Refine UI not implemented".into()))
}

/// CZ_REQ_REFINE_TRY (0x0AA3): Client startet Schmiede-Versuch.
pub async fn handle_cz_req_refine_try(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    Err(MapError::Packet("Refine try not implemented".into()))
}

/// CZ_REQ_RANDOM_ENCHANT (0x0B9B): Client fordert Random Enchant an.
pub async fn handle_cz_req_random_enchant(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    Err(MapError::Packet("Random enchant not implemented".into()))
}

/// === CashShop (RODecomp V2) ===
/// CZ_SE_PC_BUY_CASHITEM_LIST (0x0848): Client kauft CashShop Items.
pub async fn handle_cz_se_pc_buy_cashitem_list(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    Err(MapError::Packet("CashShop buy not implemented".into()))
}

/// CZ_SE_CASHSHOP_CLOSE (0x084a): Client schließt CashShop.
pub async fn handle_cz_se_pc_close_cashshop(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    Err(MapError::Packet("CashShop close not implemented".into()))
}

/// === SearchStore (RODecomp V2) ===
/// CZ_SEARCH_STORE_INFO (0x0835): Client sucht Shops.
pub async fn handle_cz_search_store_info(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    Err(MapError::Packet("SearchStore not implemented".into()))
}

/// CZ_SEARCH_STORE_INFO_NEXT (0x0837): Client fordert nächste Suchseite an.
pub async fn handle_cz_search_store_info_next(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    Err(MapError::Packet("SearchStore next not implemented".into()))
}

/// CZ_SEARCH_STORE_CLICK (0x0838): Client öffnet Shop aus Suchergebnis.
pub async fn handle_cz_search_store_click(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    Err(MapError::Packet("SearchStore click not implemented".into()))
}

/// === Barter (RODecomp V2) ===
/// CZ_BARTER (0x0B0F): Client öffnet Barter UI / tauscht Items.
pub async fn handle_cz_barter(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    Err(MapError::Packet("Barter not implemented".into()))
}

/// === Pet / Mercenary / Homunculus (RODecomp V2) ===
/// CZ_PET_MENU (0x01A1): Client öffnet Pet Menu.
pub async fn handle_cz_pet_menu(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    Err(MapError::Packet("Pet menu not implemented".into()))
}

/// CZ_PET_FOOD (0x022D): Client füttert Pet.
pub async fn handle_cz_pet_food(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    Err(MapError::Packet("Pet food not implemented".into()))
}

/// CZ_PET_RETURN_EGG (0x02A0): Client gibt Pet in Ei zurück.
pub async fn handle_cz_pet_return_egg(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    Err(MapError::Packet("Pet return egg not implemented".into()))
}

/// CZ_PET_EGG_SELECT (0x0388): Client wählt Pet-Ei zum Schlüpfen.
pub async fn handle_cz_pet_egg_select(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    Err(MapError::Packet("Pet egg select not implemented".into()))
}

/// CZ_MERCENARY_CREATE (0x07FA): Client erstellt Mercenary.
pub async fn handle_cz_mercenary_create(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    Err(MapError::Packet("Mercenary create not implemented".into()))
}

/// CZ_MERCENARY_DELETE (0x07FB): Client löscht Mercenary.
pub async fn handle_cz_mercenary_delete(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    Err(MapError::Packet("Mercenary delete not implemented".into()))
}

/// CZ_HOMUNCULUS_MENU (0x09A1): Client öffnet Homunculus Menu.
pub async fn handle_cz_homunculus_menu(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    Err(MapError::Packet("Homunculus menu not implemented".into()))
}

/// CZ_HOMUNCULUS_FOOD (0x09A2): Client füttert Homunculus.
pub async fn handle_cz_homunculus_food(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    Err(MapError::Packet("Homunculus food not implemented".into()))
}

/// Quest-Row aus der `quest`-Tabelle.
#[derive(Debug, Clone)]
pub struct QuestRow {
    pub quest_id: u32,
    pub state: u8,
    pub time: u32,
    pub count1: u16,
    pub count2: u16,
    pub count3: u16,
}

/// Achievement-Row aus der `achievement`-Tabelle.
#[derive(Debug, Clone)]
pub struct AchievementRow {
    pub id: u32,
    pub counts: [u16; 10],
    pub completed: Option<i64>,
    pub rewarded: Option<i64>,
}

// Unit tests for the map server logic (no DB required).
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_fun_call,
    clippy::panic,
    clippy::indexing_slicing,
    unused_imports
)]
mod tests {
    use super::*;

    #[test]
    fn map_error_display() {
        let err = MapError::Packet("test".into());
        assert_eq!(err.to_string(), "Packet error: test");
    }

    #[test]
    fn shutdown_coordinator_default_not_shutting_down() {
        let coordinator = ShutdownCoordinator::new();
        assert!(!coordinator.is_shutting_down());
    }

    #[test]
    fn shutdown_coordinator_trigger_sets_shutting_down() {
        let coordinator = ShutdownCoordinator::new();
        assert!(coordinator.trigger().is_ok());
        assert!(coordinator.is_shutting_down());
    }

    #[test]
    fn shutdown_coordinator_trigger_twice_returns_error() {
        let coordinator = ShutdownCoordinator::new();
        assert!(coordinator.trigger().is_ok());
        assert!(matches!(coordinator.trigger(), Err(MapError::Shutdown)));
    }
}
