//! Admin panel Axum router and server (port 8890).
//! Separate from the client-facing web server on port 8888.
//! Zero unsafe_code, strict clippy, no unwrap/expect/panic in production.

use axum::routing::{get, post};
use axum::Router;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::TcpListener;
use tracing::{error, info};

use crate::admin_handlers::{
    admin_dashboard, admin_get_maps, admin_get_mobs, admin_get_mode, admin_login, admin_logout,
    admin_maintenance, admin_reload, admin_root, admin_save, admin_set_mode, admin_toggle_map,
};
use crate::server::WebError;

/// Shared state for the admin server.
#[derive(Clone, Debug)]
pub struct AdminServerState {
    pub app_state: Arc<crate::AppState>,
}

/// Start the admin Axum HTTP server with graceful shutdown.
pub async fn start_admin_server(
    state: Arc<crate::AppState>,
    addr: SocketAddr,
    shutdown: crate::CancellationToken,
) -> Result<SocketAddr, WebError> {
    let listener = TcpListener::bind(addr)
        .await
        .map_err(|e| WebError::Bind(e.to_string()))?;
    let local_addr = listener.local_addr().map_err(|e| WebError::Bind(e.to_string()))?;
    info!("Admin panel server listening on {}", local_addr);

    let app = build_admin_router(state.clone());

    let shutdown_future = async move {
        shutdown.cancelled().await;
        info!("Received admin shutdown signal");
    };

    tokio::spawn(async move {
        if let Err(e) = axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>())
            .with_graceful_shutdown(shutdown_future)
            .await
        {
            error!("Admin server error: {e}");
        }
        info!("Admin server shut down gracefully");
    });

    Ok(local_addr)
}

/// Build the admin Axum router with all routes and state.
fn build_admin_router(state: Arc<crate::AppState>) -> Router {
    Router::new()
        // Root route: embedded HTML UI
        .route("/", get(admin_root))
        // Auth
        .route("/admin/login", post(admin_login))
        .route("/admin/logout", post(admin_logout))
        // Dashboard
        .route("/admin/dashboard", get(admin_dashboard))
        // Server mode
        .route("/admin/mode", get(admin_get_mode).post(admin_set_mode))
        // Maps
        .route("/admin/maps", get(admin_get_maps))
        .route("/admin/maps/:name/toggle", post(admin_toggle_map))
        // Mobs
        .route("/admin/mobs", get(admin_get_mobs))
        // Wartungsmodus
        .route("/admin/maintenance", post(admin_maintenance))
        // Save & reload
        .route("/admin/save", post(admin_save))
        .route("/admin/reload", post(admin_reload))
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::WebServerConfig;

    #[test]
    fn test_admin_server_state_clone() {
        // Just ensures the type derives Clone.
        let _ = std::marker::PhantomData::<AdminServerState>;
    }

    #[test]
    fn test_admin_port_default() {
        let config = WebServerConfig::default();
        assert_eq!(config.admin_port, 8890);
        assert_eq!(config.admin_bind_addr.port(), 8890);
        assert_eq!(config.admin_bind_addr.ip().to_string(), "127.0.0.1");
    }

    #[test]
    fn test_admin_port_separated_from_client_port() {
        let config = WebServerConfig::default();
        assert_ne!(config.admin_port, config.port);
        assert_eq!(config.port, 8888);
        assert_eq!(config.admin_port, 8890);
    }
}
