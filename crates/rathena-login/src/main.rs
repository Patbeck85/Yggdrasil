//! rAthena Login Server - Binary Entry Point
//! Ruft direkt rathena_login::server::start_login_listeners() auf.

use rathena_common::observability::{init_tracing, TracingConfig};
use rathena_login::server::{build_login_state, load_config, start_login_listeners};
use std::net::SocketAddr;
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let _ = dotenvy::dotenv();
    let _ = init_tracing(TracingConfig::default());
    tracing::info!("Starting rathena-login server...");

    let config_path = std::env::var("LOGIN_CONFIG_PATH").unwrap_or_else(|_| "conf/login_athena.conf".to_string());
    let yaml_config = load_config(&config_path)?;
    tracing::info!("Configuration loaded from {}", config_path);

    let state = build_login_state(yaml_config).await?;
    let shutdown = CancellationToken::new();

    let client_addr: SocketAddr = "127.0.0.1:6900".parse()?;
    let inter_addr: SocketAddr = "127.0.0.1:6901".parse()?;

    let (c_addr, i_addr) = start_login_listeners(Arc::clone(&state), client_addr, inter_addr, shutdown.clone()).await?;

    tracing::info!("rathena-login server started: client={}, inter={}", c_addr, i_addr);
    tracing::info!("Press Ctrl+C to stop.");

    tokio::signal::ctrl_c().await.ok();
    tracing::info!("Shutdown signal received, initiating graceful shutdown...");

    shutdown.cancel();

    tracing::info!("rathena-login server stopped gracefully.");
    Ok(())
}
