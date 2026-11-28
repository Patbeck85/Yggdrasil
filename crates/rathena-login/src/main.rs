//! rAthena Login Server - Binary Entry Point
//! Ruft direkt rathena_login::server::start_login_listeners() auf.

use axum::{routing::get, Json, Router};
use rathena_common::observability::{init_tracing, TracingConfig};
use rathena_login::server::{build_login_state, load_config, start_login_listeners};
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
    info!("Starting rathena-login server...");

    let config_path = std::env::var("LOGIN_CONFIG_PATH").unwrap_or_else(|_| "conf/login_athena.conf".to_string());
    let yaml_config = load_config(&config_path)?;
    info!("Configuration loaded from {}", config_path);

    let state = build_login_state(yaml_config).await?;
    let shutdown = CancellationToken::new();

    let client_addr: SocketAddr = "127.0.0.1:6900".parse()?;
    let inter_addr: SocketAddr = "127.0.0.1:6901".parse()?;

    let (c_addr, i_addr) = start_login_listeners(Arc::clone(&state), client_addr, inter_addr, shutdown.clone()).await?;

    info!("rathena-login server started: client={}, inter={}", c_addr, i_addr);

    // HTTP health endpoints
    let http_addr: SocketAddr = "127.0.0.1:6902".parse()?;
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

    info!("rathena-login server stopped gracefully.");
    Ok(())
}
