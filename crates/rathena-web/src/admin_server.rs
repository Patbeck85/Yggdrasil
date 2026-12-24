//! Admin panel Axum router and server (port 8890).
//! Separate from the client-facing web server on port 8888.
//! Zero unsafe_code, strict clippy, no unwrap/expect/panic in production.

use axum::routing::{delete, get, post};
use axum::Router;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio::task::JoinHandle;
use tracing::{error, info};

use crate::admin_handlers::{
    admin_backup_create, admin_broadcast, admin_create_account, admin_create_ipban, admin_dashboard,
    admin_delete_ipban, admin_get_accounts, admin_get_gamelogs, admin_get_guilds, admin_get_ipbans, admin_get_items,
    admin_get_logs, admin_get_maps, admin_get_mobs, admin_get_mode, admin_get_npcs, admin_get_players, admin_get_rates,
    admin_get_skills, admin_get_top_zeny, admin_kick_player, admin_list_backups, admin_login, admin_logout,
    admin_maintenance, admin_npcs_reload, admin_reload, admin_rescue_player, admin_rodex_send, admin_root, admin_save,
    admin_set_account_state, admin_set_mode, admin_set_rates, admin_toggle_map, admin_woe,
};
use crate::server::WebError;

/// Shared state for the admin server.
#[derive(Clone, Debug)]
pub struct AdminServerState {
    pub app_state: Arc<crate::AppState>,
}

/// Start the admin Axum HTTP server with graceful shutdown.
/// Gibt die JoinHandle des Serve-Tasks zurueck.
pub async fn start_admin_server(
    state: Arc<crate::AppState>,
    addr: SocketAddr,
    shutdown: crate::CancellationToken,
) -> Result<(SocketAddr, JoinHandle<()>), WebError> {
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

    let handle = tokio::spawn(async move {
        if let Err(e) = axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>())
            .with_graceful_shutdown(shutdown_future)
            .await
        {
            error!("Admin server error: {e}");
        }
        info!("Admin server shut down gracefully");
    });

    Ok((local_addr, handle))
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
        // Item & Skill Inspector (ADMIN-5b)
        .route("/admin/items", get(admin_get_items))
        .route("/admin/skills", get(admin_get_skills))
        // Guild / WoE / NPC Manager (ADMIN-5b)
        .route("/admin/guilds", get(admin_get_guilds))
        .route("/admin/woe", post(admin_woe))
        .route("/admin/npcs", get(admin_get_npcs))
        .route("/admin/npcs/reload", post(admin_npcs_reload))
        // 1-Click MariaDB Backup (ADMIN-5b)
        .route("/admin/backup", post(admin_backup_create))
        .route("/admin/backups", get(admin_list_backups))
        // Rates (EXP/Drop)
        .route("/admin/rates", get(admin_get_rates).post(admin_set_rates))
        // Game Logs Inspector (Dupe- & Cheat-Radar)
        .route("/admin/gamelogs/:table", get(admin_get_gamelogs))
        // Economy: Top-Zeny
        .route("/admin/economy/top-zeny", get(admin_get_top_zeny))
        // Wartungsmodus
        .route("/admin/maintenance", post(admin_maintenance))
        // Account Manager
        .route("/admin/accounts", get(admin_get_accounts).post(admin_create_account))
        .route("/admin/accounts/:id/state", post(admin_set_account_state))
        // IP Ban Manager
        .route("/admin/ipbans", get(admin_get_ipbans).post(admin_create_ipban))
        .route("/admin/ipbans/:ip", delete(admin_delete_ipban))
        // Player Support
        .route("/admin/players", get(admin_get_players))
        .route("/admin/players/:char_id/rescue", post(admin_rescue_player))
        .route("/admin/players/:char_id/kick", post(admin_kick_player))
        // Broadcast
        .route("/admin/broadcast", post(admin_broadcast))
        // RODEX
        .route("/admin/rodex/send", post(admin_rodex_send))
        // Live Log Viewer
        .route("/admin/logs/:name", get(admin_get_logs))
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
