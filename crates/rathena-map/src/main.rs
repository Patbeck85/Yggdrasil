//! rAthena map server (port 5121) — binary entry point.
//! Binds on 127.0.0.1 only. Zero unsafe_code, strict clippy.

use axum::{
    extract::{Request, State},
    http::StatusCode,
    middleware::{from_fn, Next},
    response::IntoResponse,
    response::Response,
    routing::get,
    routing::post,
    Json, Router,
};
use rand::SeedableRng;
use rand_chacha::ChaCha20Rng;
use rathena_common::battle_conf::BattleRates;
use rathena_common::hot_reload::{ConfigHandle, HotReloadTask};
use rathena_common::observability::{init_tracing_with_correlation, MetricsExporter, TracingConfig};
use rathena_common::server_mode::{ServerConfig, ServerStatus};
use rathena_common::{
    span_with_correlation_id, AcceptLoopStopper, CorrelationId, GracefulShutdown, GracefulShutdownError,
    PrometheusExporter, ShutdownManager, ShutdownPhase,
};
use rathena_db::log_batcher::LogBatcher;
use rathena_db::log_retention::LogRetentionTask;
use rathena_db::yaml_loader::YamlDbConfig;
use rathena_db::{
    repositories::{CharacterRepository, InventoryRepository, MailRepository, MobRepository, StorageRepository},
    static_db::{
        item_db::{CombosDb, EnchantGradeDb, ItemDb, RandomOptDb, ReformDb},
        mob_skill_db::MobSkillDb as MobSkillDbStatic,
    },
    MobDb, PoolBuilder, ResilientPool,
};
use rathena_game::combat::BattleConfig;
use rathena_map::ground_units::GroundUnitController;
use rathena_map::npc_loader::NpcLoaderParams;
use rathena_map::save_worker::{SaveSender, SaveWorker};
use rathena_map::script_host_impl::MapScriptHostParams;
use rathena_map::server::{start_map_server, MapConfigYaml, MapError, MapState, ShutdownCoordinator};
use rathena_map::{
    item_bonus_engine::ItemBonusEngine, status_change_engine::StatusChangeEngine, AtCommandController,
    ElementalController, GuildController, HomunculusController, InstanceManager, MapConfig, MapScriptHost,
    MarketplaceController, MercenaryController, MobAiController, MobSpawnLoader, MobSpawnLoaderConfig, NpcLoader,
    PartyController, PetController, PlayerManager, QuestController, RegsManager, ShardedWorldDirectory,
    SocialSystemsController, WarpEntry,
};
use rathena_protocol::codec::PacketEncoder;
use rathena_protocol::rate_limit::RateLimiter;
use rustc_hash::FxHashMap;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;
use std::sync::atomic::AtomicU32;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::sync::{mpsc, Mutex, RwLock};
use tokio_util::sync::CancellationToken;
use tracing::{debug, error, info, Instrument};

/// Wrapper, damit `Arc<ResilientPool>` als `GracefulShutdown` registriert werden kann
/// (Orphan Rule: weder `ResilientPool` noch `GracefulShutdown` sind lokale Typen).
#[derive(Debug)]
struct PoolShutdown(Arc<ResilientPool>);

#[async_trait::async_trait]
impl GracefulShutdown for PoolShutdown {
    fn supported_phases(&self) -> Vec<ShutdownPhase> {
        vec![ShutdownPhase::CloseResources]
    }

    async fn shutdown_phase(&self, phase: ShutdownPhase) -> Result<(), GracefulShutdownError> {
        match phase {
            ShutdownPhase::CloseResources => {
                self.0.shutdown().await;
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn name(&self) -> &str {
        "ResilientPool"
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let _ = dotenvy::dotenv();
    let _ = init_tracing_with_correlation(TracingConfig::default());
    info!("Starting rathena-map server (port 5121)...");

    let config_path = std::env::var("MAP_CONFIG_PATH").unwrap_or_else(|_| "conf/map_athena.conf".to_string());
    let yaml_config = load_map_config(&config_path)?;
    info!("Configuration loaded from {}", config_path);

    // Zentrale Server-Modus- & Karten-Filter-Konfiguration (ADMIN-1).
    let server_config = ServerConfig::load("conf").map_err(|e| format!("Failed to load server mode config: {e}"))?;
    info!(
        "Server-Modus: {} (Karten-Filter: {:?})",
        server_config.mode, server_config.maps.mode
    );

    let database_url =
        std::env::var("DATABASE_URL").map_err(|_| "DATABASE_URL Umgebungsvariable ist erforderlich".to_string())?;

    let pool = Arc::new(
        PoolBuilder::new()
            .database_url(&database_url)
            .max_connections(10)
            .min_connections(2)
            .max_retry_attempts(5)
            .retry_base_delay(Duration::from_millis(50))
            .sqlx_offline(false)
            .build()
            .await
            .map_err(|e| format!("Failed to create DB pool: {}", e))?,
    );
    info!("Database pool created");

    let character_repo = Arc::new(CharacterRepository::new((*pool).clone()));
    info!("Character repository initialized");

    // Skill Registry laden — echte skill_db.yml mit allen Skill-Behaviors
    // (nur skill_db.yml aus den Layern pre-re -> re -> import, nicht alle *.yml)
    let skill_db_path = std::env::var("SKILL_DB_PATH").unwrap_or_else(|_| "db".to_string());
    let skill_db = rathena_db::static_db::skill_db::SkillDb::load(&skill_db_path)
        .map_err(|e| format!("Skill-DB konnte nicht geladen werden ({skill_db_path}): {e}"))?;
    let skill_registry = Arc::new(rathena_map::skills::registry::SkillRegistry::from_skill_db(&skill_db));
    let skill_count = skill_registry.len();
    info!("Skill Registry geladen: {skill_count} Skills");

    // Battle-Formeln werden durch den Server-Modus gesteuert (Pre-RE vs RE).
    let battle_config = BattleConfig {
        renewal: server_config.is_renewal(),
        ..Default::default()
    };
    info!("Battle-Formeln: Renewal={}", battle_config.renewal);

    // === Hot-Reload Infrastruktur (WP-14.9) ===
    let config_handle = Arc::new(ConfigHandle::new("conf").map_err(|e| format!("Failed to create ConfigHandle: {e}"))?);
    info!("ConfigHandle initialisiert (conf/ Hot-Reload aktiv)");

    let hot_reload_task = HotReloadTask::new(Arc::clone(&config_handle), 5000);
    tokio::spawn(async move {
        hot_reload_task.run().await;
    });
    info!("HotReloadTask gestartet (Poll-Intervall: 5000ms)");

    // Mob-Datenbank laden — NUR mob_db.yml aus den Layern pre-re/re/import.
    // (andere mob_*.yml ohne Id-Feld, z. B. mob_chat_db.yml, werden nicht mitgeladen
    // und führten früher zu 'missing Id field' und 0 Mobs)
    //
    // Der Server-Modus steuert die Layer-Reihenfolge (letzter Layer gewinnt):
    //   Renewal   -> pre-re -> re -> import   (RE-Mobs ueberschreiben Pre-RE)
    //   PreRenewal -> re -> pre-re -> import (Pre-RE-Mobs ueberschreiben RE)
    let mob_db_path = std::env::var("MOB_DB_PATH").unwrap_or_else(|_| "db".to_string());
    let mob_layers = if server_config.is_renewal() {
        vec!["pre-re".to_string(), "re".to_string(), "import".to_string()]
    } else {
        vec!["re".to_string(), "pre-re".to_string(), "import".to_string()]
    };
    let mob_db = Arc::new(
        MobDb::load_named(
            YamlDbConfig::new(&mob_db_path).with_layers(mob_layers.clone()),
            "mob_db.yml",
        )
        .map_err(|e| format!("Mob-DB konnte nicht geladen werden ({mob_db_path}/mob_db.yml): {e}"))?,
    );
    info!("Mob-DB geladen: {} Einträge", mob_db.len());
    let mob_count = mob_db.len();

    // Item-Datenbanken laden (item_db.yml, item_combos.yml, refine.yml, enchantgrade.yml,
    // item_randomopt_db.yml, item_randomopt_group.yml, laphine_synthesis.yml, laphine_upgrade.yml)
    // Layer-Reihenfolge: Pre-RE -> RE -> Import (letzter Layer gewinnt)
    let item_db_path = std::env::var("ITEM_DB_PATH").unwrap_or_else(|_| "db".to_string());
    let item_layers = if server_config.is_renewal() {
        vec!["pre-re".to_string(), "re".to_string(), "import".to_string()]
    } else {
        vec!["re".to_string(), "pre-re".to_string(), "import".to_string()]
    };

    let item_db = Arc::new(
        ItemDb::load_all(&item_db_path)
            .map_err(|e| format!("Item-DB konnte nicht geladen werden ({item_db_path}): {e}"))?,
    );
    info!("Item-DB geladen: {} Einträge", item_db.len());

    let combos_db = Arc::new(
        CombosDb::load_named(
            YamlDbConfig::new(&item_db_path).with_layers(item_layers.clone()),
            "item_combos.yml",
        )
        .map_err(|e| format!("Combos-DB konnte nicht geladen werden ({item_db_path}/item_combos.yml): {e}"))?,
    );
    info!("Combos-DB geladen: {} Einträge", combos_db.len());

    let refine_db = Arc::new(
        ReformDb::load_named(
            YamlDbConfig::new(&item_db_path).with_layers(item_layers.clone()),
            "refine.yml",
        )
        .map_err(|e| format!("Refine-DB konnte nicht geladen werden ({item_db_path}/refine.yml): {e}"))?,
    );
    info!("Refine-DB geladen: {} Einträge", refine_db.len());

    let enchantgrade_db = Arc::new(
        EnchantGradeDb::load_named(
            YamlDbConfig::new(&item_db_path).with_layers(item_layers.clone()),
            "enchantgrade.yml",
        )
        .map_err(|e| format!("EnchantGrade-DB konnte nicht geladen werden ({item_db_path}/enchantgrade.yml): {e}"))?,
    );
    info!("EnchantGrade-DB geladen: {} Einträge", enchantgrade_db.len());

    let randomopt_db = Arc::new(
        RandomOptDb::load_named(
            YamlDbConfig::new(&item_db_path).with_layers(item_layers.clone()),
            "item_randomopt_db.yml",
        )
        .map_err(|e| format!("RandomOpt-DB konnte nicht geladen werden ({item_db_path}/item_randomopt_db.yml): {e}"))?,
    );
    info!("RandomOpt-DB geladen: {} Einträge", randomopt_db.len());

    let randomopt_group_db = Arc::new(
        RandomOptDb::load_named(
            YamlDbConfig::new(&item_db_path).with_layers(item_layers.clone()),
            "item_randomopt_group.yml",
        )
        .map_err(|e| {
            format!("RandomOptGroup-DB konnte nicht geladen werden ({item_db_path}/item_randomopt_group.yml): {e}")
        })?,
    );
    info!("RandomOptGroup-DB geladen: {} Einträge", randomopt_group_db.len());

    let laphine_synthesis_db = Arc::new(
        ReformDb::load_named(
            YamlDbConfig::new(&item_db_path).with_layers(item_layers.clone()),
            "laphine_synthesis.yml",
        )
        .map_err(|e| {
            format!("LaphineSynthesis-DB konnte nicht geladen werden ({item_db_path}/laphine_synthesis.yml): {e}")
        })?,
    );
    info!("LaphineSynthesis-DB geladen: {} Einträge", laphine_synthesis_db.len());

    let laphine_upgrade_db = Arc::new(
        ReformDb::load_named(
            YamlDbConfig::new(&item_db_path).with_layers(item_layers.clone()),
            "laphine_upgrade.yml",
        )
        .map_err(|e| {
            format!("LaphineUpgrade-DB konnte nicht geladen werden ({item_db_path}/laphine_upgrade.yml): {e}")
        })?,
    );
    info!("LaphineUpgrade-DB geladen: {} Einträge", laphine_upgrade_db.len());

    // Mob Skill Database laden (mob_skill_db.txt)
    let mob_skill_db = Arc::new(
        MobSkillDbStatic::load_named(
            YamlDbConfig::new(&mob_db_path).with_layers(mob_layers.clone()),
            "mob_skill_db.txt",
        )
        .map_err(|e| format!("MobSkill-DB konnte nicht geladen werden ({mob_db_path}/mob_skill_db.txt): {e}"))?,
    );
    info!("MobSkill-DB geladen: {} Einträge", mob_skill_db.len());

    // Mob-AI-Controller initialisieren
    let mob_ai = Arc::new(tokio::sync::Mutex::new(MobAiController::new()));

    let hmac_key = std::env::var("HMAC_KEY")
        .ok()
        .and_then(|k| hex::decode(&k).ok())
        .unwrap_or_else(|| rand::random::<[u8; 32]>().to_vec());

    // Create managers for MapState
    let player_manager = Arc::new(PlayerManager::default());
    let regs = Arc::new(RegsManager::default());
    let guild_controller = Arc::new(tokio::sync::Mutex::new(GuildController::default()));
    let party_controller = Arc::new(tokio::sync::Mutex::new(PartyController::default()));
    let instance_manager = Arc::new(InstanceManager::default());
    let quest_controller = Arc::new(QuestController::default());
    // Create and register all GM @atcommands before wrapping in Arc
    let mut atcommand_controller = AtCommandController::new();
    {
        use rathena_map::quest_system::AtCommandBinding;
        // Level 1: Basic GM commands
        atcommand_controller.register(AtCommandBinding {
            command: "go".into(),
            npc_event: "".into(),
            level: 1,
            level2: 0,
        });
        atcommand_controller.register(AtCommandBinding {
            command: "warp".into(),
            npc_event: "".into(),
            level: 1,
            level2: 0,
        });
        atcommand_controller.register(AtCommandBinding {
            command: "where".into(),
            npc_event: "".into(),
            level: 1,
            level2: 0,
        });
        atcommand_controller.register(AtCommandBinding {
            command: "who".into(),
            npc_event: "".into(),
            level: 1,
            level2: 0,
        });
        atcommand_controller.register(AtCommandBinding {
            command: "who2".into(),
            npc_event: "".into(),
            level: 1,
            level2: 0,
        });
        atcommand_controller.register(AtCommandBinding {
            command: "who3".into(),
            npc_event: "".into(),
            level: 1,
            level2: 0,
        });
        atcommand_controller.register(AtCommandBinding {
            command: "joblevelup".into(),
            npc_event: "".into(),
            level: 1,
            level2: 0,
        });
        atcommand_controller.register(AtCommandBinding {
            command: "joblvup".into(),
            npc_event: "".into(),
            level: 1,
            level2: 0,
        });
        atcommand_controller.register(AtCommandBinding {
            command: "jlevel".into(),
            npc_event: "".into(),
            level: 1,
            level2: 0,
        });
        atcommand_controller.register(AtCommandBinding {
            command: "joblvlup".into(),
            npc_event: "".into(),
            level: 1,
            level2: 0,
        });
        atcommand_controller.register(AtCommandBinding {
            command: "heal".into(),
            npc_event: "".into(),
            level: 1,
            level2: 0,
        });
        atcommand_controller.register(AtCommandBinding {
            command: "alive".into(),
            npc_event: "".into(),
            level: 1,
            level2: 0,
        });
        // Level 2: Character modification
        atcommand_controller.register(AtCommandBinding {
            command: "jobchange".into(),
            npc_event: "".into(),
            level: 2,
            level2: 0,
        });
        atcommand_controller.register(AtCommandBinding {
            command: "allstats".into(),
            npc_event: "".into(),
            level: 2,
            level2: 0,
        });
        atcommand_controller.register(AtCommandBinding {
            command: "statuspoint".into(),
            npc_event: "".into(),
            level: 2,
            level2: 0,
        });
        atcommand_controller.register(AtCommandBinding {
            command: "allskill".into(),
            npc_event: "".into(),
            level: 2,
            level2: 0,
        });
        atcommand_controller.register(AtCommandBinding {
            command: "item".into(),
            npc_event: "".into(),
            level: 2,
            level2: 0,
        });
        atcommand_controller.register(AtCommandBinding {
            command: "zeny".into(),
            npc_event: "".into(),
            level: 2,
            level2: 0,
        });
        atcommand_controller.register(AtCommandBinding {
            command: "die".into(),
            npc_event: "".into(),
            level: 2,
            level2: 0,
        });
        atcommand_controller.register(AtCommandBinding {
            command: "kill".into(),
            npc_event: "".into(),
            level: 2,
            level2: 0,
        });
        // Level 3: Player management
        atcommand_controller.register(AtCommandBinding {
            command: "kick".into(),
            npc_event: "".into(),
            level: 3,
            level2: 0,
        });
        atcommand_controller.register(AtCommandBinding {
            command: "ban".into(),
            npc_event: "".into(),
            level: 3,
            level2: 0,
        });
        // Level 4: Server reload commands
        atcommand_controller.register(AtCommandBinding {
            command: "reload".into(),
            npc_event: "".into(),
            level: 4,
            level2: 0,
        });
        atcommand_controller.register(AtCommandBinding {
            command: "reloadscript".into(),
            npc_event: "".into(),
            level: 4,
            level2: 0,
        });
        atcommand_controller.register(AtCommandBinding {
            command: "reloadbattleconf".into(),
            npc_event: "".into(),
            level: 4,
            level2: 0,
        });
        atcommand_controller.register(AtCommandBinding {
            command: "reloadmobdb".into(),
            npc_event: "".into(),
            level: 4,
            level2: 0,
        });
        atcommand_controller.register(AtCommandBinding {
            command: "reloaditemdb".into(),
            npc_event: "".into(),
            level: 4,
            level2: 0,
        });
        atcommand_controller.register(AtCommandBinding {
            command: "reloadskilldb".into(),
            npc_event: "".into(),
            level: 4,
            level2: 0,
        });
        atcommand_controller.register(AtCommandBinding {
            command: "reloadatcommand".into(),
            npc_event: "".into(),
            level: 4,
            level2: 0,
        });
        // Monster/NPC commands
        atcommand_controller.register(AtCommandBinding {
            command: "monster".into(),
            npc_event: "".into(),
            level: 2,
            level2: 0,
        });
        atcommand_controller.register(AtCommandBinding {
            command: "killmonster".into(),
            npc_event: "".into(),
            level: 2,
            level2: 0,
        });
        info!(
            "Registered {} @atcommand bindings",
            atcommand_controller.binding_count()
        );
    }
    let atcommand_controller = Arc::new(atcommand_controller);

    let marketplace_controller = Arc::new(tokio::sync::Mutex::new(MarketplaceController::default()));
    let pet_controller = Arc::new(tokio::sync::Mutex::new(PetController::new()));
    let homunculus_controller = Arc::new(tokio::sync::Mutex::new(HomunculusController::new()));
    let mercenary_controller = Arc::new(tokio::sync::Mutex::new(MercenaryController::new()));
    let elemental_controller = Arc::new(tokio::sync::Mutex::new(ElementalController::new()));
    let mail_repo = Arc::new(MailRepository::new((*pool).clone()));
    let party_repo = Arc::new(rathena_db::repositories::PartyRepository::new((*pool).clone()));
    let guild_repo = Arc::new(rathena_db::repositories::GuildRepository::new((*pool).clone()));
    let skill_repo = Arc::new(rathena_db::repositories::SkillRepository::new((*pool).clone()));
    let cart_repo = Arc::new(rathena_db::repositories::CartRepository::new((*pool).clone()));
    let vending_repo = Arc::new(rathena_db::repositories::VendingRepository::new((*pool).clone()));
    let buyingstore_repo = Arc::new(rathena_db::repositories::BuyingStoreRepository::new((*pool).clone()));
    let memo_repo = Arc::new(rathena_db::repositories::MemoRepository::new((*pool).clone()));
    let log_repo = Arc::new(rathena_db::repositories::LogRepository::new((*pool).clone()));
    let regs_repo = Arc::new(rathena_db::repositories::RegsRepository::new((*pool).clone()));

    // Load mapreg from DB at boot
    let mapreg_vars = regs_repo.get_all_map_vars().await.unwrap_or_default();
    info!("Loaded {} mapreg variables from DB", mapreg_vars.len());
    for var in &mapreg_vars {
        let varname_str = String::from_utf8_lossy(&var.varname);
        debug!("mapreg: {}[{}] = {}", varname_str, var.index, var.value);
    }

    let map_id = rathena_common::MapId(yaml_config.map_id.unwrap_or(1));
    let map_name = yaml_config.map_name.unwrap_or_else(|| "prontera.gat".to_string());
    let char_inter_port = yaml_config.bind_port.unwrap_or(5121) + 1001; // 6122 for 5121 map port

    // Platzhalter-Sender für den Save-Worker (PERF-2); Kanal wird nie benutzt,
    // da der echte Sender sofort nach dem MapState-Bau eingesetzt wird.
    let (placeholder_tx, _placeholder_rx) = mpsc::unbounded_channel();
    let (_flush_tx, _flush_rx) = mpsc::unbounded_channel();
    let placeholder_save_sender = Arc::new(SaveSender::new(placeholder_tx, _flush_tx));

    // Platzhalter-LogBatcher für PERF-2 (wird durch echten Handle ersetzt).
    let (_log_batcher_worker, placeholder_log_batcher_handle) = LogBatcher::new((*pool).clone());
    let shutdown = CancellationToken::new();
    let shutdown_manager = Arc::new(tokio::sync::RwLock::new(ShutdownManager::new()));
    // Phase 1: Accept-Loop stoppen (WP-14.4) — MUSS vor AbortTransactions/FlushState/CloseResources laufen.
    shutdown_manager
        .write()
        .await
        .register(Arc::new(AcceptLoopStopper::new("map_accept_loop", {
            let shutdown = shutdown.clone();
            move || shutdown.cancel()
        })));
    // Phase 4: DB-Pool CloseResources — läuft nach FlushState, solange der Pool noch offen ist.
    shutdown_manager
        .write()
        .await
        .register(Arc::new(PoolShutdown(Arc::clone(&pool))) as Arc<dyn GracefulShutdown>);

    let mut state = Arc::new(MapState {
        world: Arc::new(ShardedWorldDirectory::new()),
        character_repo,
        inventory_repo: Arc::new(InventoryRepository::new((*pool).clone())),
        storage_repo: Arc::new(StorageRepository::new((*pool).clone())),
        skill_repo,
        cart_repo,
        vending_repo,
        buyingstore_repo,
        memo_repo,
        log_repo,
        regs_repo,
        db_pool: pool.clone(),
        hmac_key,
        map_name: map_name.clone(),
        map_id,
        char_inter_port,
        shutdown: Arc::new(ShutdownCoordinator::new()),
        shutdown_manager: Arc::clone(&shutdown_manager),
        save_worker: Arc::clone(&placeholder_save_sender),
        npc_timers: Arc::new(RwLock::new(HashMap::new())),
        log_batcher: Arc::new(placeholder_log_batcher_handle),
        sessions: Arc::new(RwLock::new(FxHashMap::default())),
        character_cache: Arc::new(RwLock::new(HashMap::new())),
        npc_scripts: Arc::new(RwLock::new(HashMap::new())),
        skill_registry,
        mob_ai,
        mob_repository: Arc::new(MobRepository::with_db(mob_db.clone(), mob_skill_db.clone())),
        mob_db: RwLock::new(mob_db),
        mob_skill_db,
        ground_units: Arc::new(tokio::sync::Mutex::new(GroundUnitController::new())),
        item_db: RwLock::new(item_db),
        combos_db,
        refine_db,
        enchantgrade_db,
        randomopt_db,
        randomopt_group_db,
        laphine_synthesis_db,
        laphine_upgrade_db,
        battle_config: battle_config.clone(),
        battle_conf_rates: Arc::new(RwLock::new(BattleRates::load("conf/import/battle_conf.txt"))),
        pvp_enabled: std::sync::atomic::AtomicBool::new(false),
        config_handle: Arc::clone(&config_handle),
        server_status: Arc::new(tokio::sync::RwLock::new(ServerStatus {
            mode: server_config.mode,
            active_maps: 0, // wird nach der Karten-Registrierung gesetzt
            active_mobs: mob_count,
            active_skills: skill_count,
            active_npcs: 0, // wird nach dem NPC-Laden gesetzt
        })),
        broadcast_tx: Arc::new(tokio::sync::broadcast::channel(64).0),
        kick_tx: Arc::new(tokio::sync::broadcast::channel(64).0),
        rate_limiter: Arc::new(RateLimiter::default()),
        warp_entries: Arc::new(RwLock::new(HashMap::new())),
        walk_tx_map: Arc::new(RwLock::new(FxHashMap::default())),
        walk_states: Arc::new(RwLock::new(FxHashMap::default())),
        player_manager,
        regs,
        guild_controller,
        party_controller,
        instance_manager,
        quest_controller,
        atcommand_controller,
        marketplace_controller,
        pet_controller,
        homunculus_controller,
        mercenary_controller,
        elemental_controller,
        mail_repo,
        party_repo,
        guild_repo,
        social_systems: Arc::new(tokio::sync::Mutex::new(SocialSystemsController::default())),
        status_change_engine: Arc::new(tokio::sync::Mutex::new(StatusChangeEngine::new())),
        item_bonus_engine: Arc::new(tokio::sync::Mutex::new(ItemBonusEngine::new())),
        rng: Arc::new(Mutex::new(ChaCha20Rng::from_os_rng())),
        floor_items: Arc::new(RwLock::new(HashMap::new())),
        item_name_to_id: Arc::new(RwLock::new(HashMap::new())),
        next_floor_item_gid: Arc::new(AtomicU32::new(10000)),
        floor_item_ttls: Arc::new(RwLock::new(HashMap::new())),
        session_out_tx: Arc::new(RwLock::new(HashMap::new())),
        tls_acceptor: None,
    });

    // O(1) Name-zu-ID Lookup aus item_db.yml aufbauen (für String item_id von mob_db.yml Drops)
    {
        let item_db_guard = state.item_db.read().await;
        let mut name_to_id = state.item_name_to_id.write().await;
        for (item_id, _yaml_value) in item_db_guard.entries() {
            if let Ok(Some(item)) = item_db_guard.get(item_id) {
                name_to_id.insert(item.name.clone(), item_id.0);
            }
        }
        drop(name_to_id);
        drop(item_db_guard);
        info!(
            "item_name_to_id Lookup gebaut: {} Einträge",
            state.item_name_to_id.read().await.len()
        );
    }

    // Gestaffelter Save-Worker (PERF-2): Platzhalter durch echten Sender ersetzen
    // und Worker-Task starten (ersetzt den 60s-Alle-Spieler-Burst).
    let (save_worker, save_sender) = SaveWorker::new(Arc::clone(&state), shutdown.clone());
    let save_sender_for_shutdown = save_sender.clone();
    {
        if let Some(s) = Arc::get_mut(&mut state) {
            s.save_worker = Arc::new(save_sender);
        }
    }
    tokio::spawn(save_worker.run());
    // Phase 3: SaveWorker-Flush bei Shutdown (FlushState, solange der DB-Pool noch offen ist).
    shutdown_manager
        .write()
        .await
        .register(Arc::new(save_sender_for_shutdown) as Arc<dyn GracefulShutdown>);
    drop(placeholder_save_sender);

    // LogBatcher für gestaffelte Multi-Row-Logs (picklog, zenylog, atcommandlog) — PERF-2.
    let (log_batcher, log_batcher_handle) = LogBatcher::new((*pool).clone());
    let log_batcher_handle_for_shutdown = log_batcher_handle.clone();
    {
        if let Some(s) = Arc::get_mut(&mut state) {
            s.log_batcher = Arc::new(log_batcher_handle);
        }
    }
    tokio::spawn(log_batcher.run(shutdown.clone()));
    // Phase 3: LogBatcher-Flush bei Shutdown (FlushState, solange der DB-Pool noch offen ist).
    shutdown_manager
        .write()
        .await
        .register(Arc::new(log_batcher_handle_for_shutdown) as Arc<dyn GracefulShutdown>);

    // Log-Retention: alte Log-Einträge (picklog, zenylog, atcommandlog) nach
    // konfigurierbarer Frist löschen (PERF-3). Kein GracefulShutdown nötig —
    // der Task beendet sich selbst bei shutdown-Signal.
    let retention_days = state
        .config_handle
        .get_int("log_retention_days")
        .map(|v| v.clamp(1, 365) as u32)
        .unwrap_or(rathena_db::log_retention::DEFAULT_RETENTION_DAYS);
    let retention_task = LogRetentionTask::new((*pool).clone(), retention_days);
    tokio::spawn(retention_task.run(shutdown.clone()));

    // Map-TCP-Listener SOFORT starten (vor dem langsamen NPC-Laden),
    // damit der Port 5121 sofort erreichbar ist (Black-Box-E2E-Testbarkeit).
    let bind_addr: SocketAddr = format!("127.0.0.1:{}", yaml_config.bind_port.unwrap_or(5121)).parse()?;
    let actual_addr = start_map_server(Arc::clone(&state), bind_addr, shutdown.clone()).await?;
    info!("rathena-map server started: map={} addr={}", map_name, actual_addr);

    // HTTP-Server als eigene Aufgabe starten (vor dem langsamen NPC-Laden),
    // damit /healthz und /readyz sofort verfuegbar sind (Black-Box-E2E-Testbarkeit).
    let http_state = Arc::clone(&state);
    let http_port = yaml_config.http_bind_port.unwrap_or(5123);
    tokio::spawn(async move {
        let http_addr: SocketAddr = match format!("127.0.0.1:{http_port}").parse() {
            Ok(addr) => addr,
            Err(e) => {
                tracing::error!("HTTP addr parse failed: {e}");
                return;
            }
        };
        let app = Router::new()
            .route("/healthz", get(healthz))
            .route("/readyz", get(readyz))
            .route("/metrics", get(metrics))
            .route("/__admin_reload", post(reload_handler))
            .route("/__admin_reload_battleconf", post(admin_reload_battleconf_handler))
            .route("/__admin_broadcast", post(admin_broadcast_handler))
            .route("/__admin_kick", post(admin_kick_handler))
            .route("/__admin_woe", post(admin_woe_handler))
            .with_state(Arc::clone(&http_state))
            .route_layer(from_fn(correlation_middleware));
        match TcpListener::bind(http_addr).await {
            Ok(listener) => {
                info!("HTTP health endpoints on {}", http_addr);
                let _ = axum::serve(listener, app)
                    .with_graceful_shutdown(async move {
                        let _ = http_state.shutdown.subscribe().recv().await;
                    })
                    .await;
            }
            Err(e) => tracing::error!("HTTP server bind failed on {http_addr}: {e}"),
        }
    });

    // --- NPC Loader: lädt NPC-Scripts beim Boot und registriert sie im MapState ---
    let npc_loader_host = MapScriptHost::new(MapScriptHostParams {
        world: Arc::clone(&state.world),
        character_repo: Some(Arc::clone(&state.character_repo)),
        inventory_repo: Some(Arc::clone(&state.inventory_repo)),
        storage_repo: Some(Arc::clone(&state.storage_repo)),
        db_pool: Some(Arc::clone(&state.db_pool)),
        item_db: Some(Arc::clone(&*state.item_db.read().await)),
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
        rng: None,
    });
    let npc_loader_host = Arc::new(npc_loader_host);
    let npc_loader = NpcLoader::new(NpcLoaderParams {
        world: Arc::clone(&state.world),
        map_script_host: Arc::clone(&npc_loader_host),
        player_manager: Arc::new(rathena_map::player_manager::PlayerManager::default()),
        regs: Arc::new(rathena_map::regs::RegsManager::default()),
        guild_controller: Arc::new(rathena_map::social_systems::GuildController::default()),
        party_controller: Arc::new(rathena_map::social_systems::PartyController::default()),
        instance_manager: Arc::new(rathena_map::instances::InstanceManager::default()),
        quest_controller: Arc::new(rathena_map::quest_system::QuestController::default()),
        encoder: Arc::new(PacketEncoder::new()),
        server_mode: server_config.mode,
    });

    let npc_conf_path = std::env::var("NPC_CONF_PATH").unwrap_or_else(|_| "conf/scripts_main.conf".to_string());
    if let Err(e) = npc_loader.load_conf(&npc_conf_path) {
        tracing::warn!("NPC-Loader konnte Config nicht laden: {}", e);
    } else {
        info!("NPC-Config geladen: {}", npc_conf_path);
    }

    // Registriere NPC-Scripts im MapState für Dialog-Lookup
    let scripts = npc_loader.npc_scripts();
    {
        let mut ns = state.npc_scripts.write().await;
        *ns = scripts;
    }
    let npc_count = state.npc_scripts.read().await.len();
    state.server_status.write().await.active_npcs = npc_count;
    info!("{} NPC-Scripts registriert", npc_count);

    // Populate warp_entries in MapState from NpcLoader (grouped by source map)
    let warp_entries = npc_loader.warps();
    let mut warp_map: HashMap<String, Vec<WarpEntry>> = HashMap::new();
    for w in warp_entries {
        warp_map.entry(w.map.clone()).or_default().push(w);
    }
    {
        let mut we = state.warp_entries.write().await;
        *we = warp_map;
    }
    let warp_count = state.warp_entries.read().await.values().map(|v| v.len()).sum::<usize>();
    info!("{} Warp-Einträge registriert", warp_count);

    let map_config = MapConfig {
        map_id: state.map_id,
        name: state.map_name.clone(),
        width: 100,
        height: 100,
        cell_size: 16,
        pvp: false,
        save_point: false,
    };

    // Alle Maps aus conf/maps_athena.conf (Fallback: db/map_index.txt) beim Boot registrieren,
    // statt nur die einzelne Start-Map prontera.gat.
    let boot_maps = load_boot_maps();

    // Karten-Filterung (ADMIN-1): nur Karten, die der Server-Modus aktiv schaltet, registrieren.
    let all_map_names: Vec<String> = boot_maps.iter().map(|(_, name)| name.clone()).collect();
    let active_map_names: HashSet<String> = server_config.resolve_active_maps(&all_map_names).into_iter().collect();
    let boot_maps: Vec<(u16, String)> = boot_maps
        .into_iter()
        .filter(|(_, name)| active_map_names.contains(name))
        .collect();

    let mut maps_registered = 0usize;
    for (map_id, name) in &boot_maps {
        let config = MapConfig {
            map_id: rathena_common::MapId(*map_id),
            name: name.clone(),
            width: 100,
            height: 100,
            cell_size: 16,
            pvp: false,
            save_point: false,
        };
        state.world.register_map(config).await;
        maps_registered += 1;
    }
    if maps_registered == 0 {
        // Fallback: nur konfigurierte Start-Map
        state.world.register_map(map_config).await;
        info!("Fallback: einzelne Start-Map {} registriert", state.map_name);
    } else {
        info!("{} Maps beim Boot registriert", maps_registered);
    }
    state.server_status.write().await.active_maps = maps_registered;

    // --- Mob Spawn Loader: lädt npc/mobs/*.txt und spawnt Mobs beim Boot ---
    let mob_spawn_dir = std::path::PathBuf::from("npc/mobs");
    let next_entity_id = Arc::new(tokio::sync::Mutex::new(10000u32)); // Start nach Spielern
    let encoder = Arc::new(PacketEncoder::new());

    let spawn_loader = MobSpawnLoader::new(MobSpawnLoaderConfig {
        spawn_dir: mob_spawn_dir,
        world: Arc::clone(&state.world),
        mob_ai: Arc::clone(&state.mob_ai),
        mob_db: Arc::clone(&*state.mob_db.read().await),
        map_script_host: Some(Arc::clone(&npc_loader_host)),
        encoder,
        server_mode: server_config.mode,
        active_maps: active_map_names,
        next_entity_id,
    });

    info!("Starte Mob-Spawn-Loader...");
    match spawn_loader.load_and_spawn_all().await {
        Ok(spawned) => {
            info!("Mob-Spawn abgeschlossen: {} Mobs gespawnt", spawned);
            state.server_status.write().await.active_mobs = spawned as usize;
        }
        Err(e) => {
            tracing::warn!("Mob-Spawn fehlgeschlagen: {}", e);
        }
    }

    // Finale Server-Status-Zusammenfassung (ADMIN-1).
    {
        let status = state.server_status.read().await;
        info!(
            "Server-Status: mode={} active_maps={} active_mobs={} active_skills={} active_npcs={}",
            status.mode, status.active_maps, status.active_mobs, status.active_skills, status.active_npcs
        );
    }

    let shutdown_coord = Arc::clone(&state.shutdown);
    let shutdown_clone = shutdown.clone();
    let shutdown_mgr = Arc::clone(&shutdown_manager);
    tokio::spawn(async move {
        if tokio::signal::ctrl_c().await.is_ok() {
            let _ = shutdown_coord.trigger();
            shutdown_clone.cancel();
            // Graceful Shutdown in korrekter Reihenfolge (WP-14.4):
            // 1. StopAccepting (Accept-Loop stoppen) -> 2. AbortTransactions ->
            // 3. FlushState (SaveWorker+LogBatcher-Flush solange DB-Pool offen) ->
            // 4. CloseResources (ResilientPool::shutdown + restliche Tasks)
            if let Err(e) = shutdown_mgr.write().await.shutdown().await {
                for err in e {
                    tracing::warn!("Graceful shutdown error: {err}");
                }
            }
        }
    });

    // Main-Thread wartet auf Shutdown-Signal (HTTP-Server laeuft als eigene Aufgabe).
    let _ = shutdown.cancelled().await;

    info!("rathena-map server stopped gracefully.");
    Ok(())
}

#[derive(Serialize)]
struct HealthResponse {
    status: String,
    version: String,
}

#[derive(Serialize)]
struct ReadinessResponse {
    status: String,
}

async fn healthz() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".into(),
        version: env!("CARGO_PKG_VERSION").into(),
    })
}

async fn readyz() -> Json<ReadinessResponse> {
    Json(ReadinessResponse { status: "ready".into() })
}

async fn metrics() -> impl IntoResponse {
    let body = PrometheusExporter::new().export();
    let mut response = Response::new(axum::body::Body::from(body));
    response.headers_mut().insert(
        axum::http::header::CONTENT_TYPE,
        axum::http::HeaderValue::from_static("text/plain; version=0.0.4; charset=utf-8"),
    );
    response
}

/// Axum-Middleware: legt pro Request eine Korrelations-ID an und zeichnet sie
/// in den Tracing-Span auf (erscheint automatisch im JSON-Log-Ausgang).
async fn correlation_middleware(request: Request, next: Next) -> Result<Response, StatusCode> {
    let cid = CorrelationId::new();
    let span = span_with_correlation_id(cid);
    let response = next.run(request).instrument(span).await;
    Ok(response)
}

/// Admin reload hook: POST /__admin_reload triggers a graceful shutdown of the
/// map server so an external supervisor (e.g. start_servers.ps1) can restart
/// rathena-map.exe with the new server_mode.yml. No shell injection — pure HTTP.
async fn reload_handler(State(state): State<Arc<MapState>>) -> impl IntoResponse {
    match state.shutdown.trigger() {
        Ok(()) => {
            info!("Admin reload triggered — map server shutting down gracefully");
            (
                StatusCode::OK,
                "reload triggered: map server shutting down gracefully".to_string(),
            )
        }
        Err(MapError::Shutdown) => {
            tracing::warn!("Admin reload: map server already shutting down");
            (StatusCode::CONFLICT, "already shutting down".to_string())
        }
        Err(e) => {
            error!("Admin reload failed: {e}");
            (StatusCode::INTERNAL_SERVER_ERROR, format!("reload failed: {e}"))
        }
    }
}

/// POST /__admin_reload_battleconf — liest conf/import/battle_conf.txt neu und
/// aktualisiert die in-memory BattleRates ohne Map-Server-Neustart.
async fn admin_reload_battleconf_handler(State(state): State<Arc<MapState>>) -> impl IntoResponse {
    let rates = BattleRates::load("conf/import/battle_conf.txt");
    let mut guard = state.battle_conf_rates.write().await;
    *guard = rates;
    drop(guard);
    info!("Battle-Raten neu geladen (ohne Map-Server-Neustart)");
    (StatusCode::OK, "battle_conf reloaded".to_string()).into_response()
}

fn load_map_config(path: &str) -> Result<MapConfigYaml, Box<dyn std::error::Error + Send + Sync>> {
    let content = std::fs::read_to_string(path).map_err(|e| format!("Failed to read config {path}: {e}"))?;
    let config: MapConfigYaml = serde_yaml::from_str(&content).map_err(|e| format!("Failed to parse config: {e}"))?;
    Ok(config)
}

/// Lädt alle Boot-Maps aus `conf/maps_athena.conf` (Fallback: `db/map_index.txt`).
/// Format pro Zeile: `<mapname> [map_id]`; Leerzeilen und `//`-Kommentare werden ignoriert.
/// Gibt `(map_id, name)`-Tupel zurück, wobei fehlende IDs sequentiell vergeben werden.
fn load_boot_maps() -> Vec<(u16, String)> {
    let candidates = ["conf/maps_athena.conf", "db/map_index.txt"];
    let mut entries: Vec<(u16, String)> = Vec::new();
    let mut next_id: u16 = 1;
    let mut taken: HashSet<u16> = HashSet::new();

    for path in &candidates {
        let Ok(content) = std::fs::read_to_string(path) else {
            continue;
        };
        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with("//") {
                continue;
            }
            let mut parts = trimmed.split_whitespace();
            let name = parts.next().map(|s| s.trim_end_matches('\r').to_string());
            let name = match name {
                Some(n) if !n.is_empty() => n,
                _ => continue,
            };
            let map_id: u16 = parts
                .next()
                .and_then(|s| s.trim_end_matches('\r').parse::<u16>().ok())
                .unwrap_or_else(|| {
                    let mut id = next_id;
                    while taken.contains(&id) {
                        id = id.saturating_add(1);
                    }
                    next_id = id.saturating_add(1);
                    id
                });
            if taken.contains(&map_id) {
                continue;
            }
            taken.insert(map_id);
            entries.push((map_id, name));
        }
        if !entries.is_empty() {
            break;
        }
    }

    entries
}

// ============================================================================
// ADMIN-4: Map-Server Hooks für Broadcast & Kick
// ============================================================================

#[derive(Deserialize)]
struct BroadcastRequest {
    message: String,
}

#[derive(Deserialize)]
struct KickRequest {
    char_id: u32,
}

/// POST /__admin_broadcast — sendet Nachricht an alle verbundenen Clients über Broadcast-Channel.
async fn admin_broadcast_handler(
    State(state): State<Arc<MapState>>,
    Json(payload): Json<BroadcastRequest>,
) -> impl IntoResponse {
    if payload.message.is_empty() || payload.message.len() > 255 {
        return (StatusCode::BAD_REQUEST, "message must be 1-255 characters".to_string()).into_response();
    }
    let _ = state.broadcast_tx.send(payload.message.clone());
    info!("Map-server broadcast queued: message='{}'", payload.message);
    (StatusCode::OK, "broadcast queued".to_string()).into_response()
}

/// POST /__admin_kick — kickt einen Charakter über Kick-Channel.
async fn admin_kick_handler(State(state): State<Arc<MapState>>, Json(payload): Json<KickRequest>) -> impl IntoResponse {
    let _ = state.kick_tx.send(payload.char_id);
    info!("Map-server kick queued: char_id={}", payload.char_id);
    (StatusCode::OK, "kick queued".to_string()).into_response()
}

// ============================================================================
// ADMIN-4: WoE / Agit Hook (vendor/guild.cpp: guild_agit_start / guild_agit_end)
// ============================================================================

/// POST /__admin_woe — WoE starten/stoppen. Body: JSON `{ "action": "start" | "stop" }`.
/// Spiegelt `guild_agit_start()` / `guild_agit_end()` inkl. agit_flag-Status wider.
#[derive(Deserialize)]
struct WoeAction {
    action: String,
}

async fn admin_woe_handler(State(state): State<Arc<MapState>>, Json(payload): Json<WoeAction>) -> impl IntoResponse {
    let agitated = match payload.action.as_str() {
        "start" => state.social_systems.lock().await.agit_start(),
        "stop" => state.social_systems.lock().await.agit_end(),
        other => {
            tracing::warn!("Unbekannte WoE-Action: {other:?}");
            return (StatusCode::BAD_REQUEST, format!("unbekannte Action: {other}")).into_response();
        }
    };
    info!("WoE agit {}", if agitated { "gestartet" } else { "gestoppt" });
    (StatusCode::OK, format!("woe {}: agitated={}", payload.action, agitated)).into_response()
}
