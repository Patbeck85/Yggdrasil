//! rAthena Web Service (Port 8888)
//! Zero unsafe_code, strict clippy.
//! Provides Axum-based HTTP server with token auth, rate limiting, and TLS.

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
#![allow(clippy::result_large_err)]

pub mod server;

pub use server::{start_web_server, CancellationToken, WebState};

use serde::{Deserialize, Serialize};
use std::net::SocketAddr;

/// Web server configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebServerConfig {
    /// Bind address
    pub bind_addr: SocketAddr,
    /// Web server port
    pub port: u16,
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
#[allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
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
        let json = serde_json::to_string(&config).expect("operation failed");
        assert!(json.contains("8888"));
        assert!(json.contains("true"));
    }
}
