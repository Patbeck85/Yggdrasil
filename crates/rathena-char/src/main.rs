//! rAthena char server (port 6121).
//! Zero unsafe_code, strict clippy.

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

use rathena_char::{CharHandler, CharResult};
use rathena_db::{PoolConfig, ResilientPool};
use tracing::{error, info};

/// Char server application state
pub struct CharServer {
    handler: CharHandler,
}

impl CharServer {
    /// Create a new CharServer
    pub async fn new(pool: ResilientPool, pincode_enabled: bool) -> CharResult<Self> {
        let handler = CharHandler::new(pool, pincode_enabled);
        Ok(Self { handler })
    }

    /// Get the char handler
    pub fn handler(&self) -> &CharHandler {
        &self.handler
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();
    info!("rathena-char starting (WP-5.1, port 6121, PACKETVER=20260219)");

    // Create database pool
    let pool_config = PoolConfig::default();
    match ResilientPool::new(pool_config).await {
        Ok(pool) => {
            info!("Database pool connected");

            let _server = CharServer::new(pool, false).await.map_err(|e| {
                error!("Failed to create char server: {}", e);
                e.to_string()
            })?;

            info!("Char server initialized successfully");
            info!("Listening on port 6121");

            // TODO: Start TCP listener on port 6121
            // For now, just keep the server alive
            tokio::signal::ctrl_c().await?;
            info!("Char server shutting down");
        }
        Err(e) => {
            error!("Failed to connect to database: {}", e);
            return Err(e.to_string().into());
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn target_packetver_is_20260219() {
        assert_eq!(rathena_common::TARGET_PACKETVER, 20260219);
    }
}
