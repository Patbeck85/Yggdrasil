//! Admin panel HTTP handlers for rathena-web (port 8890).
//!
//! Endpoints (all under /admin/ plus GET / for the embedded UI):
//!   GET  /                -> embedded index.html (include_str!)
//!   POST /admin/login     -> session creation (group_id >= 99 required, IP rate-limit)
//!   POST /admin/logout    -> session removal
//!   GET  /admin/dashboard -> live status of 4 servers + counts + pending_reload flag
//!   GET  /admin/mode      -> current server mode
//!   POST /admin/mode      -> toggle PreRenewal <-> Renewal (confirm dialog on UI)
//!   GET  /admin/maps      -> list all maps from db/map_index.txt
//!   POST /admin/maps/:name/toggle -> enable/disable a single map (blacklist/whitelist)
//!   GET  /admin/mobs      -> searchable mob table (id, name, level, hp, exp)
//!   POST /admin/maintenance -> maintenance mode on/off (writes login_maintenance.yml + hook to login:6902)
//!   POST /admin/save      -> atomically write conf/import/server_mode.yml (tempfile + rename, .bak backup)
//!   POST /admin/reload    -> signal map server reload (best-effort HTTP notify)
//!
//! Zero unsafe_code, strict clippy, no unwrap/expect/panic in production.
//! subltle::ConstantTimeEq for session-token comparison.
//! logs/admin_audit.log for every write action (Wer, Wann, Was).

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tracing::{error, info, warn};

use crate::admin_auth::{extract_token, require_admin};
use crate::{admin_error, AdminResponseErr, AppState};
use rathena_common::server_mode::{MapFilterMode, MaintenanceConfig, ServerConfig, ServerMode};

// ============================================================================
// Configuration model for conf/import/server_mode.yml (single source of truth)
// ============================================================================

const SERVER_MODE_PATH: &str = "../../conf/import/server_mode.yml";
const LOGIN_MAINTENANCE_PATH: &str = "../../conf/import/login_maintenance.yml";

/// Load server_mode.yml from disk. Returns default if missing/invalid.
fn load_server_mode_config() -> ServerConfig {
    match ServerConfig::load(PathBuf::from(SERVER_MODE_PATH)) {
        Ok(c) => c,
        Err(e) => {
            warn!("Could not load server_mode.yml ({}), using defaults", e);
            ServerConfig::default()
        }
    }
}

/// Atomically write server_mode.yml (tempfile + rename) with a .bak backup
/// created before every overwrite.
fn write_server_mode_config_atomic(config: &ServerConfig) -> Result<(), String> {
    let yaml = serde_yaml::to_string(config).map_err(|e| e.to_string())?;

    let mode_path = PathBuf::from(SERVER_MODE_PATH);

    // 1. Create .bak backup before overwriting (if the file exists).
    if mode_path.exists() {
        let content = fs::read_to_string(&mode_path).map_err(|e| e.to_string())?;
        let bak_path = mode_path.with_extension("yml.bak");
        fs::write(&bak_path, &content).map_err(|e| e.to_string())?;
    }

    // 2. Write temp file, then rename atomically.
    let tmp_path = mode_path.with_extension("yml.tmp");
    fs::write(&tmp_path, &yaml).map_err(|e| e.to_string())?;
    fs::rename(&tmp_path, &mode_path).map_err(|e| e.to_string())?;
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
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return None;
    }
    Some(name.to_string())
}

/// Read all map names from db/map_index.txt (ignore comment lines starting with //).
fn read_master_map_names() -> Vec<String> {
    let content = match fs::read_to_string("../../db/map_index.txt") {
        Ok(c) => c,
        Err(_) => return Vec::new(),
    };
    content
        .lines()
        .filter(|l| {
            let t = l.trim();
            !t.is_empty() && !t.starts_with("//")
        })
        .map(|l| l.split('\t').next().unwrap_or(l).trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

// ============================================================================
// Security: IP rate limiter for POST /admin/login
// ============================================================================

/// Per-IP login failure state.
#[derive(Debug, Clone, Default)]
struct IpLoginState {
    fail_count: u32,
    lockout_until: u64, // Unix epoch seconds; 0 = no lockout
}

/// IP-based rate limiter: after 5 failed attempts -> 5 minute lockout (HTTP 429).
#[derive(Debug, Default)]
pub struct LoginRateLimiter {
    states: HashMap<String, IpLoginState>,
}

const LOGIN_MAX_ATTEMPTS: u32 = 5;
const LOGIN_LOCKOUT_SECS: u64 = 5 * 60; // 5 minutes

impl LoginRateLimiter {
    /// Returns `true` if the IP is allowed to attempt a login now.
    pub fn is_allowed(&mut self, ip: &str) -> bool {
        let now = now_secs();
        let state = self.states.entry(ip.to_string()).or_default();
        if state.lockout_until > 0 && now < state.lockout_until {
            return false;
        }
        // Lockout expired -> reset.
        if state.lockout_until > 0 && now >= state.lockout_until {
            state.fail_count = 0;
            state.lockout_until = 0;
        }
        true
    }

    /// Record a successful login for the IP (resets the counter).
    pub fn record_success(&mut self, ip: &str) {
        if let Some(state) = self.states.get_mut(ip) {
            state.fail_count = 0;
            state.lockout_until = 0;
        }
    }

    /// Record a failed login for the IP. Returns `true` if the IP is now locked out.
    pub fn record_failure(&mut self, ip: &str) -> bool {
        let now = now_secs();
        let state = self.states.entry(ip.to_string()).or_default();
        state.fail_count = state.fail_count.saturating_add(1);
        if state.fail_count >= LOGIN_MAX_ATTEMPTS {
            state.lockout_until = now.saturating_add(LOGIN_LOCKOUT_SECS);
            return true;
        }
        false
    }
}

// ============================================================================
// Security: audit log file (no SQL table)
// ============================================================================

const AUDIT_LOG_PATH: &str = "logs/admin_audit.log";

/// Append one audit-log line: `timestamp | account_id | ip | ACTION | details`.
pub fn audit_log(account_id: Option<u32>, ip: &str, action: &str, details: impl Into<String>) {
    let ts = now_iso8601();
    let account = account_id.map(|a| a.to_string()).unwrap_or_else(|| "-".to_string());
    let details = details.into();
    let line = format!("{} | account_id={} | ip={} | ACTION={} | {}\n", ts, account, ip, action, details);
    let _ = OpenOptions::new()
        .create(true)
        .append(true)
        .open(AUDIT_LOG_PATH)
        .and_then(|mut f| f.write_all(line.as_bytes()));
}

// ============================================================================
// Helpers
// ============================================================================

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn now_iso8601() -> String {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => {
            let secs = d.as_secs();
            // Simple ISO-8601 without external chrono dependency in this module.
            format!("{}s", secs)
        }
        Err(_) => "unknown".to_string(),
    }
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
// POST /admin/login  (rate-limited, constant-time token handling)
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
    headers: HeaderMap,
    Json(payload): Json<LoginRequest>,
) -> Result<Response, AdminResponseErr> {
    // Client IP for rate limiting + audit log.
    let client_ip = headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').next().map(|s| s.trim().to_string()))
        .unwrap_or_else(|| "unknown".to_string());

    // 1. IP rate limit check (before any DB work).
    {
        let mut limiter = state.rate_limiter.lock().await;
        if !limiter.is_allowed(&client_ip) {
            warn!("Login rate limit exceeded for IP {}", client_ip);
            audit_log(None, &client_ip, "login_rate_limited", "429 too many attempts");
            return Err(admin_error(
                StatusCode::TOO_MANY_REQUESTS,
                "too many failed login attempts, try again later",
            ));
        }
    }

    // 2. Validate credentials against MariaDB `login` table.
    let row: Option<(u32, i8)> = sqlx::query_as("SELECT `account_id`, `group_id` FROM `login` WHERE `userid` = ? AND `user_pass` = ? LIMIT 1")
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
        None => {
            // Record failure und sofort 429 bei Lockout (5. Versuch).
            let mut limiter = state.rate_limiter.lock().await;
            let locked = limiter.record_failure(&client_ip);
            drop(limiter);
            if locked {
                audit_log(None, &client_ip, "login_locked", "5 failures -> 5 min lockout");
                return Err(admin_error(
                    StatusCode::TOO_MANY_REQUESTS,
                    "too many failed login attempts, try again later",
                ));
            }
            audit_log(None, &client_ip, "login_failed", "invalid userid or password");
            return Err(admin_error(StatusCode::UNAUTHORIZED, "invalid userid or password"));
        }
    };

    if group_id < 99 {
        {
            let mut limiter = state.rate_limiter.lock().await;
            let _ = limiter.record_failure(&client_ip);
        }
        audit_log(Some(account_id), &client_ip, "login_forbidden", "group_id < 99");
        return Err(admin_error(
            StatusCode::FORBIDDEN,
            "admin privileges required (group_id >= 99)",
        ));
    }

    // Success -> reset rate limiter, create session.
    {
        let mut limiter = state.rate_limiter.lock().await;
        limiter.record_success(&client_ip);
    }

    // Create a separate admin session (NOT touching login.web_auth_token).
    let token = state.session_store.create_session(account_id);

    audit_log(Some(account_id), &client_ip, "login_ok", "admin session created");
    Ok(Json(LoginResponse { token, account_id }).into_response())
}

// ============================================================================
// POST /admin/logout
// ============================================================================

pub async fn admin_logout(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
) -> Result<Response, AdminResponseErr> {
    let token = extract_token(&headers)
        .ok_or_else(|| admin_error(StatusCode::UNAUTHORIZED, "missing authentication token"))?;
    let account_id = require_admin(&headers, &state).await?;
    state.session_store.remove_session(&token);
    audit_log(Some(account_id), &client_ip_from_headers(&headers), "logout", "session removed");
    Ok(StatusCode::OK.into_response())
}

fn client_ip_from_headers(headers: &HeaderMap) -> String {
    headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').next().map(|s| s.trim().to_string()))
        .unwrap_or_else(|| "unknown".to_string())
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
    pub pending_reload: bool,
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
    let mode = config.mode.to_string();

    let map_count = count_lines_in_file("../../db/map_index.txt");

    let mob_layer = if config.mode == ServerMode::PreRenewal {
        "../../db/pre-re"
    } else {
        "../../db/re"
    };
    let mob_count = count_yaml_entries(&format!("{mob_layer}/mob_db.yml"));

    let skill_layer = if config.mode == ServerMode::PreRenewal {
        "../../db/pre-re"
    } else {
        "../../db/re"
    };
    let skill_count = count_yaml_entries(&format!("{skill_layer}/skill_db.yml"));

    let npc_count = count_files_in_dir("../../npc");

    let pending_reload = state.pending_reload.load(Ordering::Acquire);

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
        pending_reload,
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
    Ok(Json(ModeResponse { mode: config.mode.to_string() }).into_response())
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
    let account_id = require_admin(&headers, &state).await?;

    let mode = payload.mode.trim();
    if mode != "PreRenewal" && mode != "Renewal" {
        return Err(admin_error(
            StatusCode::BAD_REQUEST,
            "mode must be 'PreRenewal' or 'Renewal'",
        ));
    }

    let mut config = load_server_mode_config();
    config.mode = mode.parse().unwrap_or(ServerMode::Renewal);
    write_server_mode_config_atomic(&config).map_err(|e| {
        admin_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("failed to write config: {e}"),
        )
    })?;

    // Mark pending reload so the UI shows the yellow banner.
    state.pending_reload.store(true, Ordering::Release);

    info!("Server mode switched to {mode} by account_id={account_id}");
    audit_log(
        Some(account_id),
        &client_ip_from_headers(&headers),
        "set_mode",
        format!("mode={mode}"),
    );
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
    State(_state): State<Arc<AppState>>,
) -> Result<Response, AdminResponseErr> {
    let _ = require_admin(&headers, &_state).await?;

    let config = load_server_mode_config();
    let all_maps = read_master_map_names();

    // Compute the active set according to the filter mode.
    let active: Vec<String> = config.resolve_active_maps(&all_maps);

    let active_set: HashMap<&str, bool> = active.iter().map(|m| (m.as_str(), true)).collect();

    let maps: Vec<MapEntry> = all_maps
        .iter()
        .map(|name| MapEntry {
            name: name.clone(),
            enabled: active_set.contains_key(name.as_str()),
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
    let account_id = require_admin(&headers, &state).await?;

    let safe_name = sanitize_map_name(&mapname)
        .ok_or_else(|| admin_error(StatusCode::BAD_REQUEST, "invalid map name"))?;

    // Validate map name against db/map_index.txt -> unknown = 400.
    let all_maps = read_master_map_names();
    if !all_maps.iter().any(|m| m == &safe_name) {
        return Err(admin_error(
            StatusCode::BAD_REQUEST,
            format!("map '{safe_name}' not found in db/map_index.txt"),
        ));
    }

    let mut config = load_server_mode_config();

    match payload.enabled {
        true => {
            // Enable: remove from blacklist (AllExcept), add to whitelist (Only).
            match config.maps.mode {
                MapFilterMode::AllExcept => {
                    config.maps.disabled_maps.retain(|m| m != &safe_name);
                }
                MapFilterMode::Only => {
                    if !config.maps.enabled_maps.contains(&safe_name) {
                        config.maps.enabled_maps.push(safe_name.clone());
                    }
                }
                MapFilterMode::All => {
                    // Switch to whitelist with this single map enabled.
                    config.maps.mode = MapFilterMode::Only;
                    config.maps.enabled_maps = vec![safe_name.clone()];
                }
            }
        }
        false => {
            // Disable: use blacklist (AllExcept) so ALL other maps stay active.
            match config.maps.mode {
                MapFilterMode::AllExcept => {
                    if !config.maps.disabled_maps.contains(&safe_name) {
                        config.maps.disabled_maps.push(safe_name.clone());
                    }
                }
                MapFilterMode::Only => {
                    config.maps.enabled_maps.retain(|m| m != &safe_name);
                    if config.maps.enabled_maps.is_empty() {
                        // No whitelist left -> fall back to blacklist with just this map.
                        config.maps.mode = MapFilterMode::AllExcept;
                        config.maps.disabled_maps = vec![safe_name.clone()];
                    }
                }
                MapFilterMode::All => {
                    config.maps.mode = MapFilterMode::AllExcept;
                    config.maps.disabled_maps = vec![safe_name.clone()];
                }
            }
        }
    }

    write_server_mode_config_atomic(&config).map_err(|e| {
        admin_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("failed to write config: {e}"),
        )
    })?;

    state.pending_reload.store(true, Ordering::Release);

    info!("Map {safe_name} enabled={} by account_id={account_id}", payload.enabled);
    audit_log(
        Some(account_id),
        &client_ip_from_headers(&headers),
        "toggle_map",
        format!("map={safe_name} enabled={}", payload.enabled),
    );
    Ok(Json(json!({ "status": "ok", "map": safe_name, "enabled": payload.enabled })).into_response())
}

// ============================================================================
// POST /admin/maintenance  (Wartungsmodus)
// ============================================================================

#[derive(Deserialize)]
pub struct MaintenanceRequest {
    pub enabled: bool,
}

#[derive(Serialize)]
pub struct MaintenanceResponse {
    pub status: String,
    pub enabled: bool,
}

/// Set the maintenance flag: writes conf/import/login_maintenance.yml and
/// notifies the login server (127.0.0.1:6902 /__admin/maintenance) best-effort.
pub async fn admin_maintenance(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Json(payload): Json<MaintenanceRequest>,
) -> Result<Response, AdminResponseErr> {
    let account_id = require_admin(&headers, &state).await?;

    let maintenance = MaintenanceConfig {
        enabled: payload.enabled,
        min_group_id: 99,
        set_at: now_secs(),
        set_by: account_id,
    };

    let yaml = serde_yaml::to_string(&maintenance).map_err(|e| {
        admin_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("failed to serialise maintenance config: {e}"),
        )
    })?;

    let path = PathBuf::from(LOGIN_MAINTENANCE_PATH);
    let tmp = path.with_extension("yml.tmp");
    fs::write(&tmp, &yaml).map_err(|e| {
        admin_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("failed to write maintenance config: {e}"),
        )
    })?;
    fs::rename(&tmp, &path).map_err(|e| {
        admin_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("failed to rename maintenance config: {e}"),
        )
    })?;

    // Notify login server via internal hook (best-effort).
    let _notify = notify_login_maintenance(payload.enabled).await;

    state.pending_reload.store(true, Ordering::Release);

    info!(
        "Maintenance mode {} by account_id={account_id}",
        if payload.enabled { "enabled" } else { "disabled" }
    );
    audit_log(
        Some(account_id),
        &client_ip_from_headers(&headers),
        "maintenance",
        format!("enabled={}", payload.enabled),
    );

    Ok(Json(MaintenanceResponse {
        status: "ok".to_string(),
        enabled: payload.enabled,
    })
    .into_response())
}

/// Notify the login server to (de)activate maintenance mode (best-effort HTTP POST).
async fn notify_login_maintenance(enabled: bool) -> bool {
    let body = serde_json::to_string(&json!({ "enabled": enabled })).unwrap_or_default();
    match reqwest_client_post("http://127.0.0.1:6902/__admin/maintenance", body.as_bytes()).await {
        Ok(status) => status == 200 || status == 202,
        Err(_) => false,
    }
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
    State(_state): State<Arc<AppState>>,
) -> Result<Response, AdminResponseErr> {
    let _ = require_admin(&headers, &_state).await?;

    let config = load_server_mode_config();
    let layer = if config.mode == ServerMode::PreRenewal {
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

pub async fn admin_save(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
) -> Result<Response, AdminResponseErr> {
    let account_id = require_admin(&headers, &state).await?;

    let config = load_server_mode_config();
    write_server_mode_config_atomic(&config)
        .map_err(|e| admin_error(StatusCode::INTERNAL_SERVER_ERROR, format!("failed to save config: {e}")))?;

    state.pending_reload.store(true, Ordering::Release);

    info!("server_mode.yml saved atomically by account_id={account_id}");
    audit_log(Some(account_id), &client_ip_from_headers(&headers), "save", "server_mode.yml written");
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
    let account_id = require_admin(&headers, &state).await?;

    // Ensure config is saved before reload.
    let config = load_server_mode_config();
    write_server_mode_config_atomic(&config).map_err(|e| {
        admin_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("failed to save config before reload: {e}"),
        )
    })?;

    // Notify map server via HTTP POST to its reload hook (best-effort).
    let reload_notified = notify_map_server_reload().await;

    if reload_notified {
        state.pending_reload.store(false, Ordering::Release);
        info!("Map server reload notified by account_id={account_id}");
        audit_log(Some(account_id), &client_ip_from_headers(&headers), "reload", "map server reload notified");
        Ok(Json(ReloadResponse {
            status: "reloaded".to_string(),
            message: "server_mode.yml saved and map server reload notified.".to_string(),
        })
        .into_response())
    } else {
        warn!("Map server reload notification failed (server may not be running or lacks /__admin_reload hook)");
        audit_log(Some(account_id), &client_ip_from_headers(&headers), "reload", "map server reload NOT notified");
        Ok(Json(ReloadResponse {
            status: "saved".to_string(),
            message: "server_mode.yml saved. Map server reload not notified — restart rathena-map manually.".to_string(),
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
// Tests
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
        assert!(sanitize_map_name("foo\\\\bar").is_none());
        assert!(sanitize_map_name("foo;rm -rf /").is_none());
    }

    #[test]
    fn test_rate_limiter_lockout_after_5_failures() {
        let mut limiter = LoginRateLimiter::default();
        let ip = "10.0.0.1";
        for _ in 0..4 {
            assert!(limiter.is_allowed(ip));
            let _ = limiter.record_failure(ip);
        }
        // 5th failure triggers lockout.
        assert!(limiter.is_allowed(ip));
        assert!(limiter.record_failure(ip));
        // Now locked out.
        assert!(!limiter.is_allowed(ip));
        // Success resets.
        limiter.record_success(ip);
        assert!(limiter.is_allowed(ip));
    }

    #[test]
    fn test_default_config() {
        let c = ServerConfig::default();
        assert_eq!(c.mode, ServerMode::PreRenewal);
    }
}
