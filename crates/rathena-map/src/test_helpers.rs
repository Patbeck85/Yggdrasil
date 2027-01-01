//! Test-Helfer fuer rathena-map Integrationstests.
//! Zentrale Konstruktion von `MapState` fuer alle Tests unter
//! `crates/rathena-map/tests/`. Neue `MapState`-Felder (z. B. P100-4b) werden
//! hier einmal gepflegt, anstatt in jeder Testdatei einzeln zu patchen.
//!
//! Alle Konstruktoren sind infallibel (kein `unwrap`/`expect`/`panic` im
//! Hilfscode), sodass der Helper auch gates-konform im Produktions-Build bleibt.

use rustc_hash::FxHashMap;
use std::collections::HashMap;
use std::fs;
use std::sync::atomic::AtomicU32;
use std::sync::Arc;

use crate::ground_units::GroundUnitController;
use crate::instances::InstanceManager;
use crate::item_bonus_engine::ItemBonusEngine;
use crate::marketplace::MarketplaceController;
use crate::mob_ai::MobAiController;
use crate::player_manager::PlayerManager;
use crate::quest_system::{AtCommandController, QuestController};
use crate::regs::RegsManager;
use crate::save_worker::SaveSender;
use crate::server::{MapState, ShutdownCoordinator};
use crate::skills::registry::SkillRegistry;
use crate::social_systems::{GuildController, PartyController, SocialSystemsController};
use crate::status_change_engine::StatusChangeEngine;
use crate::world_directory::ShardedWorldDirectory;
use crate::{ElementalController, HomunculusController, MercenaryController, PetController};
use rand::SeedableRng;
use rand_chacha::ChaCha20Rng;
use rathena_common::hot_reload::ConfigHandle;
use rathena_common::server_mode::ServerMode;
use rathena_common::{battle_conf::BattleRates, server_mode::ServerStatus, MapId, ShutdownManager};
use rathena_db::log_batcher::LogBatcher;
use rathena_db::repositories::MobRepository;
use rathena_db::{
    repositories::{
        BuyingStoreRepository, CartRepository, CharacterRepository, GuildRepository, InventoryRepository,
        LogRepository, MailRepository, MemoRepository, PartyRepository, RegsRepository, SkillRepository,
        StorageRepository, VendingRepository,
    },
    static_db::{
        item_db::{CombosDb, EnchantGradeDb, ItemDb, RandomOptDb, ReformDb},
        mob_skill_db::MobSkillDb as MobSkillDbStatic,
    },
    MobDb, ResilientPool,
};
use rathena_game::combat::BattleConfig;
use rathena_protocol::rate_limit::RateLimiter;
use tokio::sync::{broadcast, mpsc, Mutex, RwLock};

/// Baut einen `MapState` fuer Integrationstests aus einem bestehenden Pool.
/// Alle Felder werden mit leeren Standardwerten initialisiert; der Caller
/// besitzt den Pool und kann ihn nach dem Bau weiterhin fuer direkte
/// SQL-Assertions verwenden.
pub fn for_test(pool: Arc<ResilientPool>) -> Arc<MapState> {
    // Platzhalter-Sender für den Save-Worker (PERF-2); Kanal wird nie benutzt,
    // da der echte Sender sofort danach eingesetzt wird.
    let (placeholder_tx, _placeholder_rx) = mpsc::unbounded_channel();
    let (_flush_tx, _flush_rx) = mpsc::unbounded_channel();
    let placeholder_save_sender = Arc::new(SaveSender::new(placeholder_tx, _flush_tx));

    // Platzhalter-LogBatcher für PERF-2 (Worker wird in Tests nicht gestartet;
    // Einträge sammeln sich im Channel, werden nicht verarbeitet).
    let (_log_batcher_worker, placeholder_log_batcher_handle) = LogBatcher::new((*pool).clone());

    let character_repo = Arc::new(CharacterRepository::new((*pool).clone()));
    let inventory_repo = Arc::new(InventoryRepository::new((*pool).clone()));
    let storage_repo = Arc::new(StorageRepository::new((*pool).clone()));
    let party_repo = Arc::new(PartyRepository::new((*pool).clone()));
    let guild_repo = Arc::new(GuildRepository::new((*pool).clone()));
    let regs_repo = Arc::new(RegsRepository::new((*pool).clone()));
    let mail_repo = Arc::new(MailRepository::new((*pool).clone()));
    let skill_repo = Arc::new(SkillRepository::new((*pool).clone()));
    let cart_repo = Arc::new(CartRepository::new((*pool).clone()));
    let vending_repo = Arc::new(VendingRepository::new((*pool).clone()));
    let buyingstore_repo = Arc::new(BuyingStoreRepository::new((*pool).clone()));
    let memo_repo = Arc::new(MemoRepository::new((*pool).clone()));
    let log_repo = Arc::new(LogRepository::new((*pool).clone()));

    let skill_registry = Arc::new(SkillRegistry::new());
    let mob_ai = Arc::new(Mutex::new(MobAiController::new()));
    let social_systems = Arc::new(Mutex::new(SocialSystemsController::default()));

    // Temp-Verzeichnis für Test-ConfigHandle (keine echten conf/ Dateien im Test)
    let test_conf_dir = std::env::temp_dir().join("rathena_map_test_conf");
    let _ = fs::create_dir_all(&test_conf_dir);
    let config_handle = Arc::new(match ConfigHandle::new(&test_conf_dir) {
        Ok(h) => h,
        Err(e) => {
            eprintln!("ConfigHandle::new failed: {e}");
            std::process::exit(1);
        }
    });

    let state = Arc::new(MapState {
        world: Arc::new(ShardedWorldDirectory::new()),
        shutdown_manager: Arc::new(tokio::sync::RwLock::new(ShutdownManager::new())),
        character_repo,
        inventory_repo,
        storage_repo,
        skill_repo,
        cart_repo,
        vending_repo,
        buyingstore_repo,
        memo_repo,
        log_repo,
        party_repo,
        guild_repo,
        db_pool: pool,
        hmac_key: vec![0u8; 32],
        map_name: "prontera".to_string(),
        map_id: MapId(1),
        char_inter_port: 6122,
        shutdown: Arc::new(ShutdownCoordinator::new()),
        save_worker: Arc::clone(&placeholder_save_sender),
        npc_timers: Arc::new(RwLock::new(HashMap::new())),
        log_batcher: Arc::new(placeholder_log_batcher_handle),
        sessions: Arc::new(RwLock::new(FxHashMap::default())),
        character_cache: Arc::new(RwLock::new(HashMap::new())),
        npc_scripts: Arc::new(RwLock::new(HashMap::new())),
        skill_registry,
        mob_ai,
        mob_repository: Arc::new(MobRepository::with_db(
            Arc::new(MobDb::empty()),
            Arc::new(MobSkillDbStatic::empty()),
        )),
        mob_db: RwLock::new(Arc::new(MobDb::empty())),
        mob_skill_db: Arc::new(MobSkillDbStatic::empty()),
        item_db: RwLock::new(Arc::new(ItemDb::empty())),
        combos_db: Arc::new(CombosDb::empty()),
        refine_db: Arc::new(ReformDb::empty()),
        enchantgrade_db: Arc::new(EnchantGradeDb::empty()),
        randomopt_db: Arc::new(RandomOptDb::empty()),
        randomopt_group_db: Arc::new(RandomOptDb::empty()),
        laphine_synthesis_db: Arc::new(ReformDb::empty()),
        laphine_upgrade_db: Arc::new(ReformDb::empty()),
        battle_config: BattleConfig::default(),
        battle_conf_rates: Arc::new(RwLock::new(BattleRates::default())),
        pvp_enabled: std::sync::atomic::AtomicBool::new(false),
        config_handle: Arc::clone(&config_handle),
        tls_acceptor: None,
        server_status: Arc::new(tokio::sync::RwLock::new(ServerStatus {
            mode: ServerMode::PreRenewal,
            active_maps: 0,
            active_mobs: 0,
            active_skills: 0,
            active_npcs: 0,
        })),
        broadcast_tx: Arc::new(broadcast::channel(64).0),
        kick_tx: Arc::new(broadcast::channel(64).0),
        rate_limiter: Arc::new(RateLimiter::default()),
        warp_entries: Arc::new(RwLock::new(HashMap::new())),
        // Walk-Kanäle und Walk-Zustände (NET-OPT-1).
        walk_tx_map: Arc::new(RwLock::new(FxHashMap::default())),
        walk_states: Arc::new(RwLock::new(FxHashMap::default())),
        player_manager: Arc::new(PlayerManager::default()),
        regs: Arc::new(RegsManager::default()),
        guild_controller: Arc::new(Mutex::new(GuildController::default())),
        quest_controller: Arc::new(QuestController::default()),
        atcommand_controller: Arc::new(AtCommandController::new()),
        party_controller: Arc::new(Mutex::new(PartyController::default())),
        instance_manager: Arc::new(InstanceManager::default()),
        marketplace_controller: Arc::new(Mutex::new(MarketplaceController::new())),
        pet_controller: Arc::new(Mutex::new(PetController::new())),
        homunculus_controller: Arc::new(Mutex::new(HomunculusController::new())),
        mercenary_controller: Arc::new(Mutex::new(MercenaryController::new())),
        elemental_controller: Arc::new(Mutex::new(ElementalController::new())),
        mail_repo,
        regs_repo,
        social_systems,
        status_change_engine: Arc::new(tokio::sync::Mutex::new(StatusChangeEngine::new())),
        item_bonus_engine: Arc::new(tokio::sync::Mutex::new(ItemBonusEngine::new())),
        rng: Arc::new(Mutex::new(ChaCha20Rng::from_rng(&mut rand::rng()))),
        floor_items: Arc::new(RwLock::new(HashMap::new())),
        item_name_to_id: Arc::new(RwLock::new(HashMap::new())),
        next_floor_item_gid: Arc::new(AtomicU32::new(10000)),
        floor_item_ttls: Arc::new(RwLock::new(HashMap::new())),
        session_out_tx: Arc::new(RwLock::new(HashMap::new())),
        ground_units: Arc::new(tokio::sync::Mutex::new(GroundUnitController::new())),
    });

    // Echter Save-Worker-Handle wird nicht ersetzt (Platzhalter bleibt für Tests aktiv;
    // der Worker-Task wird in Tests nicht gestartet).
    drop(placeholder_save_sender);

    state
}
