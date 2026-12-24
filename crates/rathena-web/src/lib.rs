//! rAthena Web Service (Port 8888 + Admin Panel on Port 8890)
//! Zero unsafe_code, strict clippy.
//! Provides Axum-based HTTP server with token auth, rate limiting, and TLS.
//! A second, separated Axum router serves the GM-99 admin control panel.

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
#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::indexing_slicing,
        clippy::expect_fun_call
    )
)]

pub mod admin_auth;
pub mod admin_handlers;
pub mod admin_server;
pub mod admin_session;
pub mod server;

pub use admin_handlers::LoginRateLimiter;
pub use admin_session::AdminSessionStore;
pub use server::{start_web_server, CancellationToken, WebState};

use rathena_common::hot_reload::ConfigHandle;

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use rathena_db::{
    CharacterRepository, InventoryRepository, MailRepository, RegsRepository, ResilientPool, StorageRepository,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use tokio::sync::Mutex;

/// Boxed HTTP response error shared between client and admin servers.
pub struct AdminResponseErr(Box<Response>);

impl IntoResponse for AdminResponseErr {
    fn into_response(self) -> Response {
        *self.0
    }
}

/// JSON error response returning a boxed error.
pub fn admin_error(status: StatusCode, message: impl Into<String>) -> AdminResponseErr {
    let body = serde_json::json!({ "error": message.into(), "code": status.as_u16() });
    AdminResponseErr(Box::new((status, Json(body)).into_response()))
}

/// Shared application state for the admin panel server.
/// Completely separate from `login.web_auth_token` — admin sessions live
/// only in the in-memory `AdminSessionStore`.
#[derive(Debug, Clone)]
pub struct AppState {
    pub pool: ResilientPool,
    pub config: WebServerConfig,
    pub session_store: Arc<AdminSessionStore>,
    pub rate_limiter: Arc<Mutex<LoginRateLimiter>>,
    pub pending_reload: Arc<AtomicBool>,
    /// Character repository (char table) — player lookup, rescue, stats.
    pub character_repo: Arc<CharacterRepository>,
    /// Inventory repository (inventory table) — player items.
    pub inventory_repo: Arc<InventoryRepository>,
    /// Storage repository (storage table) — account storage.
    pub storage_repo: Arc<StorageRepository>,
    /// Mail repository (mail / mail_attachments tables) — RODEX support.
    pub mail_repo: Arc<MailRepository>,
    /// Registers repository (acc_reg_num etc.) — #CASHPOINTS and account vars.
    pub regs_repo: Arc<RegsRepository>,
    /// Shared bounded RAM-Cache (PERF-2) — gleiche Instanz wie in WebState.
    pub cache: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    /// ConfigHandle für Hot-Reload aller conf/ Dateien (WP-14.9).
    pub config_handle: Arc<ConfigHandle>,
}

/// Web server configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebServerConfig {
    /// Bind address
    pub bind_addr: SocketAddr,
    /// Web server port
    pub port: u16,
    /// Admin panel bind address (default 127.0.0.1:8890)
    pub admin_bind_addr: SocketAddr,
    /// Admin panel port (default 8890, separated from client port 8888)
    pub admin_port: u16,
    /// Max emblem size in bytes (RO default: 50000)
    pub max_emblem_size: usize,
    /// Emblem transparency limit (100 = check disabled)
    pub emblem_transparency_limit: u8,
    /// Allow GIF emblems
    pub allow_gifs: bool,
    /// Rate limit: max requests per minute per IP
    pub rate_limit_per_min: u32,
    /// Rate limit: burst size
    pub rate_limit_burst: u32,
    /// Token auth: require valid web_auth_token for protected routes
    pub require_auth: bool,
}

impl Default for WebServerConfig {
    fn default() -> Self {
        Self {
            bind_addr: SocketAddr::from(([0, 0, 0, 0], 8888)),
            port: 8888,
            admin_bind_addr: SocketAddr::from(([127, 0, 0, 1], 8890)),
            admin_port: 8890,
            max_emblem_size: 50_000,
            emblem_transparency_limit: 100,
            allow_gifs: true,
            rate_limit_per_min: 60,
            rate_limit_burst: 10,
            require_auth: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_web_server_config_default() {
        let config = WebServerConfig::default();
        assert_eq!(config.port, 8888);
        assert_eq!(config.rate_limit_per_min, 60);
        assert_eq!(config.rate_limit_burst, 10);
        assert!(config.require_auth);
        assert_eq!(config.max_emblem_size, 50_000);
        assert_eq!(config.emblem_transparency_limit, 100);
        assert!(config.allow_gifs);
    }

    #[test]
    fn test_web_server_creation() {
        let config = WebServerConfig::default();
        assert_eq!(config.bind_addr.port(), 8888);
    }

    #[test]
    fn test_web_server_config_serialization() {
        let config = WebServerConfig::default();
        let json = serde_json::to_string(&config).unwrap_or_else(|_| String::new());
        assert!(json.contains("8888"));
        assert!(json.contains("true"));
    }
}
