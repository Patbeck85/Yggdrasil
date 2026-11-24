//! rAthena char server (port 6121).
//! Zero unsafe_code, strict clippy.
//! Ruft direkt rathena_char::server::start_char_listeners() auf.

#![forbid(unsafe_code)]
#![deny(
    clippy::all,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::float_arithmetic,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    rust_2018_idioms
)]

use rathena_char::server::{build_char_state, load_config, start_char_listeners};
use rathena_common::observability::{init_tracing, TracingConfig};
use std::net::SocketAddr;
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let _ = dotenvy::dotenv();
    let _ = init_tracing(TracingConfig::default());
    tracing::info!("Starting rathena-char server...");

    let config_path = std::env::var("CHAR_CONFIG_PATH").unwrap_or_else(|_| "conf/char_athena.conf".to_string());
    let yaml_config = load_config(&config_path)?;
    tracing::info!("Configuration loaded from {}", config_path);

    let state = build_char_state(yaml_config).await?;
    let shutdown = CancellationToken::new();

    let client_addr: SocketAddr = "127.0.0.1:6121".parse()?;
    let inter_addr: SocketAddr = "127.0.0.1:6122".parse()?;

    let (c_addr, i_addr) = start_char_listeners(Arc::clone(&state), client_addr, inter_addr, shutdown.clone()).await?;

    tracing::info!("rathena-char server started: client={}, inter={}", c_addr, i_addr);
    tracing::info!("Press Ctrl+C to stop.");

    tokio::signal::ctrl_c().await.ok();
    tracing::info!("Shutdown signal received, initiating graceful shutdown...");

    shutdown.cancel();

    tracing::info!("rathena-char server stopped gracefully.");
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn target_packetver_is_20260219() {
        assert_eq!(rathena_common::TARGET_PACKETVER, 20260219);
    }
}
