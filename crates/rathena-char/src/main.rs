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

use axum::{routing::get, Json, Router};
use rathena_char::server::{build_char_state, load_config, start_char_listeners};
use rathena_common::hot_reload::HotReloadTask;
use rathena_common::observability::{init_tracing, TracingConfig};
use serde::Serialize;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;
use tracing::info;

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

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let _ = dotenvy::dotenv();
    let _ = init_tracing(TracingConfig::default());
    info!("Starting rathena-char server...");

    let config_path = std::env::var("CHAR_CONFIG_PATH").unwrap_or_else(|_| "conf/char_athena.conf".to_string());
    let yaml_config = load_config(&config_path)?;
    info!("Configuration loaded from {}", config_path);

    let state = build_char_state(yaml_config).await?;

    // === Hot-Reload Infrastruktur (WP-14.9) ===
    // Ein einziger ConfigHandle: build_char_state verankert ihn bereits im State;
    // der HotReloadTask teilt sich diesen Handle (keine zweite Instanz, kein get_mut).
    let config_handle = state.config_handle.clone();
    info!("ConfigHandle initialisiert (conf/ Hot-Reload aktiv)");
    let hot_reload_task = HotReloadTask::new(Arc::clone(&config_handle), 5000);
    tokio::spawn(async move { hot_reload_task.run().await });
    info!("HotReloadTask gestartet (Poll-Intervall: 5000ms)");
    let shutdown = CancellationToken::new();

    let client_addr: SocketAddr = "127.0.0.1:6121".parse()?;
    let inter_addr: SocketAddr = "127.0.0.1:6122".parse()?;

    let (c_addr, i_addr) = start_char_listeners(Arc::clone(&state), client_addr, inter_addr, shutdown.clone()).await?;

    info!("rathena-char server started: client={}, inter={}", c_addr, i_addr);

    // HTTP health endpoints
    let http_addr: SocketAddr = "127.0.0.1:6123".parse()?;
    let app = Router::new()
        .route("/healthz", get(healthz))
        .route("/readyz", get(readyz));

    let http_listener = TcpListener::bind(http_addr).await?;
    info!("HTTP health endpoints on {}", http_addr);

    let shutdown_clone = shutdown.clone();
    tokio::spawn(async move {
        if tokio::signal::ctrl_c().await.is_ok() {
            shutdown_clone.cancel();
        }
    });

    axum::serve(http_listener, app)
        .with_graceful_shutdown(async move {
            let _ = shutdown.cancelled().await;
        })
        .await
        .map_err(|e| format!("HTTP server error: {}", e))?;

    info!("rathena-char server stopped gracefully.");
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn target_packetver_is_20260219() {
        assert_eq!(rathena_common::TARGET_PACKETVER, 20260219);
    }
}
