//! rAthena web service (port 8888) - entry point.
//! Connects ResilientPool (MariaDB Port 3306 from .env), loads conf/web_athena.conf
//! (without passwords) and starts the Axum HTTP server.

use rathena_common::config::ConfigLoader;
use rathena_db::pool::PoolBuilder;
use rathena_web::{start_web_server, CancellationToken, WebServerConfig, WebState};
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::signal::ctrl_c;
use tracing::info;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let _ = dotenvy::dotenv();
    tracing_subscriber::fmt::init();
    tracing::info!("rathena-web starting (port 8888)");

    // 1. Database pool from .env (DATABASE_URL -> MariaDB Port 3306).
    let database_url =
        std::env::var("DATABASE_URL").unwrap_or_else(|_| "mysql://root:@127.0.0.1:3306/rathena".to_string());
    let pool = PoolBuilder::new().database_url(database_url).build().await?;

    // 2. Load conf/web_athena.conf (no passwords in the repo).
    let mut loader = ConfigLoader::new("conf");
    loader.load_file(std::path::Path::new("conf/web_athena.conf"))?;
    let config = WebServerConfig {
        bind_addr: SocketAddr::from(([0, 0, 0, 0], 8888)),
        port: 8888,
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

    let state = Arc::new(WebState { pool, config });
    let addr = SocketAddr::from(([0, 0, 0, 0], 8888));
    let shutdown = CancellationToken::new();

    let _local_addr = start_web_server(state, addr, shutdown.clone()).await?;

    info!("rathena-web server started on {}", addr);

    // Wait for shutdown signal (Ctrl+C)
    let shutdown_clone = shutdown.clone();
    let shutdown_wait = async move {
        if ctrl_c().await.is_ok() {
            info!("Received Ctrl+C, initiating graceful shutdown...");
            shutdown_clone.cancel();
        }
    };

    // Block until shutdown is triggered
    tokio::select! {
        _ = shutdown_wait => {},
        _ = shutdown.cancelled() => {},
    }

    info!("rathena-web server stopped gracefully.");
    Ok(())
}
