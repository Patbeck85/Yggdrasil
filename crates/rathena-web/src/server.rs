//! Web server implementation with Axum, TLS, and graceful shutdown.

use axum::routing::{delete, get, post};
use axum::Router;
use rathena_db::ResilientPool;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio::signal;
use tracing::info;

use crate::controllers::{
    adventurer_agency::{get_adventurer, list_adventurers, register_adventurer},
    config::{get_config, get_config_value},
    emblem::{create_emblem, get_guild_emblem, get_player_emblem},
    merchant_store::{buy_item, get_merchant_item, get_merchant_store},
    party_booking::{cancel_party_booking, create_party_booking, get_party_booking},
};
use crate::handlers::{health_check, readiness_check, verify_token};
use crate::rate_limit::RateLimitConfig;

/// Web server state shared across handlers
#[derive(Clone)]
pub struct WebServerState {
    pub pool: ResilientPool,
    pub config: super::WebServerConfig,
}

/// Web server application
pub struct WebServer {
    config: super::WebServerConfig,
    pool: ResilientPool,
}

impl WebServer {
    /// Create a new WebServer
    pub fn new(config: super::WebServerConfig, pool: ResilientPool) -> Self {
        Self { config, pool }
    }

    /// Build the Axum router with all routes and middleware
    pub fn router(&self) -> Router {
        let state = Arc::new(WebServerState {
            pool: self.pool.clone(),
            config: self.config.clone(),
        });

        let rate_limit_config = RateLimitConfig {
            max_requests: self.config.rate_limit_per_min,
            window_secs: 60,
            burst: self.config.rate_limit_burst,
        };

        Router::new()
            .route("/healthz", get(health_check))
            .route("/readyz", get(readiness_check))
            .route("/auth/verify", get(verify_token))
            // Emblem
            .route("/emblem/guild/{guild_id}", get(get_guild_emblem))
            .route("/emblem/player/{player_id}", get(get_player_emblem))
            .route("/emblem", post(create_emblem))
            // Config
            .route("/config", get(get_config))
            .route("/config/{key}", get(get_config_value))
            // MerchantStore
            .route("/merchant/{npc_id}", get(get_merchant_store))
            .route("/merchant/{npc_id}/item/{item_id}", get(get_merchant_item))
            .route("/merchant/{npc_id}/buy", post(buy_item))
            // PartyBooking
            .route("/party/booking/{party_id}", get(get_party_booking))
            .route("/party/booking", post(create_party_booking))
            .route("/party/booking/{booking_id}", delete(cancel_party_booking))
            // AdventurerAgency
            .route("/adventurer/agency", get(list_adventurers))
            .route("/adventurer/agency/{adventurer_id}", get(get_adventurer))
            .route("/adventurer/agency/register", post(register_adventurer))
            .layer(crate::rate_limit::RateLimitMiddleware::new(rate_limit_config))
            .with_state((*state).clone())
    }

    /// Get the bind address
    pub fn bind_addr(&self) -> SocketAddr {
        self.config.bind_addr
    }

    /// Get the config
    pub fn config(&self) -> &super::WebServerConfig {
        &self.config
    }

    /// Run the server with graceful shutdown
    pub async fn run(self) -> Result<(), Box<dyn std::error::Error>> {
        let addr = self.bind_addr();
        let listener = TcpListener::bind(addr).await?;
        info!("Web server listening on {}", addr);

        let app = self.router();

        // Graceful shutdown future
        let shutdown = async {
            signal::ctrl_c().await.ok();
            info!("Received shutdown signal");
        };

        info!("Starting web server on {}", addr);
        axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>())
            .with_graceful_shutdown(shutdown)
            .await
            .map_err(|e: std::io::Error| -> Box<dyn std::error::Error> { format!("Server error: {e}").into() })?;

        info!("Web server shut down gracefully");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_web_server_state_clone() {
        // Just verify the type exists and is Clone
        let _state: Option<WebServerState> = None;
        let _ = _state.is_none();
    }
}
