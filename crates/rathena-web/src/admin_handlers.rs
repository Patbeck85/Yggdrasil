//! Admin panel HTTP handlers for rathena-web (port 8890).
//!
//! Endpoints (all under /admin/ plus GET / for the embedded UI):
//!   GET  /                -> embedded index.html (include_str!)
//!   POST /admin/login     -> session creation (group_id >= 99 required)
//!   POST /admin/logout    -> session removal
//!   GET  /admin/dashboard -> live status of 4 servers + counts
//!   GET  /admin/mode      -> current server mode
//!   POST /admin/mode      -> toggle PreRenewal <-> Renewal
//!   GET  /admin/maps      -> list all maps from db/map_index.txt
//!   POST /admin/maps/:name/toggle -> enable/disable a single map
//!   GET  /admin/mobs      -> searchable mob table (id, name, level, hp, exp)
//!   POST /admin/save      -> atomally write conf/import/server_mode.yml (tempfile + rename)
//!   POST /admin/reload    -> signal map server reload (best-effort HTTP notify)
//!
//! Zero unsafe_code, strict clippy, no unwrap/expect/panic in production.

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use tracing::{error, info, warn};

use crate::admin_auth::{extract_token, require_admin};
use crate::{admin_error, AdminResponseErr, AppState};

// ============================================================================
// Configuration model for conf/import/server_mode.yml
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerModeConfig {
    pub mode: String,
    pub maps: ServerModeMaps,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerModeMaps {
    pub mode: String,
    #[serde(default)]
    pub enabled_maps: Option<Vec<String>>,
    #[serde(default)]
    pub disabled_maps: Option<Vec<String>>,
}

impl Default for ServerModeConfig {
    fn default() -> Self {
        Self {
            mode: "Renewal".to_string(),
            maps: ServerModeMaps {
                mode: "All".to_string(),
                enabled_maps: None,
                disabled_maps: None,
            },
        }
    }
}

const SERVER_MODE_PATH: &str = "../../conf/import/server_mode.yml";

/// Load server_mode.yml from disk. Returns default if missing/invalid.
fn load_server_mode_config() -> ServerModeConfig {
    let content = match fs::read_to_string(SERVER_MODE_PATH) {
        Ok(c) => c,
        Err(_) => return ServerModeConfig::default(),
    };
    serde_yaml::from_str(&content).unwrap_or(ServerModeConfig::default())
}

/// Atomically write server_mode.yml (tempfile + rename).
fn write_server_mode_config_atomic(config: &ServerModeConfig) -> Result<(), String> {
    let yaml = serde_yaml::to_string(config).map_err(|e| e.to_string())?;
    let tmp_path = PathBuf::from(SERVER_MODE_PATH).with_extension("yml.tmp");
    fs::write(&tmp_path, &yaml).map_err(|e| e.to_string())?;
    fs::rename(&tmp_path, SERVER_MODE_PATH).map_err(|e| e.to_string())?;
    Ok(())
}

/// Sanitise a map name: only alphanumeric + underscore, no path traversal.
fn sanitize_map_name(name: &str) -> Option<String> {
    if name.is_empty() || name.len() > 64 {
        return None;
    }
    if name.contains("..") || name.contains('/') || name.contains('\\') {
        return None;
    }
    if !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return None;
    }
    Some(name.to_string())
}

// ============================================================================
// GET / — embedded UI (include_str!)
// ============================================================================

const ADMIN_HTML: &str = include_str!("admin_panel.html");

pub async fn admin_root() -> impl IntoResponse {
    (
        StatusCode::OK,
        [("content-type", "text/html; charset=utf-8")],
        ADMIN_HTML,
    )
}

// ============================================================================
// POST /admin/login
// ============================================================================

#[derive(Deserialize)]
pub struct LoginRequest {
    pub userid: String,
    pub password: String,
}

#[derive(Serialize)]
pub struct LoginResponse {
    pub token: String,
    pub account_id: u32,
}

pub async fn admin_login(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<LoginRequest>,
) -> Result<Response, AdminResponseErr> {
    // Validate credentials against MariaDB `login` table.
    let row: Option<(u32, i8)> =
        sqlx::query_as("SELECT `account_id`, `group_id` FROM `login` WHERE `userid` = ? AND `user_pass` = ? LIMIT 1")
            .bind(&payload.userid)
            .bind(&payload.password)
            .fetch_optional(&state.pool.inner)
            .await
            .map_err(|e| {
                error!("login db query failed: {e}");
                admin_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
            })?;

    let (account_id, group_id) = match row {
        Some((aid, gid)) => (aid, gid),
        None => return Err(admin_error(StatusCode::UNAUTHORIZED, "invalid userid or password")),
    };

    if group_id < 99 {
        return Err(admin_error(
            StatusCode::FORBIDDEN,
            "admin privileges required (group_id >= 99)",
        ));
    }

    // Create a separate admin session (NOT touching login.web_auth_token).
    let token = state.session_store.create_session(account_id);

    Ok(Json(LoginResponse { token, account_id }).into_response())
}

// ============================================================================
// POST /admin/logout
// ============================================================================

pub async fn admin_logout(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
) -> Result<Response, AdminResponseErr> {
    let token =
        extract_token(&headers).ok_or_else(|| admin_error(StatusCode::UNAUTHORIZED, "missing authentication token"))?;
    state.session_store.remove_session(&token);
    Ok(StatusCode::OK.into_response())
}

// ============================================================================
// GET /admin/dashboard
// ============================================================================

#[derive(Serialize)]
pub struct DashboardResponse {
    pub mode: String,
    pub map_count: usize,
    pub mob_count: usize,
    pub skill_count: usize,
    pub npc_count: usize,
    pub servers: Vec<ServerStatusInfo>,
}

#[derive(Serialize)]
pub struct ServerStatusInfo {
    pub name: String,
    pub host: String,
    pub port: u16,
    pub online: bool,
}

const SERVERS_TO_CHECK: &[(&str, &str, u16)] = &[
    ("Login", "127.0.0.1", 6902),
    ("Char", "127.0.0.1", 6123),
    ("Web", "127.0.0.1", 8888),
    ("Map", "127.0.0.1", 5123),
];

pub async fn admin_dashboard(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
) -> Result<Response, AdminResponseErr> {
    let _account_id = require_admin(&headers, &state).await?;

    let config = load_server_mode_config();
    let mode = config.mode;

    // Count maps from db/map_index.txt (ignore comment lines starting with //).
    let map_count = count_lines_in_file("../../db/map_index.txt");

    // Count mobs from the active layer (pre-re or re).
    let mob_layer = if mode == "PreRenewal" {
        "../../db/pre-re"
    } else {
        "../../db/re"
    };
    let mob_count = count_yaml_entries(format!("{mob_layer}/mob_db.yml").as_str());

    // Count skills from the active layer.
    let skill_layer = if mode == "PreRenewal" {
        "../../db/pre-re"
    } else {
        "../../db/re"
    };
    let skill_count = count_yaml_entries(format!("{skill_layer}/skill_db.yml").as_str());

    // NPC count: count .txt files in npc/ directory (rough estimate).
    let npc_count = count_files_in_dir("../../npc");

    // Check live status of all 4 servers via HTTP GET /healthz.
    let mut servers = Vec::with_capacity(SERVERS_TO_CHECK.len());
    for (name, host, port) in SERVERS_TO_CHECK.iter() {
        let online = check_healthz(host, *port).await;
        servers.push(ServerStatusInfo {
            name: (*name).to_string(),
            host: (*host).to_string(),
            port: *port,
            online,
        });
    }

    Ok(Json(DashboardResponse {
        mode,
        map_count,
        mob_count,
        skill_count,
        npc_count,
        servers,
    })
    .into_response())
}

/// Count non-comment, non-empty lines in a text file.
fn count_lines_in_file(path: &str) -> usize {
    let content = match fs::read_to_string(path) {
        Ok(c) => c,
        Err(_) => return 0,
    };
    content
        .lines()
        .filter(|l| {
            let t = l.trim();
            !t.is_empty() && !t.starts_with("//")
        })
        .count()
}

/// Count top-level entries in a YAML map file.
fn count_yaml_entries(path: &str) -> usize {
    let content = match fs::read_to_string(path) {
        Ok(c) => c,
        Err(_) => return 0,
    };
    let value: serde_yaml::Value = match serde_yaml::from_str(&content) {
        Ok(v) => v,
        Err(_) => return 0,
    };
    match value {
        serde_yaml::Value::Mapping(m) => m.len(),
        serde_yaml::Value::Sequence(s) => s.len(),
        _ => 0,
    }
}

/// Count files in a directory (rough NPC estimate).
fn count_files_in_dir(dir: &str) -> usize {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return 0,
    };
    entries.filter_map(|e| e.ok()).count()
}

/// Check if a server responds to GET /healthz with 200.
async fn check_healthz(host: &str, port: u16) -> bool {
    let url = format!("http://{host}:{port}/healthz");
    match reqwest_client_get(&url).await {
        Ok(status) => status == 200,
        Err(_) => false,
    }
}

/// Simple HTTP GET using tokio::net::TcpStream (no extra dependency like reqwest).
async fn reqwest_client_get(url: &str) -> Result<u16, String> {
    // Minimal HTTP/1.1 GET over TCP.
    let (host_port, path) = match url.strip_prefix("http://") {
        Some(stripped) => match stripped.split_once('/') {
            Some((host, path)) => (host.to_string(), format!("/{path}")),
            None => (stripped.to_string(), "/".to_string()),
        },
        None => return Err("invalid url".to_string()),
    };
    let stream = tokio::net::TcpStream::connect(host_port.as_str())
        .await
        .map_err(|e| e.to_string())?;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let request = format!(
        "GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n",
        host = host_port,
    );
    let (mut rd, mut wr) = stream.into_split();
    wr.write_all(request.as_bytes()).await.map_err(|e| e.to_string())?;
    let mut buf = Vec::new();
    rd.read_to_end(&mut buf).await.map_err(|e| e.to_string())?;
    let response = String::from_utf8_lossy(&buf);
    let status_line = response.lines().next().unwrap_or("HTTP/1.1 000");
    let code: u16 = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    Ok(code)
}

// ============================================================================
// GET /admin/mode
// ============================================================================

#[derive(Serialize)]
pub struct ModeResponse {
    pub mode: String,
}

pub async fn admin_get_mode(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
) -> Result<Response, AdminResponseErr> {
    let _account_id = require_admin(&headers, &state).await?;
    let config = load_server_mode_config();
    Ok(Json(ModeResponse { mode: config.mode }).into_response())
}

// ============================================================================
// POST /admin/mode
// ============================================================================

#[derive(Deserialize)]
pub struct ModeRequest {
    pub mode: String,
}

pub async fn admin_set_mode(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Json(payload): Json<ModeRequest>,
) -> Result<Response, AdminResponseErr> {
    let _account_id = require_admin(&headers, &state).await?;

    let mode = payload.mode.trim();
    if mode != "PreRenewal" && mode != "Renewal" {
        return Err(admin_error(
            StatusCode::BAD_REQUEST,
            "mode must be 'PreRenewal' or 'Renewal'",
        ));
    }

    let mut config = load_server_mode_config();
    config.mode = mode.to_string();
    write_server_mode_config_atomic(&config).map_err(|e| {
        admin_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("failed to write config: {e}"),
        )
    })?;

    info!("Server mode switched to {mode}");
    Ok(Json(json!({ "status": "ok", "mode": mode })).into_response())
}

// ============================================================================
// GET /admin/maps
// ============================================================================

#[derive(Serialize)]
pub struct MapsResponse {
    pub maps: Vec<MapEntry>,
}

#[derive(Serialize)]
pub struct MapEntry {
    pub name: String,
    pub enabled: bool,
}

pub async fn admin_get_maps(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
) -> Result<Response, AdminResponseErr> {
    let _account_id = require_admin(&headers, &state).await?;

    let config = load_server_mode_config();
    let disabled: HashMap<&str, bool> = config
        .maps
        .disabled_maps
        .as_deref()
        .unwrap_or(&[])
        .iter()
        .map(|m| (m.as_str(), true))
        .collect();

    // Read all maps from db/map_index.txt.
    let content = match fs::read_to_string("../../db/map_index.txt") {
        Ok(c) => c,
        Err(e) => {
            return Err(admin_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("cannot read map_index: {e}"),
            ))
        }
    };

    let maps: Vec<MapEntry> = content
        .lines()
        .filter(|l| {
            let t = l.trim();
            !t.is_empty() && !t.starts_with("//")
        })
        .map(|l| {
            // Format: mapname<tab>index or just mapname
            let name = l.split('\t').next().unwrap_or(l).trim().to_string();
            let enabled = !disabled.contains_key(name.as_str());
            MapEntry { name, enabled }
        })
        .collect();

    Ok(Json(MapsResponse { maps }).into_response())
}

// ============================================================================
// POST /admin/maps/:name/toggle
// ============================================================================

#[derive(Deserialize)]
pub struct ToggleMapRequest {
    pub enabled: bool,
}

pub async fn admin_toggle_map(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path(mapname): Path<String>,
    Json(payload): Json<ToggleMapRequest>,
) -> Result<Response, AdminResponseErr> {
    let _account_id = require_admin(&headers, &state).await?;

    let safe_name =
        sanitize_map_name(&mapname).ok_or_else(|| admin_error(StatusCode::BAD_REQUEST, "invalid map name"))?;

    let mut config = load_server_mode_config();

    // Ensure maps.mode is "List" when individual maps are toggled.
    if config.maps.mode != "List" {
        config.maps.mode = "List".to_string();
        config.maps.enabled_maps = None;
    }

    match payload.enabled {
        true => {
            // Add to enabled, remove from disabled.
            if let Some(ref mut disabled) = config.maps.disabled_maps {
                disabled.retain(|m| m != &safe_name);
            }
            if let Some(ref mut enabled) = config.maps.enabled_maps {
                if !enabled.contains(&safe_name) {
                    enabled.push(safe_name.clone());
                }
            } else {
                config.maps.enabled_maps = Some(vec![safe_name.clone()]);
            }
        }
        false => {
            // Add to disabled, remove from enabled.
            if let Some(ref mut enabled) = config.maps.enabled_maps {
                enabled.retain(|m| m != &safe_name);
            }
            if let Some(ref mut disabled) = config.maps.disabled_maps {
                if !disabled.contains(&safe_name) {
                    disabled.push(safe_name.clone());
                }
            } else {
                config.maps.disabled_maps = Some(vec![safe_name.clone()]);
            }
        }
    }

    write_server_mode_config_atomic(&config).map_err(|e| {
        admin_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("failed to write config: {e}"),
        )
    })?;

    Ok(Json(json!({ "status": "ok", "map": safe_name, "enabled": payload.enabled })).into_response())
}

// ============================================================================
// GET /admin/mobs
// ============================================================================

#[derive(Serialize)]
pub struct MobsResponse {
    pub mobs: Vec<MobEntry>,
}

#[derive(Serialize)]
pub struct MobEntry {
    pub id: u32,
    pub name: String,
    pub level: u32,
    pub hp: u32,
    pub exp: u32,
}

pub async fn admin_get_mobs(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
) -> Result<Response, AdminResponseErr> {
    let _account_id = require_admin(&headers, &state).await?;

    let config = load_server_mode_config();
    let layer = if config.mode == "PreRenewal" {
        "db/pre-re"
    } else {
        "db/re"
    };
    let path = format!("{layer}/mob_db.yml");

    let content = match fs::read_to_string(&path) {
        Ok(c) => c,
        Err(_) => return Ok(Json(MobsResponse { mobs: Vec::new() }).into_response()),
    };

    let value: serde_yaml::Value = match serde_yaml::from_str(&content) {
        Ok(v) => v,
        Err(_) => return Ok(Json(MobsResponse { mobs: Vec::new() }).into_response()),
    };

    let mut mobs: Vec<MobEntry> = Vec::new();

    if let serde_yaml::Value::Mapping(map) = value {
        for (id_key, data) in map {
            let id_str = id_key.as_str().unwrap_or("");
            let id: u32 = id_str.parse().unwrap_or(0);
            if id == 0 {
                continue;
            }

            let name = data
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown")
                .to_string();
            let level_u64 = data.get("level").and_then(|v| v.as_u64()).unwrap_or(1);
            let hp_u64 = data.get("hp").and_then(|v| v.as_u64()).unwrap_or(100);
            let exp_u64 = data.get("exp").and_then(|v| v.as_u64()).unwrap_or(0);
            let level = u32::try_from(level_u64).unwrap_or(1);
            let hp = u32::try_from(hp_u64).unwrap_or(100);
            let exp = u32::try_from(exp_u64).unwrap_or(0);

            mobs.push(MobEntry {
                id,
                name,
                level,
                hp,
                exp,
            });
        }
    }

    mobs.sort_by_key(|m| m.id);

    Ok(Json(MobsResponse { mobs }).into_response())
}

// ============================================================================
// POST /admin/save
// ============================================================================

#[derive(Serialize)]
pub struct SaveResponse {
    pub status: String,
    pub path: String,
}

pub async fn admin_save(headers: HeaderMap, State(state): State<Arc<AppState>>) -> Result<Response, AdminResponseErr> {
    let _account_id = require_admin(&headers, &state).await?;

    let config = load_server_mode_config();
    write_server_mode_config_atomic(&config)
        .map_err(|e| admin_error(StatusCode::INTERNAL_SERVER_ERROR, format!("failed to save config: {e}")))?;

    info!("server_mode.yml saved atomically");
    Ok(Json(SaveResponse {
        status: "saved".to_string(),
        path: SERVER_MODE_PATH.to_string(),
    })
    .into_response())
}

// ============================================================================
// POST /admin/reload
// ============================================================================

#[derive(Serialize)]
pub struct ReloadResponse {
    pub status: String,
    pub message: String,
}

pub async fn admin_reload(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
) -> Result<Response, AdminResponseErr> {
    let _account_id = require_admin(&headers, &state).await?;

    // Ensure config is saved before reload.
    let config = load_server_mode_config();
    write_server_mode_config_atomic(&config).map_err(|e| {
        admin_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("failed to save config before reload: {e}"),
        )
    })?;

    // Notify map server via HTTP POST to its reload hook (best-effort).
    // rathena-map exposes a /__admin_reload endpoint on a separate admin port
    // (or the same health port). We try 127.0.0.1:5123/__admin_reload.
    let reload_notified = notify_map_server_reload().await;

    if reload_notified {
        info!("Map server reload notified successfully");
        Ok(Json(ReloadResponse {
            status: "reloaded".to_string(),
            message: "server_mode.yml saved and map server reload notified.".to_string(),
        })
        .into_response())
    } else {
        warn!("Map server reload notification failed (server may not be running or lacks /__admin_reload hook)");
        Ok(Json(ReloadResponse {
            status: "saved".to_string(),
            message: "server_mode.yml saved. Map server reload not notified — restart rathena-map manually."
                .to_string(),
        })
        .into_response())
    }
}

/// Notify the map server to reload (best-effort HTTP POST).
async fn notify_map_server_reload() -> bool {
    let url = "http://127.0.0.1:5123/__admin_reload";
    match reqwest_client_post(url, b"").await {
        Ok(status) => status == 200 || status == 202,
        Err(_) => false,
    }
}

/// Simple HTTP POST using tokio::net::TcpStream.
async fn reqwest_client_post(url: &str, body: &[u8]) -> Result<u16, String> {
    let (host_port, path) = match url.strip_prefix("http://") {
        Some(stripped) => match stripped.split_once('/') {
            Some((host, path)) => (host.to_string(), format!("/{path}")),
            None => (stripped.to_string(), "/".to_string()),
        },
        None => return Err("invalid url".to_string()),
    };
    let stream = tokio::net::TcpStream::connect(host_port.as_str())
        .await
        .map_err(|e| e.to_string())?;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let request = format!(
        "POST {path} HTTP/1.1\r\nHost: {host}\r\nContent-Length: {len}\r\nConnection: close\r\n\r\n",
        host = host_port,
        len = body.len(),
    );
    let (mut rd, mut wr) = stream.into_split();
    wr.write_all(request.as_bytes()).await.map_err(|e| e.to_string())?;
    wr.write_all(body).await.map_err(|e| e.to_string())?;
    let mut buf = Vec::new();
    rd.read_to_end(&mut buf).await.map_err(|e| e.to_string())?;
    let response = String::from_utf8_lossy(&buf);
    let status_line = response.lines().next().unwrap_or("HTTP/1.1 000");
    let code: u16 = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    Ok(code)
}

// ============================================================================
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sanitize_map_name_valid() {
        assert_eq!(sanitize_map_name("prontera"), Some("prontera".to_string()));
        assert_eq!(sanitize_map_name("alb_ship"), Some("alb_ship".to_string()));
    }

    #[test]
    fn test_sanitize_map_name_invalid() {
        assert!(sanitize_map_name("").is_none());
        assert!(sanitize_map_name("../etc/passwd").is_none());
        assert!(sanitize_map_name("foo/bar").is_none());
        assert!(sanitize_map_name("foo\\bar").is_none());
        assert!(sanitize_map_name("foo;rm -rf /").is_none());
    }

    #[test]
    fn test_default_config() {
        let c = ServerModeConfig::default();
        assert_eq!(c.mode, "Renewal");
        assert_eq!(c.maps.mode, "All");
    }
}
