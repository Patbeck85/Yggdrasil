//! rAthena Login Server - Binary Entry Point
//! Ruft direkt rathena_login::server::start_login_listeners() auf.

use axum::{extract::State, http::StatusCode, response::IntoResponse, routing::get, routing::post, Json, Router};
use rathena_common::hot_reload::HotReloadTask;
use rathena_common::observability::{init_tracing, TracingConfig};
use rathena_login::server::{build_login_state, load_config, start_login_listeners, LoginState};
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;
use tracing::{info, warn};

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

/// Wartungsmodus-Umschaltung via interner Hook (POST /__admin/maintenance).
/// Wird vom Admin-Panel aufgerufen (localhost-only Port 6902).
#[derive(Deserialize)]
struct MaintenanceRequest {
    enabled: bool,
}

async fn maintenance_handler(
    State(state): State<Arc<LoginState>>,
    Json(payload): Json<MaintenanceRequest>,
) -> impl IntoResponse {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let mut guard = match state.maintenance.write() {
        Ok(g) => g,
        Err(e) => e.into_inner(),
    };
    guard.enabled = payload.enabled;
    guard.min_group_id = 99;
    guard.set_at = now;
    guard.set_by = 0; // interner Hook; der ausloesende Admin wird im Audit-Log des Web-Panels erfasst
    let config = guard.clone();
    drop(guard);

    if let Err(e) = config.save("conf") {
        warn!("Konnte login_maintenance.yml nicht schreiben: {e}");
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("failed to persist maintenance config: {e}"),
        )
            .into_response();
    }

    info!(
        "Wartungsmodus per internem Hook {} (set_at={now})",
        if payload.enabled { "aktiviert" } else { "deaktiviert" }
    );
    (StatusCode::OK, "maintenance updated".to_string()).into_response()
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

    // === Hot-Reload Infrastruktur (WP-14.9) ===
    // Ein einziger ConfigHandle: build_login_state verankert ihn bereits im State;
    // der HotReloadTask teilt sich diesen Handle (keine zweite Instanz, kein get_mut).
    let config_handle = state.config_handle.clone();
    info!("ConfigHandle initialisiert (conf/ Hot-Reload aktiv)");
    let hot_reload_task = HotReloadTask::new(Arc::clone(&config_handle), 5000);
    tokio::spawn(async move { hot_reload_task.run().await });
    info!("HotReloadTask gestartet (Poll-Intervall: 5000ms)");
    let shutdown = CancellationToken::new();

    let client_addr: SocketAddr = "127.0.0.1:6900".parse()?;
    let inter_addr: SocketAddr = "127.0.0.1:6901".parse()?;

    let (c_addr, i_addr) = start_login_listeners(Arc::clone(&state), client_addr, inter_addr, shutdown.clone()).await?;

    info!("rathena-login server started: client={}, inter={}", c_addr, i_addr);

    // HTTP health endpoints + admin maintenance hook (localhost only, 127.0.0.1:6902)
    let http_addr: SocketAddr = "127.0.0.1:6902".parse()?;
    let app = Router::new()
        .route("/healthz", get(healthz))
        .route("/readyz", get(readyz))
        .route("/__admin/maintenance", post(maintenance_handler))
        .with_state(Arc::clone(&state));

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
