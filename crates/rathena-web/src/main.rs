//! rAthena web service (port 8888) + Admin Panel (port 8890) - entry point.
//! Connects ResilientPool (MariaDB Port 3306 from .env), loads conf/web_athena.conf
//! (without passwords) and starts both Axum HTTP servers.

use rathena_common::battle_conf::BattleRates;
use rathena_common::config::ConfigLoader;
use rathena_common::hot_reload::{ConfigHandle, HotReloadTask};
use rathena_common::observability::{init_tracing_with_correlation, TracingConfig};
use rathena_common::{AcceptLoopStopper, GracefulShutdown, ShutdownManager};
use rathena_db::static_db::item_db::ItemDb;
use rathena_db::static_db::mob_db::MobDb;
use rathena_db::{
    pool::PoolBuilder, yaml_loader::YamlDbConfig, CharacterRepository, InventoryRepository, MailRepository,
    RegsRepository, StorageRepository,
};
use rathena_web::{
    admin_server::start_admin_server, start_web_server, AdminSessionStore, AppState, CancellationToken,
    LoginRateLimiter, WebServerConfig, WebState,
};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use tokio::signal::ctrl_c;
use tokio::sync::Mutex;
use tokio::sync::RwLock;
use tracing::{info, warn};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let _ = dotenvy::dotenv();
    let _ = init_tracing_with_correlation(TracingConfig::default());
    tracing::info!("rathena-web starting (web: 8888, admin: 8890)");

    // 1. Database pool from .env (DATABASE_URL -> MariaDB Port 3306).
    let database_url =
        std::env::var("DATABASE_URL").unwrap_or_else(|_| "mysql://root:@127.0.0.1:3306/rathena".to_string());
    let pool = PoolBuilder::new()
        .database_url(database_url.clone())
        .build()
        .await
        .map_err(|e| format!("Failed to create DB pool: {e}"))?;

    // 2. Load conf/web_athena.conf (no passwords in the repo).
    let mut loader = ConfigLoader::new("conf");
    loader.load_file(std::path::Path::new("conf/web_athena.conf"))?;

    // Admin port from conf (default 8890, separated from client port 8888).
    let admin_port = loader
        .get_int("admin_bind_port")
        .and_then(|v| u16::try_from(v).ok())
        .unwrap_or(8890);

    let config = WebServerConfig {
        bind_addr: SocketAddr::from(([0, 0, 0, 0], 8888)),
        port: 8888,
        admin_bind_addr: SocketAddr::from(([127, 0, 0, 1], admin_port)),
        admin_port,
        max_emblem_size: loader
            .get_int("max_emblem_size")
            .and_then(|v| usize::try_from(v).ok())
            .unwrap_or(50_000),
        emblem_transparency_limit: loader
            .get_int("emblem_transparency_limit")
            .and_then(|v| u8::try_from(v).ok())
            .unwrap_or(100),
        allow_gifs: loader.get_bool("allow_gifs").unwrap_or(true),
        rate_limit_per_min: loader
            .get_int("rate_limit_per_min")
            .and_then(|v| u32::try_from(v).ok())
            .unwrap_or(60),
        rate_limit_burst: loader
            .get_int("rate_limit_burst")
            .and_then(|v| u32::try_from(v).ok())
            .unwrap_or(10),
        require_auth: loader.get_bool("require_auth").unwrap_or(true),
    };

    // 3. Static DBs laden (MobDb, ItemDb) + BattleRates für /api/mob_info.
    // load_named lädt nur die jeweilige Datei (mob_db.yml / item_db.yml),
    // nicht alle .yml-Dateien im db/-Verzeichnis. Das verhindert, dass Einträge
    // aus anderen DB-Dateien (z. B. pet_db.yml mit derselben ID) Mob-Einträge
    // überschreiben und zu 404-Fehlern führen.
    let mob_db = Arc::new(MobDb::load_named(YamlDbConfig::new("db"), "mob_db.yml").unwrap_or_else(|_| MobDb::empty()));
    let item_db =
        Arc::new(ItemDb::load_named(YamlDbConfig::new("db"), "item_db.yml").unwrap_or_else(|_| ItemDb::empty()));
    let battle_rates = Arc::new(RwLock::new(BattleRates::load("conf/import/battle_conf.txt")));

    // === Hot-Reload Infrastruktur (WP-14.9) ===
    let config_handle = Arc::new(ConfigHandle::new("conf").map_err(|e| format!("Failed to create ConfigHandle: {e}"))?);
    info!("ConfigHandle initialisiert (conf/ Hot-Reload aktiv)");
    let hot_reload_task = HotReloadTask::new(Arc::clone(&config_handle), 5000);
    tokio::spawn(async move { hot_reload_task.run().await });
    info!("HotReloadTask gestartet (Poll-Intervall: 5000ms)");
    let cache = Arc::new(Mutex::new(HashMap::new()));

    // 3. Web state for client-facing server (port 8888).
    let web_state = Arc::new(WebState {
        pool: pool.clone(),
        config: config.clone(),
        mob_db,
        battle_rates,
        item_db,
        cache: cache.clone(),
        config_handle: Arc::clone(&config_handle),
    });

    // 4. Admin state for GM-99 control panel (port 8890).
    //    Session store is fully separate from login.web_auth_token.
    let session_store = Arc::new(AdminSessionStore::new());
    // Repositories aus dem gemeinsamen Pool (char, inventory, storage, mail, regs).
    let character_repo = Arc::new(CharacterRepository::new(pool.clone()));
    let inventory_repo = Arc::new(InventoryRepository::new(pool.clone()));
    let storage_repo = Arc::new(StorageRepository::new(pool.clone()));
    let mail_repo = Arc::new(MailRepository::new(pool.clone()));
    let regs_repo = Arc::new(RegsRepository::new(pool.clone()));
    let app_state = Arc::new(AppState {
        pool: pool.clone(),
        config,
        session_store,
        rate_limiter: Arc::new(Mutex::new(LoginRateLimiter::default())),
        pending_reload: Arc::new(AtomicBool::new(false)),
        character_repo,
        inventory_repo,
        storage_repo,
        mail_repo,
        regs_repo,
        cache: cache.clone(),
        config_handle: Arc::clone(&config_handle),
    });

    // 5. Shared shutdown token for both servers.
    let shutdown = CancellationToken::new();

    // Shutdown-Manager (WP-14.4):
    // Phase 1 StopAccepting: Accept-Loops beider Axum-Server stoppen (Token cancel).
    // Phase 4 CloseResources: DB-Pool schliessen (nachdem Phase 3 noch keine
    // eigenen Flush-Komponenten hat, laeuft der Pool-Shutdown hier).
    let mut shutdown_manager = ShutdownManager::new();
    shutdown_manager.register(Arc::new(AcceptLoopStopper::new("web_accept_loops", {
        let shutdown = shutdown.clone();
        move || shutdown.cancel()
    })));
    shutdown_manager.register(Arc::new(pool.clone()) as Arc<dyn GracefulShutdown>);

    // 6. Start client-facing web server on 0.0.0.0:8888.
    let (_web_addr, web_handle) =
        start_web_server(web_state, SocketAddr::from(([0, 0, 0, 0], 8888)), shutdown.clone()).await?;

    // 7. Start admin panel server on 127.0.0.1:8890 (localhost only).
    let (_admin_addr, admin_handle) = start_admin_server(
        app_state,
        SocketAddr::from(([127, 0, 0, 1], admin_port)),
        shutdown.clone(),
    )
    .await?;

    info!(
        "rathena-web started: web on 0.0.0.0:8888, admin panel on 127.0.0.1:{}",
        admin_port
    );

    // Auf Shutdown-Signal warten, dann geordnet durch die Phasen 1-4 durchlaufen.
    let shutdown_handle = tokio::spawn(async move {
        if ctrl_c().await.is_ok() {
            info!("Received Ctrl+C, initiating graceful shutdown...");
            if let Err(e) = shutdown_manager.shutdown().await {
                for err in e {
                    warn!("Graceful shutdown error: {}", err);
                }
            }
        }
    });

    let _ = web_handle.await;
    let _ = admin_handle.await;
    let _ = shutdown_handle.await;

    info!("rathena-web stopped gracefully.");
    Ok(())
}
