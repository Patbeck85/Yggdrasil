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

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use rathena_login::password::{hash_password, is_argon2id_hash, verify_password};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{Column, Row};
use std::collections::{HashMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::net::Ipv4Addr;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tracing::{debug, error, info, warn};
use uuid::Uuid;

use crate::admin_auth::{extract_token, require_admin};
use crate::{admin_error, AdminResponseErr, AppState};
use rathena_common::battle_conf::{write_atomic, BattleRates};
use rathena_common::server_mode::{MaintenanceConfig, MapFilterMode, ServerConfig, ServerMode};

// ============================================================================
// Configuration model for conf/import/server_mode.yml (single source of truth)
// ============================================================================

const SERVER_MODE_DIR: &str = "../../conf";
const LOGIN_MAINTENANCE_PATH: &str = "../../conf/import/login_maintenance.yml";
const BATTLE_CONF_PATH: &str = "../../conf/import/battle_conf.txt";

/// Load server_mode.yml from disk. Returns default if missing/invalid.
fn load_server_mode_config() -> ServerConfig {
    match ServerConfig::load(PathBuf::from(SERVER_MODE_DIR)) {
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

    let mode_path = PathBuf::from(SERVER_MODE_DIR).join("import").join("server_mode.yml");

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
    if !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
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
    let line = format!(
        "{} | account_id={} | ip={} | ACTION={} | {}\n",
        ts, account, ip, action, details
    );
    let _ = OpenOptions::new()
        .create(true)
        .append(true)
        .open(AUDIT_LOG_PATH)
        .and_then(|mut f| f.write_all(line.as_bytes()));
}

/// Append one audit-log line with an explicit correlation ID for request tracing.
/// Used for every state-changing GM action (kick, broadcast, rates, mode, account
/// state, IP ban, item/player intervention, backup, maintenance, save, reload).
pub fn audit_log_with_cid(
    account_id: Option<u32>,
    ip: &str,
    action: &str,
    details: impl Into<String>,
    correlation_id: &str,
) {
    let ts = now_iso8601();
    let account = account_id.map(|a| a.to_string()).unwrap_or_else(|| "-".to_string());
    let details = details.into();
    let line = format!(
        "{} | account_id={} | ip={} | ACTION={} | correlation_id={} | {}\n",
        ts, account, ip, action, correlation_id, details
    );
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
    let body = axum::body::Body::from(ADMIN_HTML);
    (StatusCode::OK, [("content-type", "text/html; charset=utf-8")], body)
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

    // 2. Load account by userid (not password compare in SQL — Argon2id hashes can't be compared directly).
    let row: Option<(u32, String, i16)> =
        sqlx::query_as("SELECT `account_id`, `user_pass`, `group_id` FROM `login` WHERE `userid` = ? LIMIT 1")
            .bind(&payload.userid)
            .fetch_optional(&state.pool.inner)
            .await
            .map_err(|e| {
                error!("login db query failed: {e}");
                admin_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
            })?;

    let (account_id, stored_pass, group_id) = match row {
        Some((aid, pass, gid)) => (aid, pass, gid),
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

    // 3. Verify password with Argon2id (supports Legacy MD5/Plaintext migration).
    let password_result = verify_password(&stored_pass, &payload.password);
    let (password_ok, needs_rehash) = match password_result {
        Some(true) => {
            // Passwort korrekt. Prüfe ob Re-Hashing nötig (Legacy MD5/Klartext -> Argon2id).
            let needs_rehash = !is_argon2id_hash(&stored_pass);
            (true, needs_rehash)
        }
        Some(false) => (false, false), // wirklich falsches Passwort
        None => (false, false),        // nicht verifizierbar
    };

    if !password_ok {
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

    // 4. Legacy migration: re-hash to Argon2id on first successful login.
    if needs_rehash {
        match hash_password(&payload.password) {
            Ok(new_hash) => {
                let _ = sqlx::query("UPDATE `login` SET `user_pass` = ? WHERE `account_id` = ?")
                    .bind(&new_hash)
                    .bind(account_id)
                    .execute(&state.pool.inner)
                    .await;
                debug!(
                    "Account {} password migrated to Argon2id via web admin login",
                    account_id
                );
            }
            Err(e) => {
                warn!(
                    "Failed to Argon2id-hash password for web admin account {}: {}",
                    account_id, e
                );
            }
        }
    }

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

    let correlation_id = Uuid::new_v4().to_string();
    audit_log_with_cid(
        Some(account_id),
        &client_ip,
        "login_ok",
        "admin session created",
        &correlation_id,
    );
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
    let account_id = require_admin(&headers, &state).await?;
    let correlation_id = Uuid::new_v4().to_string();
    state.session_store.remove_session(&token);
    audit_log_with_cid(
        Some(account_id),
        &client_ip_from_headers(&headers),
        "logout",
        "session removed",
        &correlation_id,
    );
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
    match tokio::time::timeout(std::time::Duration::from_secs(2), reqwest_client_get(&url)).await {
        Ok(Ok(status)) => status == 200,
        _ => false,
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
    Ok(Json(ModeResponse {
        mode: config.mode.to_string(),
    })
    .into_response())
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

    let correlation_id = Uuid::new_v4().to_string();
    info!("Server mode switched to {mode} by account_id={account_id}");
    audit_log_with_cid(
        Some(account_id),
        &client_ip_from_headers(&headers),
        "set_mode",
        format!("mode={mode}"),
        &correlation_id,
    );
    // Cache invalidieren nach Admin-Modus-Änderung (PERF-2)
    let mut cache = state.cache.lock().await;
    cache.clear();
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

    let safe_name =
        sanitize_map_name(&mapname).ok_or_else(|| admin_error(StatusCode::BAD_REQUEST, "invalid map name"))?;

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

    let correlation_id = Uuid::new_v4().to_string();
    info!("Map {safe_name} enabled={} by account_id={account_id}", payload.enabled);
    audit_log_with_cid(
        Some(account_id),
        &client_ip_from_headers(&headers),
        "toggle_map",
        format!("map={safe_name} enabled={}", payload.enabled),
        &correlation_id,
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

    let correlation_id = Uuid::new_v4().to_string();
    info!(
        "Maintenance mode {} by account_id={account_id}",
        if payload.enabled { "enabled" } else { "disabled" }
    );
    audit_log_with_cid(
        Some(account_id),
        &client_ip_from_headers(&headers),
        "maintenance",
        format!("enabled={}", payload.enabled),
        &correlation_id,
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

pub async fn admin_save(headers: HeaderMap, State(state): State<Arc<AppState>>) -> Result<Response, AdminResponseErr> {
    let account_id = require_admin(&headers, &state).await?;

    let config = load_server_mode_config();
    write_server_mode_config_atomic(&config)
        .map_err(|e| admin_error(StatusCode::INTERNAL_SERVER_ERROR, format!("failed to save config: {e}")))?;

    state.pending_reload.store(true, Ordering::Release);

    let correlation_id = Uuid::new_v4().to_string();
    info!("server_mode.yml saved atomically by account_id={account_id}");
    audit_log_with_cid(
        Some(account_id),
        &client_ip_from_headers(&headers),
        "save",
        "server_mode.yml written",
        &correlation_id,
    );
    Ok(Json(SaveResponse {
        status: "saved".to_string(),
        path: format!("{}/import/server_mode.yml", SERVER_MODE_DIR),
    })
    .into_response())
}

// ============================================================================
// GET /admin/rates  (EXP/Drop-Raten aus battle_conf.txt)
// ============================================================================

#[derive(Serialize)]
pub struct RatesResponse {
    pub status: String,
    pub rates: BattleRates,
}

/// GET /admin/rates — liest die aktuellen EXP/Drop-Raten aus battle_conf.txt.
pub async fn admin_get_rates(
    headers: HeaderMap,
    State(_state): State<Arc<AppState>>,
) -> Result<Response, AdminResponseErr> {
    let _account_id = require_admin(&headers, &_state).await?;
    let rates = BattleRates::load(BATTLE_CONF_PATH);
    Ok(Json(RatesResponse {
        status: "ok".to_string(),
        rates,
    })
    .into_response())
}

/// Teilweises Update der Raten (unset Felder bleiben unveraendert).
#[derive(Deserialize)]
pub struct RatesUpdateRequest {
    pub base_exp_rate: Option<u32>,
    pub job_exp_rate: Option<u32>,
    pub item_rate_common: Option<u32>,
    pub item_rate_heal: Option<u32>,
    pub item_rate_use: Option<u32>,
    pub item_rate_equip: Option<u32>,
    pub item_rate_card: Option<u32>,
    pub item_rate_mvp: Option<u32>,
    pub max_lv: Option<u32>,
}

#[derive(Serialize)]
pub struct RatesSaveResponse {
    pub status: String,
    pub path: String,
    pub rates: BattleRates,
}

/// POST /admin/rates — aendert die EXP/Drop-Raten atomar (.bak + Tempfile + Rename)
/// und schreibt ins Audit-Log.
pub async fn admin_set_rates(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Json(payload): Json<RatesUpdateRequest>,
) -> Result<Response, AdminResponseErr> {
    let account_id = require_admin(&headers, &state).await?;

    // Aktuelle Raten laden und nur die uebermittelten Felder ueberschreiben.
    let mut rates = BattleRates::load(BATTLE_CONF_PATH);
    if let Some(v) = payload.base_exp_rate {
        rates.base_exp_rate = v;
    }
    if let Some(v) = payload.job_exp_rate {
        rates.job_exp_rate = v;
    }
    if let Some(v) = payload.item_rate_common {
        rates.item_rate_common = v;
    }
    if let Some(v) = payload.item_rate_heal {
        rates.item_rate_heal = v;
    }
    if let Some(v) = payload.item_rate_use {
        rates.item_rate_use = v;
    }
    if let Some(v) = payload.item_rate_equip {
        rates.item_rate_equip = v;
    }
    if let Some(v) = payload.item_rate_card {
        rates.item_rate_card = v;
    }
    if let Some(v) = payload.item_rate_mvp {
        rates.item_rate_mvp = v;
    }
    if let Some(v) = payload.max_lv {
        rates.max_lv = v;
    }

    // Atomar schreiben (.bak Backup, Tempfile + Rename).
    write_atomic(BATTLE_CONF_PATH, &rates).map_err(|e| {
        admin_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("failed to write battle_conf: {e}"),
        )
    })?;

    // Map-Server via Hook neu laden (best-effort, ohne Restart).
    let _reloaded = notify_map_server_battle_conf_reload().await;

    state.pending_reload.store(true, Ordering::Release);

    let correlation_id = Uuid::new_v4().to_string();
    info!("Battle-Raten geaendert von account_id={account_id}");
    audit_log_with_cid(
        Some(account_id),
        &client_ip_from_headers(&headers),
        "set_rates",
        format!(
            "base_exp={} job_exp={} item_common={} item_heal={} item_use={} item_equip={} item_card={} item_mvp={} max_lv={}",
            rates.base_exp_rate,
            rates.job_exp_rate,
            rates.item_rate_common,
            rates.item_rate_heal,
            rates.item_rate_use,
            rates.item_rate_equip,
            rates.item_rate_card,
            rates.item_rate_mvp,
            rates.max_lv
        ),
        &correlation_id,
    );

    // Cache invalidieren nach Rates-Änderung (PERF-2)
    let mut cache = state.cache.lock().await;
    cache.clear();

    Ok(Json(RatesSaveResponse {
        status: "saved".to_string(),
        path: BATTLE_CONF_PATH.to_string(),
        rates,
    })
    .into_response())
}

/// Notify map server to reload battle_conf (best-effort HTTP POST to 127.0.0.1:5123/__admin_reload_battleconf).
async fn notify_map_server_battle_conf_reload() -> bool {
    let url = "http://127.0.0.1:5123/__admin_reload_battleconf";
    match reqwest_client_post(url, b"").await {
        Ok(status) => status == 200 || status == 202,
        Err(_) => false,
    }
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

    let correlation_id = Uuid::new_v4().to_string();
    if reload_notified {
        state.pending_reload.store(false, Ordering::Release);
        info!("Map server reload notified by account_id={account_id}");
        audit_log_with_cid(
            Some(account_id),
            &client_ip_from_headers(&headers),
            "reload",
            "map server reload notified",
            &correlation_id,
        );
        // Cache invalidieren nach Reload (PERF-2)
        let mut cache = state.cache.lock().await;
        cache.clear();
        Ok(Json(ReloadResponse {
            status: "reloaded".to_string(),
            message: "server_mode.yml saved and map server reload notified.".to_string(),
        })
        .into_response())
    } else {
        warn!("Map server reload notification failed (server may not be running or lacks /__admin_reload hook)");
        audit_log_with_cid(
            Some(account_id),
            &client_ip_from_headers(&headers),
            "reload",
            "map server reload NOT notified",
            &correlation_id,
        );
        // Cache invalidieren nach Reload (PERF-2)
        let mut cache = state.cache.lock().await;
        cache.clear();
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

/// Simple HTTP POST using tokio::net::TcpStream mit expliziten Timeouts
/// (vermeidet Hänger, wenn z. B. der Map-Server-Reload-Endpoint nicht lauscht).
async fn reqwest_client_post(url: &str, body: &[u8]) -> Result<u16, String> {
    let (host_port, path) = match url.strip_prefix("http://") {
        Some(stripped) => match stripped.split_once('/') {
            Some((host, path)) => (host.to_string(), format!("/{path}")),
            None => (stripped.to_string(), "/".to_string()),
        },
        None => return Err("invalid url".to_string()),
    };
    use std::time::Duration;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::time::timeout;

    let stream = timeout(
        Duration::from_secs(5),
        tokio::net::TcpStream::connect(host_port.as_str()),
    )
    .await
    .map_err(|e| format!("connect timeout: {e}"))?
    .map_err(|e| e.to_string())?;
    let request = format!(
        "POST {path} HTTP/1.1\
\\nHost: {host}\
\\nContent-Length: {len}\
\\nConnection: close\
\\n\
\\n",
        host = host_port,
        len = body.len(),
    );
    let (mut rd, mut wr) = stream.into_split();
    wr.write_all(request.as_bytes()).await.map_err(|e| e.to_string())?;
    wr.write_all(body).await.map_err(|e| e.to_string())?;
    let mut buf = Vec::new();
    timeout(Duration::from_secs(5), rd.read_to_end(&mut buf))
        .await
        .map_err(|e| format!("read timeout: {e}"))?
        .map_err(|e| e.to_string())?;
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
// GAME LOGS INSPECTOR (ADMIN-5a) — DUPE- & CHEAT-RADAR
// ============================================================================

/// Pro-Tabelle: Sortier- und Filter-Spalten (aus 02_logs.sql Schema).
struct GameLogTableInfo {
    order_col: &'static str,
    char_id_col: Option<&'static str>,
    nameid_col: Option<&'static str>,
}

const GAMELOGS_TABLE_INFO: &[(&str, GameLogTableInfo)] = &[
    (
        "picklog",
        GameLogTableInfo {
            order_col: "id",
            char_id_col: Some("char_id"),
            nameid_col: Some("nameid"),
        },
    ),
    (
        "zenylog",
        GameLogTableInfo {
            order_col: "id",
            char_id_col: Some("char_id"),
            nameid_col: None,
        },
    ),
    (
        "loginlog",
        GameLogTableInfo {
            order_col: "time",
            char_id_col: None,
            nameid_col: None,
        },
    ),
    (
        "atcommandlog",
        GameLogTableInfo {
            order_col: "atcommand_id",
            char_id_col: Some("char_id"),
            nameid_col: None,
        },
    ),
    (
        "mvplog",
        GameLogTableInfo {
            order_col: "mvp_id",
            char_id_col: Some("kill_char_id"),
            nameid_col: None,
        },
    ),
];

/// Query-Parameter fuer GET /admin/gamelogs/:table.
#[derive(Deserialize)]
pub struct GamelogsQuery {
    pub char_id: Option<u32>,
    pub nameid: Option<u32>,
    pub limit: Option<u32>,
}

/// GET /admin/gamelogs/:table — Liefert Zeilen aus einer whitelisted Log-Tabelle.
/// Alle Filter sind 100% parametrisiertes sqlx (kein dynamisches SQL aus User-Input).
pub async fn admin_get_gamelogs(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path(table): Path<String>,
    Query(query): Query<GamelogsQuery>,
) -> Result<Response, AdminResponseErr> {
    let _account_id = require_admin(&headers, &state).await?;

    let info = GAMELOGS_TABLE_INFO
        .iter()
        .find(|(name, _)| *name == table)
        .ok_or_else(|| admin_error(StatusCode::BAD_REQUEST, format!("table '{table}' not allowed")))?;

    // Filter-Spalten validieren: angefragt aber nicht vorhanden -> 400.
    if query.char_id.is_some() && info.1.char_id_col.is_none() {
        return Err(admin_error(
            StatusCode::BAD_REQUEST,
            format!("table '{table}' does not support char_id filter"),
        ));
    }
    if query.nameid.is_some() && info.1.nameid_col.is_none() {
        return Err(admin_error(
            StatusCode::BAD_REQUEST,
            format!("table '{table}' does not support nameid filter"),
        ));
    }

    // SQL bauen: Tabellenname + Spaltennamen stammen aus der festen Konstante,
    // niemals aus User-Input. (? IS NULL OR col = ?) erlaubt optionale Filter
    // mit immer gleicher Bind-Anzahl (5: char_id x2, nameid x2, limit x1).
    let char_id_cond = match info.1.char_id_col {
        Some(col) => format!("(? IS NULL OR `{col}` = ?)"),
        None => "(? IS NULL OR 1 = 1)".to_string(),
    };
    let nameid_cond = match info.1.nameid_col {
        Some(col) => format!("(? IS NULL OR `{col}` = ?)"),
        None => "(? IS NULL OR 1 = 1)".to_string(),
    };

    let limit = query.limit.unwrap_or(100).min(1000);
    let sql = format!(
        "SELECT * FROM `{table}` WHERE {char_id_cond} AND {nameid_cond} \
         ORDER BY `{order_col}` DESC LIMIT ?",
        order_col = info.1.order_col
    );

    // Immer exakt 5 Bindings (kein conditionales .bind() -> Typen bleiben stabil).
    let char_id_val: Option<i64> = query.char_id.map(i64::from);
    let nameid_val: Option<i64> = query.nameid.map(i64::from);

    let rows: Vec<sqlx::mysql::MySqlRow> = sqlx::query(&sql)
        .bind(char_id_val)
        .bind(char_id_val)
        .bind(nameid_val)
        .bind(nameid_val)
        .bind(limit)
        .fetch_all(&state.pool.inner)
        .await
        .map_err(|e| {
            error!("gamelogs query failed for {table}: {e}");
            admin_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
        })?;

    let entries: Vec<serde_json::Value> = rows.iter().map(row_to_json).collect();

    Ok(Json(json!({
        "table": table,
        "count": entries.len(),
        "entries": entries
    }))
    .into_response())
}

/// GET /admin/economy/top-zeny — Top-10 Charaktere nach Zeny aus der `char` Tabelle.
pub async fn admin_get_top_zeny(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
) -> Result<Response, AdminResponseErr> {
    let _account_id = require_admin(&headers, &state).await?;

    let rows: Vec<sqlx::mysql::MySqlRow> =
        sqlx::query("SELECT `name`, `zeny` FROM `char` ORDER BY `zeny` DESC LIMIT 10")
            .fetch_all(&state.pool.inner)
            .await
            .map_err(|e| {
                error!("top-zeny query failed: {e}");
                admin_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
            })?;

    let entries: Vec<serde_json::Value> = rows.iter().map(row_to_json).collect();

    Ok(Json(json!({ "top_zeny": entries })).into_response())
}

/// Wandelt eine MySqlRow dynamisch in ein JSON-Objekt um.
/// Da MySqlValueRef in sqlx 0.8 keine öffentlichen Typ-Zugriffe bietet,
/// wird jede Spalte ueber eine TryGet-Fallback-Kette decodiert
/// (String -> NaiveDateTime -> i32/u32/i64/u64/i16/u16/i8/u8 -> f64 -> bool).
fn row_to_json(row: &sqlx::mysql::MySqlRow) -> serde_json::Value {
    use sqlx::Row;
    let mut map = serde_json::Map::new();
    for (i, col) in row.columns().iter().enumerate() {
        let name = col.name().to_string();
        let value = cell_to_json(row, i);
        map.insert(name, value);
    }
    serde_json::Value::Object(map)
}

/// Dekodiert eine einzelne Zelle durch Aufzaehlung der moeglichen MySQL-Typen.
/// Der erste erfolgreiche Decode gewinnt.
fn cell_to_json(row: &sqlx::mysql::MySqlRow, i: usize) -> serde_json::Value {
    // 1. Text (VARCHAR, ENUM, CHAR, TEXT)
    if let Ok(s) = row.try_get::<String, _>(i) {
        return serde_json::Value::String(s);
    }
    // 2. Datum/Zeit (DATETIME, TIMESTAMP)
    if let Ok(t) = row.try_get::<chrono::NaiveDateTime, _>(i) {
        return serde_json::Value::String(t.to_string());
    }
    // 3. Ganze Zahlen (signed + unsigned, alle Breiten)
    if let Ok(n) = row.try_get::<i32, _>(i) {
        return serde_json::Value::Number(serde_json::Number::from(n));
    }
    if let Ok(n) = row.try_get::<u32, _>(i) {
        return serde_json::Value::Number(serde_json::Number::from(n));
    }
    if let Ok(n) = row.try_get::<i64, _>(i) {
        return serde_json::Value::Number(serde_json::Number::from(n));
    }
    if let Ok(n) = row.try_get::<u64, _>(i) {
        return serde_json::Value::Number(serde_json::Number::from(n));
    }
    if let Ok(n) = row.try_get::<i16, _>(i) {
        return serde_json::Value::Number(serde_json::Number::from(n));
    }
    if let Ok(n) = row.try_get::<u16, _>(i) {
        return serde_json::Value::Number(serde_json::Number::from(n));
    }
    if let Ok(n) = row.try_get::<i8, _>(i) {
        return serde_json::Value::Number(serde_json::Number::from(n));
    }
    if let Ok(n) = row.try_get::<u8, _>(i) {
        return serde_json::Value::Number(serde_json::Number::from(n));
    }
    // 4. Fließkomma
    if let Ok(n) = row.try_get::<f64, _>(i) {
        return serde_json::Number::from_f64(n)
            .map(serde_json::Value::Number)
            .unwrap_or(serde_json::Value::Null);
    }
    // 5. Boolean
    if let Ok(b) = row.try_get::<bool, _>(i) {
        return serde_json::Value::Bool(b);
    }
    serde_json::Value::Null
}

// ============================================================================
// ACCOUNT MANAGER (ADMIN-4)
// ============================================================================

#[derive(Serialize)]
pub struct AccountEntry {
    pub account_id: u32,
    pub userid: String,
    pub group_id: u32,
    pub state: u32,
    pub email: String,
    pub last_ip: String,
    pub logincount: u32,
}

#[derive(Deserialize)]
pub struct AccountListQuery {
    pub search: Option<String>,
    pub limit: Option<u32>,
    pub offset: Option<u32>,
}

/// GET /admin/accounts — Suche nach userid / account_id mit Pagination.
pub async fn admin_get_accounts(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Query(query): Query<AccountListQuery>,
) -> Result<Response, AdminResponseErr> {
    let _account_id = require_admin(&headers, &state).await?;

    let limit = query.limit.unwrap_or(50).min(500);
    let offset = query.offset.unwrap_or(0);
    let search_pattern = query.search.as_deref().unwrap_or("%");

    let rows: Vec<(u32, String, u32, u32, String, String, u32)> = sqlx::query_as(
        "SELECT `account_id`, `userid`, `group_id`, `state`, `email`, `last_ip`, `logincount`
         FROM `login`
         WHERE `userid` LIKE ?
         ORDER BY `account_id` DESC
         LIMIT ? OFFSET ?",
    )
    .bind(search_pattern)
    .bind(i64::from(limit))
    .bind(i64::from(offset))
    .fetch_all(&state.pool.inner)
    .await
    .map_err(|e| {
        error!("accounts query failed: {e}");
        admin_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
    })?;

    let accounts: Vec<AccountEntry> = rows
        .into_iter()
        .map(
            |(aid, userid, gid, state_val, email, last_ip, logincount)| AccountEntry {
                account_id: aid,
                userid,
                group_id: gid,
                state: state_val,
                email,
                last_ip,
                logincount,
            },
        )
        .collect();

    Ok(Json(json!({ "accounts": accounts, "count": accounts.len() })).into_response())
}

#[derive(Deserialize)]
pub struct AccountCreateRequest {
    pub userid: String,
    pub password: String,
    pub email: String,
    pub sex: Option<String>,
    pub group_id: Option<i8>,
}

/// POST /admin/accounts — neuen Account anlegen (echte `login` Tabelle).
pub async fn admin_create_account(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Json(payload): Json<AccountCreateRequest>,
) -> Result<Response, AdminResponseErr> {
    let actor_id = require_admin(&headers, &state).await?;

    if payload.userid.is_empty() || payload.userid.len() > 24 {
        return Err(admin_error(StatusCode::BAD_REQUEST, "userid must be 1-24 characters"));
    }
    if payload.password.is_empty() || payload.password.len() > 32 {
        return Err(admin_error(StatusCode::BAD_REQUEST, "password must be 1-32 characters"));
    }

    let sex = payload.sex.as_deref().unwrap_or("M");
    let group_id = payload.group_id.unwrap_or(0);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| u32::try_from(d.as_secs()).unwrap_or(0))
        .unwrap_or(0);

    // Hash password with Argon2id before storing
    let password_hash = hash_password(&payload.password).map_err(|e| {
        error!("argon2id hash failed: {e}");
        admin_error(StatusCode::INTERNAL_SERVER_ERROR, "password hashing failed")
    })?;

    let result = sqlx::query(
        "INSERT INTO `login` (`userid`, `user_pass`, `sex`, `email`, `group_id`, `state`, `unban_time`, `expiration_time`, `logincount`, `last_ip`, `character_slots`, `web_auth_token`, `web_auth_token_enabled`, `language`)
         VALUES (?, ?, ?, ?, ?, 0, 0, ?, 0, ?, 9, ?, 1, '')",
    )
    .bind(&payload.userid)
    .bind(&password_hash)
    .bind(sex)
    .bind(&payload.email)
    .bind(group_id)
    .bind(now.saturating_add(2_592_000)) // 30 Tage Ablauf
    .bind("127.0.0.1")
    .bind(Uuid::new_v4().to_string())
    .execute(&state.pool.inner)
    .await;

    let result = match result {
        Ok(r) => r,
        Err(e) => {
            error!("account create failed: {e}");
            return Err(admin_error(StatusCode::INTERNAL_SERVER_ERROR, "database error"));
        }
    };

    let new_id = u32::try_from(result.last_insert_id())
        .map_err(|e| admin_error(StatusCode::INTERNAL_SERVER_ERROR, format!("id overflow: {e}")))?;

    let correlation_id = Uuid::new_v4().to_string();
    info!(
        "Account created: userid={} account_id={} by actor={}",
        payload.userid, new_id, actor_id
    );
    audit_log_with_cid(
        Some(actor_id),
        &client_ip_from_headers(&headers),
        "create_account",
        format!("userid={} account_id={}", payload.userid, new_id),
        &correlation_id,
    );

    Ok(Json(json!({ "status": "ok", "account_id": new_id, "userid": payload.userid })).into_response())
}

#[derive(Deserialize)]
pub struct AccountStateRequest {
    pub state: Option<u32>,
    pub unban_time: Option<u32>,
    pub password: Option<String>,
    pub group_id: Option<i8>,
}

/// POST /admin/accounts/:id/state — Ban/Unban, Passwort-Reset, GM-Level ändern.
pub async fn admin_set_account_state(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path(account_id): Path<u32>,
    Json(payload): Json<AccountStateRequest>,
) -> Result<Response, AdminResponseErr> {
    let actor_id = require_admin(&headers, &state).await?;

    let exists: Option<(u32,)> = sqlx::query_as("SELECT `account_id` FROM `login` WHERE `account_id` = ? LIMIT 1")
        .bind(i64::from(account_id))
        .fetch_optional(&state.pool.inner)
        .await
        .map_err(|e| {
            error!("account lookup failed: {e}");
            admin_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
        })?;

    if exists.is_none() {
        return Err(admin_error(StatusCode::NOT_FOUND, "account not found"));
    }

    if let Some(state_val) = payload.state {
        sqlx::query("UPDATE `login` SET `state` = ? WHERE `account_id` = ?")
            .bind(state_val)
            .bind(i64::from(account_id))
            .execute(&state.pool.inner)
            .await
            .map_err(|e| {
                error!("account state update failed: {e}");
                admin_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
            })?;
    }
    if let Some(unban_time) = payload.unban_time {
        sqlx::query("UPDATE `login` SET `unban_time` = ? WHERE `account_id` = ?")
            .bind(unban_time)
            .bind(i64::from(account_id))
            .execute(&state.pool.inner)
            .await
            .map_err(|e| {
                error!("account unban_time update failed: {e}");
                admin_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
            })?;
    }
    if let Some(ref password) = payload.password {
        if password.is_empty() || password.len() > 32 {
            return Err(admin_error(StatusCode::BAD_REQUEST, "password must be 1-32 characters"));
        }
        let password_hash = hash_password(password).map_err(|e| {
            error!("argon2id hash failed: {e}");
            admin_error(StatusCode::INTERNAL_SERVER_ERROR, "password hashing failed")
        })?;
        sqlx::query("UPDATE `login` SET `user_pass` = ? WHERE `account_id` = ?")
            .bind(&password_hash)
            .bind(i64::from(account_id))
            .execute(&state.pool.inner)
            .await
            .map_err(|e| {
                error!("account password reset failed: {e}");
                admin_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
            })?;
    }
    if let Some(group_id) = payload.group_id {
        sqlx::query("UPDATE `login` SET `group_id` = ? WHERE `account_id` = ?")
            .bind(group_id)
            .bind(i64::from(account_id))
            .execute(&state.pool.inner)
            .await
            .map_err(|e| {
                error!("account group_id update failed: {e}");
                admin_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
            })?;
    }

    let correlation_id = Uuid::new_v4().to_string();
    info!("Account state updated: account_id={} by actor={}", account_id, actor_id);
    audit_log_with_cid(
        Some(actor_id),
        &client_ip_from_headers(&headers),
        "set_account_state",
        format!(
            "account_id={} state={:?} unban_time={:?} password_reset={} group_id={:?}",
            account_id,
            payload.state,
            payload.unban_time,
            payload.password.is_some(),
            payload.group_id
        ),
        &correlation_id,
    );

    Ok(Json(json!({ "status": "ok", "account_id": account_id })).into_response())
}

// ============================================================================
// IP BAN MANAGER (ADMIN-4)
// ============================================================================

#[derive(Serialize)]
pub struct IpBanEntryDto {
    pub list: String,
    pub btime: String,
    pub rtime: String,
    pub reason: String,
}

/// GET /admin/ipbans — aktive IP-Bans aus `ipbanlist`.
pub async fn admin_get_ipbans(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
) -> Result<Response, AdminResponseErr> {
    let _account_id = require_admin(&headers, &state).await?;

    let rows: Vec<(String, String, String, String)> = sqlx::query_as(
        "SELECT `list`, `btime`, `rtime`, `reason` FROM `ipbanlist` WHERE `rtime` > NOW() ORDER BY `btime` DESC",
    )
    .fetch_all(&state.pool.inner)
    .await
    .map_err(|e| {
        error!("ipbans query failed: {e}");
        admin_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
    })?;

    let bans: Vec<IpBanEntryDto> = rows
        .into_iter()
        .map(|(list, btime, rtime, reason)| IpBanEntryDto {
            list,
            btime,
            rtime,
            reason,
        })
        .collect();

    Ok(Json(json!({ "ipbans": bans })).into_response())
}

#[derive(Deserialize)]
pub struct IpBanCreateRequest {
    pub ip: String,
    pub duration_minutes: Option<u32>,
    pub reason: Option<String>,
}

/// POST /admin/ipbans — IP sperren (Subnet /24 Blacklist in `ipbanlist`).
pub async fn admin_create_ipban(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Json(payload): Json<IpBanCreateRequest>,
) -> Result<Response, AdminResponseErr> {
    let actor_id = require_admin(&headers, &state).await?;

    let ip: Ipv4Addr = payload
        .ip
        .parse()
        .map_err(|_| admin_error(StatusCode::BAD_REQUEST, "invalid IP address"))?;

    let duration = payload.duration_minutes.unwrap_or(60);
    let reason = payload.reason.unwrap_or_else(|| "Admin ban".to_string());

    let octets = ip.octets();
    let subnet_pattern = format!("{}.{}.{}.*", octets[0], octets[1], octets[2]);

    sqlx::query(
        "INSERT INTO `ipbanlist` (`list`, `btime`, `rtime`, `reason`) VALUES (?, NOW(), NOW() + INTERVAL ? MINUTE, ?)",
    )
    .bind(&subnet_pattern)
    .bind(i64::from(duration))
    .bind(&reason)
    .execute(&state.pool.inner)
    .await
    .map_err(|e| {
        error!("ipban create failed: {e}");
        admin_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
    })?;

    let correlation_id = Uuid::new_v4().to_string();
    info!(
        "IP ban created: ip={} subnet={} duration={}min by actor={}",
        payload.ip, subnet_pattern, duration, actor_id
    );
    audit_log_with_cid(
        Some(actor_id),
        &client_ip_from_headers(&headers),
        "create_ipban",
        format!(
            "ip={} subnet={} duration={}min reason={}",
            payload.ip, subnet_pattern, duration, reason
        ),
        &correlation_id,
    );

    Ok(
        Json(json!({ "status": "ok", "ip": payload.ip, "subnet": subnet_pattern, "duration_minutes": duration }))
            .into_response(),
    )
}

/// DELETE /admin/ipbans/:ip — IP-Ban aufheben.
pub async fn admin_delete_ipban(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path(ip): Path<String>,
) -> Result<Response, AdminResponseErr> {
    let actor_id = require_admin(&headers, &state).await?;

    let _: Ipv4Addr = ip
        .parse()
        .map_err(|_| admin_error(StatusCode::BAD_REQUEST, "invalid IP address"))?;

    let octets: Vec<&str> = ip.split('.').collect();
    if octets.len() != 4 {
        return Err(admin_error(StatusCode::BAD_REQUEST, "invalid IP address"));
    }

    let patterns = vec![
        ip.clone(),
        format!(
            "{}.{}.{}.*",
            octets.first().copied().unwrap_or(""),
            octets.get(1).copied().unwrap_or(""),
            octets.get(2).copied().unwrap_or("")
        ),
        format!(
            "{}.{}.*.*",
            octets.first().copied().unwrap_or(""),
            octets.get(1).copied().unwrap_or("")
        ),
        format!("{}.*.*.*", octets.first().copied().unwrap_or("")),
    ];

    let mut deleted = 0u64;
    for pattern in &patterns {
        let result = sqlx::query("DELETE FROM `ipbanlist` WHERE `list` = ?")
            .bind(pattern)
            .execute(&state.pool.inner)
            .await
            .map_err(|e| {
                error!("ipban delete failed: {e}");
                admin_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
            })?;
        deleted = deleted.saturating_add(result.rows_affected());
    }

    let correlation_id = Uuid::new_v4().to_string();
    info!("IP ban deleted: ip={} deleted={} by actor={}", ip, deleted, actor_id);
    audit_log_with_cid(
        Some(actor_id),
        &client_ip_from_headers(&headers),
        "delete_ipban",
        format!("ip={} deleted={}", ip, deleted),
        &correlation_id,
    );

    Ok(Json(json!({ "status": "ok", "ip": ip, "deleted": deleted })).into_response())
}

// ============================================================================
// PLAYER SUPPORT (ADMIN-4)
// ============================================================================

#[derive(Serialize)]
pub struct PlayerEntry {
    pub char_id: u32,
    pub account_id: u32,
    pub name: String,
    pub base_level: u32,
    pub job_level: u32,
    pub zeny: u32,
    pub cashpoints: u32,
    pub last_map: String,
    pub last_x: u16,
    pub last_y: u16,
    pub online: bool,
    pub inventory_count: usize,
    pub storage_count: usize,
}

#[derive(Deserialize)]
pub struct PlayerListQuery {
    pub search: Option<String>,
    pub limit: Option<u32>,
    pub offset: Option<u32>,
}

/// GET /admin/players — Online/Offline-Chars suchen mit Details (Stats, Zeny, #CASHPOINTS, Map, Inventory, Storage).
pub async fn admin_get_players(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Query(query): Query<PlayerListQuery>,
) -> Result<Response, AdminResponseErr> {
    let _account_id = require_admin(&headers, &state).await?;

    let limit = query.limit.unwrap_or(50).min(500);
    let offset = query.offset.unwrap_or(0);
    let search_pattern = query.search.as_deref().unwrap_or("%");

    let characters: Vec<rathena_db::repositories::Character> = sqlx::query_as(
        "SELECT `char_id`, `account_id`, CAST(`char_num` AS UNSIGNED) AS `char_num`, `name`, `class`, `base_level`, `job_level`,
               `base_exp`, `job_exp`, `zeny`, `str`, `agi`, `vit`, `int`, `dex`, `luk`,
               `pow`, `sta`, `wis`, `spl`, `con`, `crt`,
               `max_hp`, `hp`, `max_sp`, `sp`, `max_ap`, `ap`,
               `status_point`, `skill_point`, `trait_point`, `option`,
               `karma`, `manner`, `party_id`, `guild_id`, `pet_id`, `homun_id`,
               `elemental_id`, `hair`, `hair_color`, `clothes_color`, `body`,
               `weapon`, `shield`, `head_top`, `head_mid`, `head_bottom`, `robe`,
               `last_map`, `last_x`, `last_y`, `last_instanceid`,
               `save_map`, `save_x`, `save_y`,
               `partner_id`, `online`, `father`, `mother`, `child`, `fame`,
               `rename`, `delete_date`, `moves`, `unban_time`, `font`, `uniqueitem_counter`,
               `sex`, `hotkey_rowshift`, `hotkey_rowshift2`, `clan_id`,
               `last_login`, `title_id`, `show_equip`,
               `inventory_slots`, CAST(`body_direction` AS UNSIGNED) AS `body_direction`, `disable_call`, CAST(`disable_partyinvite` AS UNSIGNED) AS `disable_partyinvite`, CAST(`disable_showcostumes` AS UNSIGNED) AS `disable_showcostumes`,
               NULL AS `max_weight`
         FROM `char`
         WHERE `name` LIKE ?
         ORDER BY `char_id` DESC
         LIMIT ? OFFSET ?",
    )
    .bind(search_pattern)
    .bind(i64::from(limit))
    .bind(i64::from(offset))
    .fetch_all(&state.pool.inner)
    .await
    .map_err(|e| {
        error!("players query failed: {e}");
        admin_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
    })?;

    let mut players = Vec::with_capacity(characters.len());
    for c in &characters {
        let cashpoints: i64 = state
            .regs_repo
            .get_acc_reg_num(c.account_id, "#CASHPOINTS", 0)
            .await
            .map_err(|e| {
                error!("cashpoints query failed: {e}");
                admin_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
            })?
            .unwrap_or(0);

        let inventory = state.inventory_repo.find_by_char(c.char_id as u64).await.map_err(|e| {
            error!("inventory query failed: {e}");
            admin_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
        })?;

        let storage = state.storage_repo.find_by_account(c.account_id).await.map_err(|e| {
            error!("storage query failed: {e}");
            admin_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
        })?;

        players.push(PlayerEntry {
            char_id: c.char_id,
            account_id: c.account_id,
            name: c.name.clone(),
            base_level: c.base_level,
            job_level: c.job_level,
            zeny: c.zeny,
            cashpoints: u32::try_from(cashpoints).unwrap_or(0),
            last_map: c.last_map.clone(),
            last_x: c.last_x,
            last_y: c.last_y,
            online: c.online != 0,
            inventory_count: inventory.len(),
            storage_count: storage.len(),
        });
    }

    Ok(Json(json!({ "players": players, "count": players.len() })).into_response())
}

/// POST /admin/players/:char_id/rescue — Position auf prontera,156,191 setzen + kick falls online.
pub async fn admin_rescue_player(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path(char_id): Path<u32>,
) -> Result<Response, AdminResponseErr> {
    let actor_id = require_admin(&headers, &state).await?;

    let _ = state
        .character_repo
        .update_position(char_id as u64, "prontera", 156, 191, 0)
        .await
        .map_err(|e| {
            error!("rescue position update failed: {e}");
            admin_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
        })?;

    let kick_notified = notify_map_server_kick(char_id).await;

    let correlation_id = Uuid::new_v4().to_string();
    info!(
        "Player rescued: char_id={} map=prontera x=156 y=191 by actor={}",
        char_id, actor_id
    );
    audit_log_with_cid(
        Some(actor_id),
        &client_ip_from_headers(&headers),
        "rescue_player",
        format!(
            "char_id={} map=prontera x=156 y=191 kick_notified={}",
            char_id, kick_notified
        ),
        &correlation_id,
    );

    Ok(Json(json!({
        "status": "ok",
        "char_id": char_id,
        "map": "prontera",
        "x": 156,
        "y": 191,
        "kick_notified": kick_notified,
    }))
    .into_response())
}

/// POST /admin/players/:char_id/kick — Spieler kicken (über Map-Server Hook).
pub async fn admin_kick_player(
    headers: HeaderMap,
    State(_state): State<Arc<AppState>>,
    Path(char_id): Path<u32>,
) -> Result<Response, AdminResponseErr> {
    let actor_id = require_admin(&headers, &_state).await?;

    let kick_notified = notify_map_server_kick(char_id).await;

    info!(
        "Player kicked: char_id={} by actor={} notified={}",
        char_id, actor_id, kick_notified
    );
    audit_log(
        Some(actor_id),
        &client_ip_from_headers(&headers),
        "kick_player",
        format!("char_id={} kick_notified={}", char_id, kick_notified),
    );

    Ok(Json(json!({ "status": "ok", "char_id": char_id, "kick_notified": kick_notified })).into_response())
}

// ============================================================================
// BROADCAST (ADMIN-4)
// ============================================================================

#[derive(Deserialize)]
pub struct BroadcastRequest {
    pub message: String,
}

/// POST /admin/broadcast — sendet echte Ingame-ZC_BROADCAST-Meldung über rathena-map (127.0.0.1:5123/__admin_broadcast).
pub async fn admin_broadcast(
    headers: HeaderMap,
    State(_state): State<Arc<AppState>>,
    Json(payload): Json<BroadcastRequest>,
) -> Result<Response, AdminResponseErr> {
    let actor_id = require_admin(&headers, &_state).await?;

    if payload.message.is_empty() || payload.message.len() > 255 {
        return Err(admin_error(StatusCode::BAD_REQUEST, "message must be 1-255 characters"));
    }

    let notified = notify_map_server_broadcast(&payload.message).await;

    let correlation_id = Uuid::new_v4().to_string();
    info!(
        "Broadcast sent: message='{}' notified={} by actor={}",
        payload.message, notified, actor_id
    );
    audit_log_with_cid(
        Some(actor_id),
        &client_ip_from_headers(&headers),
        "broadcast",
        format!("message='{}' notified={}", payload.message, notified),
        &correlation_id,
    );

    Ok(Json(json!({ "status": "ok", "message": payload.message, "notified": notified })).into_response())
}

/// Notify map server to broadcast a message to all online players (best-effort HTTP POST to 127.0.0.1:5123/__admin_broadcast).
async fn notify_map_server_broadcast(message: &str) -> bool {
    let body = serde_json::to_string(&json!({ "message": message })).unwrap_or_default();
    match reqwest_client_post("http://127.0.0.1:5123/__admin_broadcast", body.as_bytes()).await {
        Ok(status) => status == 200 || status == 202,
        Err(_) => false,
    }
}

/// Notify map server to kick a character (best-effort HTTP POST to 127.0.0.1:5123/__admin_kick).
async fn notify_map_server_kick(char_id: u32) -> bool {
    let body = serde_json::to_string(&json!({ "char_id": char_id })).unwrap_or_default();
    match reqwest_client_post("http://127.0.0.1:5123/__admin_kick", body.as_bytes()).await {
        Ok(status) => status == 200 || status == 202,
        Err(_) => false,
    }
}

// ============================================================================
// RODEX SUPPORT (ADMIN-4)
// ============================================================================

#[derive(Deserialize)]
pub struct RoxSendRequest {
    pub dest_name: String,
    pub title: String,
    pub message: String,
    pub zeny: Option<u32>,
    pub item_id: Option<u32>,
    pub amount: Option<u32>,
}

/// POST /admin/rodex/send — schreibt atomar in `mail` + `mail_attachments` (funktioniert online & offline).
pub async fn admin_rodex_send(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Json(payload): Json<RoxSendRequest>,
) -> Result<Response, AdminResponseErr> {
    let actor_id = require_admin(&headers, &state).await?;

    if payload.dest_name.is_empty() || payload.dest_name.len() > 24 {
        return Err(admin_error(
            StatusCode::BAD_REQUEST,
            "dest_name must be 1-24 characters",
        ));
    }
    if payload.title.is_empty() || payload.title.len() > 80 {
        return Err(admin_error(StatusCode::BAD_REQUEST, "title must be 1-80 characters"));
    }
    if payload.message.len() > 4000 {
        return Err(admin_error(
            StatusCode::BAD_REQUEST,
            "message must be max 4000 characters",
        ));
    }

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| u32::try_from(d.as_secs()).unwrap_or(0))
        .unwrap_or(0);

    let mail = rathena_db::NewMail {
        send_name: "Admin".to_string(),
        dest_name: payload.dest_name.clone(),
        title: payload.title.clone(),
        message: payload.message.clone(),
        send_id: actor_id,
        dest_id: 0,
        time: now,
        status: 0,
        zeny: payload.zeny.unwrap_or(0),
        r#type: 0,
    };

    let mail_id = state.mail_repo.insert(&mail).await.map_err(|e| {
        error!("rodex mail insert failed: {e}");
        admin_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
    })?;

    // Attachment falls Item angegeben
    if let (Some(item_id), Some(amount)) = (payload.item_id, payload.amount) {
        let attachment = rathena_db::NewMailAttachment {
            id: mail_id as u64,
            attachment_index: 0,
            nameid: item_id,
            amount,
            refine: 0,
            attribute: 0,
            identify: 1,
            card0: 0,
            card1: 0,
            card2: 0,
            card3: 0,
            option_id0: 0,
            option_val0: 0,
            option_parm0: 0,
            option_id1: 0,
            option_val1: 0,
            option_parm1: 0,
            option_id2: 0,
            option_val2: 0,
            option_parm2: 0,
            option_id3: 0,
            option_val3: 0,
            option_parm3: 0,
            option_id4: 0,
            option_val4: 0,
            option_parm4: 0,
            unique_id: 0,
            bound: 0,
            enchantgrade: 0,
        };
        state.mail_repo.insert_attachment(&attachment).await.map_err(|e| {
            error!("rodex attachment insert failed: {e}");
            admin_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
        })?;
    }

    info!(
        "RODEX sent: dest={} title={} zeny={} item={:?} amount={:?} by actor={}",
        payload.dest_name,
        payload.title,
        payload.zeny.unwrap_or(0),
        payload.item_id,
        payload.amount,
        actor_id
    );
    audit_log(
        Some(actor_id),
        &client_ip_from_headers(&headers),
        "rodex_send",
        format!(
            "dest={} title={} zeny={} item={:?}",
            payload.dest_name,
            payload.title,
            payload.zeny.unwrap_or(0),
            payload.item_id
        ),
    );

    Ok(Json(json!({ "status": "ok", "mail_id": mail_id })).into_response())
}

// ============================================================================
// LIVE LOG VIEWER (ADMIN-4)
// ============================================================================

#[derive(Deserialize)]
pub struct LogQuery {
    pub lines: Option<u32>,
}

/// GET /admin/logs/:name?lines=200 — Whitelist auf map.log, login.log, char.log, web.log, admin_audit.log.
/// Kein Path-Traversal erlaubt (../ -> 400).
pub async fn admin_get_logs(
    headers: HeaderMap,
    State(_state): State<Arc<AppState>>,
    Path(log_name): Path<String>,
    Query(query): Query<LogQuery>,
) -> Result<Response, AdminResponseErr> {
    let _account_id = require_admin(&headers, &_state).await?;

    const ALLOWED_LOGS: &[&str] = &["map.log", "login.log", "char.log", "web.log", "admin_audit.log"];

    // Path-Traversal-Schutz: kein '/', kein '\\', kein '..'
    if log_name.contains('/') || log_name.contains('\\') || log_name.contains("..") || log_name.is_empty() {
        return Err(admin_error(StatusCode::BAD_REQUEST, "invalid log name"));
    }

    if !ALLOWED_LOGS.iter().any(|&n| n == log_name) {
        return Err(admin_error(StatusCode::BAD_REQUEST, "invalid log name"));
    }

    let lines = query.lines.unwrap_or(200).min(1000);
    let path = format!("logs/{}", log_name);

    let content = std::fs::read_to_string(&path).map_err(|e| {
        error!("log read failed for {}: {e}", log_name);
        admin_error(StatusCode::NOT_FOUND, "log not found")
    })?;

    let all_lines: Vec<&str> = content.lines().collect();
    let skip = all_lines.len().saturating_sub(lines as usize);
    let log_lines: Vec<&str> = all_lines.into_iter().skip(skip).collect();

    Ok(Json(json!({
        "log": log_name,
        "lines": log_lines.len(),
        "content": log_lines.join("\n"),
    }))
    .into_response())
}

// ============================================================================
// ITEM & SKILL INSPEKTOR (ADMIN-5b)
// ============================================================================

#[derive(Serialize)]
pub struct ItemDto {
    pub id: u32,
    pub aegis_name: String,
    pub name: String,
    #[serde(rename = "type")]
    pub type_: String,
    pub slots: u32,
    pub weight: u32,
    pub buy: u32,
    pub sell: u32,
}

#[derive(Deserialize)]
pub struct ItemListQuery {
    pub search: Option<String>,
    pub limit: Option<u32>,
    pub offset: Option<u32>,
}

#[derive(Deserialize)]
struct ItemDbFile {
    #[serde(rename = "Body")]
    body: Vec<ItemRaw>,
}

#[derive(Deserialize)]
struct ItemRaw {
    #[serde(rename = "Id")]
    id: u32,
    #[serde(rename = "AegisName")]
    aegis_name: String,
    #[serde(rename = "Name")]
    name: String,
    #[serde(rename = "Type")]
    type_: String,
    #[serde(default, rename = "Slots")]
    slots: u32,
    #[serde(default, rename = "Weight")]
    weight: u32,
    #[serde(default, rename = "Buy")]
    buy: u32,
    #[serde(default, rename = "Sell")]
    sell: u32,
}

/// Liest alle item_db*.yml-Dateien aus dem angegebenen Layer (pre-re oder re).
fn load_items_from_layer(layer: &str) -> Vec<ItemDto> {
    let dir = format!("{}/", layer);
    let mut items: Vec<ItemDto> = Vec::new();
    let dir_entries = match fs::read_dir(&dir) {
        Ok(e) => e,
        Err(_) => return items,
    };
    for entry in dir_entries.flatten() {
        let path = entry.path();
        let file_name = match path.file_name() {
            Some(n) => n.to_string_lossy().to_string(),
            None => continue,
        };
        if !file_name.starts_with("item_db") || path.extension().is_none_or(|e| e != "yml") {
            continue;
        }
        let content = match fs::read_to_string(&path) {
            Ok(c) => c,
            Err(_) => continue,
        };
        let db: ItemDbFile = match serde_yaml::from_str(&content) {
            Ok(d) => d,
            Err(_) => continue,
        };
        for raw in db.body {
            items.push(ItemDto {
                id: raw.id,
                aegis_name: raw.aegis_name,
                name: raw.name,
                type_: raw.type_,
                slots: raw.slots,
                weight: raw.weight,
                buy: raw.buy,
                sell: raw.sell,
            });
        }
    }
    items.sort_by_key(|i| i.id);
    items
}

/// GET /admin/items — durchsuchbare Item-Liste aus ItemDb (ID, AegisName, Name, Type, Slots, Weight, Buy/Sell).
pub async fn admin_get_items(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Query(query): Query<ItemListQuery>,
) -> Result<Response, AdminResponseErr> {
    let _account_id = require_admin(&headers, &state).await?;
    let config = load_server_mode_config();
    let layer = if config.mode == ServerMode::PreRenewal {
        "../../db/pre-re"
    } else {
        "../../db/re"
    };
    let mut items = load_items_from_layer(layer);
    if let Some(ref search) = query.search {
        let s = search.to_lowercase();
        items.retain(|i| i.name.to_lowercase().contains(&s) || i.aegis_name.to_lowercase().contains(&s));
    }
    let total = items.len();
    let offset = query.offset.unwrap_or(0) as usize;
    let limit = query.limit.unwrap_or(50).min(500) as usize;
    let page: Vec<ItemDto> = items.into_iter().skip(offset).take(limit).collect();
    Ok(Json(json!({ "items": page, "count": page.len(), "total": total })).into_response())
}

// --- Skills ---

#[derive(Serialize)]
pub struct SkillDto {
    pub id: u32,
    pub name: String,
    pub description: String,
    pub max_level: u32,
    pub sp_cost: String,
}

#[derive(Deserialize)]
pub struct SkillListQuery {
    pub search: Option<String>,
    pub limit: Option<u32>,
    pub offset: Option<u32>,
}

#[derive(Deserialize)]
struct SkillDbFile {
    #[serde(rename = "Body")]
    body: Vec<SkillRaw>,
}

#[derive(Deserialize)]
struct SkillRaw {
    #[serde(rename = "Id")]
    id: u32,
    #[serde(rename = "Name")]
    name: String,
    #[serde(rename = "Description")]
    description: String,
    #[serde(rename = "MaxLevel")]
    max_level: u32,
    #[serde(default)]
    requires: Option<SkillRequiresRaw>,
}

#[derive(Deserialize, Default)]
struct SkillRequiresRaw {
    #[serde(default, rename = "SpCost")]
    sp_cost: Option<Vec<SpCostRaw>>,
}

#[derive(Deserialize, Default)]
struct SpCostRaw {
    #[serde(default, rename = "Amount")]
    amount: u32,
}

/// Liest skill_db.yml aus dem angegebenen Layer (pre-re oder re).
fn load_skills_from_layer(layer: &str) -> Vec<SkillDto> {
    let path = format!("{}/skill_db.yml", layer);
    let mut skills: Vec<SkillDto> = Vec::new();
    let content = match fs::read_to_string(&path) {
        Ok(c) => c,
        Err(_) => return skills,
    };
    let db: SkillDbFile = match serde_yaml::from_str(&content) {
        Ok(d) => d,
        Err(_) => return skills,
    };
    for raw in db.body {
        let sp_cost = raw
            .requires
            .and_then(|r| r.sp_cost)
            .map(|costs| costs.iter().map(|c| c.amount).max().unwrap_or(0))
            .unwrap_or(0);
        skills.push(SkillDto {
            id: raw.id,
            name: raw.name,
            description: raw.description,
            max_level: raw.max_level,
            sp_cost: sp_cost.to_string(),
        });
    }
    skills.sort_by_key(|s| s.id);
    skills
}

/// GET /admin/skills — durchsuchbare Skill-Liste aus SkillDb (ID, Name, Beschreibung, MaxLevel, SP-Kosten).
pub async fn admin_get_skills(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Query(query): Query<SkillListQuery>,
) -> Result<Response, AdminResponseErr> {
    let _account_id = require_admin(&headers, &state).await?;
    let config = load_server_mode_config();
    let layer = if config.mode == ServerMode::PreRenewal {
        "../../db/pre-re"
    } else {
        "../../db/re"
    };
    let mut skills = load_skills_from_layer(layer);
    if let Some(ref search) = query.search {
        let s = search.to_lowercase();
        skills.retain(|skill| skill.name.to_lowercase().contains(&s) || skill.description.to_lowercase().contains(&s));
    }
    let total = skills.len();
    let offset = query.offset.unwrap_or(0) as usize;
    let limit = query.limit.unwrap_or(50).min(500) as usize;
    let page: Vec<SkillDto> = skills.into_iter().skip(offset).take(limit).collect();
    Ok(Json(json!({ "skills": page, "count": page.len(), "total": total })).into_response())
}

// ============================================================================
// GILDEN-, WO- & NPC-MANAGER (ADMIN-5b)
// ============================================================================

#[derive(Serialize)]
pub struct GuildDto {
    pub guild_id: u32,
    pub name: String,
    pub master: String,
    pub guild_level: u32,
    pub member_count: u32,
    pub castle_owner: bool,
    pub emblem_url: String,
}

/// GET /admin/guilds — Gildenliste aus MariaDB mit Mitgliederzahl, Level, Castle-Besitzer, Emblem-URL.
pub async fn admin_get_guilds(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
) -> Result<Response, AdminResponseErr> {
    let _account_id = require_admin(&headers, &state).await?;

    let guild_rows: Vec<(u32, String, String, u32)> =
        sqlx::query_as("SELECT `guild_id`, `name`, `master`, `guild_lv` FROM `guild` ORDER BY `guild_id`")
            .fetch_all(&state.pool.inner)
            .await
            .map_err(|e| {
                error!("guilds query failed: {e}");
                admin_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
            })?;

    // Castle-Besitzer: guild_ids, die in guild_castle als Owner eingetragen sind.
    let castle_rows: Vec<(u32,)> =
        sqlx::query_as("SELECT DISTINCT `guild_id` FROM `guild_castle` WHERE `guild_id` != 0")
            .fetch_all(&state.pool.inner)
            .await
            .unwrap_or_default();
    let castle_owners: HashSet<u32> = castle_rows.into_iter().map(|(gid,)| gid).collect();

    let mut guilds: Vec<GuildDto> = Vec::with_capacity(guild_rows.len());
    for (guild_id, name, master, guild_level) in guild_rows {
        let member_count: Option<(i64,)> =
            sqlx::query_as("SELECT COUNT(*) AS `cnt` FROM `guild_member` WHERE `guild_id` = ?")
                .bind(i64::from(guild_id))
                .fetch_optional(&state.pool.inner)
                .await
                .ok()
                .flatten();
        let member_count = member_count.map(|(c,)| u32::try_from(c).unwrap_or(0)).unwrap_or(0);

        guilds.push(GuildDto {
            guild_id,
            name,
            master,
            guild_level,
            member_count,
            castle_owner: castle_owners.contains(&guild_id),
            emblem_url: format!("/emblem/download?guild_id={}", guild_id),
        });
    }

    Ok(Json(json!({ "guilds": guilds, "count": guilds.len() })).into_response())
}

#[derive(Deserialize)]
pub struct WoeRequest {
    pub action: String,
}

/// POST /admin/woe — Startet/stoppt WoE via sicheren 127.0.0.1:5123 Hook POST /__admin_woe (5s Timeout).
pub async fn admin_woe(
    headers: HeaderMap,
    State(_state): State<Arc<AppState>>,
    Json(payload): Json<WoeRequest>,
) -> Result<Response, AdminResponseErr> {
    let _account_id = require_admin(&headers, &_state).await?;
    let action = payload.action.trim();
    if action != "start" && action != "stop" {
        return Err(admin_error(StatusCode::BAD_REQUEST, "action must be 'start' or 'stop'"));
    }
    let notified = notify_map_server_woe(action).await;
    audit_log(
        None,
        "unknown",
        "woe",
        format!("action={} notified={}", action, notified),
    );
    Ok(Json(json!({ "status": "ok", "action": action, "notified": notified })).into_response())
}

async fn notify_map_server_woe(action: &str) -> bool {
    let body = serde_json::to_string(&json!({ "action": action })).unwrap_or_default();
    match reqwest_client_post("http://127.0.0.1:5123/__admin_woe", body.as_bytes()).await {
        Ok(status) => status == 200 || status == 202,
        Err(_) => false,
    }
}

#[derive(Serialize)]
pub struct NpcFileDto {
    pub path: String,
    pub referenced_from: String,
}

/// GET /admin/npcs — Listet NPC-Dateien aus conf/scripts_*.conf.
pub async fn admin_get_npcs(
    headers: HeaderMap,
    State(_state): State<Arc<AppState>>,
) -> Result<Response, AdminResponseErr> {
    let _account_id = require_admin(&headers, &_state).await?;
    let conf_dir = "../../conf";
    let mut npcs: Vec<NpcFileDto> = Vec::new();
    let entries = match fs::read_dir(conf_dir) {
        Ok(e) => e,
        Err(_) => return Ok(Json(json!({ "npcs": npcs, "count": 0 })).into_response()),
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let file_name = match path.file_name() {
            Some(n) => n.to_string_lossy().to_string(),
            None => continue,
        };
        if !file_name.starts_with("scripts_") || path.extension().is_none_or(|e| e != "conf") {
            continue;
        }
        let content = match fs::read_to_string(&path) {
            Ok(c) => c,
            Err(_) => continue,
        };
        for line in content.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("npc:") {
                let npc_path = rest.trim();
                if !npc_path.is_empty() {
                    npcs.push(NpcFileDto {
                        path: npc_path.to_string(),
                        referenced_from: file_name.clone(),
                    });
                }
            } else if let Some(rest) = trimmed.strip_prefix("import:") {
                let import_path = rest.trim();
                if !import_path.is_empty() && import_path.contains("npc/") {
                    npcs.push(NpcFileDto {
                        path: import_path.to_string(),
                        referenced_from: file_name.clone(),
                    });
                }
            }
        }
    }
    npcs.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(Json(json!({ "npcs": npcs, "count": npcs.len() })).into_response())
}

/// POST /admin/npcs/reload — lädt NPC-Skripte neu via 127.0.0.1:5123 Hook /__admin_reload_scripts.
pub async fn admin_npcs_reload(
    headers: HeaderMap,
    State(_state): State<Arc<AppState>>,
) -> Result<Response, AdminResponseErr> {
    let _account_id = require_admin(&headers, &_state).await?;
    let correlation_id = Uuid::new_v4().to_string();
    let notified = notify_map_server_reload_scripts().await;
    audit_log_with_cid(
        None,
        "unknown",
        "npcs_reload",
        format!("notified={}", notified),
        &correlation_id,
    );
    Ok(Json(json!({ "status": "ok", "notified": notified })).into_response())
}

async fn notify_map_server_reload_scripts() -> bool {
    match reqwest_client_post("http://127.0.0.1:5123/__admin_reload_scripts", b"").await {
        Ok(status) => status == 200 || status == 202,
        Err(_) => false,
    }
}

// ============================================================================
// 1-KLICK-MARIADB-BACKUP (ADMIN-5b)
// ============================================================================

#[derive(Serialize)]
pub struct BackupInfo {
    pub file_name: String,
    pub size: u64,
    pub modified: u64,
}

const BACKUP_DIR: &str = "../../backups";
const MARIADB_DUMP_PATHS: &[&str] = &[
    "C:/Program Files/MariaDB 13.0/bin/mariadb-dump.exe",
    "C:/Program Files/MariaDB 13.0/bin/mysqldump.exe",
    "C:/Program Files (x86)/MariaDB 13.0/bin/mariadb-dump.exe",
    "C:/Program Files (x86)/MariaDB 13.0/bin/mysqldump.exe",
];

fn find_mariadb_dump() -> Option<String> {
    for path in MARIADB_DUMP_PATHS {
        if std::path::Path::new(path).exists() {
            return Some(path.to_string());
        }
    }
    None
}

fn parse_database_url(url: &str) -> Option<(String, String, String, u16, String)> {
    let stripped = url.strip_prefix("mysql://")?;
    let (auth, rest) = stripped.split_once('@')?;
    let (user, password) = auth.split_once(':').unwrap_or((auth, ""));
    let (host_port, database) = rest.split_once('/').unwrap_or((rest, ""));
    let (host, port_str) = host_port.split_once(':').unwrap_or((host_port, "3306"));
    let port: u16 = port_str.parse().ok()?;
    Some((
        user.to_string(),
        password.to_string(),
        host.to_string(),
        port,
        database.to_string(),
    ))
}

/// POST /admin/backup — erstellt ein 1-Klick-MariaDB-Backup (keine Shell-Injection, Passwort über MYSQL_PWD Env).
pub async fn admin_backup_create(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
) -> Result<Response, AdminResponseErr> {
    let account_id = require_admin(&headers, &state).await?;

    let database_url =
        std::env::var("DATABASE_URL").unwrap_or_else(|_| "mysql://root:@127.0.0.1:3306/rathena".to_string());
    let (_user, password, host, port, database) = parse_database_url(&database_url)
        .ok_or_else(|| admin_error(StatusCode::INTERNAL_SERVER_ERROR, "invalid DATABASE_URL"))?;

    let dump_path = find_mariadb_dump()
        .ok_or_else(|| admin_error(StatusCode::INTERNAL_SERVER_ERROR, "mariadb-dump.exe not found"))?;

    let _ = fs::create_dir_all(BACKUP_DIR);

    let timestamp = chrono::Local::now().format("%Y%m%d_%H%M%S").to_string();
    let file_name = format!("rathena_{}.sql", timestamp);
    let backup_path = std::path::Path::new(BACKUP_DIR).join(&file_name);

    let mut cmd = std::process::Command::new(&dump_path);
    cmd.env("MYSQL_PWD", &password);
    cmd.arg(format!("--host={}", host));
    cmd.arg(format!("--port={}", port));
    cmd.arg(format!("--user={}", _user));
    cmd.arg(&database);

    let output_file = std::fs::File::create(&backup_path).map_err(|e| {
        admin_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("cannot create backup file: {e}"),
        )
    })?;
    cmd.stdout(output_file);

    let status = cmd
        .status()
        .map_err(|e| admin_error(StatusCode::INTERNAL_SERVER_ERROR, format!("mariadb-dump failed: {e}")))?;

    if !status.success() {
        let _ = std::fs::remove_file(&backup_path);
        return Err(admin_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "mariadb-dump exited with error",
        ));
    }

    let metadata = std::fs::metadata(&backup_path).map_err(|e| {
        admin_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("cannot read backup metadata: {e}"),
        )
    })?;

    audit_log(
        Some(account_id),
        &client_ip_from_headers(&headers),
        "backup_create",
        format!("database={} file={} size={}", database, file_name, metadata.len()),
    );

    info!("MariaDB backup created: {} by account_id={}", file_name, account_id);

    Ok(Json(json!({
        "status": "ok",
        "file": file_name,
        "size": metadata.len(),
    }))
    .into_response())
}

/// GET /admin/backups — listet alle vorhandenen Backups im backups/-Verzeichnis.
pub async fn admin_list_backups(
    headers: HeaderMap,
    State(_state): State<Arc<AppState>>,
) -> Result<Response, AdminResponseErr> {
    let _account_id = require_admin(&headers, &_state).await?;

    let mut backups: Vec<BackupInfo> = Vec::new();
    let entries = match fs::read_dir(BACKUP_DIR) {
        Ok(e) => e,
        Err(_) => return Ok(Json(json!({ "backups": backups, "count": 0 })).into_response()),
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|e| e != "sql") {
            continue;
        }
        let file_name = match path.file_name() {
            Some(n) => n.to_string_lossy().to_string(),
            None => continue,
        };
        let metadata = match path.metadata() {
            Ok(m) => m,
            Err(_) => continue,
        };
        let modified = metadata
            .modified()
            .map(|t| t.duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0))
            .unwrap_or(0);
        backups.push(BackupInfo {
            file_name,
            size: metadata.len(),
            modified,
        });
    }
    backups.sort_by_key(|a| std::cmp::Reverse(a.modified));
    Ok(Json(json!({ "backups": backups, "count": backups.len() })).into_response())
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
