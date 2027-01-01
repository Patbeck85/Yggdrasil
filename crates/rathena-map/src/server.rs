//! Map Server — echter TCP Map-Server auf Port 5121.
//! Verdrahtet WorldDirectory, SlotMap, MapActor und Char-Inter-Link.
//! Zero unsafe_code, strict clippy, kein unwrap/expect/panic in Produktion.

use crate::ground_units::GroundUnitController;
use crate::mob_ai::MobSkillCheckResult;
use crate::quest_system::AtCommandController;
use crate::skills::registry::SkillRegistry;
use crate::{
    item_bonus_engine::ItemBonusEngine, status_change_engine::StatusChangeEngine, ElementalController, FloorItemDrop,
    GuildController, HomunculusController, InstanceManager, MapConfig, MapScriptHost, MarketplaceController,
    MercenaryController, MobAiController, PartyController, PetController, PlayerManager, QuestController, RegsManager,
    ShardedWorldDirectory, SocialSystemsController, WarpEntry,
};
use bytes::{BufMut, Bytes, BytesMut};
use hmac::{Hmac, Mac};
use rand_chacha::ChaCha20Rng;
use rathena_common::battle_conf::BattleRates;
use rathena_common::hot_reload::ConfigHandle;
use rathena_common::{
    gauge_set, histogram_observe, server_mode::ServerStatus, CharId, EntityId, GridCoord, MapId, ShutdownManager,
};
use rathena_db::log_batcher::LogBatcherHandle;
use rathena_db::{
    repositories::{MailRepository, RegsRepository, StorageRepository},
    static_db::{
        item_db::{CombosDb, EnchantGradeDb, ItemDb, RandomOptDb, ReformDb},
        mob_skill_db::MobSkillDb as MobSkillDbStatic,
    },
    Character, CharacterRepository, MobDb, ResilientPool,
};
use rathena_game::combat::BattleConfig;
use rathena_protocol::codec::{PacketDecoder, PacketEncoder, PacketFrame};
use rathena_protocol::item_trade_packets::ZcItemDisappearPacket;
use rathena_protocol::rate_limit::RateLimiter;
use rathena_script::script_coroutine::ScriptCoroutine;
use rustc_hash::FxHashMap;
use serde::Deserialize;
use sha2::Sha256;
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::atomic::AtomicU32;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use thiserror::Error;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{broadcast, mpsc, Mutex, RwLock};
use tokio_rustls::TlsAcceptor;
use tokio_util::sync::CancellationToken;
use tracing::{debug, error, info, warn};

use crate::handlers::movement::{ID_ZC_NOTIFY_MOVE, ID_ZC_NOTIFY_PLAYERMOVE};
use crate::save_worker::{SaveSender, SaveWorker};
use crate::script_host_impl::NpcTimer;

use crate::handlers::connection::{
    fire_system_event, handle_cz_enter2, handle_cz_notify_actor_init, handle_cz_request_time2, remove_actor,
};

pub use crate::handlers::connection::{handle_cz_request_time, save_character_full};

pub use crate::handlers::movement::{
    handle_cz_change_direction, handle_cz_memo, handle_cz_req_emotion, handle_cz_request_move2, WalkState,
};

pub use crate::handlers::combat::{handle_cz_request_act, handle_cz_restart, handle_cz_use_skill2};

pub use crate::handlers::items::{
    handle_cz_item_pickup, handle_cz_item_pickup2, handle_cz_item_throw, handle_cz_move_item_from_body_to_cart,
    handle_cz_move_item_from_cart_to_body, handle_cz_req_takeoff_equip, handle_cz_req_weapon_refine,
    handle_cz_req_wear_equip, handle_cz_shortcut_key_change, handle_cz_status_change, handle_cz_upgrade_skilllevel,
    handle_cz_use_item, handle_cz_use_item2,
};

pub use crate::handlers::npc::{
    handle_cz_choose_menu, handle_cz_close_dialog, handle_cz_contact_npc, handle_cz_input_editdlg,
    handle_cz_req_next_script,
};

pub use crate::handlers::economy_shop_storage::{
    build_guild_storage_equip_body, build_guild_storage_normal_body, get_item_buy_price, get_item_sell_price,
    handle_cz_ack_select_dealtype, handle_cz_barter, handle_cz_cart_storage_open, handle_cz_close_store,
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

pub use crate::handlers::atcommands::handle_cz_request_chat;
use crate::handlers::market_roulette::{
    handle_cz_npc_market_close, handle_cz_npc_market_purchase, handle_cz_recv_roulette_item,
    handle_cz_req_close_roulette, handle_cz_req_generate_roulette, handle_cz_req_open_roulette,
    handle_cz_req_roulette_info,
};
use crate::handlers::ui_and_companions::{handle_cz_close_ui_styling_shop, handle_cz_req_style_change_v3};
pub use crate::handlers::ui_and_companions::{
    handle_cz_homunculus_food, handle_cz_homunculus_menu, handle_cz_mercenary_create, handle_cz_mercenary_delete,
    handle_cz_pet_egg_select, handle_cz_pet_food, handle_cz_pet_menu, handle_cz_pet_return_egg,
    handle_cz_req_random_enchant, handle_cz_req_refine, handle_cz_req_refine_try,
};

type HmacSha256 = Hmac<Sha256>;

const INTER_AUTH_PACKET_ID: u16 = 0x2712;
const INTER_AUTH_ACK: &[u8; 2] = &[0x12, 0x27];
/// Map-Server-ID für Inter-Server-HMAC Binding (Char-Server akzeptiert Platzhalter 0 = alle).
const MAP_SERVER_ID: u32 = 2;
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

// === V2-Gameplay Opcodes (RODecomp V2 Client) — Paket-IDs wortgleich aus vendor/rodecomp-ref/PacketId.h =====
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
/// CZ_REQ_REFINE_TRY: Client -> Server, Schmiede-Versuch starten (0x0AA3)
const ID_CZ_REQ_REFINE_TRY: u16 = 0x0AA3;
/// ZC_ACK_REFINE_TRY: Server -> Client, Schmiede-Versuch-Ergebnis (0x0AA4)
/// CZ_REQ_RANDOM_ENCHANT: Client -> Server, Random Enchant anfordern (0x0B9B)
const ID_CZ_REQ_RANDOM_ENCHANT: u16 = 0x0B9B;
/// CZ_REQUEST_PERFECT_ENCHANT: Client -> Server, Perfect Enchant anfordern (0x0B9C)
/// Vendor/rodecomp-ref PacketId.h: 0x0B9C = CZ_REQUEST_PERFECT_ENCHANT (C2S), NICHT ZC_ACK_RANDOM_ENCHANT.
/// Nicht im Dispatch wired, da noch kein Handler implementiert (FINAL-7a Dokumentation).
/// === CashShop (RODecomp V2) — Paket-IDs wortgleich aus vendor/rodecomp-ref/PacketId.h ===
/// CZ_SE_PC_BUY_CASHITEM_LIST: Client -> Server, CashShop Items kaufen (0x0848)
const ID_CZ_SE_PC_BUY_CASHITEM_LIST: u16 = 0x0848;
/// ZC_SE_PC_BUY_CASHITEM_RESULT: Server -> Client, CashShop Kauf Ergebnis (0x0849)
/// CZ_SE_CASHSHOP_CLOSE: Client -> Server, CashShop schließen (0x084a)
const ID_CZ_SE_PC_CLOSE_CASHSHOP: u16 = 0x084a;
/// CZ_CART_STORAGE_OPEN: Client -> Server, Cart-Storage öffnen (0x09BC)
const ID_CZ_CART_STORAGE_OPEN: u16 = 0x09BC;
/// === SearchStore (RODecomp V2) — Paket-IDs wortgleich aus vendor/rodecomp-ref/PacketId.h ===
/// CZ_SEARCH_STORE_INFO: Client -> Server, Shop-Suche (0x0835)
const ID_CZ_SEARCH_STORE_INFO: u16 = 0x0835;
/// ZC_SEARCH_STORE_INFO_ACK: Server -> Client, Suchergebnisse (0x0836)
/// CZ_SEARCH_STORE_INFO_NEXT: Client -> Server, Nächste Suchseite (0x0837)
const ID_CZ_SEARCH_STORE_INFO_NEXT: u16 = 0x0837;
/// CZ_SEARCH_STORE_CLICK: Client -> Server, Shop aus Ergebnissen öffnen (0x0838)
const ID_CZ_SEARCH_STORE_CLICK: u16 = 0x0838;

/// === Barter (RODecomp V2) — Paket-IDs wortgleich aus vendor/rodecomp-ref/PacketId.h ===
/// CZ_BARTER: Client -> Server, Barter UI öffnen/Item tauschen (0x0B0F)
const ID_CZ_BARTER: u16 = 0x0B0F;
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

/// === NPC Market (db_market) — Paket-IDs wortgleich aus vendor/rodecomp-ref/PacketId.h ===
/// CZ_NPC_MARKET_PURCHASE: Client -> Server, Markt-Kauf (0x09D6)
const ID_CZ_NPC_MARKET_PURCHASE: u16 = 0x09D6;
/// CZ_NPC_MARKET_CLOSE: Client -> Server, Markt schließen (0x09D8)
const ID_CZ_NPC_MARKET_CLOSE: u16 = 0x09D8;

/// === db_roulette — Paket-IDs wortgleich aus vendor/rodecomp-ref/PacketId.h ===
/// CZ_REQ_OPEN_ROULETTE: Client -> Server, Roulette öffnen (0x0A19)
const ID_CZ_REQ_OPEN_ROULETTE: u16 = 0x0A19;
/// CZ_REQ_ROULETTE_INFO: Client -> Server, Roulette-Info abfragen (0x0A1B)
const ID_CZ_REQ_ROULETTE_INFO: u16 = 0x0A1B;
/// CZ_REQ_CLOSE_ROULETTE: Client -> Server, Roulette schließen (0x0A1D)
const ID_CZ_REQ_CLOSE_ROULETTE: u16 = 0x0A1D;
/// CZ_REQ_GENERATE_ROULETTE: Client -> Server, Roulette generieren (0x0A1F)
const ID_CZ_REQ_GENERATE_ROULETTE: u16 = 0x0A1F;
/// CZ_RECV_ROULETTE_ITEM: Client -> Server, Roulette-Item empfangen (0x0A21)
const ID_CZ_RECV_ROULETTE_ITEM: u16 = 0x0A21;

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
    #[error("Script error: {0}")]
    Script(String),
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
    /// TLS 1.3 enabled (tokio-rustls). Default false.
    pub tls_enabled: Option<bool>,
    /// Path to server certificate (PEM). Required if tls_enabled.
    pub tls_cert_path: Option<String>,
    /// Path to server private key (PKCS#8 PEM). Required if tls_enabled.
    pub tls_key_path: Option<String>,
}

/// Shared server state for the map server.
pub struct MapState {
    pub world: Arc<ShardedWorldDirectory>,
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
    /// LogBatcher für gestaffelte Multi-Row-Logs (picklog, zenylog, atcommandlog) — PERF-2.
    pub log_batcher: Arc<LogBatcherHandle>,
    pub db_pool: Arc<ResilientPool>,
    pub hmac_key: Vec<u8>,
    pub map_name: String,
    pub map_id: MapId,
    pub char_inter_port: u16,
    pub shutdown: Arc<ShutdownCoordinator>,
    /// Geordneter Graceful-Shutdown-Manager für alle Map-Komponenten (WP-14.4).
    pub shutdown_manager: Arc<tokio::sync::RwLock<ShutdownManager>>,
    /// Handle zum gestaffelten Save-Worker (Prioritäts-Saves bei kritischen Events).
    pub save_worker: Arc<SaveSender>,
    /// NPC-Timer-Zustand (initnpctimer/startnpctimer/setnpctimer). Dient der
    /// Idle-Map-Entscheidung: Timer-NPCs auf leeren Maps dürfen weiter ticken.
    pub npc_timers: Arc<RwLock<HashMap<String, NpcTimer>>>,
    pub sessions: Arc<RwLock<FxHashMap<EntityId, ClientSession>>>,
    /// Optional character cache for testing (gid -> Character).
    pub character_cache: Arc<RwLock<HashMap<u32, Character>>>,
    /// NPC scripts indexed by entity ID (loaded by NpcLoader at boot).
    pub npc_scripts: Arc<RwLock<HashMap<u32, rathena_script::ast::Script>>>,
    /// Skill Registry — alle Skills aus skill_db.yml mit ihrem Behavior.
    pub skill_registry: Arc<SkillRegistry>,
    /// Mob-AI-Controller — verwaltet alle Mobs auf der Map (HP, AI, Damage-Log).
    pub mob_ai: Arc<tokio::sync::Mutex<MobAiController>>,
    /// Mob-Repository — Kampfgwerte aus mob_db.yml mit Cache (Schicht-Regel:
    /// Datenzugriffe laufen über Repository in rathena-db).
    pub mob_repository: Arc<rathena_db::repositories::MobRepository>,
    /// Mob-Datenbank — Basiswerte (HP, EXP) pro Mob-ID aus mob_db.yml.
    /// Hinter RwLock, damit @reload mobdb den inneren Arc auch unter voller Last
    /// (Tick-Loop, HTTP-Server, Sessions halten weitere Arc<MapState>) tauschen kann.
    pub mob_db: RwLock<Arc<MobDb>>,
    /// Mob Skill Database — Skills pro Mob-ID aus mob_skill_db.txt
    pub mob_skill_db: Arc<MobSkillDbStatic>,
    /// Ground-Unit-Controller für Boden-Zonen-Schaden (Storm Gust, Quagmire, etc.)
    pub ground_units: Arc<tokio::sync::Mutex<GroundUnitController>>,
    /// Item-Datenbank — alle Items aus item_db.yml
    /// Hinter RwLock, damit @reload itemdb den inneren Arc auch unter voller Last
    /// (Tick-Loop, HTTP-Server, Sessions halten weitere Arc<MapState>) tauschen kann.
    pub item_db: RwLock<Arc<ItemDb>>,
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
    /// PvP-Flag für diese Map — gesteuert über @pvpon/@pvpoff Commands
    pub pvp_enabled: std::sync::atomic::AtomicBool,
    /// ConfigHandle für Hot-Reload aller conf/ Dateien (battle_conf.txt, server_mode.yml, etc.)
    pub config_handle: Arc<ConfigHandle>,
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
    /// Walk-Sende-Kanäle pro Spieler (server-autoritatives Zell-für-Zell-Stepping).
    /// Key: EntityId, Value: Sender für ausgehende Walk-Pakete (0x0087/0x0086).
    pub walk_tx_map: Arc<RwLock<FxHashMap<EntityId, mpsc::UnboundedSender<Bytes>>>>,
    /// Aktive Walk-Zustände pro Spieler.
    /// Key: EntityId, Value: laufender WalkState (oder inaktiv).
    pub walk_states: Arc<RwLock<FxHashMap<EntityId, WalkState>>>,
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
    /// Pet Controller — Hunger, Intimacy, Autofeed, Bonus (DEPTH-3).
    pub pet_controller: Arc<tokio::sync::Mutex<PetController>>,
    /// Homunculus Controller — Hunger, Evolution, Skill-Tree (DEPTH-3).
    pub homunculus_controller: Arc<tokio::sync::Mutex<HomunculusController>>,
    /// Mercenary Controller — Vertrags-Laufzeit & Owner (DEPTH-3).
    pub mercenary_controller: Arc<tokio::sync::Mutex<MercenaryController>>,
    /// Elemental Controller — Modi & Summon-Timer (DEPTH-3).
    pub elemental_controller: Arc<tokio::sync::Mutex<ElementalController>>,
    /// RODEX/Mail Repository — atomare Mail- und Anhang-Operationen (P100-3b).
    pub mail_repo: Arc<MailRepository>,
    /// Regs Repository — mapreg, account/char variables persistence.
    pub regs_repo: Arc<RegsRepository>,
    /// WoE / Agit-Steuerung (vendor/guild.cpp: guild_agit_start / guild_agit_end, agit_flag).
    pub social_systems: Arc<tokio::sync::Mutex<SocialSystemsController>>,
    /// Status Change Engine — SC_* effects per entity (Freeze, Stun, Berserk, etc.).
    pub status_change_engine: Arc<tokio::sync::Mutex<StatusChangeEngine>>,
    /// Item Bonus Engine — equipment/autobonus stat recalculation.
    pub item_bonus_engine: Arc<tokio::sync::Mutex<ItemBonusEngine>>,
    /// RNG Source for fair random generation (ChaCha20Rng in production).
    pub rng: Arc<Mutex<ChaCha20Rng>>,
    /// Floor-Items auf der Map — Key: item_gid, Value: FloorItemDrop (String item_id).
    /// Atomisches Entnehmen beim Pickup verhindert Duplikation.
    pub floor_items: Arc<RwLock<HashMap<u32, FloorItemDrop>>>,
    /// O(1) Name-zu-ID Auflösung für Item-Drop-Strings (z. B. „Jellopy“ -> 501).
    /// Bei Boot aus item_db.yml aufgebaut; @reload itemdb baut neu.
    pub item_name_to_id: Arc<RwLock<HashMap<String, u32>>>,
    /// Atomischer GID-Generator für Floor-Items (kollisionsfrei mit Player/Mob/NPC-GIDs).
    pub next_floor_item_gid: Arc<AtomicU32>,
    /// TTL-Tracking für Floor-Items — Key: item_gid, Value: Instant wann das Item verfällt.
    pub floor_item_ttls: Arc<RwLock<HashMap<u32, Instant>>>,
    /// Send-Kanäle pro Client-Session — für server-initiierte Pakete (z. B. ZC_ITEM_DISAPPEAR beim TTL-Despawn).
    /// Bei CZ_ENTER2 (0x0436) eingetragen, bei Disconnect entfernt.
    pub session_out_tx: Arc<RwLock<HashMap<EntityId, mpsc::UnboundedSender<Bytes>>>>,
    /// Optional TLS-Acceptor für Client-Verbindungen (wenn tls_enabled).
    pub tls_acceptor: Option<Arc<TlsAcceptor>>,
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
    /// Aktuelle Anzahl der Geisterkugeln (Spirit Spheres, MO_CALLSPIRITS / MO_ABSORBSPIRITS).
    pub spirit_balls: u8,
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
///
/// Wenn `state.tls_acceptor` gesetzt ist (von main.rs konfiguriert), wird
/// jede Client-Verbindung durch den tokio-rustls TLS-Handshake geschickt.
pub async fn start_map_server(
    mut state: Arc<MapState>,
    addr: SocketAddr,
    shutdown: CancellationToken,
) -> Result<SocketAddr, MapError> {
    let tls_acceptor = state.tls_acceptor.clone();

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

    // Inter-client to Char server (port from state) — bleibt IMMER Klartext.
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
        accept_loop(listener, state_accept, tls_acceptor, shutdown_accept).await;
    });

    // Map actor tick loop.
    let state_tick = Arc::clone(&state);
    let shutdown_tick = shutdown.clone();
    tokio::spawn(async move {
        map_actor_tick_loop(state_tick, shutdown_tick).await;
    });

    // Walk-Tick-Loop: server-autoritatives Zell-für-Zell-Stepping (10ms Raster).
    let state_walk = Arc::clone(&state);
    let shutdown_walk = shutdown.clone();
    tokio::spawn(async move {
        walk_tick_loop(state_walk, shutdown_walk).await;
    });

    // Gestaffelter Save-Worker (PERF-2): ersetzt den 60s-"Alle-Spieler-Burst".
    // Pro Tick (100 ms) werden max. REGULAR_BATCH_PER_TICK schmutzige, nicht-AFK-Spieler
    // gespeichert (= max. 20 DB-Writes/Sekunde). Kritische Events (Disconnect, Level-Up)
    // gehen über den Prioritäts-Kanal von state.save_worker.
    let (save_worker, save_sender) = SaveWorker::new(Arc::clone(&state), shutdown.clone());
    {
        if let Some(s) = Arc::get_mut(&mut state) {
            s.save_worker = Arc::new(save_sender);
        }
    }
    tokio::spawn(save_worker.run());

    Ok(local_addr)
}

/// Accept loop: accepts incoming client connections and spawns a handler per connection.
/// Wenn `tls_acceptor` gesetzt ist, wird jede Verbindung durch den TLS-Handshake geschickt.
pub async fn accept_loop(
    listener: TcpListener,
    state: Arc<MapState>,
    tls_acceptor: Option<Arc<TlsAcceptor>>,
    shutdown: CancellationToken,
) {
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
                        let peer_addr = stream.peer_addr().unwrap_or(addr);
                        let std_stream = match stream.into_std() {
                            Ok(s) => s,
                            Err(e) => {
                                error!("into_std Fehler für {addr}: {e}");
                                continue;
                            }
                        };
                        let _ = std_stream.set_nodelay(true);
                        let stream = match tokio::net::TcpStream::from_std(std_stream) {
                            Ok(s) => s,
                            Err(e) => {
                                error!("from_std Fehler für {addr}: {e}");
                                continue;
                            }
                        };

                        let s = Arc::clone(&state);
                        let acceptor = tls_acceptor.clone();
                        tokio::spawn(async move {
                            if let Some(acc) = &acceptor {
                                match acc.accept(stream).await {
                                    Ok(tls_stream) => {
                                        if let Err(e) = client_handler(s, peer_addr, tls_stream).await {
                                            warn!("Client handler error for {peer_addr}: {e}");
                                        }
                                    }
                                    Err(e) => {
                                        error!("TLS Handshake fehlgeschlagen für {peer_addr}: {e}");
                                    }
                                }
                            } else {
                                if let Err(e) = client_handler(s, peer_addr, stream).await {
                                    warn!("Client handler error for {peer_addr}: {e}");
                                }
                            }
                        });
                    }
                    Err(e) => {
                        error!("Accept error: {e}");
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
// Generisch über Klartext-TcpStream oder tokio_rustls::TlsStream<TcpStream>.
async fn client_handler<S>(state: Arc<MapState>, peer_addr: SocketAddr, stream: S) -> Result<(), MapError>
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    info!("Client connected from {}", peer_addr);

    let mut decoder = PacketDecoder::new();
    let encoder = Arc::new(PacketEncoder::new());
    let (mut read_half, mut write_half) = tokio::io::split(stream);
    let mut buffer = BytesMut::new();
    let mut shutdown_rx = state.shutdown.subscribe();
    let mut broadcast_rx = state.broadcast_tx.subscribe();
    let mut kick_rx = state.kick_tx.subscribe();
    let mut session: Option<ClientSession> = None;
    // Ein Outbound-Kanal sammelt alle ausgehenden Pakete (Handler-Antworten,
    // Admin-Broadcasts und server-autoritative Walk-Pakete vom Walk-Tick-Loop)
    // und schreibt sie serialisiert über `write_half`. Damit wird `write_half`
    // nur in EINEM `select!`-Zweig mutably geborgt.
    let (out_tx, mut out_rx) = mpsc::unbounded_channel::<Bytes>();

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
                                                // Antwort über den serialisierten Outbound-Kanal senden
                                                // (write_half wird nur im out_rx-Zweig geborgt).
                                                let _ = out_tx.send(Bytes::from(bytes));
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
                                        // Nach erfolgreichem CZ_ENTER2 den Outbound-Sender fuer
                                        // server-autoritative Walk-Pakete registrieren.
                                        if packet_id == 0x0436 {
                                            if let Some(ref sess) = session {
                                                let _ = state
                                                    .walk_tx_map
                                                    .write()
                                                    .await
                                                    .insert(sess.entity_id, out_tx.clone());
                                                let _ = state
                                                    .session_out_tx
                                                    .write()
                                                    .await
                                                    .insert(sess.entity_id, out_tx.clone());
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
                    send_broadcast_packet(&out_tx, &message);
                }
            },
            // Server-autoritative Walk-Pakete (0x0087 an Self, 0x0086 an Nachbarn) vom Walk-Tick-Loop.
            Some(first) = out_rx.recv() => {
                // Tick-Coalescing / Frame-Batching: Erstes Paket + alle schon im Channel
                // wartenden Pakete in einen wiederverwendeten BytesMut-Puffer packen,
                // dann mit einem einzigen write_all + flush() versenden (0 ms Zusatzlatenz,
                // massiv weniger Syscalls).
                let mut buf = BytesMut::with_capacity(32 * 1024);
                buf.extend_from_slice(&first);
                while let Ok(more) = out_rx.try_recv() {
                    buf.extend_from_slice(&more);
                }
                let payload = buf.freeze();
                write_half
                    .write_all(&payload)
                    .await
                    .map_err(MapError::Io)?;
                write_half.flush().await.map_err(MapError::Io)?;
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
    // Reihenfolge (H-04 / M-03):
    // 1. Prioritäts-Save / State-Snapshot (solange Player-Daten noch vorhanden)
    // 2. AOI-Despawn / remove_actor aus WorldDirectory
    // 3. walk_tx_map + walk_states bereinigen
    // 4. Status-Change-Engine und Regs entitaeten-bereinigen (nach Save sicher)
    // 5. player_manager.remove_player -> is_char_logged_in(char_id) wieder false
    if let Some(s) = session {
        let ClientSession {
            char_id,
            entity_id,
            map_id,
            ..
        } = s;
        // 1. Prioritäts-Save (vollstaendiger Charakter-Save vor dem Entfernen)
        if let Err(e) = state.save_worker.request_priority_save(entity_id, char_id).await {
            error!(
                "Disconnect Priority-Save fehlgeschlagen für entity {} char {}: {e}",
                entity_id.0, char_id.0
            );
        }
        // 2. AOI-Despawn / remove_actor aus WorldDirectory
        if let Err(e) = remove_actor(Arc::clone(&state), entity_id, map_id).await {
            error!("Disconnect remove_actor fehlgeschlagen für entity {}: {e}", entity_id.0);
        }
        // 3. Walk-Kanäle und Walk-Zustände bereinigen (M-03)
        state.walk_tx_map.write().await.remove(&entity_id);
        state.walk_states.write().await.remove(&entity_id);
        state.session_out_tx.write().await.remove(&entity_id);
        // 4. Status-Change-Engine und Regs entitaeten-bereinigen (nach Save sicher)
        state.status_change_engine.lock().await.clear_entity(entity_id);
        state.regs.clear_entity(entity_id).await;
        // 5. Spieler aus PlayerManager entfernen (H-04)
        state.player_manager.remove_player(entity_id).await;
        state.sessions.write().await.remove(&entity_id);
    }

    Ok(())
}

/// Walk-Tick-Loop: laeuft im 10ms-Raster und laesst alle aktiven Walks
/// zell-fuer-zell fortschreiten (server-autoritativ, kein Client-Speedhack moeglich).
pub async fn walk_tick_loop(state: Arc<MapState>, shutdown: CancellationToken) {
    let mut interval = tokio::time::interval(Duration::from_millis(10));
    loop {
        tokio::select! {
            _ = interval.tick() => {
                if let Err(e) = tick_all_walks(&state).await {
                    warn!("Walk-Tick-Fehler: {e}");
                }
            }
            _ = shutdown.cancelled() => {
                info!("Walk-Tick-Loop beendet");
                break;
            }
        }
    }
}

/// Tickt alle aktiven Walks einmal (einmal pro 10ms-Tick).
pub async fn tick_all_walks(state: &Arc<MapState>) -> Result<(), MapError> {
    let now = crate::handlers::movement::server_tick_ms();
    let active: Vec<EntityId> = {
        let states = state.walk_states.read().await;
        states.iter().filter(|(_, s)| s.active).map(|(e, _)| *e).collect()
    };
    // Ein wiederverwendeter Scratch-Buffer für alle Pakete dieses Ticks (Zero-Temp-Alloc).
    let mut scratch = BytesMut::new();
    for entity_id in active {
        tick_walk(state, entity_id, now, &mut scratch).await?;
    }
    Ok(())
}

/// Führt einen Zell-Schritt eines aktiven Walks durch (wenn der Step-Intervall
/// `speed_ms` abgelaufen ist) und sendet die entsprechenden Pakete.
/// `scratch` wird wiederverwendet, damit pro Paket kein temporäres `Vec<u8>` allokiert
/// wird (Zero-Temp-Alloc Encoding, PERF-2).
pub async fn tick_walk(
    state: &Arc<MapState>,
    entity_id: EntityId,
    now: u64,
    scratch: &mut BytesMut,
) -> Result<(), MapError> {
    let step = {
        let mut states = state.walk_states.write().await;
        let Some(s) = states.get_mut(&entity_id) else {
            return Ok(()); // kein Eintrag mehr
        };
        if !s.active {
            return Ok(()); // nicht mehr aktiv
        }
        if now.saturating_sub(s.last_step_tick) < s.speed_ms as u64 {
            return Ok(()); // noch nicht soweit
        }
        let next_idx = s.next_idx;
        let next_cell = match s.path.get(next_idx) {
            Some(c) => *c,
            None => {
                // Walk abgeschlossen.
                s.active = false;
                return Ok(());
            }
        };
        let current_cell = s.path.get(next_idx.saturating_sub(1)).copied().unwrap_or(next_cell);
        s.next_idx = next_idx.saturating_add(1);
        s.last_step_tick = now;
        Some(WalkStep {
            entity_id,
            map_id: s.map_id,
            current_cell,
            next_cell,
            start_tick: s.start_tick,
        })
    };

    let Some(step) = step else {
        return Ok(()); // kein Schritt
    };

    // Actor-Position auf der Map aktualisieren (remove + set + add, konsistent mit handle_cz_request_move).
    let map = state
        .world
        .get_map(step.map_id)
        .await
        .ok_or_else(|| MapError::Packet("Map not found".into()))?;
    if let Some(mut actor) = map.get_actor(step.entity_id).await {
        map.remove_actor(step.entity_id).await;
        actor.set_position(step.next_cell);
        map.add_actor(actor).await;
    }

    // Pakete bauen (Wire-Format gemäss encode_s2c Fixed: [2B ID][Body], kein Längenfeld).
    let start_tick = u32::try_from(step.start_tick).unwrap_or(u32::MAX);
    let move_data = crate::handlers::movement::pack_move_data(
        step.current_cell.x,
        step.current_cell.y,
        step.next_cell.x,
        step.next_cell.y,
    );

    // 0x0087 ZC_NOTIFY_PLAYERMOVE an Self (Body = start_tick(4) + move_data(6) = 10 Bytes).
    let mut body87 = [0u8; 10];
    body87[..4].copy_from_slice(&start_tick.to_le_bytes());
    body87[4..].copy_from_slice(&move_data);
    let pkt87: Bytes = encode_packet_into(ID_ZC_NOTIFY_PLAYERMOVE, &body87, scratch)?;

    // 0x0086 ZC_NOTIFY_MOVE an AOI-Nachbarn (Body = aid(4) + start_tick(4) + move_data(6) = 14 Bytes).
    let mut body86 = [0u8; 14];
    body86[..4].copy_from_slice(&step.entity_id.0.to_le_bytes());
    body86[4..8].copy_from_slice(&start_tick.to_le_bytes());
    body86[8..].copy_from_slice(&move_data);
    let pkt86: Bytes = encode_packet_into(ID_ZC_NOTIFY_MOVE, &body86, scratch)?;

    // 0x0087 an den Walkenden selbst ueber dessen Outbound-Kanal (Zero-Copy Bytes).
    if let Some(tx) = state.walk_tx_map.read().await.get(&entity_id) {
        let _ = tx.send(pkt87);
    }

    // 0x0086 an AOI-Nachbar-Spieler ueber deren Outbound-Kanäle.
    let rates = state.battle_conf_rates.read().await;
    let view_area_size = u16::try_from(rates.view_area_size).unwrap_or(u16::MAX);
    drop(rates);
    let neighbors = map.get_actors_in_radius(step.next_cell, view_area_size).await;
    // Paket einmal kodieren, dann pro Empfänger nur Refcount-Erhöhung (Bytes::clone = 0 Heap-Kopien).
    for nb in neighbors {
        if nb.entity_id == entity_id {
            continue;
        }
        if let Some(tx) = state.walk_tx_map.read().await.get(&nb.entity_id) {
            let _ = tx.send(pkt86.clone());
        }
    }

    Ok(())
}

/// Kodiert ein Fixed-Paket mit `encode_s2c_into` in den wiederverwendeten Scratch-Buffer
/// und gibt die Wire-Bytes als `Bytes` zurück (kein temporäres Vec).
fn encode_packet_into(packet_id: u16, body: &[u8], scratch: &mut BytesMut) -> Result<Bytes, MapError> {
    rathena_protocol::codec::PacketEncoder::new()
        .encode_s2c_into(packet_id, body, scratch)
        .map_err(|e| MapError::Codec(e.to_string()))
}

/// Zwischenergebnis eines Walk-Schritts.
#[derive(Clone, Debug)]
struct WalkStep {
    entity_id: EntityId,
    map_id: MapId,
    current_cell: GridCoord,
    next_cell: GridCoord,
    start_tick: u64,
}

/// Sendet ein ZC_BROADCAST-Paket an einen Client (ADMIN-4) über den serialisierten
/// Outbound-Kanal (write_half wird im client_handler out_rx-Zweig beschrieben).
fn send_broadcast_packet(out_tx: &mpsc::UnboundedSender<Bytes>, message: &str) {
    let msg_bytes = message.as_bytes();
    // Paket: [2B ID: 0x002C][2B TotalLen][1B Type=0x00][N Bytes Message]
    let total_len: u16 = 4u16.saturating_add(u16::try_from(msg_bytes.len()).unwrap_or(0));
    let mut wire = BytesMut::with_capacity(4usize.saturating_add(msg_bytes.len()));
    wire.extend_from_slice(&0x002Cu16.to_le_bytes()); // ZC_BROADCAST
    wire.extend_from_slice(&total_len.to_le_bytes());
    wire.put_u8(0x00); // type: normal chat
    wire.extend_from_slice(msg_bytes);
    let _ = out_tx.send(wire.freeze());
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
        // Equip: der RODecomp-Client sendet CZ_REQ_WEAR_EQUIP_V5 (0x0998, 8 Bytes:
        // index.W + location.L), NICHT den Legacy-Opcode 0x00A9 (6 Bytes).
        // Quelle: vendor/rodecomp-ref GameMode.cpp (PACKET_CZ_REQ_WEAR_EQUIP_V5,
        // static_assert==8, gesendet mit ID_CZ_REQ_WEAR_EQUIP_V5=0x0998) und
        // rathena-ref clif.cpp:12112 ("0998 <index>.W <position>.L").
        0x0998 => handle_cz_req_wear_equip(Arc::clone(&state), session, &frame.body, encoder).await,
        0x00AB => handle_cz_req_takeoff_equip(Arc::clone(&state), session, &frame.body, encoder).await,
        0x0222 => handle_cz_req_weapon_refine(Arc::clone(&state), session, &frame.body, encoder).await,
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
        ID_CZ_CART_STORAGE_OPEN => handle_cz_cart_storage_open(Arc::clone(&state), session, &frame.body, encoder).await,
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
        // === NPC Market (db_market) ===
        ID_CZ_NPC_MARKET_PURCHASE => {
            handle_cz_npc_market_purchase(Arc::clone(&state), session, &frame.body, encoder).await
        }
        ID_CZ_NPC_MARKET_CLOSE => handle_cz_npc_market_close(Arc::clone(&state), session, &frame.body, encoder).await,
        // === db_roulette ===
        ID_CZ_REQ_OPEN_ROULETTE => handle_cz_req_open_roulette(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_REQ_ROULETTE_INFO => handle_cz_req_roulette_info(Arc::clone(&state), session, &frame.body, encoder).await,
        ID_CZ_REQ_CLOSE_ROULETTE => {
            handle_cz_req_close_roulette(Arc::clone(&state), session, &frame.body, encoder).await
        }
        ID_CZ_REQ_GENERATE_ROULETTE => {
            handle_cz_req_generate_roulette(Arc::clone(&state), session, &frame.body, encoder).await
        }
        ID_CZ_RECV_ROULETTE_ITEM => {
            handle_cz_recv_roulette_item(Arc::clone(&state), session, &frame.body, encoder).await
        }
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
        crate::handlers::atcommands::ID_CZ_REQUEST_CHAT => {
            crate::handlers::atcommands::handle_cz_request_chat(Arc::clone(&state), session, &frame.body, encoder).await
        }
        // === V2-Gameplay Opcodes (RODecomp V2) =============================
        crate::handlers::movement::ID_CZ_REQUEST_MOVE2 => {
            handle_cz_request_move2(Arc::clone(&state), session, &frame.body).await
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

    // Build HMAC auth packet (0x2712): [2B ID][2B TotalLen][ServerID: u32][Timestamp: u64][Payload][MAC32].
    let server_id: u32 = MAP_SERVER_ID;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let mut payload_body = BytesMut::new();
    payload_body.put_slice(&server_id.to_le_bytes());
    payload_body.put_slice(&now.to_le_bytes());
    payload_body.put_slice(&[0u8; 28]);
    let payload_vec = payload_body.freeze().to_vec();

    let mut mac = HmacSha256::new_from_slice(&state.hmac_key)
        .map_err(|e| MapError::InterServer(format!("HMAC key invalid: {e}")))?;
    mac.update(&server_id.to_le_bytes());
    mac.update(&now.to_le_bytes());
    mac.update(&[0u8; 28]);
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
                let tick_instant = Instant::now();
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
                    let _ = fire_system_event(&state, &format!("OnMinute{}", cur_minute)).await;
                    last_minute = Some(cur_minute);
                }

                // --- OnHourXX (jede Stunde) ---
                if last_hour != Some(cur_hour) {
                    let _ = fire_system_event(&state, &format!("OnHour{}", cur_hour)).await;
                    last_hour = Some(cur_hour);
                }

                // --- OnClockHHMM (jede Minute, wenn HH:MM passt) ---
                let _ = fire_system_event(&state, &format!("OnClock{}", cur_hhmm)).await;

                // --- Mob-AI-Tick (Idle-Map-Sleep: Tick laeuft weiter, wenn Spieler online
                // ODER aktive NPC-Timer auf der Map vorhanden sind, damit Timer-NPCs auf
                // leeren Maps ticken; ~1.290 leere Maps brauchen 0 % CPU) ---
                let has_players = {
                    let sessions = state.sessions.read().await;
                    !sessions.is_empty()
                };
                let has_active_npc_timer = {
                    let timers = state.npc_timers.read().await;
                    timers.values().any(|t| t.active && t.next_fire_ms <= now_ms)
                };
                if has_players || has_active_npc_timer {
                    // --- Mob Skill AI (mob_skill_db) --- Batch: ein Lock für alle Mobs
                    // (ersetzt 3 Locks pro Mob: IDs, get_mob, process_mob_skills + get_mob_mut)
                    let skill_results = {
                        let mut mob_ai = state.mob_ai.lock().await;
                        mob_ai.tick_all_mobs(now_ms, &state.mob_skill_db)
                    };
                    // Mob-Skill-Ergebnisse anwenden oder explizit loggen (Phase 4)
                    let skill_results: Vec<crate::combat_wiring::MobSkillResult> = skill_results
                        .into_iter()
                        .filter_map(|(mob_id, result)| match result {
                            MobSkillCheckResult::CastSkill(skill_id) => {
                                Some(crate::combat_wiring::MobSkillResult::CastSkill {
                                    mob_id,
                                    skill_id: skill_id as u32,
                                    target_id: mob_id, // Platzhalter bis echte Ziel-Auswahl implementiert
                                })
                            }
                            MobSkillCheckResult::None => None,
                        })
                        .collect();
                    let skill_result = crate::combat_wiring::apply_mob_skill_results(&state, skill_results).await;
                    if let Err(e) = skill_result {
                        warn!("Mob-Skill-Anwendung fehlgeschlagen: {e}");
                    }

                    // --- Mob-AI-Tick: Angriff / Think-Time ---
                    let mob_ids = {
                        let mob_ai = state.mob_ai.lock().await;
                        mob_ai.mob_ids()
                    };
                    for entity_id in mob_ids {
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
                            // Primitive Werte kopieren und den &mut-Borrow von mob beenden,
                            // damit mob_ai weiter unten (unlock_target / Think-Time) erneut
                            // gesperrt werden kann, ohne das vorherige Mob-Guard zu halten.
                            let mob_map_id = mob.map_id;
                            let mob_id = mob.mob_id;
                            let _ = mob;
                            drop(mob_ai);

                            // Prüfe ob Ziel noch auf der Map ist
                            let map = match state.world.get_map(mob_map_id).await {
                                Some(m) => m,
                                None => {
                                    let mut mob_ai = state.mob_ai.lock().await;
                                    if let Some(mob) = mob_ai.get_mob_mut(entity_id) {
                                        mob.next_think_time = now_ms.saturating_add(1000);
                                    }
                                    continue;
                                }
                            };

                            let target_actor = map.get_actor(target_id).await;
                            if target_actor.is_none() {
                                let mut mob_ai = state.mob_ai.lock().await;
                                mob_ai.unlock_target(entity_id);
                                if let Some(mob) = mob_ai.get_mob_mut(entity_id) {
                                    mob.next_think_time = now_ms.saturating_add(1000);
                                }
                                continue;
                            }

                            // Totes Ziel angreifen? Dann Ziel aufgeben und nicht weiter angreifen.
                            if !crate::combat_wiring::is_target_attackable(&state, target_id).await {
                                let mut mob_ai = state.mob_ai.lock().await;
                                mob_ai.unlock_target(entity_id);
                                if let Some(mob) = mob_ai.get_mob_mut(entity_id) {
                                    mob.next_think_time = now_ms.saturating_add(1000);
                                }
                                continue;
                            }

                            // Mob-Angriff: Schaden aus DB-Kampfwerten berechnen (statt
                            // hartkodierter Defaults: ATK unwrap_or(20), Level unwrap_or(1),
                            // HIT hartkodiert 10). Fehlen die Kampfwerte, wird der
                            // Angriff uebersprungen und ein Fehler geloggt (kein Default-Mob).
                            let Some(damage) =
                                crate::combat_wiring::mob_attack_damage(&state, mob_id, target_id)
                                    .await
                            else {
                                warn!(
                                    "Mob-AI: Mob {} ueberspringt Angriff auf {} (keine DB-Kampfwerte oder Schaden 0)",
                                    entity_id.0, target_id.0
                                );
                                let mut mob_ai = state.mob_ai.lock().await;
                                if let Some(mob) = mob_ai.get_mob_mut(entity_id) {
                                    mob.next_think_time = now_ms.saturating_add(1000);
                                }
                                continue;
                            };

                            debug!(
                                "Mob-AI: Mob {} greift {} an, {} Schaden",
                                entity_id.0, target_id.0, damage
                            );
                            // HP-Abzug durch Mob-Angriff am Spieler anwenden (Phase 3)
                            crate::combat_wiring::apply_mob_damage_to_player(
                                &state,
                                entity_id,
                                target_id,
                                damage,
                                &PacketEncoder::new(),
                            )
                            .await;

                            let mut mob_ai = state.mob_ai.lock().await;
                            if let Some(mob) = mob_ai.get_mob_mut(entity_id) {
                                mob.next_think_time = now_ms.saturating_add(1000);
                            }
                        } else {
                            // Kein Ziel - nächster Think in 1 Sekunde
                            mob.next_think_time = now_ms.saturating_add(1000);
                            drop(mob_ai);
                        }
                    }
                } // if has_players

                // --- Status Change Engine Tick (alle Entities: Spieler + Mobs) ---
                {
                    let mut sc_engine = state.status_change_engine.lock().await;
                    let (expired, dot_damage) = sc_engine.tick(u32::try_from(TICK_INTERVAL_MS).unwrap_or(100));

                    // DoT-Schäden auf Spieler-HP anwenden
                    for (entity_id, hp_delta) in dot_damage {
                        if hp_delta < 0 {
                            // HP reduzieren (negative DoT-Schäden)
                            let damage = hp_delta.unsigned_abs();
                            let mut sessions = state.sessions.write().await;
                            if let Some(session) = sessions.get_mut(&entity_id) {
                                let current_hp = session.character.hp;
                                let new_hp = current_hp.saturating_sub(damage);
                                session.character.hp = new_hp;
                                debug!(
                                    "SC DoT: entity {} takes {} HP (remaining: {})",
                                    entity_id.0, damage, new_hp
                                );
                            }
                        }
                    }

                    // ZC_MSG_STATE_CHANGE Pakete für abgelaufene SCs senden
                    if !expired.is_empty() {
                        use crate::status_change_engine::{build_zc_msg_state_change_body, StateChangePacketParams};
                        use rathena_protocol::codec::PacketEncoder;

                        let encoder = PacketEncoder::new();
                        let out_tx_entries = state.session_out_tx.read().await;

                        for (entity_id, sc_type) in expired {
                            debug!("SC {:?} expired for entity {}", sc_type, entity_id.0);

                            // ZC_MSG_STATE_CHANGE Paket bauen (state=0 für "expired")
                            let body = build_zc_msg_state_change_body(StateChangePacketParams {
                                sc_type,
                                target_id: entity_id,
                                started: false,
                                duration_ms: 0,
                                remaining_ms: 0,
                                val1: 0,
                                val2: 0,
                                val3: 0,
                            });

                            // Paket encodieren (0x0289 = ZC_MSG_STATE_CHANGE)
                            if let Ok(packet) = encoder.encode_s2c(0x0289, &body) {
                                // Paket an den entsprechenden Client senden
                                if let Some(out_tx) = out_tx_entries.get(&entity_id) {
                                    let _ = out_tx.send(packet.into());
                                }
                            }
                        }
                    }
                }

                // --- Ground-Unit-Tick ---
                // Ground-Unit-Schaden an nahegelegene Entitäten anwenden (Phase 5)
                let session_entries = state.sessions.read().await;
                for (_entity_id, session) in session_entries.iter() {
                    let map = match state.world.get_map(session.map_id).await {
                        Some(m) => m,
                        None => continue,
                    };
                    let actor = map.get_actor(*_entity_id).await;
                    if let Some(actor) = actor {
                        let ground_result = crate::combat_wiring::apply_ground_damage_to_entities(
                            &state,
                            actor.position,
                        )
                        .await;
                        if ground_result.total_damage > 0 {
                            debug!(
                                "Bodenzone: entity {} erlitt {} Schaden in {} Zonen",
                                _entity_id.0, ground_result.total_damage, ground_result.zones_triggered
                            );
                        }
                    }
                }
                drop(session_entries);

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

                // --- Instance Idle Cleanup (DEPTH-3) ---
                // Remove instances that have been empty for > 5 minutes (300,000 ms)
                // and warp any remaining players back to their save points.
                {
                    let instances_to_remove = {
                        let instances = state.instance_manager.instances.write().await;
                        let mut to_remove = Vec::new();
                        for (instance_id, instance) in instances.iter() {
                            if instance.player_count() == 0 {
                                if let Some(last_left) = instance.last_player_left_at {
                                    let elapsed = now_ms.saturating_sub(last_left);
                                    if elapsed > 300_000 {
                                        to_remove.push(*instance_id);
                                    }
                                }
                            }
                        }
                        to_remove
                    };

                    for instance_id in instances_to_remove {
                        info!("Cleaning up idle instance {}", instance_id);
                        let mut instances = state.instance_manager.instances.write().await;
                        instances.remove(&instance_id);
                    }
                }

                // --- H-03: Floor-Item TTL-Cleanup ---
                // Entfernt abgelaufene Floor-Items und sendet ZC_ITEM_DISAPPEAR an alle Clients.
                {
                    let now = Instant::now();
                    let expired_gids = {
                        let ttls = state.floor_item_ttls.read().await;
                        ttls.iter()
                            .filter_map(|(gid, expiry)| if now >= *expiry { Some(*gid) } else { None })
                            .collect::<Vec<_>>()
                    };
                    if !expired_gids.is_empty() {
                        let mut floor_items = state.floor_items.write().await;
                        let mut ttls = state.floor_item_ttls.write().await;
                        let mut disappear_packets = Vec::new();
                        let mut scratch = BytesMut::new();
                        for gid in &expired_gids {
                            floor_items.remove(gid);
                            ttls.remove(gid);
                            // ZC_ITEM_DISAPRE (0x00A1): item_gid(4)
                            let mut body = Vec::with_capacity(4);
                            body.extend_from_slice(&gid.to_le_bytes());
                            if let Ok(pkt) = encode_packet_into(ZcItemDisappearPacket::PACKET_ID, &body, &mut scratch) {
                                disappear_packets.push(pkt);
                            }
                        }
                        drop(floor_items);
                        drop(ttls);

                        // Broadcast an alle verbundenen Clients über session_out_tx
                        let out_tx_entries = state.session_out_tx.read().await;
                        for out_tx in out_tx_entries.values() {
                            for pkt in &disappear_packets {
                                let _ = out_tx.send(pkt.clone());
                            }
                        }
                        drop(out_tx_entries);

                        debug!("TTL-Cleanup: {} Floor-Items entfernt", expired_gids.len());
                    }
                }

                // --- WP-14.5 Observability: Tick-Dauer, aktive Spieler, DB-Latenz ---
                let tick_duration_ms = tick_instant.elapsed().as_secs_f64() * 1000.0;
                histogram_observe("tick_duration_ms", "map server tick duration in ms", tick_duration_ms);
                let active_players = state.sessions.read().await.len() as i64;
                gauge_set("active_players", "currently active players on map server", active_players);

                // DB-Latenz per Health Check messen und als Histogram aufzeichnen.
                let db_start = Instant::now();
                if state.db_pool.health_check().await.is_ok() {
                    let db_latency_seconds = db_start.elapsed().as_secs_f64();
                    histogram_observe("db_query_latency_seconds", "database query latency in seconds", db_latency_seconds);
                }
            }
            _ = shutdown.cancelled() => {
                info!("Map actor tick loop shutting down");
                break;
            }
        }
    }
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
