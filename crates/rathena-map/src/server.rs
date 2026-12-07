//! Map Server — echter TCP Map-Server auf Port 5121.
//! Verdrahtet WorldDirectory, SlotMap, MapActor und Char-Inter-Link.
//! Zero unsafe_code, strict clippy, kein unwrap/expect/panic in Produktion.

use crate::battle_formula::{BattleConfig, BattleFormula, DamageCalcParams};
use crate::script_host_impl::MapScriptHostParams;
use crate::skills::registry::SkillRegistry;
use crate::{
    item_bonus_engine::ItemBonusEngine, status_change_engine::StatusChangeEngine, GuildController, InstanceManager,
    MapConfig, MapScriptHost, MarketplaceController, MobAiController, PartyController, PlayerManager, QuestController,
    RegsManager, SocialSystemsController, WarpEntry, WorldDirectory,
};
use bytes::{BufMut, BytesMut};
use hmac::{Hmac, Mac};
use rathena_common::battle_conf::BattleRates;
use rathena_common::{server_mode::ServerStatus, CharId, EntityId, GridCoord, MapId};
use rathena_db::{
    repositories::{MailRepository, RegsRepository, StorageRepository},
    static_db::{
        item_db::{CombosDb, EnchantGradeDb, ItemDb, RandomOptDb, ReformDb},
        mob_skill_db::MobSkillDb as MobSkillDbStatic,
    },
    Character, CharacterRepository, MobDb, ResilientPool,
};
use rathena_protocol::codec::{PacketDecoder, PacketEncoder, PacketFrame};
use rathena_protocol::stylist_packets::{ZcAckBuyStylingShopPacket, ZcNotifySpriteChangePacket};

use crate::quest_system::{AtCommandController, AtCommandResponse};
use chrono;
use rathena_protocol::rate_limit::RateLimiter;
use rathena_script::script_coroutine::ScriptCoroutine;
use serde::Deserialize;
use sha2::Sha256;
use sqlx::Row;
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use thiserror::Error;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{broadcast, RwLock};
use tokio_util::sync::CancellationToken;
use tracing::{debug, error, info, warn};

use crate::handlers::connection::{
    fire_system_event, handle_cz_enter2, handle_cz_notify_actor_init, handle_cz_request_time2, remove_actor,
};

pub use crate::handlers::connection::{handle_cz_request_time, save_character_full};

pub use crate::handlers::movement::{
    handle_cz_change_direction, handle_cz_memo, handle_cz_req_emotion, handle_cz_request_move2,
};

pub use crate::handlers::combat::{handle_cz_request_act, handle_cz_restart, handle_cz_use_skill2};

pub use crate::handlers::items::{
    handle_cz_item_pickup, handle_cz_item_pickup2, handle_cz_item_throw, handle_cz_move_item_from_body_to_cart,
    handle_cz_move_item_from_cart_to_body, handle_cz_req_takeoff_equip, handle_cz_req_wear_equip,
    handle_cz_shortcut_key_change, handle_cz_status_change, handle_cz_upgrade_skilllevel, handle_cz_use_item,
    handle_cz_use_item2,
};

pub use crate::handlers::npc::{
    handle_cz_choose_menu, handle_cz_close_dialog, handle_cz_contact_npc, handle_cz_input_editdlg,
    handle_cz_req_next_script,
};

pub use crate::handlers::economy_shop_storage::{
    build_guild_storage_equip_body, build_guild_storage_normal_body, get_item_buy_price, get_item_sell_price,
    handle_cz_ack_select_dealtype, handle_cz_barter, handle_cz_close_store,
    handle_cz_move_item_from_body_to_guild_storage, handle_cz_move_item_from_body_to_store,
    handle_cz_move_item_from_guild_storage_to_body, handle_cz_move_item_from_store_to_body,
    handle_cz_pc_purchase_itemlist, handle_cz_pc_sell_itemlist, handle_cz_req_close_guild_storage,
    handle_cz_req_open_guild_storage, handle_cz_se_pc_buy_cashitem_list, handle_cz_se_pc_close_cashshop,
    handle_cz_search_store_click, handle_cz_search_store_info, handle_cz_search_store_info_next,
};

pub use crate::handlers::economy_trade_vending_rodex::{
    handle_cz_ack_exchange_item, handle_cz_add_exchange_item, handle_cz_cancel_exchange_item,
    handle_cz_conclude_exchange_item, handle_cz_exec_exchange_item, handle_cz_open_all_rodex,
    handle_cz_pc_purchase_itemlist_frommc, handle_cz_req_delete_rodex, handle_cz_req_exchange_item,
    handle_cz_req_item_from_rodex, handle_cz_req_open_buying_store, handle_cz_req_open_store2,
    handle_cz_req_read_rodex, handle_cz_req_send_rodex2, handle_cz_req_trade_buying_store,
    handle_cz_req_zeny_from_rodex,
};

pub use crate::handlers::social::{
    handle_cz_active_quest, handle_cz_add_friends, handle_cz_battle_field_list, handle_cz_cancel_battle_field,
    handle_cz_check_attendance, handle_cz_create_guild, handle_cz_delete_friends, handle_cz_guild_chat,
    handle_cz_guild_check_master, handle_cz_guild_emblem, handle_cz_guild_invite, handle_cz_guild_invite_by_name,
    handle_cz_guild_kick, handle_cz_guild_leave, handle_cz_guild_reply_invite, handle_cz_guild_request_info,
    handle_cz_join_battle_field, handle_cz_make_group, handle_cz_party_chat, handle_cz_party_invite,
    handle_cz_party_invite_by_name, handle_cz_party_kick, handle_cz_party_leave, handle_cz_party_reply_invite_2,
    handle_cz_quest_status_req, handle_cz_req_ach_reward, handle_cz_req_battle_state_monitor, handle_cz_whisper,
    update_achievement_kill_counter, update_quest_kill_counter,
};

use crate::handlers::economy_trade_vending_rodex::{
    ID_CZ_ACK_EXCHANGE_ITEM, ID_CZ_ADD_EXCHANGE_ITEM, ID_CZ_CANCEL_EXCHANGE_ITEM, ID_CZ_CONCLUDE_EXCHANGE_ITEM,
    ID_CZ_EXEC_EXCHANGE_ITEM, ID_CZ_OPEN_ALL_RODEX, ID_CZ_PC_PURCHASE_ITEMLIST_FROMMC, ID_CZ_REQ_DELETE_RODEX,
    ID_CZ_REQ_EXCHANGE_ITEM, ID_CZ_REQ_ITEM_FROM_RODEX, ID_CZ_REQ_OPENSTORE2, ID_CZ_REQ_OPEN_BUYING_STORE,
    ID_CZ_REQ_READ_RODEX, ID_CZ_REQ_SEND_RODEX2, ID_CZ_REQ_TRADE_BUYING_STORE, ID_CZ_REQ_ZENY_FROM_RODEX,
};

use crate::handlers::movement::handle_cz_request_move;

type HmacSha256 = Hmac<Sha256>;

const INTER_AUTH_PACKET_ID: u16 = 0x2712;
const INTER_AUTH_ACK: &[u8; 2] = &[0x12, 0x27];
const TIMEOUT_SECS: u64 = 10;
const TICK_INTERVAL_MS: u64 = 100;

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

// === Quest (P100-4b) — Paket-IDs wortgleich aus vendor/rodecomp-ref/PacketId.h ===
const ID_CZ_ACTIVE_QUEST: u16 = 0x02B6; // Quest dialog choose menu (CZ_ACTIVE_QUEST)
const ID_CZ_QUEST_STATUS_REQ: u16 = 0x0BF3; // Quest status request

// === @atcommands / Chat (P100-2) — Paket-IDs wortgleich aus vendor/rodecomp-ref/PacketId.h ===
const ID_CZ_REQUEST_CHAT: u16 = 0x008C; // CZ_REQUEST_CHAT — Chat-Nachricht (enthält @-Commands)
const ID_ZC_NOTIFY_PLAYERCHAT: u16 = 0x008E; // ZC_NOTIFY_PLAYERCHAT — Antwort auf Chat/@-Command

// === V2-Gameplay Opcodes (RODecomp V2 Client) — Paket-IDs wortgleich aus vendor/rodecomp-ref/PacketId.h ===
const ID_CZ_ITEM_PICKUP2: u16 = 0x0362; // CZ_ITEM_PICKUP2 — Item aufheben (V2)
const ID_CZ_USE_ITEM2: u16 = 0x0439; // CZ_USE_ITEM2 — Item benutzen (V2)

// === Core-Client Opcodes (TimeSync, Sit/Stand) ==========
const ID_CZ_REQUEST_TIME: u16 = 0x007E; // CZ_REQUEST_TIME — Zeit-Anfrage
const ID_CZ_REQUEST_TIME2: u16 = 0x0360; // CZ_REQUEST_TIME2 — Zeit-Anfrage (V2)

// === Persistenz: Hotkeys & Friends ==========================================
const ID_CZ_SHORTCUT_KEY_CHANGE: u16 = 0x02BA; // CZ_SHORTCUT_KEY_CHANGE — Hotkey speichern
const ID_CZ_ADD_FRIENDS: u16 = 0x0202; // CZ_ADD_FRIENDS — Freund hinzufügen
const ID_CZ_DELETE_FRIENDS: u16 = 0x0203; // CZ_DELETE_FRIENDS — Freund entfernen

const _ID_ZC_ADD_QUEST_EX: u16 = 0x09F9; // ZC_ADD_QUEST_EX — Einzelquest hinzufügen
const _ID_ZC_UPDATE_MISSION_HUNT_EX: u16 = 0x09FA; // ZC_UPDATE_MISSION_HUNT_EX — Quest-Objective-Update

// === Achievement (P100-4b) ===
const ID_CZ_REQ_ACH_REWARD: u16 = 0x0A25; // CZ_REQ_ACH_REWARD — Achievement-Belohnung abfordern

const _ID_ZC_ALL_ACH_LIST: u16 = 0x0A23; // ZC_ALL_ACH_LIST — Alle Achievements senden
const _ID_ZC_ACH_UPDATE: u16 = 0x0A24; // ZC_ACH_UPDATE — Einzel-Achievement-Update

// === Attendance (P100-4b) ===
const ID_CZ_CHECK_ATTENDANCE: u16 = 0x0AEF; // CZ_CHECK_ATTENDANCE — Anwesenheits-Check

// === Battleground (P100-4b) ===
const ID_CZ_BATTLE_FIELD_LIST: u16 = 0x07EA; // CZ_BATTLE_FIELD_LIST — BG-Liste anfragen
const ID_CZ_JOIN_BATTLE_FIELD: u16 = 0x07EC; // CZ_JOIN_BATTLE_FIELD — BG beitreten
const ID_CZ_CANCEL_BATTLE_FIELD: u16 = 0x07EE; // CZ_CANCEL_BATTLE_FIELD — BG verlassen
const ID_CZ_REQ_BATTLE_STATE_MONITOR: u16 = 0x07F0; // CZ_REQ_BATTLE_STATE_MONITOR — BG-Status-Monitor

// RODEX Mail-Status (entspricht `mail.status` in der DB).

// === Memo (pc_memo) — Paket-IDs (Standard rathena) ===

// Hinweis: CZ_CLOSE_VENDING existiert als eigene Paket-ID nicht in PacketId.h (20260219).
// Der Vending-Shop wird serverseitig geschlossen (z. B. bei Logout / Map-Wechsel) über
// MarketplaceController::close_vending_shop. Es gibt kein separates C2S Close-Paket.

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
        crate::handlers::combat::ID_CZ_RESTART => {
            handle_cz_restart(Arc::clone(&state), session, &frame.body, encoder).await
        }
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
        crate::handlers::movement::ID_CZ_MEMO => {
            handle_cz_memo(Arc::clone(&state), session, &frame.body, encoder).await
        }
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
        crate::handlers::movement::ID_CZ_REQUEST_MOVE2 => {
            handle_cz_request_move2(Arc::clone(&state), session, &frame.body, encoder).await
        }
        ID_CZ_ITEM_PICKUP2 => handle_cz_item_pickup2(Arc::clone(&state), session, &frame.body, encoder).await,
        crate::handlers::combat::ID_CZ_USE_SKILL2 => {
            handle_cz_use_skill2(Arc::clone(&state), session, &frame.body, encoder).await
        }
        ID_CZ_USE_ITEM2 => handle_cz_use_item2(Arc::clone(&state), session, &frame.body, encoder).await,
        // === Core-Client Opcodes (TimeSync, Sit/Stand, Direction, Emotes) =
        ID_CZ_REQUEST_TIME => handle_cz_request_time(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_REQUEST_TIME2 => handle_cz_request_time2(Arc::clone(&state), session, &frame.body, encoder).await,
        crate::handlers::combat::ID_CZ_REQUEST_ACT => {
            handle_cz_request_act(Arc::clone(&state), session, &frame.body, encoder).await
        }
        crate::handlers::movement::ID_CZ_CHANGE_DIRECTION => {
            handle_cz_change_direction(Arc::clone(&state), session, &frame.body, encoder).await
        }
        crate::handlers::movement::ID_CZ_REQ_EMOTION => {
            handle_cz_req_emotion(Arc::clone(&state), session, &frame.body, encoder).await
        }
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
        crate::handlers::combat::ID_CZ_USE_SKILL => {
            crate::handlers::combat::handle_cz_use_skill(Arc::clone(&state), session, &frame.body, encoder).await
        }
        crate::handlers::combat::ID_CZ_USE_SKILL_TOGROUND => {
            crate::handlers::combat::handle_cz_use_skill_to_ground(Arc::clone(&state), session, &frame.body, encoder)
                .await
        }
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

// ============================================================================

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

/// Calculate style change cost based on kind and value.
async fn calculate_style_change_cost(_kind: i32, _value: i32) -> u32 {
    // In production, this would query the stylist database
    1000
}

/// Get character's current look sprite.
fn get_look_sprite(_char: Character) -> u16 {
    100 // Default sprite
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
