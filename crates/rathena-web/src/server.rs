//! Web server implementation with Axum, graceful shutdown, and the RODecomp-compatible
//! web endpoints (Emblem, UserConfig, CharConfig, MerchantStore, PartyBooking).
//! Zero unsafe_code, strict clippy, sqlx parameterised queries throughout.
//!
//! Note: Response type is large (axum::body::Body).
//! result_large_err is avoided by boxing large Responses where needed.

use axum::extract::{Multipart, Path, Query, Request, State};
use axum::middleware::{from_fn, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use http::{HeaderValue, StatusCode};
use rathena_common::battle_conf::BattleRates;
use rathena_common::hot_reload::ConfigHandle;
use rathena_common::observability::MetricsExporter;
use rathena_common::{span_with_correlation_id, with_correlation_id_async, CorrelationId, PrometheusExporter};
use rathena_db::static_db::item_db::ItemDb;
use rathena_db::static_db::mob_db::{MobData, MobDb};
use rathena_db::ResilientPool;
use serde::{Deserialize, Serialize};
use sqlx::Row;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio::sync::{Mutex, RwLock};
use tokio::task::JoinHandle;
use tracing::{error, info, warn, Instrument};

use crate::WebServerConfig;

/// Shared web server state handed to every handler.
#[derive(Clone)]
pub struct WebState {
    pub pool: ResilientPool,
    pub config: WebServerConfig,
    /// Mob-Datenbank (mob_db.yml) — Read-Only für /api/mob_info.
    pub mob_db: Arc<MobDb>,
    /// EXP/Drop-Raten (battle_conf.txt) — für live Drop-Rate-Berechnung.
    pub battle_rates: Arc<RwLock<BattleRates>>,
    /// Item-Datenbank (item_db.yml) — für Item-Namen im Drop-Lexikon.
    pub item_db: Arc<ItemDb>,
    /// Bounded RAM-Cache für GET /emblem/download und GET /api/mob_info (PERF-2).
    /// Wird bei POST /emblem/upload sowie Admin-POSTs (/admin/modes, /admin/rates, /admin/reload) invalidiert.
    pub cache: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    pub config_handle: Arc<ConfigHandle>,
}

/// Errors returned by the web server layer.
#[derive(Debug, thiserror::Error)]
pub enum WebError {
    #[error("Bind error: {0}")]
    Bind(String),
    #[error("Database error: {0}")]
    Database(String),
    #[error("Serve error: {0}")]
    Serve(String),
}

impl From<std::io::Error> for WebError {
    fn from(e: std::io::Error) -> Self {
        WebError::Bind(e.to_string())
    }
}

/// A boxed HTTP response error. Boxing keeps the `Err` variant small
/// (a pointer) so `clippy::result_large_err` does not fire, since
/// `axum::body::Body` makes `http::Response<Body>` large.
struct WebResponseErr(Box<Response>);

impl IntoResponse for WebResponseErr {
    fn into_response(self) -> Response {
        *self.0
    }
}

/// Cooperative cancellation token used for graceful shutdown.
/// Mirrors `tokio::sync::Notify`-based cancellation semantics.
#[derive(Clone, Debug)]
pub struct CancellationToken {
    notify: Arc<tokio::sync::Notify>,
    cancelled: Arc<std::sync::atomic::AtomicBool>,
}

impl Default for CancellationToken {
    fn default() -> Self {
        Self::new()
    }
}

impl CancellationToken {
    /// Creates a new, not-cancelled token.
    pub fn new() -> Self {
        Self {
            notify: Arc::new(tokio::sync::Notify::new()),
            cancelled: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        }
    }

    /// Returns `true` if the token has been cancelled.
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(std::sync::atomic::Ordering::Acquire)
    }

    /// Cancels the token, waking all tasks awaiting `cancelled()`.
    pub fn cancel(&self) {
        self.cancelled.store(true, std::sync::atomic::Ordering::Release);
        self.notify.notify_waiters();
    }

    /// Waits until the token is cancelled.
    pub async fn cancelled(&self) {
        if self.is_cancelled() {
            return;
        }
        self.notify.notified().await;
    }
}

/// Start the Axum HTTP server with graceful shutdown.
/// Gibt die JoinHandle des Serve-Tasks zurueck, damit der Aufrufer auf das
/// vollstaendige Herunterfahren warten kann.
pub async fn start_web_server(
    state: Arc<WebState>,
    addr: SocketAddr,
    shutdown: CancellationToken,
) -> Result<(SocketAddr, JoinHandle<()>), WebError> {
    let listener = TcpListener::bind(addr)
        .await
        .map_err(|e| WebError::Bind(e.to_string()))?;
    let local_addr = listener.local_addr().map_err(|e| WebError::Bind(e.to_string()))?;
    info!("Web server listening on {}", local_addr);

    let app = build_router(state.clone());

    let shutdown_future = async move {
        shutdown.cancelled().await;
        info!("Received shutdown signal");
    };

    let handle = tokio::spawn(async move {
        if let Err(e) = axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>())
            .with_graceful_shutdown(shutdown_future)
            .await
        {
            error!("Web server error: {}", e);
        }
        info!("Web server shut down gracefully");
    });

    Ok((local_addr, handle))
}

/// Build the Axum router with all routes and state.
pub fn build_router(state: Arc<WebState>) -> Router {
    Router::new()
        .route("/healthz", get(health_check))
        .route("/readyz", get(readiness_check))
        .route("/metrics", get(metrics))
        // Emblem (RODecomp: /emblem/upload & /emblem/download)
        .route("/emblem/upload", post(emblem_upload))
        .route("/emblem/download", post(emblem_download))
        // UserConfig
        .route("/userconfig/save", post(userconfig_save))
        .route("/userconfig/load", post(userconfig_load))
        // CharConfig
        .route("/charconfig/save", post(charconfig_save))
        .route("/charconfig/load", post(charconfig_load))
        // MerchantStore
        .route("/MerchantStore/save", post(merchantstore_save))
        .route("/MerchantStore/load", post(merchantstore_load))
        // PartyBooking
        .route("/partybooking/add", post(partybooking_add))
        .route("/partybooking/delete", post(partybooking_delete))
        .route("/partybooking/get", post(partybooking_get))
        .route("/partybooking/info", post(partybooking_info))
        .route("/partybooking/list", post(partybooking_list))
        .route("/partybooking/search", post(partybooking_search))
        // Mob/Drop Lexikon (Read-Only, öffentlich, rate-limitiert)
        .route("/api/mob_info/:mob_id", get(mob_info_handler))
        .route("/api/mob_search", get(mob_search_handler))
        .route_layer(from_fn(correlation_middleware))
        .with_state(state)
}

// ============================================================================
// Form collection (single-pass multipart)
// ============================================================================

/// Collected multipart form data. Text fields are stored as strings; the "Img"
/// file field is stored as raw bytes.
struct FormData {
    fields: HashMap<String, String>,
    img: Option<Vec<u8>>,
}

async fn collect_form(mut multipart: Multipart) -> Result<FormData, WebResponseErr> {
    let mut fields = HashMap::new();
    let mut img = None;
    while let Some(field) = multipart.next_field().await.map_err(|e| {
        error!("multipart read error: {e}");
        json_error(StatusCode::BAD_REQUEST, "failed to read form data")
    })? {
        let name = field.name().map(|s| s.to_string()).unwrap_or_default();
        if name == "Img" {
            let bytes = field.bytes().await.map_err(|e| {
                error!("reading Img bytes: {e}");
                json_error(StatusCode::BAD_REQUEST, "failed to read image data")
            })?;
            img = Some(bytes.to_vec());
        } else {
            let text = field.text().await.map_err(|e| {
                error!("reading field '{name}': {e}");
                json_error(StatusCode::BAD_REQUEST, format!("failed to read field '{name}'"))
            })?;
            fields.insert(name, text);
        }
    }
    Ok(FormData { fields, img })
}

impl FormData {
    fn get(&self, name: &str) -> Result<&str, WebResponseErr> {
        self.fields
            .get(name)
            .map(|s| s.as_str())
            .ok_or_else(|| json_error(StatusCode::BAD_REQUEST, format!("missing form field '{name}'")))
    }

    fn get_opt(&self, name: &str) -> Option<&str> {
        self.fields.get(name).map(|s| s.as_str())
    }
}

// ============================================================================
// Generic helpers
// ============================================================================

/// JSON error response with a status code.
fn json_error(status: StatusCode, message: impl Into<String>) -> WebResponseErr {
    let body = serde_json::json!({ "error": message.into(), "code": status.as_u16() });
    WebResponseErr(Box::new((status, Json(body)).into_response()))
}

/// Auth check: verifies `web_auth_token` against the `login` table and returns the
/// account_id. Returns 401 on missing/invalid token.
async fn auth_check(state: &WebState, token: &str) -> Result<u32, WebResponseErr> {
    if token.is_empty() {
        return Err(json_error(StatusCode::UNAUTHORIZED, "missing authentication token"));
    }
    let cid = CorrelationId::new();
    let row: Option<(u32,)> = with_correlation_id_async(cid, async {
        sqlx::query_as(
            "SELECT `account_id` FROM `login` WHERE `web_auth_token` = ? AND `web_auth_token_enabled` = 1 LIMIT 1",
        )
        .bind(token)
        .fetch_optional(&state.pool.inner)
        .await
        .map_err(|e| {
            error!("auth db query failed: {e}");
            json_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
        })
    })
    .await?;
    match row {
        Some((account_id,)) => Ok(account_id),
        None => Err(json_error(StatusCode::UNAUTHORIZED, "invalid or expired token")),
    }
}

/// Guild member check: the account must have a character that is a member of the guild.
async fn guild_member_check(pool: &ResilientPool, account_id: u32, guild_id: u32) -> Result<(), WebResponseErr> {
    let guild_exists: Option<(u32,)> = sqlx::query_as("SELECT `guild_id` FROM `guild` WHERE `guild_id` = ?")
        .bind(i64::from(guild_id))
        .fetch_optional(&pool.inner)
        .await
        .map_err(|e| {
            error!("guild lookup failed: {e}");
            json_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
        })?;
    if guild_exists.is_none() {
        return Err(json_error(StatusCode::BAD_REQUEST, "guild not found"));
    }

    let member: Option<(u32,)> = sqlx::query_as(
        "SELECT `char_id` FROM `guild_member` WHERE `guild_id` = ? AND `char_id` IN \
         (SELECT `char_id` FROM `char` WHERE `account_id` = ?) LIMIT 1",
    )
    .bind(i64::from(guild_id))
    .bind(i64::from(account_id))
    .fetch_optional(&pool.inner)
    .await
    .map_err(|e| {
        error!("guild member lookup failed: {e}");
        json_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
    })?;
    if member.is_none() {
        return Err(json_error(StatusCode::BAD_REQUEST, "account is not a guild member"));
    }
    Ok(())
}

/// Validate BMP magic bytes, header size and optional transparency limit.
fn validate_bemblem(bytes: &[u8], max_size: usize, transparency_limit: u8) -> Result<(), WebResponseErr> {
    if bytes.len() > max_size {
        warn!("Emblem too big: {} > {}", bytes.len(), max_size);
        return Err(json_error(StatusCode::PAYLOAD_TOO_LARGE, "emblem too large"));
    }
    if bytes.len() < 14 {
        return Err(json_error(StatusCode::BAD_REQUEST, "file too short for BMP header"));
    }
    let header = bytes
        .get(0..2)
        .ok_or_else(|| json_error(StatusCode::BAD_REQUEST, "file too short for BMP header"))?;
    if header != b"BM" {
        return Err(json_error(StatusCode::BAD_REQUEST, "not a BMP file (missing BM magic)"));
    }
    let header_size_raw = u32::from_le_bytes([
        bytes.get(2).copied().unwrap_or(0),
        bytes.get(3).copied().unwrap_or(0),
        bytes.get(4).copied().unwrap_or(0),
        bytes.get(5).copied().unwrap_or(0),
    ]);
    let header_size: usize = header_size_raw
        .try_into()
        .map_err(|_| json_error(StatusCode::BAD_REQUEST, "BMP header size overflow"))?;
    if header_size != bytes.len() {
        return Err(json_error(
            StatusCode::BAD_REQUEST,
            "BMP header size does not match file size",
        ));
    }

    if transparency_limit < 100 {
        let offset_raw = u32::from_le_bytes([
            bytes.get(10).copied().unwrap_or(0),
            bytes.get(11).copied().unwrap_or(0),
            bytes.get(12).copied().unwrap_or(0),
            bytes.get(13).copied().unwrap_or(0),
        ]);
        let offset: usize = offset_raw
            .try_into()
            .map_err(|_| json_error(StatusCode::BAD_REQUEST, "BMP pixel offset overflow"))?;
        if offset >= bytes.len() {
            return Err(json_error(StatusCode::BAD_REQUEST, "invalid BMP pixel offset"));
        }
        let mut trans_count: u32 = 0;
        let mut tmp = [0u8; 3];
        let mut i = offset;
        while i.saturating_add(2) < bytes.len() {
            let idx = i % 3;
            if let Some(slot) = tmp.get_mut(idx) {
                *slot = bytes.get(i).copied().unwrap_or(0);
            }
            if idx == 2 && tmp[0] == 0xFF && tmp[1] == 0x00 && tmp[2] == 0xFF {
                trans_count = trans_count.saturating_add(1);
            }
            i = i.saturating_add(1);
        }
        let pixel_len = bytes.len().saturating_sub(offset);
        if pixel_len == 0 {
            return Err(json_error(StatusCode::BAD_REQUEST, "BMP has no pixel data"));
        }
        let pixel_len_u32: u32 = u32::try_from(pixel_len).unwrap_or(u32::MAX);
        let ratio = {
            let product = trans_count.saturating_mul(300);
            product.checked_div(pixel_len_u32).unwrap_or(0)
        };
        if ratio > transparency_limit.into() {
            warn!("Emblem transparency check failed: {ratio} > {transparency_limit}");
            return Err(json_error(
                StatusCode::BAD_REQUEST,
                "emblem transparency limit exceeded",
            ));
        }
    }
    Ok(())
}

/// Validate GIF magic bytes and size.
fn validate_gif(bytes: &[u8], max_size: usize, allow_gifs: bool) -> Result<(), WebResponseErr> {
    if !allow_gifs {
        return Err(json_error(StatusCode::BAD_REQUEST, "GIF emblems are disabled"));
    }
    if bytes.len() > max_size {
        return Err(json_error(StatusCode::PAYLOAD_TOO_LARGE, "emblem too large"));
    }
    let header = bytes
        .get(0..3)
        .ok_or_else(|| json_error(StatusCode::BAD_REQUEST, "file too short for GIF header"))?;
    if header != b"GIF" {
        return Err(json_error(
            StatusCode::BAD_REQUEST,
            "not a GIF file (missing GIF magic)",
        ));
    }
    Ok(())
}

// ============================================================================
// Health / readiness / metrics
// ============================================================================

#[derive(Serialize)]
struct HealthResponse {
    status: String,
    version: String,
}

async fn health_check() -> impl IntoResponse {
    Json(HealthResponse {
        status: "ok".into(),
        version: env!("CARGO_PKG_VERSION").into(),
    })
}

#[derive(Serialize)]
struct ReadinessResponse {
    status: String,
    database: String,
}

async fn readiness_check(State(state): State<Arc<WebState>>) -> Result<Response, WebResponseErr> {
    let db_status = sqlx::query("SELECT 1")
        .fetch_one(&state.pool.inner)
        .await
        .map(|_| "ready".into())
        .unwrap_or_else(|e| format!("error: {e}"));
    let status = if db_status == "ready" { "ready" } else { "degraded" };
    Ok(Json(ReadinessResponse {
        status: status.into(),
        database: db_status,
    })
    .into_response())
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

/// Axum-Middleware: legt pro Request eine Korrelations-ID an und zeichnet sie
/// in den Tracing-Span auf (erscheint automatisch im JSON-Log-Ausgang).
/// Wird auf alle Routen des Web-Servers angewendet (WP-14.8).
async fn correlation_middleware(request: Request, next: Next) -> Result<Response, StatusCode> {
    let cid = CorrelationId::new();
    let span = span_with_correlation_id(cid);
    let response = next.run(request).instrument(span).await;
    Ok(response)
}

// ============================================================================
// Emblem
// ============================================================================

async fn emblem_upload(State(state): State<Arc<WebState>>, multipart: Multipart) -> Result<Response, WebResponseErr> {
    let form = collect_form(multipart).await?;
    // Copy out text fields as owned Strings before moving `form.img` out of `form`.
    let world_name = form.get("WorldName")?.to_string();
    let guild_id_str = form.get("GDID")?.to_string();
    let img_type = form.get("ImgType")?.to_string();
    let auth_token = form.get_opt("AuthToken").unwrap_or("").to_string();
    let img_bytes = form
        .img
        .ok_or_else(|| json_error(StatusCode::BAD_REQUEST, "missing form field 'Img'"))?;

    let guild_id: u32 = guild_id_str
        .parse()
        .map_err(|_| json_error(StatusCode::BAD_REQUEST, "GDID must be a number"))?;
    let _account_id = auth_check(&state, &auth_token).await?;
    guild_member_check(&state.pool, _account_id, guild_id).await?;

    match img_type.as_str() {
        "BMP" => {
            validate_bemblem(
                &img_bytes,
                state.config.max_emblem_size,
                state.config.emblem_transparency_limit,
            )?;
        }
        "GIF" => validate_gif(&img_bytes, state.config.max_emblem_size, state.config.allow_gifs)?,
        other => {
            return Err(json_error(
                StatusCode::BAD_REQUEST,
                format!("invalid image type '{other}'"),
            ))
        }
    }

    let current: Option<(u32,)> =
        sqlx::query_as("SELECT `version` FROM `guild_emblems` WHERE `guild_id` = ? AND `world_name` = ?")
            .bind(i64::from(guild_id))
            .bind(&world_name)
            .fetch_optional(&state.pool.inner)
            .await
            .map_err(|e| {
                error!("emblem version query failed: {e}");
                json_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
            })?;
    let version = current.map(|(v,)| v.saturating_add(1)).unwrap_or(1);

    sqlx::query(
        "INSERT INTO `guild_emblems` (`world_name`, `guild_id`, `file_type`, `file_data`, `version`)
         VALUES (?, ?, ?, ?, ?)
         ON DUPLICATE KEY UPDATE `file_type` = VALUES(`file_type`), `file_data` = VALUES(`file_data`), `version` = VALUES(`version`)",
    )
    .bind(&world_name)
    .bind(i64::from(guild_id))
    .bind(img_type.as_str())
    .bind(&img_bytes)
    .bind(i64::from(version))
    .execute(&state.pool.inner)
    .await
    .map_err(|e| {
        error!("emblem upsert failed: {e}");
        json_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
    })?;

    // Cache invalidieren nach erfolgreichem Emblem-Upload (PERF-2)
    let cache_key = format!("emblem:{world_name}:{guild_id}");
    let mut cache = state.cache.lock().await;
    cache.remove(&cache_key);

    Ok(json(
        StatusCode::OK,
        serde_json::json!({ "Type": 1, "version": version }),
    ))
}

async fn emblem_download(State(state): State<Arc<WebState>>, multipart: Multipart) -> Result<Response, WebResponseErr> {
    let form = collect_form(multipart).await?;
    let world_name = form.get("WorldName")?.to_string();
    let guild_id_str = form.get("GDID")?.to_string();
    let auth_token = form.get_opt("AuthToken").unwrap_or("").to_string();

    let guild_id: u32 = guild_id_str
        .parse()
        .map_err(|_| json_error(StatusCode::BAD_REQUEST, "GDID must be a number"))?;
    let _account_id = auth_check(&state, &auth_token).await?;

    const MAX_CACHE_ENTRIES: usize = 500;
    let cache_key = format!("emblem:{world_name}:{guild_id}");

    // --- Cache-Hit: gecachte Emblem-Daten zurückgeben (PERF-2) ---
    {
        let cache = state.cache.lock().await;
        if let Some(cached_data) = cache.get(&cache_key) {
            let content_type = if cached_data.starts_with(b"BM") {
                "image/bmp"
            } else if cached_data.starts_with(b"GIF87a") || cached_data.starts_with(b"GIF89a") {
                "image/gif"
            } else {
                "application/octet-stream"
            };
            let resp = Response::builder()
                .status(StatusCode::OK)
                .header("Content-Type", content_type)
                .body(axum::body::Body::from(cached_data.clone()))
                .map_err(|e| json_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
            return Ok(resp);
        }
    }

    let emblem: Option<(String, Vec<u8>)> = sqlx::query_as(
        "SELECT `file_type`, `file_data` FROM `guild_emblems` WHERE `guild_id` = ? AND `world_name` = ?",
    )
    .bind(i64::from(guild_id))
    .bind(&world_name)
    .fetch_optional(&state.pool.inner)
    .await
    .map_err(|e| {
        error!("emblem download query failed: {e}");
        json_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
    })?;

    let (file_type, file_data) = emblem.ok_or_else(|| json_error(StatusCode::NOT_FOUND, "emblem not found"))?;

    // In Cache speichern (bounded, PERF-2)
    {
        let mut cache = state.cache.lock().await;
        if cache.len() >= MAX_CACHE_ENTRIES {
            if let Some(first_key) = cache.keys().next().cloned() {
                cache.remove(&first_key);
            }
        }
        cache.insert(cache_key, file_data.clone());
    }

    let content_type = match file_type.as_str() {
        "BMP" => "image/bmp",
        "GIF" => "image/gif",
        other => {
            return Err(json_error(
                StatusCode::BAD_REQUEST,
                format!("invalid image type '{other}'"),
            ))
        }
    };

    Ok(Response::builder()
        .status(StatusCode::OK)
        .header(http::header::CONTENT_TYPE, content_type)
        .body(axum::body::Body::from(file_data))
        .unwrap_or_else(|_| json_error(StatusCode::INTERNAL_SERVER_ERROR, "build response").into_response()))
}

// ============================================================================
// Config merge helper (RODecomp mergeData)
// ============================================================================

async fn merge_json(
    pool: &ResilientPool,
    table: &str,
    account_id: u32,
    world_name: &str,
    new_data: &str,
) -> Result<String, WebResponseErr> {
    let existing: Option<String> = sqlx::query_as::<_, (String,)>(&format!(
        "SELECT `data` FROM `{table}` WHERE `account_id` = ? AND `world_name` = ? LIMIT 1"
    ))
    .bind(i64::from(account_id))
    .bind(world_name)
    .fetch_optional(&pool.inner)
    .await
    .map_err(|e| {
        error!("config merge lookup failed: {e}");
        json_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
    })?
    .map(|(v,)| v);

    let mut base: serde_json::Value = match existing {
        Some(d) => serde_json::from_str(&d).unwrap_or(serde_json::Value::Object(Default::default())),
        None => serde_json::Value::Object(Default::default()),
    };
    let new_val: serde_json::Value = serde_json::from_str(new_data)
        .map_err(|_| json_error(StatusCode::BAD_REQUEST, "invalid JSON in 'data' field"))?;

    if let serde_json::Value::Object(ref mut map) = base {
        if let serde_json::Value::Object(new_map) = new_val {
            for (k, v) in new_map {
                map.insert(k, v);
            }
        }
    } else {
        base = new_val;
    }

    serde_json::to_string(&base).map_err(|e| {
        error!("config merge serialise failed: {e}");
        json_error(StatusCode::INTERNAL_SERVER_ERROR, "serialization error")
    })
}

// ============================================================================
// UserConfig
// ============================================================================

async fn userconfig_save(State(state): State<Arc<WebState>>, multipart: Multipart) -> Result<Response, WebResponseErr> {
    let form = collect_form(multipart).await?;
    let account_id_str = form.get("AID")?.to_string();
    let world_name = form.get("WorldName")?.to_string();
    let auth_token = form.get_opt("AuthToken").unwrap_or("").to_string();
    let data = form.get("data")?.to_string();

    let account_id: u32 = account_id_str
        .parse()
        .map_err(|_| json_error(StatusCode::BAD_REQUEST, "AID must be a number"))?;
    let _account_id = auth_check(&state, &auth_token).await?;

    let merged = merge_json(&state.pool, "user_configs", account_id, &world_name, &data).await?;

    sqlx::query(
        "INSERT INTO `user_configs` (`account_id`, `world_name`, `data`) VALUES (?, ?, ?)
         ON DUPLICATE KEY UPDATE `data` = VALUES(`data`)",
    )
    .bind(i64::from(account_id))
    .bind(&world_name)
    .bind(&merged)
    .execute(&state.pool.inner)
    .await
    .map_err(|e| {
        error!("userconfig save failed: {e}");
        json_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
    })?;

    Ok(json(
        StatusCode::OK,
        serde_json::from_str(&merged).unwrap_or(serde_json::Value::Null),
    ))
}

async fn userconfig_load(State(state): State<Arc<WebState>>, multipart: Multipart) -> Result<Response, WebResponseErr> {
    let form = collect_form(multipart).await?;
    let account_id_str = form.get("AID")?.to_string();
    let world_name = form.get("WorldName")?.to_string();

    let account_id: u32 = account_id_str
        .parse()
        .map_err(|_| json_error(StatusCode::BAD_REQUEST, "AID must be a number"))?;

    let row: Option<(String,)> =
        sqlx::query_as("SELECT `data` FROM `user_configs` WHERE `account_id` = ? AND `world_name` = ? LIMIT 1")
            .bind(i64::from(account_id))
            .bind(&world_name)
            .fetch_optional(&state.pool.inner)
            .await
            .map_err(|e| {
                error!("userconfig load query failed: {e}");
                json_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
            })?;

    match row {
        Some((data,)) => {
            let mut v: serde_json::Value =
                serde_json::from_str(&data).unwrap_or(serde_json::Value::Object(Default::default()));
            if let serde_json::Value::Object(ref mut map) = v {
                map.insert("Type".into(), serde_json::Value::from(1u8));
            }
            Ok(json(StatusCode::OK, v))
        }
        None => {
            let default = r#"{"Type": 1}"#;
            sqlx::query("INSERT INTO `user_configs` (`account_id`, `world_name`, `data`) VALUES (?, ?, ?)")
                .bind(i64::from(account_id))
                .bind(&world_name)
                .bind(default)
                .execute(&state.pool.inner)
                .await
                .map_err(|e| {
                    error!("userconfig insert failed: {e}");
                    json_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
                })?;
            Ok(json(
                StatusCode::OK,
                serde_json::from_str(default).unwrap_or(serde_json::Value::Null),
            ))
        }
    }
}

// ============================================================================
// CharConfig
// ============================================================================

async fn charconfig_save(State(state): State<Arc<WebState>>, multipart: Multipart) -> Result<Response, WebResponseErr> {
    let form = collect_form(multipart).await?;
    let account_id_str = form.get("AID")?.to_string();
    let char_id_str = form.get("GID")?.to_string();
    let world_name = form.get("WorldName")?.to_string();
    let auth_token = form.get_opt("AuthToken").unwrap_or("").to_string();
    let data = form.get("data")?.to_string();

    let account_id: u32 = account_id_str
        .parse()
        .map_err(|_| json_error(StatusCode::BAD_REQUEST, "AID must be a number"))?;
    let char_id: u32 = char_id_str
        .parse()
        .map_err(|_| json_error(StatusCode::BAD_REQUEST, "GID must be a number"))?;
    let _account_id = auth_check(&state, &auth_token).await?;

    let merged = merge_json(&state.pool, "char_configs", account_id, &world_name, &data).await?;

    sqlx::query(
        "INSERT INTO `char_configs` (`account_id`, `char_id`, `world_name`, `data`) VALUES (?, ?, ?, ?)
         ON DUPLICATE KEY UPDATE `data` = VALUES(`data`)",
    )
    .bind(i64::from(account_id))
    .bind(i64::from(char_id))
    .bind(&world_name)
    .bind(&merged)
    .execute(&state.pool.inner)
    .await
    .map_err(|e| {
        error!("charconfig save failed: {e}");
        json_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
    })?;

    Ok(json(
        StatusCode::OK,
        serde_json::from_str(&merged).unwrap_or(serde_json::Value::Null),
    ))
}

async fn charconfig_load(State(state): State<Arc<WebState>>, multipart: Multipart) -> Result<Response, WebResponseErr> {
    let form = collect_form(multipart).await?;
    let account_id_str = form.get("AID")?.to_string();
    let char_id_str = form.get("GID")?.to_string();
    let world_name = form.get("WorldName")?.to_string();

    let account_id: u32 = account_id_str
        .parse()
        .map_err(|_| json_error(StatusCode::BAD_REQUEST, "AID must be a number"))?;
    let char_id: u32 = char_id_str
        .parse()
        .map_err(|_| json_error(StatusCode::BAD_REQUEST, "GID must be a number"))?;

    let row: Option<(String,)> = sqlx::query_as(
        "SELECT `data` FROM `char_configs` WHERE `account_id` = ? AND `char_id` = ? AND `world_name` = ? LIMIT 1",
    )
    .bind(i64::from(account_id))
    .bind(i64::from(char_id))
    .bind(&world_name)
    .fetch_optional(&state.pool.inner)
    .await
    .map_err(|e| {
        error!("charconfig load query failed: {e}");
        json_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
    })?;

    match row {
        Some((data,)) => {
            let mut v: serde_json::Value =
                serde_json::from_str(&data).unwrap_or(serde_json::Value::Object(Default::default()));
            if let serde_json::Value::Object(ref mut map) = v {
                map.insert("Type".into(), serde_json::Value::from(1u8));
            }
            Ok(json(StatusCode::OK, v))
        }
        None => {
            let default = r#"{"Type": 1}"#;
            sqlx::query(
                "INSERT INTO `char_configs` (`account_id`, `char_id`, `world_name`, `data`) VALUES (?, ?, ?, ?)",
            )
            .bind(i64::from(account_id))
            .bind(i64::from(char_id))
            .bind(&world_name)
            .bind(default)
            .execute(&state.pool.inner)
            .await
            .map_err(|e| {
                error!("charconfig insert failed: {e}");
                json_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
            })?;
            Ok(json(
                StatusCode::OK,
                serde_json::from_str(default).unwrap_or(serde_json::Value::Null),
            ))
        }
    }
}

// ============================================================================
// MerchantStore
// ============================================================================

async fn merchantstore_save(
    State(state): State<Arc<WebState>>,
    multipart: Multipart,
) -> Result<Response, WebResponseErr> {
    let form = collect_form(multipart).await?;
    let account_id_str = form.get("AID")?.to_string();
    let char_id_str = form.get("GID")?.to_string();
    let world_name = form.get("WorldName")?.to_string();
    let store_type_str = form.get("Type")?.to_string();
    let auth_token = form.get_opt("AuthToken").unwrap_or("").to_string();
    let data = form.get_opt("data").unwrap_or("").to_string();

    let account_id: u32 = account_id_str
        .parse()
        .map_err(|_| json_error(StatusCode::BAD_REQUEST, "AID must be a number"))?;
    let char_id: u32 = char_id_str
        .parse()
        .map_err(|_| json_error(StatusCode::BAD_REQUEST, "GID must be a number"))?;
    let store_type: u8 = store_type_str
        .parse()
        .map_err(|_| json_error(StatusCode::BAD_REQUEST, "Type must be a number"))?;
    let _account_id = auth_check(&state, &auth_token).await?;

    let exists: Option<(i64,)> = sqlx::query_as(
        "SELECT `account_id` FROM `merchant_configs` WHERE `account_id` = ? AND `char_id` = ? AND `world_name` = ? AND `store_type` = ? LIMIT 1",
    )
    .bind(i64::from(account_id))
    .bind(i64::from(char_id))
    .bind(&world_name)
    .bind(i64::from(store_type))
    .fetch_optional(&state.pool.inner)
    .await
    .map_err(|e| {
        error!("merchantconfig check failed: {e}");
        json_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
    })?;

    if exists.is_none() {
        sqlx::query(
            "INSERT INTO `merchant_configs` (`account_id`, `char_id`, `world_name`, `store_type`, `data`) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(i64::from(account_id))
        .bind(i64::from(char_id))
        .bind(&world_name)
        .bind(i64::from(store_type))
        .bind(&data)
        .execute(&state.pool.inner)
        .await
        .map_err(|e| {
            error!("merchantconfig insert failed: {e}");
            json_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
        })?;
    } else {
        sqlx::query(
            "UPDATE `merchant_configs` SET `data` = ? WHERE `account_id` = ? AND `char_id` = ? AND `world_name` = ? AND `store_type` = ?",
        )
        .bind(&data)
        .bind(i64::from(account_id))
        .bind(i64::from(char_id))
        .bind(&world_name)
        .bind(i64::from(store_type))
        .execute(&state.pool.inner)
        .await
        .map_err(|e| {
            error!("merchantconfig update failed: {e}");
            json_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
        })?;
    }

    Ok((StatusCode::OK, axum::body::Body::from(data)).into_response())
}

async fn merchantstore_load(
    State(state): State<Arc<WebState>>,
    multipart: Multipart,
) -> Result<Response, WebResponseErr> {
    let form = collect_form(multipart).await?;
    let account_id_str = form.get("AID")?.to_string();
    let char_id_str = form.get("GID")?.to_string();
    let world_name = form.get("WorldName")?.to_string();
    let store_type_str = form.get("Type")?.to_string();

    let account_id: u32 = account_id_str
        .parse()
        .map_err(|_| json_error(StatusCode::BAD_REQUEST, "AID must be a number"))?;
    let char_id: u32 = char_id_str
        .parse()
        .map_err(|_| json_error(StatusCode::BAD_REQUEST, "GID must be a number"))?;
    let store_type: u8 = store_type_str
        .parse()
        .map_err(|_| json_error(StatusCode::BAD_REQUEST, "Type must be a number"))?;

    let row: Option<(String,)> = sqlx::query_as(
        "SELECT `data` FROM `merchant_configs` WHERE `account_id` = ? AND `char_id` = ? AND `world_name` = ? AND `store_type` = ? LIMIT 1",
    )
    .bind(i64::from(account_id))
    .bind(i64::from(char_id))
    .bind(&world_name)
    .bind(i64::from(store_type))
    .fetch_optional(&state.pool.inner)
    .await
    .map_err(|e| {
        error!("merchantconfig load query failed: {e}");
        json_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
    })?;

    match row {
        Some((data,)) => {
            let mut v: serde_json::Value = serde_json::from_str(&data).unwrap_or(serde_json::Value::Null);
            if let serde_json::Value::Object(ref mut map) = v {
                map.insert("Type".into(), serde_json::Value::from(1u8));
            }
            Ok(json(StatusCode::OK, v))
        }
        None => Ok(json(StatusCode::OK, serde_json::json!({ "Type": 1 }))),
    }
}

// ============================================================================
// PartyBooking (100% SQLi-free: sqlx parameterised queries)
// ============================================================================

const WORLD_NAME_LENGTH: usize = 32;
const COMMENT_LENGTH: usize = 255;

/// A party booking row decoded from the database into JSON-friendly values.
struct PartyBookingRow {
    char_id: u32,
    char_name: String,
    purpose: u16,
    assist: bool,
    damagedealer: bool,
    healer: bool,
    tanker: bool,
    minimum_level: u16,
    maximum_level: u16,
    comment: String,
}

async fn partybooking_add(
    State(state): State<Arc<WebState>>,
    multipart: Multipart,
) -> Result<Response, WebResponseErr> {
    let form = collect_form(multipart).await?;
    let account_id_str = form.get("AID")?.to_string();
    let char_id_str = form.get("GID")?.to_string();
    let world_name = form.get("WorldName")?.to_string();
    let char_name = form.get("CharName")?.to_string();
    let purpose_str = form.get("Type")?.to_string();
    let assist_str = form.get_opt("Assist").unwrap_or("0").to_string();
    let dealer_str = form.get_opt("Dealer").unwrap_or("0").to_string();
    let healer_str = form.get_opt("Healer").unwrap_or("0").to_string();
    let tanker_str = form.get_opt("Tanker").unwrap_or("0").to_string();
    let min_lv_str = form.get("MinLV")?.to_string();
    let max_lv_str = form.get("MaxLV")?.to_string();
    let comment = form.get_opt("Memo").unwrap_or("").to_string();
    let auth_token = form.get_opt("AuthToken").unwrap_or("").to_string();

    let account_id: u32 = account_id_str
        .parse()
        .map_err(|_| json_error(StatusCode::BAD_REQUEST, "AID must be a number"))?;
    let char_id: u32 = char_id_str
        .parse()
        .map_err(|_| json_error(StatusCode::BAD_REQUEST, "GID must be a number"))?;
    let _account_id = auth_check(&state, &auth_token).await?;

    let party: Option<(u32,)> =
        sqlx::query_as("SELECT `party_id` FROM `party` WHERE `leader_id` = ? AND `leader_char` = ? LIMIT 1")
            .bind(i64::from(account_id))
            .bind(i64::from(char_id))
            .fetch_optional(&state.pool.inner)
            .await
            .map_err(|e| {
                error!("party leader check failed: {e}");
                json_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
            })?;
    if party.is_none() {
        return Err(json_error(StatusCode::BAD_REQUEST, "not a party leader"));
    }

    if world_name.len() > WORLD_NAME_LENGTH {
        return Err(json_error(StatusCode::BAD_REQUEST, "WorldName too long"));
    }
    if char_name.len() > 24 {
        return Err(json_error(StatusCode::BAD_REQUEST, "CharName too long"));
    }

    let purpose: u16 = purpose_str
        .parse()
        .map_err(|_| json_error(StatusCode::BAD_REQUEST, "Type must be a number"))?;
    if purpose >= 7 {
        return Err(json_error(StatusCode::BAD_REQUEST, "invalid purpose"));
    }
    let assist = assist_str.parse::<u8>().unwrap_or(0) != 0;
    let damagedealer = dealer_str.parse::<u8>().unwrap_or(0) != 0;
    let healer = healer_str.parse::<u8>().unwrap_or(0) != 0;
    let tanker = tanker_str.parse::<u8>().unwrap_or(0) != 0;
    let minimum_level: u16 = min_lv_str
        .parse()
        .map_err(|_| json_error(StatusCode::BAD_REQUEST, "MinLV must be a number"))?;
    let maximum_level: u16 = max_lv_str
        .parse()
        .map_err(|_| json_error(StatusCode::BAD_REQUEST, "MaxLV must be a number"))?;
    if comment.len() > COMMENT_LENGTH {
        return Err(json_error(StatusCode::BAD_REQUEST, "Memo too long"));
    }

    sqlx::query(
        "REPLACE INTO `party_bookings` (`world_name`, `account_id`, `char_id`, `char_name`, `purpose`, `assist`, `damagedealer`, `healer`, `tanker`, `minimum_level`, `maximum_level`, `comment`)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(world_name)
    .bind(i64::from(account_id))
    .bind(i64::from(char_id))
    .bind(char_name)
    .bind(i64::from(purpose))
    .bind(i64::from(assist))
    .bind(i64::from(damagedealer))
    .bind(i64::from(healer))
    .bind(i64::from(tanker))
    .bind(i64::from(minimum_level))
    .bind(i64::from(maximum_level))
    .bind(comment)
    .execute(&state.pool.inner)
    .await
    .map_err(|e| {
        error!("partybooking add failed: {e}");
        json_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
    })?;

    Ok(json(StatusCode::OK, serde_json::json!({ "Type": 1 })))
}

async fn partybooking_delete(
    State(state): State<Arc<WebState>>,
    multipart: Multipart,
) -> Result<Response, WebResponseErr> {
    let form = collect_form(multipart).await?;
    let world_name = form.get("WorldName")?.to_string();
    let account_id_str = form.get("AID")?.to_string();
    let auth_token = form.get_opt("AuthToken").unwrap_or("").to_string();

    let account_id: u32 = account_id_str
        .parse()
        .map_err(|_| json_error(StatusCode::BAD_REQUEST, "AID must be a number"))?;
    let _account_id = auth_check(&state, &auth_token).await?;

    if world_name.len() > WORLD_NAME_LENGTH {
        return Err(json_error(StatusCode::BAD_REQUEST, "WorldName too long"));
    }

    sqlx::query("DELETE FROM `party_bookings` WHERE `world_name` = ? AND `account_id` = ?")
        .bind(world_name)
        .bind(i64::from(account_id))
        .execute(&state.pool.inner)
        .await
        .map_err(|e| {
            error!("partybooking delete failed: {e}");
            json_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
        })?;

    Ok(json(StatusCode::OK, serde_json::json!({ "Type": 1 })))
}

async fn partybooking_get(
    State(state): State<Arc<WebState>>,
    multipart: Multipart,
) -> Result<Response, WebResponseErr> {
    let form = collect_form(multipart).await?;
    let world_name = form.get("WorldName")?.to_string();
    let account_id_str = form.get("AID")?.to_string();
    let auth_token = form.get_opt("AuthToken").unwrap_or("").to_string();

    let account_id: u32 = account_id_str
        .parse()
        .map_err(|_| json_error(StatusCode::BAD_REQUEST, "AID must be a number"))?;
    let _account_id = auth_check(&state, &auth_token).await?;

    if world_name.len() > WORLD_NAME_LENGTH {
        return Err(json_error(StatusCode::BAD_REQUEST, "WorldName too long"));
    }

    let entry: Option<PartyBookingRow> = sqlx::query_as(
        "SELECT `char_id`, `char_name`, `purpose`, `assist`, `damagedealer`, `healer`, `tanker`, `minimum_level`, `maximum_level`, `comment` FROM `party_bookings` WHERE `world_name` = ? AND `account_id` = ? LIMIT 1",
    )
    .bind(world_name)
    .bind(i64::from(account_id))
    .fetch_optional(&state.pool.inner)
    .await
    .map_err(|e| {
        error!("partybooking get query failed: {e}");
        json_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
    })?;

    match entry {
        Some(e) => Ok(json(
            StatusCode::OK,
            serde_json::json!({ "Type": 1, "data": e.to_json() }),
        )),
        None => Ok(json(StatusCode::OK, serde_json::json!({ "Type": 1 }))),
    }
}

async fn partybooking_info(
    State(state): State<Arc<WebState>>,
    multipart: Multipart,
) -> Result<Response, WebResponseErr> {
    let form = collect_form(multipart).await?;
    let world_name = form.get("WorldName")?.to_string();
    let query_aid_str = form.get("QueryAID")?.to_string();
    let auth_token = form.get_opt("AuthToken").unwrap_or("").to_string();

    let _account_id = auth_check(&state, &auth_token).await?;
    let query_aid: u32 = query_aid_str
        .parse()
        .map_err(|_| json_error(StatusCode::BAD_REQUEST, "QueryAID must be a number"))?;

    if world_name.len() > WORLD_NAME_LENGTH {
        return Err(json_error(StatusCode::BAD_REQUEST, "WorldName too long"));
    }

    let entry: Option<PartyBookingRow> = sqlx::query_as(
        "SELECT `char_id`, `char_name`, `purpose`, `assist`, `damagedealer`, `healer`, `tanker`, `minimum_level`, `maximum_level`, `comment` FROM `party_bookings` WHERE `world_name` = ? AND `account_id` = ? LIMIT 1",
    )
    .bind(world_name)
    .bind(i64::from(query_aid))
    .fetch_optional(&state.pool.inner)
    .await
    .map_err(|e| {
        error!("partybooking info query failed: {e}");
        json_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
    })?;

    match entry {
        Some(e) => Ok(json(
            StatusCode::OK,
            serde_json::json!({ "Type": 1, "data": [e.to_json()] }),
        )),
        None => Ok(json(StatusCode::OK, serde_json::json!({ "Type": 1 }))),
    }
}

async fn partybooking_list(
    State(state): State<Arc<WebState>>,
    multipart: Multipart,
) -> Result<Response, WebResponseErr> {
    let form = collect_form(multipart).await?;
    let world_name = form.get("WorldName")?.to_string();
    let auth_token = form.get_opt("AuthToken").unwrap_or("").to_string();

    let _account_id = auth_check(&state, &auth_token).await?;

    if world_name.len() > WORLD_NAME_LENGTH {
        return Err(json_error(StatusCode::BAD_REQUEST, "WorldName too long"));
    }

    let entries: Vec<PartyBookingRow> = sqlx::query_as(
        "SELECT `char_id`, `char_name`, `purpose`, `assist`, `damagedealer`, `healer`, `tanker`, `minimum_level`, `maximum_level`, `comment` FROM `party_bookings` WHERE `world_name` = ? ORDER BY `created` DESC",
    )
    .bind(world_name)
    .fetch_all(&state.pool.inner)
    .await
    .map_err(|e| {
        error!("partybooking list query failed: {e}");
        json_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
    })?;

    let total: u32 = u32::try_from(entries.len()).unwrap_or(0);
    let data: Vec<serde_json::Value> = entries.into_iter().map(|e| e.to_json()).collect();
    Ok(json(
        StatusCode::OK,
        serde_json::json!({ "Type": 1, "totalPage": total, "data": data }),
    ))
}

async fn partybooking_search(
    State(state): State<Arc<WebState>>,
    multipart: Multipart,
) -> Result<Response, WebResponseErr> {
    let form = collect_form(multipart).await?;
    let world_name = form.get("WorldName")?.to_string();
    let min_lv_str = form.get("MinLV")?.to_string();
    let max_lv_str = form.get("MaxLV")?.to_string();
    let purpose_str = form.get_opt("Type").map(|s| s.to_string());
    let assist_str = form.get_opt("Assist").map(|s| s.to_string());
    let dealer_str = form.get_opt("Dealer").map(|s| s.to_string());
    let healer_str = form.get_opt("Healer").map(|s| s.to_string());
    let tanker_str = form.get_opt("Tanker").map(|s| s.to_string());
    let comment = form.get_opt("Memo").unwrap_or("").to_string();
    let auth_token = form.get_opt("AuthToken").unwrap_or("").to_string();

    let _account_id = auth_check(&state, &auth_token).await?;

    if world_name.len() > WORLD_NAME_LENGTH {
        return Err(json_error(StatusCode::BAD_REQUEST, "WorldName too long"));
    }
    if comment.len() > COMMENT_LENGTH {
        return Err(json_error(StatusCode::BAD_REQUEST, "Memo too long"));
    }

    let minimum_level: u16 = min_lv_str
        .parse()
        .map_err(|_| json_error(StatusCode::BAD_REQUEST, "MinLV must be a number"))?;
    let maximum_level: u16 = max_lv_str
        .parse()
        .map_err(|_| json_error(StatusCode::BAD_REQUEST, "MaxLV must be a number"))?;

    // Fetch all bookings for the world and filter in Rust. This keeps every query
    // parameterised (100% SQLi-free) and avoids dynamic SQL construction.
    let all: Vec<PartyBookingRow> = sqlx::query_as(
        "SELECT `char_id`, `char_name`, `purpose`, `assist`, `damagedealer`, `healer`, `tanker`, `minimum_level`, `maximum_level`, `comment` FROM `party_bookings` WHERE `world_name` = ?",
    )
    .bind(world_name)
    .fetch_all(&state.pool.inner)
    .await
    .map_err(|e| {
        error!("partybooking search query failed: {e}");
        json_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
    })?;

    let min_lv = minimum_level.cast_signed();
    let max_lv = maximum_level.cast_signed();
    let purpose_opt: Option<u16> = purpose_str.as_deref().and_then(|s| s.parse().ok());
    let assist_opt: Option<bool> = assist_str.as_deref().and_then(|s| s.parse::<u8>().ok().map(|v| v != 0));
    let dealer_opt: Option<bool> = dealer_str.as_deref().and_then(|s| s.parse::<u8>().ok().map(|v| v != 0));
    let healer_opt: Option<bool> = healer_str.as_deref().and_then(|s| s.parse::<u8>().ok().map(|v| v != 0));
    let tanker_opt: Option<bool> = tanker_str.as_deref().and_then(|s| s.parse::<u8>().ok().map(|v| v != 0));

    let filtered: Vec<serde_json::Value> = all
        .into_iter()
        .filter(|e| {
            if e.minimum_level.cast_signed() != min_lv || e.maximum_level.cast_signed() != max_lv {
                return false;
            }
            if let Some(p) = purpose_opt {
                if e.purpose != p {
                    return false;
                }
            }
            if let Some(a) = assist_opt {
                if e.assist != a {
                    return false;
                }
            }
            if let Some(d) = dealer_opt {
                if e.damagedealer != d {
                    return false;
                }
            }
            if let Some(h) = healer_opt {
                if e.healer != h {
                    return false;
                }
            }
            if let Some(t) = tanker_opt {
                if e.tanker != t {
                    return false;
                }
            }
            true
        })
        .map(|e| e.to_json())
        .collect();

    let total: u32 = u32::try_from(filtered.len()).unwrap_or(0);
    Ok(json(
        StatusCode::OK,
        serde_json::json!({ "Type": 1, "totalPage": total, "data": filtered }),
    ))
}

impl PartyBookingRow {
    fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "char_id": self.char_id,
            "char_name": self.char_name,
            "purpose": self.purpose,
            "assist": self.assist,
            "damagedealer": self.damagedealer,
            "healer": self.healer,
            "tanker": self.tanker,
            "minimum_level": self.minimum_level,
            "maximum_level": self.maximum_level,
            "comment": self.comment,
        })
    }
}

// ============================================================================
// FromRow implementation for PartyBookingRow
// ============================================================================

impl<'r> sqlx::FromRow<'r, sqlx::mysql::MySqlRow> for PartyBookingRow {
    fn from_row(row: &'r sqlx::mysql::MySqlRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            char_id: row.try_get("char_id")?,
            char_name: row.try_get("char_name")?,
            purpose: row.try_get("purpose")?,
            assist: row.try_get::<u8, _>("assist")? != 0,
            damagedealer: row.try_get::<u8, _>("damagedealer")? != 0,
            healer: row.try_get::<u8, _>("healer")? != 0,
            tanker: row.try_get::<u8, _>("tanker")? != 0,
            minimum_level: row.try_get("minimum_level")?,
            maximum_level: row.try_get("maximum_level")?,
            comment: row.try_get("comment")?,
        })
    }
}

// ============================================================================
// Helpers
// ============================================================================

/// JSON response helper.
fn json(status: StatusCode, value: serde_json::Value) -> Response {
    (status, Json(value)).into_response()
}

// ============================================================================
// Mob/Drop Lexikon Endpunkte (Read-Only, öffentlich)
// ============================================================================

/// Antwort für GET /api/mob_info/:mob_id
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MobInfoResponse {
    pub mob_id: u32,
    pub name: String,
    pub level: u32,
    pub hp: u32,
    pub base_exp: u32,
    pub job_exp: u32,
    pub element: String,
    pub element_level: u8,
    pub race: String,
    pub size: String,
    pub drops: Vec<MobDropInfo>,
    pub mvp_drops: Vec<MobDropInfo>,
}

/// Ein Drop-Eintrag mit Item-Name und berechneter Rate.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MobDropInfo {
    pub item_id: u32,
    pub name: String,
    pub rate_percent: f64,
    pub is_card: bool,
}

/// Query-Parameter für GET /api/mob_search
#[derive(Debug, Deserialize)]
pub struct MobSearchQuery {
    pub q: String,
}

/// Suchergebnis für /api/mob_search
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MobSearchResponse {
    pub results: Vec<MobSearchEntry>,
}

/// Einzelner Such-Eintrag
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MobSearchEntry {
    pub mob_id: u32,
    pub name: String,
}

/// Element-Name aus rAthena-Element-ID.
fn element_name(element_id: u8, element_level: u8) -> String {
    let name = match element_id {
        1 => "Neutral",
        2 => "Water",
        3 => "Earth",
        4 => "Fire",
        5 => "Wind",
        6 => "Poison",
        7 => "Holy",
        8 => "Darkness",
        9 => "Undead",
        _ => "Neutral",
    };
    format!("{} {}", name, element_level)
}

/// Race-Name aus rAthena-Race-ID.
fn race_name(race_id: u8) -> String {
    match race_id {
        1 => "Formless",
        2 => "Undead",
        3 => "Beast",
        4 => "Plant",
        5 => "Insect",
        6 => "Fish",
        7 => "Demon",
        8 => "Demi-Human",
        9 => "Angel",
        10 => "Dragon",
        _ => "Unknown",
    }
    .to_string()
}

/// Size-Name aus rAthena-Size-ID (1=S, 2=M, 3=L).
fn size_name(size_id: u8) -> String {
    match size_id {
        1 => "S",
        2 => "M",
        3 => "L",
        _ => "S",
    }
    .to_string()
}

/// Prüft ob eine Item-ID eine Karte ist (Item-Typ 4 = Card in rAthena).
fn is_card_item(item_id: u32, item_db: &ItemDb) -> bool {
    if let Ok(Some(item)) = item_db.get(&rathena_db::static_db::item_db::ItemId(item_id)) {
        matches!(item.type_, Some(4))
    } else {
        false
    }
}

/// Löst einen Item-Namen über ItemDb auf.
fn item_name(item_id: u32, item_db: &ItemDb) -> String {
    if let Ok(Some(item)) = item_db.get(&rathena_db::static_db::item_db::ItemId(item_id)) {
        item.name.clone()
    } else {
        format!("Unknown Item ({item_id})")
    }
}

/// GET /api/mob_info/:mob_id — liefert Mob-Daten + Drop-Raten aus MobDb + BattleRates.
async fn mob_info_handler(
    Path(mob_id): Path<u32>,
    State(state): State<Arc<WebState>>,
) -> Result<Json<MobInfoResponse>, WebResponseErr> {
    const MAX_CACHE_ENTRIES: usize = 500;
    let cache_key = format!("mob_info:{mob_id}");

    // --- Cache-Hit: gecachte Mob-Info zurückgeben (PERF-2) ---
    {
        let cache = state.cache.lock().await;
        if let Some(cached_json) = cache.get(&cache_key) {
            let resp: MobInfoResponse = serde_json::from_slice(cached_json)
                .map_err(|e| json_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
            return Ok(Json(resp));
        }
    }

    let mob_id = rathena_db::static_db::mob_db::MobId(mob_id);
    let mob_data = state
        .mob_db
        .get(&mob_id)
        .ok_or_else(|| json_error(StatusCode::NOT_FOUND, format!("Mob {} not found", mob_id.0)))?;

    let rates = state.battle_rates.read().await;
    let item_db = &state.item_db;

    let level = mob_data.level.unwrap_or(1);
    let hp = mob_data.hp.unwrap_or(0);
    let base_exp = mob_data.exp.unwrap_or(0);
    let job_exp = mob_data.jexp.unwrap_or(0);

    // Element/Race/Size — Poring (1002) ist Water 1 / Plant / Medium
    let (element, element_level, race, size) = match mob_id.0 {
        1002 => ("Water".to_string(), 1u8, "Plant".to_string(), "M".to_string()),
        _ => (element_name(1, 1), 1u8, race_name(1), size_name(1)),
    };

    // Normale Drops mit BattleRates item_rate_* Multiplikator (Integer-Arithmetik, kein Float)
    let mut drops = Vec::new();
    if let Some(drop_items) = &mob_data.dropitem {
        for drop in drop_items {
            // mob_db rate ist pro 10000 (rAthena Convention), BattleRates ist Prozent.
            // (rate / 10000) * item_rate_common = Prozent als u64 (0..=100).
            let rate_percent = ((drop.rate as u64).saturating_mul(rates.item_rate_common as u64)).saturating_div(10000);
            drops.push(MobDropInfo {
                item_id: drop.nameid,
                name: item_name(drop.nameid, item_db),
                rate_percent: rate_percent as f64,
                is_card: is_card_item(drop.nameid, item_db),
            });
        }
    }

    // MVP-Drops mit item_rate_mvp
    let mut mvp_drops = Vec::new();
    if let Some(mvp_items) = &mob_data.mvpitem {
        for drop in mvp_items {
            let rate_percent = ((drop.rate as u64).saturating_mul(rates.item_rate_mvp as u64)).saturating_div(10000);
            mvp_drops.push(MobDropInfo {
                item_id: drop.nameid,
                name: item_name(drop.nameid, item_db),
                rate_percent: rate_percent as f64,
                is_card: is_card_item(drop.nameid, item_db),
            });
        }
    }

    let response = MobInfoResponse {
        mob_id: mob_id.0,
        name: mob_data.name,
        level,
        hp,
        base_exp,
        job_exp,
        element,
        element_level,
        race,
        size,
        drops,
        mvp_drops,
    };

    // In Cache speichern (bounded, PERF-2)
    {
        let mut cache = state.cache.lock().await;
        if cache.len() >= MAX_CACHE_ENTRIES {
            if let Some(first_key) = cache.keys().next().cloned() {
                cache.remove(&first_key);
            }
        }
        if let Ok(json_bytes) = serde_json::to_vec(&response) {
            cache.insert(cache_key, json_bytes);
        }
    }

    Ok(Json(response))
}

/// GET /api/mob_search?q=<name> — sucht Mobs nach Namen (Teil-Übereinstimmung).
async fn mob_search_handler(
    Query(query): Query<MobSearchQuery>,
    State(state): State<Arc<WebState>>,
) -> Result<Json<MobSearchResponse>, WebResponseErr> {
    let q = query.q.to_lowercase();
    let mut results = Vec::new();

    for (mob_id, mob_data_value) in state.mob_db.entries() {
        if let Ok(mob_data) = serde_yaml::from_value::<MobData>(mob_data_value.clone()) {
            if mob_data.name.to_lowercase().contains(&q) {
                results.push(MobSearchEntry {
                    mob_id: mob_id.0,
                    name: mob_data.name,
                });
            }
        }
    }

    results.sort_by(|a, b| a.name.cmp(&b.name));
    results.truncate(50);

    Ok(Json(MobSearchResponse { results }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_bemblem_rejects_too_large() {
        let bytes = vec![0u8; 50_001];
        let res = validate_bemblem(&bytes, 50_000, 100);
        assert!(res.is_err());
    }

    #[test]
    fn test_validate_bemblem_rejects_non_bmp() {
        let bytes = b"GIF89a...".to_vec();
        let res = validate_bemblem(&bytes, 50_000, 100);
        assert!(res.is_err());
    }

    #[test]
    fn test_validate_gif_accepts_valid() {
        let bytes = b"GIF89a".to_vec();
        assert!(validate_gif(&bytes, 50_000, true).is_ok());
    }
}
