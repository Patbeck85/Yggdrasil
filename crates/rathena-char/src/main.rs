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

use axum::http::{HeaderValue, StatusCode};
use axum::{
    extract::Request,
    middleware::{from_fn, Next},
    response::IntoResponse,
    response::Response,
    routing::get,
    Json, Router,
};
use rathena_char::server::{build_char_state, load_config, register_with_login, start_char_listeners};
use rathena_common::hot_reload::HotReloadTask;
use rathena_common::observability::{init_tracing_with_correlation, MetricsExporter, TracingConfig};
use rathena_common::{span_with_correlation_id, AcceptLoopStopper, CorrelationId, PrometheusExporter, ShutdownManager};
use serde::Serialize;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;
use tracing::{info, warn, Instrument};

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
    let _ = init_tracing_with_correlation(TracingConfig::default());
    info!("Starting rathena-char server...");

    let config_path = std::env::var("CHAR_CONFIG_PATH").unwrap_or_else(|_| "conf/char_athena.conf".to_string());
    let yaml_config = load_config(&config_path)?;
    info!("Configuration loaded from {}", config_path);
    let login_server_port = yaml_config.login_server_port.unwrap_or(6901);

    // Shutdown-Token + Phase-1-Stopper (WP-14.4) MUSS vor build_char_state existieren.
    let shutdown = CancellationToken::new();
    let mut shutdown_manager = ShutdownManager::new();
    shutdown_manager.register(Arc::new(AcceptLoopStopper::new("char_accept_loop", {
        let shutdown = shutdown.clone();
        move || shutdown.cancel()
    })));

    let state = build_char_state(yaml_config, Arc::new(shutdown_manager)).await?;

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

    // Char-Server registriert sich beim Login-Server (Inter-Server auf Port 6901),
    // damit auth_nodes für CH_ENTER-Validierung befüllt werden.
    let login_inter_addr: SocketAddr = format!("127.0.0.1:{}", login_server_port).parse()?;
    register_with_login(Arc::clone(&state), login_inter_addr).await?;

    info!("rathena-char server started: client={}, inter={}", c_addr, i_addr);

    // HTTP health endpoints + /metrics (localhost only, 127.0.0.1:6123)
    let http_addr: SocketAddr = "127.0.0.1:6123".parse()?;
    let app = Router::new()
        .route("/healthz", get(healthz))
        .route("/readyz", get(readyz))
        .route("/metrics", get(metrics))
        .route_layer(from_fn(correlation_middleware))
        .with_state(Arc::clone(&state));

    let http_listener = TcpListener::bind(http_addr).await?;
    info!("HTTP health endpoints on {http_addr}");

    let shutdown_handle = tokio::spawn(async move {
        tokio::signal::ctrl_c().await.ok();
        info!("Shutdown signal received, initiating graceful shutdown...");
        if let Err(e) = state.shutdown_manager.shutdown().await {
            for err in e {
                warn!("Graceful shutdown error: {}", err);
            }
        }
        state.shutdown.trigger().ok();
    });

    axum::serve(http_listener, app)
        .with_graceful_shutdown(async move {
            let _ = shutdown.cancelled().await;
        })
        .await
        .map_err(|e| format!("HTTP server error: {e}"))?;

    let _ = shutdown_handle.await;
    info!("rathena-char server stopped gracefully.");
    Ok(())
}

/// Axum-Middleware: legt pro Request eine Korrelations-ID an und zeichnet sie
/// in den Tracing-Span auf (erscheint automatisch im JSON-Log-Ausgang).
async fn correlation_middleware(request: Request, next: Next) -> Result<Response, StatusCode> {
    let cid = CorrelationId::new();
    let span = span_with_correlation_id(cid);
    let response = next.run(request).instrument(span).await;
    Ok(response)
}

/// Exportiert alle registrierten Prometheus-Metriken als Text (WP-14.5).
async fn metrics() -> impl IntoResponse {
    let body = PrometheusExporter::new().export();
    let mut response = Response::new(axum::body::Body::from(body));
    response.headers_mut().insert(
        axum::http::header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; version=0.0.4; charset=utf-8"),
    );
    response
}

#[cfg(test)]
mod tests {
    #[test]
    fn target_packetver_is_20260219() {
        assert_eq!(rathena_common::TARGET_PACKETVER, 20260219);
    }
}
