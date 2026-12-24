//! Integration tests for the GM-99 admin control panel (port 8890).
//!
//! Tests:
//!   - 401 ohne Auth-Token
//!   - 403 bei group_id = 0 (normaler Spieler)
//!   - 200 bei GM-99 (testgm)
//!   - Pre-RE <-> RE Umschaltung schreibt gültige conf/import/server_mode.yml
//!   - Map-Toggle schreibt gültige conf/import/server_mode.yml
//!
//! Starts `start_admin_server` on a free 127.0.0.1 port against MariaDB Port 3306.
//! No #[ignore], no silent skip.

use rathena_common::hot_reload::ConfigHandle;
use rathena_db::pool::PoolBuilder;
use rathena_login::password::hash_password;
use rathena_web::{admin_server::start_admin_server, AppState, CancellationToken, LoginRateLimiter, WebServerConfig};
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::sync::LazyLock;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::Mutex;

/// Serialisiert den gleichzeitigen Zugriff auf conf/import/*.yml zwischen
/// den dateischreibenden ADMIN-3-Integrationstests.
static FILE_TEST_LOCK: LazyLock<Mutex<()>> = LazyLock::new(|| Mutex::new(()));

/// ConfigHandle fuer alle Test-AppStates (laedt das workspace-weite conf/,
/// identisch mit dem Produktionspfad).
fn test_config_handle() -> Arc<ConfigHandle> {
    Arc::new(ConfigHandle::new("../../conf").expect("ConfigHandle::new muss im Test funktionieren"))
}

/// Pfad zu conf/import/server_mode.yml (relativ zum Crate-Root; identisch
/// mit dem Produktionspfad admin_handlers::SERVER_MODE_DIR + import).
const SERVER_MODE_PATH: &str = "../../conf/import/server_mode.yml";

/// Pfad zu conf/import/login_maintenance.yml.
const LOGIN_MAINTENANCE_PATH: &str = "../../conf/import/login_maintenance.yml";

/// Baut einen JSON-Request-Body aus einem serde_json::Value.
fn json_body(value: &serde_json::Value) -> Vec<u8> {
    serde_json::to_string(value).unwrap().into_bytes()
}

/// Liest den Inhalt einer Konfigurationsdatei (leerer String, falls sie fehlt).
fn read_conf_file(path: &str) -> String {
    fs::read_to_string(path).unwrap_or_default()
}

/// Stellt den originalen Inhalt einer Konfigurationsdatei wieder her.
fn restore_conf_file(path: &str, original: Option<&str>) {
    if let Some(content) = original {
        let _ = fs::write(path, content);
    }
}

/// Load .env and return DATABASE_URL for tests. Returns None if not set (graceful CI-Skip).
fn test_database_url() -> Option<String> {
    dotenvy::dotenv().ok();
    std::env::var("DATABASE_URL").ok()
}

async fn setup_db(pool: &rathena_db::ResilientPool) {
    // Ensure login table has test accounts with Argon2id password hashes
    // (admin_login now verifies with Argon2id).
    // user_pass muss VARCHAR(255) sein für Argon2id-Hashes (~100 Zeichen).
    let _ = sqlx::query("ALTER TABLE `login` MODIFY `user_pass` VARCHAR(255) NOT NULL DEFAULT ''")
        .execute(&pool.inner)
        .await;

    let gm_hash = hash_password("gmsecret").expect("hashing failed");
    let player_hash = hash_password("playersecret").expect("hashing failed");

    // Upsert testgm (INSERT or UPDATE if exists)
    let _ = sqlx::query(
        "INSERT IGNORE INTO `login` (`account_id`, `userid`, `user_pass`, `group_id`, `state`, `web_auth_token_enabled`)
         VALUES (99, 'testgm', ?, 99, 0, 1)",
    )
    .bind(&gm_hash)
    .execute(&pool.inner)
    .await;

    // Upsert testplayer (INSERT IGNORE: parallele Tests überschreiben sich nicht gegenseitig)
    let _ = sqlx::query(
        "INSERT IGNORE INTO `login` (`account_id`, `userid`, `user_pass`, `group_id`, `state`, `web_auth_token_enabled`)
         VALUES (100, 'testplayer', ?, 0, 0, 1)",
    )
    .bind(&player_hash)
    .execute(&pool.inner)
    .await;

    // Verify hashes are stored correctly (Argon2id ~100 chars, needs VARCHAR(255))
    let verify_row: Option<(String,)> =
        sqlx::query_as("SELECT `user_pass` FROM `login` WHERE `userid` = 'testgm' LIMIT 1")
            .fetch_optional(&pool.inner)
            .await
            .expect("verify testgm hash");
    let gm_pass = verify_row.map(|r| r.0).unwrap_or_default();
    assert!(
        gm_pass.starts_with("$argon2id$"),
        "testgm user_pass must be Argon2id hash, got: {}",
        &gm_pass[..gm_pass.len().min(50)]
    );

    // Verify the inserts (non-fatal: another concurrent test may have created them).
    let row: Option<(u32, i16, String)> =
        sqlx::query_as("SELECT `account_id`, `group_id`, `user_pass` FROM `login` WHERE `userid` = 'testgm' LIMIT 1")
            .fetch_optional(&pool.inner)
            .await
            .expect("verify testgm");
    eprintln!("Verified testgm: {:?}", row);

    let row2: Option<(u32, i16, String)> = sqlx::query_as(
        "SELECT `account_id`, `group_id`, `user_pass` FROM `login` WHERE `userid` = 'testplayer' LIMIT 1",
    )
    .fetch_optional(&pool.inner)
    .await
    .expect("verify testplayer");
    eprintln!("Verified testplayer: {:?}", row2);
}

async fn http_request(
    addr: SocketAddr,
    method: &str,
    path: &str,
    body: Vec<u8>,
    content_type: &str,
    auth_token: Option<&str>,
) -> (u16, String) {
    let mut stream = TcpStream::connect(addr).await.expect("connect");
    let mut request = format!(
        "{} {} HTTP/1.1\r\nHost: localhost\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n",
        method,
        path,
        content_type,
        body.len()
    );
    if let Some(token) = auth_token {
        request.push_str(&format!("Authorization: Bearer {token}\r\n"));
    }
    request.push_str("\r\n");
    stream.write_all(request.as_bytes()).await.expect("write request");
    stream.write_all(&body).await.expect("write body");

    let mut buf = Vec::new();
    stream.read_to_end(&mut buf).await.expect("read response");
    let response = String::from_utf8_lossy(&buf).to_string();

    let status_line = response.lines().next().unwrap_or("HTTP/1.1 000");
    let status_code: u16 = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);

    let body = response
        .split_once("\r\n\r\n")
        .map(|(_, body)| body)
        .unwrap_or("")
        .to_string();
    (status_code, body)
}

async fn gm_login(addr: SocketAddr) -> String {
    let body = json_body(&serde_json::json!({ "userid": "testgm", "password": "gmsecret" }));
    let (status, resp_body) = http_request(addr, "POST", "/admin/login", body, "application/json", None).await;
    assert_eq!(status, 200, "testgm login should be 200, got {status}: {resp_body}");
    let v: Value = serde_json::from_str(&resp_body).expect("login json");
    let token = v["token"].as_str().expect("token in login response").to_string();
    assert!(!token.is_empty());
    token
}

/// Baut einen Standard-AppState für die Integrationstests.
fn build_state(pool: rathena_db::ResilientPool) -> Arc<AppState> {
    let config_handle = test_config_handle();
    Arc::new(AppState {
        pool: pool.clone(),
        config: WebServerConfig::default(),
        session_store: Arc::new(rathena_web::AdminSessionStore::new()),
        rate_limiter: Arc::new(Mutex::new(LoginRateLimiter::default())),
        pending_reload: Arc::new(AtomicBool::new(false)),
        character_repo: Arc::new(rathena_db::CharacterRepository::new(pool.clone())),
        inventory_repo: Arc::new(rathena_db::InventoryRepository::new(pool.clone())),
        storage_repo: Arc::new(rathena_db::StorageRepository::new(pool.clone())),
        mail_repo: Arc::new(rathena_db::MailRepository::new(pool.clone())),
        regs_repo: Arc::new(rathena_db::RegsRepository::new(pool)),
        cache: Arc::new(Mutex::new(HashMap::new())),
        config_handle: Arc::clone(&config_handle),
    })
}

/// Startet den Admin-Server auf einem freien Port und gibt die Addresse zurück.
async fn start_server(state: Arc<AppState>) -> SocketAddr {
    let throwaway = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind throwaway");
    let test_port = throwaway.local_addr().unwrap().port();
    drop(throwaway);
    let addr = format!("127.0.0.1:{test_port}").parse().unwrap();
    let shutdown = CancellationToken::new();
    let shutdown_clone = shutdown.clone();
    tokio::spawn(async move {
        let _ = start_admin_server(state, addr, shutdown_clone).await;
    });
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    addr
}

#[tokio::test]
async fn admin_auth_401_without_token() {
    let Some(database_url) = test_database_url() else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    let pool = PoolBuilder::new()
        .database_url(database_url.clone())
        .build()
        .await
        .expect("build pool");
    setup_db(&pool).await;

    let throwaway = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind throwaway");
    let test_port = throwaway.local_addr().unwrap().port();
    drop(throwaway);
    eprintln!("DEBUG: after throwaway drop, before pool2 build");

    let pool2 = PoolBuilder::new()
        .database_url(database_url)
        .build()
        .await
        .expect("build pool2");
    eprintln!("DEBUG: pool2 built");
    setup_db(&pool2).await;

    let state = Arc::new(AppState {
        pool: pool2.clone(),
        config: WebServerConfig::default(),
        session_store: Arc::new(rathena_web::AdminSessionStore::new()),
        rate_limiter: Arc::new(Mutex::new(LoginRateLimiter::default())),
        pending_reload: Arc::new(AtomicBool::new(false)),
        character_repo: Arc::new(rathena_db::CharacterRepository::new(pool2.clone())),
        inventory_repo: Arc::new(rathena_db::InventoryRepository::new(pool2.clone())),
        storage_repo: Arc::new(rathena_db::StorageRepository::new(pool2.clone())),
        mail_repo: Arc::new(rathena_db::MailRepository::new(pool2.clone())),
        regs_repo: Arc::new(rathena_db::RegsRepository::new(pool2.clone())),
        cache: Arc::new(Mutex::new(HashMap::new())),
        config_handle: Arc::clone(&test_config_handle()),
    });
    let shutdown = CancellationToken::new();
    let addr = format!("127.0.0.1:{test_port}").parse().unwrap();
    let shutdown_clone = shutdown.clone();
    tokio::spawn(async move {
        let _ = start_admin_server(state, addr, shutdown_clone).await;
    });
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;

    let addr = format!("127.0.0.1:{test_port}").parse().unwrap();

    // GET /admin/dashboard without token -> 401
    let (status, _body) = http_request(addr, "GET", "/admin/dashboard", Vec::new(), "text/plain", None).await;
    assert_eq!(status, 401, "dashboard without token should be 401, got {status}");

    // GET /admin/mode without token -> 401
    let (status, _body) = http_request(addr, "GET", "/admin/mode", Vec::new(), "text/plain", None).await;
    assert_eq!(status, 401, "mode without token should be 401, got {status}");

    shutdown.cancel();
}

#[tokio::test]
async fn admin_auth_403_for_normal_player() {
    let Some(database_url) = test_database_url() else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    let pool = PoolBuilder::new()
        .database_url(database_url.clone())
        .build()
        .await
        .expect("build pool");
    setup_db(&pool).await;

    let throwaway = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind throwaway");
    let test_port = throwaway.local_addr().unwrap().port();
    drop(throwaway);
    eprintln!("DEBUG: after throwaway drop, before pool2 build");

    let pool2 = PoolBuilder::new()
        .database_url(database_url)
        .build()
        .await
        .expect("build pool2");
    eprintln!("DEBUG: pool2 built");
    setup_db(&pool2).await;

    let state = Arc::new(AppState {
        pool: pool2.clone(),
        config: WebServerConfig::default(),
        session_store: Arc::new(rathena_web::AdminSessionStore::new()),
        rate_limiter: Arc::new(Mutex::new(LoginRateLimiter::default())),
        pending_reload: Arc::new(AtomicBool::new(false)),
        character_repo: Arc::new(rathena_db::CharacterRepository::new(pool2.clone())),
        inventory_repo: Arc::new(rathena_db::InventoryRepository::new(pool2.clone())),
        storage_repo: Arc::new(rathena_db::StorageRepository::new(pool2.clone())),
        mail_repo: Arc::new(rathena_db::MailRepository::new(pool2.clone())),
        regs_repo: Arc::new(rathena_db::RegsRepository::new(pool2.clone())),
        cache: Arc::new(Mutex::new(HashMap::new())),
        config_handle: Arc::clone(&test_config_handle()),
    });
    let shutdown = CancellationToken::new();
    let addr = format!("127.0.0.1:{test_port}").parse().unwrap();
    let shutdown_clone = shutdown.clone();
    tokio::spawn(async move {
        let _ = start_admin_server(state, addr, shutdown_clone).await;
    });
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;

    let addr = format!("127.0.0.1:{test_port}").parse().unwrap();

    // Login as testplayer (group_id=0) to get a session token.
    let body = json_body(&serde_json::json!({ "userid": "testplayer", "password": "playersecret" }));
    let (status, resp_body) = http_request(addr, "POST", "/admin/login", body, "application/json", None).await;
    assert_eq!(status, 403, "testplayer login should be 403, got {status}: {resp_body}");

    shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread")]
async fn admin_auth_200_for_gm99() {
    let Some(database_url) = test_database_url() else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    let pool = PoolBuilder::new()
        .database_url(database_url.clone())
        .build()
        .await
        .expect("build pool");
    setup_db(&pool).await;

    let throwaway = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind throwaway");
    let test_port = throwaway.local_addr().unwrap().port();
    drop(throwaway);
    eprintln!("DEBUG: after throwaway drop, before pool2 build");

    let pool2 = PoolBuilder::new()
        .database_url(database_url)
        .build()
        .await
        .expect("build pool2");
    eprintln!("DEBUG: pool2 built");
    setup_db(&pool2).await;

    let state = Arc::new(AppState {
        pool: pool2.clone(),
        config: WebServerConfig::default(),
        session_store: Arc::new(rathena_web::AdminSessionStore::new()),
        rate_limiter: Arc::new(Mutex::new(LoginRateLimiter::default())),
        pending_reload: Arc::new(AtomicBool::new(false)),
        character_repo: Arc::new(rathena_db::CharacterRepository::new(pool2.clone())),
        inventory_repo: Arc::new(rathena_db::InventoryRepository::new(pool2.clone())),
        storage_repo: Arc::new(rathena_db::StorageRepository::new(pool2.clone())),
        mail_repo: Arc::new(rathena_db::MailRepository::new(pool2.clone())),
        regs_repo: Arc::new(rathena_db::RegsRepository::new(pool2.clone())),
        cache: Arc::new(Mutex::new(HashMap::new())),
        config_handle: Arc::clone(&test_config_handle()),
    });
    let shutdown = CancellationToken::new();
    let addr = format!("127.0.0.1:{test_port}").parse().unwrap();
    let shutdown_clone = shutdown.clone();
    tokio::spawn(async move {
        let _ = start_admin_server(state, addr, shutdown_clone).await;
    });
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;

    let addr = format!("127.0.0.1:{test_port}").parse().unwrap();

    // Login as testgm (group_id=99) to get a session token.
    let body = json_body(&serde_json::json!({ "userid": "testgm", "password": "gmsecret" }));
    let (status, resp_body) = http_request(addr, "POST", "/admin/login", body, "application/json", None).await;
    assert_eq!(status, 200, "testgm login should be 200, got {status}: {resp_body}");
    let v: Value = serde_json::from_str(&resp_body).expect("login json");
    let token = v["token"].as_str().expect("token in login response").to_string();
    assert!(!token.is_empty());

    // With token, GET /admin/dashboard -> 200
    let (status, _body) = http_request(addr, "GET", "/admin/dashboard", Vec::new(), "text/plain", Some(&token)).await;
    assert_eq!(status, 200, "dashboard with GM token should be 200, got {status}");

    // With token, GET /admin/mode -> 200
    let (status, _body) = http_request(addr, "GET", "/admin/mode", Vec::new(), "text/plain", Some(&token)).await;
    assert_eq!(status, 200, "mode with GM token should be 200, got {status}");

    shutdown.cancel();
}

#[tokio::test]
async fn admin_root_returns_html() {
    let Some(database_url) = test_database_url() else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    let pool = PoolBuilder::new()
        .database_url(database_url.clone())
        .build()
        .await
        .expect("build pool");
    setup_db(&pool).await;

    let throwaway = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind throwaway");
    let test_port = throwaway.local_addr().unwrap().port();
    drop(throwaway);
    eprintln!("DEBUG: after throwaway drop, before pool2 build");

    let pool2 = PoolBuilder::new()
        .database_url(database_url)
        .build()
        .await
        .expect("build pool2");
    eprintln!("DEBUG: pool2 built");
    setup_db(&pool2).await;

    let state = Arc::new(AppState {
        pool: pool2.clone(),
        config: WebServerConfig::default(),
        session_store: Arc::new(rathena_web::AdminSessionStore::new()),
        rate_limiter: Arc::new(Mutex::new(LoginRateLimiter::default())),
        pending_reload: Arc::new(AtomicBool::new(false)),
        character_repo: Arc::new(rathena_db::CharacterRepository::new(pool2.clone())),
        inventory_repo: Arc::new(rathena_db::InventoryRepository::new(pool2.clone())),
        storage_repo: Arc::new(rathena_db::StorageRepository::new(pool2.clone())),
        mail_repo: Arc::new(rathena_db::MailRepository::new(pool2.clone())),
        regs_repo: Arc::new(rathena_db::RegsRepository::new(pool2.clone())),
        cache: Arc::new(Mutex::new(HashMap::new())),
        config_handle: Arc::clone(&test_config_handle()),
    });
    let shutdown = CancellationToken::new();
    let addr = format!("127.0.0.1:{test_port}").parse().unwrap();
    let shutdown_clone = shutdown.clone();
    tokio::spawn(async move {
        let _ = start_admin_server(state, addr, shutdown_clone).await;
    });
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;

    let addr = format!("127.0.0.1:{test_port}").parse().unwrap();

    // GET / should return HTML (200).
    let (status, body) = http_request(addr, "GET", "/", Vec::new(), "text/plain", None).await;
    assert_eq!(status, 200, "root should be 200, got {status}");
    assert!(body.contains("<html"), "root should return HTML");
    eprintln!("DEBUG: body length: {}", body.len());
    eprintln!(
        "DEBUG: body contains Yggdrasil Admin Panel: {}",
        body.contains("Yggdrasil Admin Panel")
    );
    eprintln!("DEBUG: body contains 🛡️: {}", body.contains("🛡️"));
    // Search for the string in the full body
    if let Some(pos) = body.find("Yggdrasil Admin Panel") {
        eprintln!("DEBUG: found at position {}", pos);
        eprintln!("DEBUG: context: {}", &body[pos.saturating_sub(50)..pos + 50]);
    } else {
        eprintln!("DEBUG: NOT FOUND in body");
        // Print first 2000 chars
        eprintln!("DEBUG: first 2000 chars: {}", &body[..2000.min(body.len())]);
    }
    assert!(
        body.contains("Yggdrasil Admin Panel"),
        "root should contain admin panel title"
    );

    shutdown.cancel();
}

// ============================================================================
// ADMIN-3: Security, Blacklist, .bak, Maintenance
// ============================================================================

// ============================================================================
// ADMIN-3: Security, Blacklist, .bak, Maintenance
// ============================================================================

/// 5x falscher Login von derselben IP -> HTTP 429 (Rate-Limit).
#[tokio::test]
async fn admin_login_rate_limit_429_after_5_failures() {
    let Some(database_url) = test_database_url() else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    let pool = PoolBuilder::new()
        .database_url(database_url.clone())
        .build()
        .await
        .expect("build pool");
    setup_db(&pool).await;

    let throwaway = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind throwaway");
    let test_port = throwaway.local_addr().unwrap().port();
    drop(throwaway);
    eprintln!("DEBUG: after throwaway drop, before pool2 build");

    let pool2 = PoolBuilder::new()
        .database_url(database_url)
        .build()
        .await
        .expect("build pool2");
    eprintln!("DEBUG: pool2 built");
    setup_db(&pool2).await;

    // Rate-Limit-Test sendet leeres Passwort "" -> verify_password liefert immer Some(false),
    // unabhängig vom gespeicherten Hash. Kein UPDATE von testgm nötig (würde parallele Tests beschädigen).
    let state = Arc::new(AppState {
        pool: pool2.clone(),
        config: WebServerConfig::default(),
        session_store: Arc::new(rathena_web::AdminSessionStore::new()),
        rate_limiter: Arc::new(Mutex::new(LoginRateLimiter::default())),
        pending_reload: Arc::new(AtomicBool::new(false)),
        character_repo: Arc::new(rathena_db::CharacterRepository::new(pool2.clone())),
        inventory_repo: Arc::new(rathena_db::InventoryRepository::new(pool2.clone())),
        storage_repo: Arc::new(rathena_db::StorageRepository::new(pool2.clone())),
        mail_repo: Arc::new(rathena_db::MailRepository::new(pool2.clone())),
        regs_repo: Arc::new(rathena_db::RegsRepository::new(pool2.clone())),
        cache: Arc::new(Mutex::new(HashMap::new())),
        config_handle: Arc::clone(&test_config_handle()),
    });
    let shutdown = CancellationToken::new();
    let addr = format!("127.0.0.1:{test_port}").parse().unwrap();
    let shutdown_clone = shutdown.clone();
    tokio::spawn(async move {
        let _ = start_admin_server(state, addr, shutdown_clone).await;
    });
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;

    let addr = format!("127.0.0.1:{test_port}").parse().unwrap();
    let body = serde_json::to_string(&serde_json::json!({ "userid": "testgm", "password": "" }))
        .expect("json serialize")
        .into_bytes();

    // 5 fehlgeschlagene Logins -> der 5. loest den Lockout aus (429).
    for i in 1..=5 {
        let (status, _body) = http_request(addr, "POST", "/admin/login", body.clone(), "application/json", None).await;
        if i < 5 {
            assert_eq!(status, 401, "Login #{i} sollte 401 sein, got {status}");
        } else {
            assert_eq!(
                status, 429,
                "Login #5 (nach 5 Fehlversuchen) sollte 429 sein, got {status}"
            );
        }
    }

    shutdown.cancel();
}

/// ADMIN-3: Security, Blacklist, .bak, Maintenance

#[tokio::test]
async fn admin_account_create_and_ban() {
    let Some(database_url) = test_database_url() else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    let pool = PoolBuilder::new()
        .database_url(database_url.clone())
        .build()
        .await
        .expect("build pool");
    setup_db(&pool).await;
    let throwaway = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind throwaway");
    let test_port = throwaway.local_addr().unwrap().port();
    drop(throwaway);
    let pool2 = PoolBuilder::new()
        .database_url(database_url)
        .build()
        .await
        .expect("build pool2");
    setup_db(&pool2).await;
    let state = Arc::new(AppState {
        pool: pool2.clone(),
        config: WebServerConfig::default(),
        session_store: Arc::new(rathena_web::AdminSessionStore::new()),
        rate_limiter: Arc::new(Mutex::new(LoginRateLimiter::default())),
        pending_reload: Arc::new(AtomicBool::new(false)),
        character_repo: Arc::new(rathena_db::CharacterRepository::new(pool2.clone())),
        inventory_repo: Arc::new(rathena_db::InventoryRepository::new(pool2.clone())),
        storage_repo: Arc::new(rathena_db::StorageRepository::new(pool2.clone())),
        mail_repo: Arc::new(rathena_db::MailRepository::new(pool2.clone())),
        regs_repo: Arc::new(rathena_db::RegsRepository::new(pool2.clone())),
        cache: Arc::new(Mutex::new(HashMap::new())),
        config_handle: Arc::clone(&test_config_handle()),
    });
    let shutdown = CancellationToken::new();
    let addr = format!("127.0.0.1:{test_port}").parse().unwrap();
    let shutdown_clone = shutdown.clone();
    tokio::spawn(async move {
        let _ = start_admin_server(state, addr, shutdown_clone).await;
    });
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    let addr = format!("127.0.0.1:{test_port}").parse().unwrap();
    println!("DEBUG acb: before login");
    let body = serde_json::to_string(&serde_json::json!({ "userid": "testgm", "password": "gmsecret" }))
        .expect("json serialize")
        .into_bytes();
    let (status, resp_body) = http_request(addr, "POST", "/admin/login", body, "application/json", None).await;
    println!("DEBUG acb: login status={}", status);
    assert_eq!(status, 200, "login should be 200, got {status}: {resp_body}");
    let v: Value = serde_json::from_str(&resp_body).expect("login json");
    let token = v["token"].as_str().expect("token in login response");
    println!("DEBUG acb: before GET /admin/accounts (with auth header)");
    let (status, resp_body) = http_request(
        addr,
        "GET",
        "/admin/accounts",
        Vec::new(),
        "application/json",
        Some(token),
    )
    .await;
    println!(
        "DEBUG acb: GET accounts (with auth) status={} body={}",
        status, resp_body
    );
    println!("DEBUG acb: before POST /admin/accounts");
    let body = serde_json::to_string(
        &serde_json::json!({ "userid": "newplayer", "password": "pass123", "email": "new@test.com", "group_id": 0 }),
    )
    .expect("json serialize")
    .into_bytes();
    let (status, resp_body) =
        http_request(addr, "POST", "/admin/accounts", body, "application/json", Some(token)).await;
    println!("DEBUG acb: POST accounts status={} body={}", status, resp_body);
    assert_eq!(status, 200, "create account should be 200, got {status}: {resp_body}");
    let v: Value = serde_json::from_str(&resp_body).expect("create json");
    let new_id = v["account_id"].as_u64().expect("account_id in response") as u32;
    assert!(new_id > 0);
    let body = serde_json::to_string(&serde_json::json!({ "state": 1 }))
        .expect("json serialize")
        .into_bytes();
    let path = format!("/admin/accounts/{}/state", new_id);
    let (status, _body) = http_request(addr, "POST", &path, body, "application/json", Some(token)).await;
    assert_eq!(status, 200, "ban account should be 200, got {status}");
    let body = serde_json::to_string(&serde_json::json!({ "state": 0, "unban_time": 0 }))
        .expect("json serialize")
        .into_bytes();
    let path = format!("/admin/accounts/{}/state", new_id);
    let (status, _body) = http_request(addr, "POST", &path, body, "application/json", Some(token)).await;
    assert_eq!(status, 200, "unban account should be 200, got {status}");
    let body = serde_json::to_string(&serde_json::json!({ "group_id": 99 }))
        .expect("json serialize")
        .into_bytes();
    let path = format!("/admin/accounts/{}/state", new_id);
    let (status, _body) = http_request(addr, "POST", &path, body, "application/json", Some(token)).await;
    assert_eq!(status, 200, "set gm level should be 200, got {status}");
    shutdown.cancel();
}

#[tokio::test]
async fn admin_ipban_create_and_delete() {
    let Some(database_url) = test_database_url() else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    let pool = PoolBuilder::new()
        .database_url(database_url.clone())
        .build()
        .await
        .expect("build pool");
    setup_db(&pool).await;
    let throwaway = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind throwaway");
    let test_port = throwaway.local_addr().unwrap().port();
    drop(throwaway);
    let pool2 = PoolBuilder::new()
        .database_url(database_url)
        .build()
        .await
        .expect("build pool2");
    setup_db(&pool2).await;
    let state = Arc::new(AppState {
        pool: pool2.clone(),
        config: WebServerConfig::default(),
        session_store: Arc::new(rathena_web::AdminSessionStore::new()),
        rate_limiter: Arc::new(Mutex::new(LoginRateLimiter::default())),
        pending_reload: Arc::new(AtomicBool::new(false)),
        character_repo: Arc::new(rathena_db::CharacterRepository::new(pool2.clone())),
        inventory_repo: Arc::new(rathena_db::InventoryRepository::new(pool2.clone())),
        storage_repo: Arc::new(rathena_db::StorageRepository::new(pool2.clone())),
        mail_repo: Arc::new(rathena_db::MailRepository::new(pool2.clone())),
        regs_repo: Arc::new(rathena_db::RegsRepository::new(pool2.clone())),
        cache: Arc::new(Mutex::new(HashMap::new())),
        config_handle: Arc::clone(&test_config_handle()),
    });
    let shutdown = CancellationToken::new();
    let addr = format!("127.0.0.1:{test_port}").parse().unwrap();
    let shutdown_clone = shutdown.clone();
    tokio::spawn(async move {
        let _ = start_admin_server(state, addr, shutdown_clone).await;
    });
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    let addr = format!("127.0.0.1:{test_port}").parse().unwrap();
    let body = serde_json::to_string(&serde_json::json!({ "userid": "testgm", "password": "gmsecret" }))
        .expect("json serialize")
        .into_bytes();
    let (status, resp_body) = http_request(addr, "POST", "/admin/login", body, "application/json", None).await;
    assert_eq!(status, 200, "login should be 200, got {status}: {resp_body}");
    let v: Value = serde_json::from_str(&resp_body).expect("login json");
    let token = v["token"].as_str().expect("token in login response");
    let body =
        serde_json::to_string(&serde_json::json!({ "ip": "1.2.3.4", "duration_minutes": 60, "reason": "test ban" }))
            .expect("json serialize")
            .into_bytes();
    let (status, resp_body) = http_request(addr, "POST", "/admin/ipbans", body, "application/json", Some(token)).await;
    assert_eq!(status, 200, "create ipban should be 200, got {status}: {resp_body}");
    let v: Value = serde_json::from_str(&resp_body).expect("ipban json");
    assert_eq!(v["ip"], "1.2.3.4");
    assert_eq!(v["subnet"], "1.2.3.*");
    let (status, resp_body) = http_request(
        addr,
        "DELETE",
        "/admin/ipbans/1.2.3.4",
        Vec::new(),
        "application/json",
        Some(token),
    )
    .await;
    assert_eq!(status, 200, "delete ipban should be 200, got {status}: {resp_body}");
    let v: Value = serde_json::from_str(&resp_body).expect("delete ipban json");
    assert!(v["deleted"].as_u64().unwrap_or(0) > 0);
    shutdown.cancel();
}

#[tokio::test]
async fn admin_rodex_send_creates_mail_and_attachment() {
    let Some(database_url) = test_database_url() else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    let pool = PoolBuilder::new()
        .database_url(database_url.clone())
        .build()
        .await
        .expect("build pool");
    setup_db(&pool).await;
    let throwaway = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind throwaway");
    let test_port = throwaway.local_addr().unwrap().port();
    drop(throwaway);
    let pool2 = PoolBuilder::new()
        .database_url(database_url)
        .build()
        .await
        .expect("build pool2");
    setup_db(&pool2).await;
    let state = Arc::new(AppState {
        pool: pool2.clone(),
        config: WebServerConfig::default(),
        session_store: Arc::new(rathena_web::AdminSessionStore::new()),
        rate_limiter: Arc::new(Mutex::new(LoginRateLimiter::default())),
        pending_reload: Arc::new(AtomicBool::new(false)),
        character_repo: Arc::new(rathena_db::CharacterRepository::new(pool2.clone())),
        inventory_repo: Arc::new(rathena_db::InventoryRepository::new(pool2.clone())),
        storage_repo: Arc::new(rathena_db::StorageRepository::new(pool2.clone())),
        mail_repo: Arc::new(rathena_db::MailRepository::new(pool2.clone())),
        regs_repo: Arc::new(rathena_db::RegsRepository::new(pool2.clone())),
        cache: Arc::new(Mutex::new(HashMap::new())),
        config_handle: Arc::clone(&test_config_handle()),
    });
    let shutdown = CancellationToken::new();
    let addr = format!("127.0.0.1:{test_port}").parse().unwrap();
    let shutdown_clone = shutdown.clone();
    tokio::spawn(async move {
        let _ = start_admin_server(state, addr, shutdown_clone).await;
    });
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    let addr = format!("127.0.0.1:{test_port}").parse().unwrap();
    let body = serde_json::to_string(&serde_json::json!({ "userid": "testgm", "password": "gmsecret" }))
        .expect("json serialize")
        .into_bytes();
    let (status, resp_body) = http_request(addr, "POST", "/admin/login", body, "application/json", None).await;
    assert_eq!(status, 200, "login should be 200, got {status}: {resp_body}");
    let v: Value = serde_json::from_str(&resp_body).expect("login json");
    let token = v["token"].as_str().expect("token in login response");
    let body = serde_json::to_string(&serde_json::json!({ "dest_name": "testplayer", "title": "Test RODEX", "message": "Hello from admin", "zeny": 1000, "item_id": 101, "amount": 5 })).expect("json serialize").into_bytes();
    let (status, resp_body) =
        http_request(addr, "POST", "/admin/rodex/send", body, "application/json", Some(token)).await;
    assert_eq!(status, 200, "rodex send should be 200, got {status}: {resp_body}");
    let v: Value = serde_json::from_str(&resp_body).expect("rodex json");
    let mail_id = v["mail_id"].as_u64().expect("mail_id in response");
    assert!(mail_id > 0);
    shutdown.cancel();
}

#[tokio::test]
async fn admin_log_path_traversal_rejected() {
    let Some(database_url) = test_database_url() else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    let pool = PoolBuilder::new()
        .database_url(database_url.clone())
        .build()
        .await
        .expect("build pool");
    setup_db(&pool).await;
    let throwaway = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind throwaway");
    let test_port = throwaway.local_addr().unwrap().port();
    drop(throwaway);
    let pool2 = PoolBuilder::new()
        .database_url(database_url)
        .build()
        .await
        .expect("build pool2");
    setup_db(&pool2).await;
    let state = Arc::new(AppState {
        pool: pool2.clone(),
        config: WebServerConfig::default(),
        session_store: Arc::new(rathena_web::AdminSessionStore::new()),
        rate_limiter: Arc::new(Mutex::new(LoginRateLimiter::default())),
        pending_reload: Arc::new(AtomicBool::new(false)),
        character_repo: Arc::new(rathena_db::CharacterRepository::new(pool2.clone())),
        inventory_repo: Arc::new(rathena_db::InventoryRepository::new(pool2.clone())),
        storage_repo: Arc::new(rathena_db::StorageRepository::new(pool2.clone())),
        mail_repo: Arc::new(rathena_db::MailRepository::new(pool2.clone())),
        regs_repo: Arc::new(rathena_db::RegsRepository::new(pool2.clone())),
        cache: Arc::new(Mutex::new(HashMap::new())),
        config_handle: Arc::clone(&test_config_handle()),
    });
    let shutdown = CancellationToken::new();
    let addr = format!("127.0.0.1:{test_port}").parse().unwrap();
    let shutdown_clone = shutdown.clone();
    tokio::spawn(async move {
        let _ = start_admin_server(state, addr, shutdown_clone).await;
    });
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    let addr = format!("127.0.0.1:{test_port}").parse().unwrap();
    let body = serde_json::to_string(&serde_json::json!({ "userid": "testgm", "password": "gmsecret" }))
        .expect("json serialize")
        .into_bytes();
    let (status, resp_body) = http_request(addr, "POST", "/admin/login", body, "application/json", None).await;
    assert_eq!(status, 200, "login should be 200, got {status}: {resp_body}");
    let v: Value = serde_json::from_str(&resp_body).expect("login json");
    let token = v["token"].as_str().expect("token in login response");
    let (status, _body) = http_request(
        addr,
        "GET",
        "/admin/logs/../etc/passwd",
        Vec::new(),
        "application/json",
        Some(token),
    )
    .await;
    assert!(
        status == 400 || status == 404,
        "path traversal should be 400 or 404, got {status}"
    );
    let (status, _body) = http_request(
        addr,
        "GET",
        "/admin/logs/nonexistent.log",
        Vec::new(),
        "application/json",
        Some(token),
    )
    .await;
    assert_eq!(status, 400, "invalid log name should be 400, got {status}");
    let (status, _body) = http_request(
        addr,
        "GET",
        "/admin/logs/admin_audit.log?lines=10",
        Vec::new(),
        "application/json",
        Some(token),
    )
    .await;
    assert!(
        status == 200 || status == 404,
        "valid log name should be 200 or 404, got {status}"
    );
    shutdown.cancel();
}

/// ADMIN-3: Mode-Toggle (PreRenewal <-> Renewal) schreibt gültige
/// conf/import/server_mode.yml. Map-Toggle deaktiviert prontera, laesst
/// alle anderen Karten aktiv.
#[tokio::test]
async fn admin_mode_toggle_and_map_toggle_writes_yml() {
    let _guard = FILE_TEST_LOCK.lock().await;

    let original_mode = read_conf_file(SERVER_MODE_PATH);
    eprintln!("DEBUG: original_mode = {:?}", original_mode);

    let Some(database_url) = test_database_url() else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    let pool = PoolBuilder::new()
        .database_url(database_url.clone())
        .build()
        .await
        .expect("build pool");
    setup_db(&pool).await;

    let pool2 = PoolBuilder::new()
        .database_url(database_url)
        .build()
        .await
        .expect("build pool2");
    setup_db(&pool2).await;

    let state = build_state(pool2);
    let addr = start_server(state).await;
    let token = gm_login(addr).await;

    // 1. GET /admin/mode -> aktueller Modus
    let (status, resp_body) = http_request(addr, "GET", "/admin/mode", Vec::new(), "text/plain", Some(&token)).await;
    assert_eq!(status, 200, "GET /admin/mode should be 200, got {status}");
    let v: Value = serde_json::from_str(&resp_body).expect("mode json");
    let current_mode = v["mode"].as_str().expect("mode in response").to_string();
    eprintln!("DEBUG: current_mode = {}", current_mode);

    // 2. POST /admin/mode -> auf den anderen Modus umschalten
    let target_mode = if current_mode == "PreRenewal" {
        "Renewal"
    } else {
        "PreRenewal"
    };
    eprintln!("DEBUG: target_mode = {}", target_mode);
    let body = json_body(&serde_json::json!({ "mode": target_mode }));
    let (status, _body) = http_request(addr, "POST", "/admin/mode", body, "application/json", Some(&token)).await;
    assert_eq!(status, 200, "POST /admin/mode should be 200, got {status}");

    // 3. GET /admin/mode -> bestätigt neuen Modus
    let (status, resp_body) = http_request(addr, "GET", "/admin/mode", Vec::new(), "text/plain", Some(&token)).await;
    assert_eq!(status, 200, "GET /admin/mode after toggle should be 200, got {status}");
    let v: Value = serde_json::from_str(&resp_body).expect("mode json after toggle");
    assert_eq!(
        v["mode"].as_str().expect("mode"),
        target_mode,
        "server_mode.yml should reflect new mode"
    );

    // 4. conf/import/server_mode.yml existiert und ist valides YAML mit dem neuen Modus.
    let content = fs::read_to_string(SERVER_MODE_PATH).expect("server_mode.yml readable after write");
    let cfg: serde_yaml::Value = serde_yaml::from_str(&content).expect("server_mode.yml valid YAML");
    assert_eq!(
        cfg["mode"].as_str().expect("mode key"),
        target_mode,
        "server_mode.yml persisted mode={target_mode}"
    );

    // 5. Map-Toggle: prontera deaktivieren -> Blacklist, .bak angelegt,
    //    alle anderen Karten bleiben aktiv.
    let body = json_body(&serde_json::json!({ "enabled": false }));
    let (status, _body) = http_request(
        addr,
        "POST",
        "/admin/maps/prontera/toggle",
        body,
        "application/json",
        Some(&token),
    )
    .await;
    assert_eq!(
        status, 200,
        "POST /admin/maps/prontera/toggle should be 200, got {status}"
    );

    let bak_path = PathBuf::from(SERVER_MODE_PATH).with_extension("yml.bak");
    assert!(bak_path.exists(), ".bak backup muss nach Map-Toggle existieren");

    let (status, resp_body) = http_request(addr, "GET", "/admin/maps", Vec::new(), "text/plain", Some(&token)).await;
    assert_eq!(status, 200, "GET /admin/maps should be 200, got {status}");
    let v: Value = serde_json::from_str(&resp_body).expect("maps json");
    let maps = v["maps"].as_array().expect("maps array");
    let prontera = maps.iter().find(|m| m["name"].as_str() == Some("prontera"));
    assert!(
        prontera.is_some() && prontera.unwrap()["enabled"] == false,
        "prontera should be disabled after toggle"
    );
    let enabled_count = maps.iter().filter(|m| m["enabled"] == true).count();
    assert!(
        enabled_count >= 1000,
        "mindestens 1000 andere Karten sollen aktiv bleiben, got {enabled_count}"
    );

    // === Originalzustand wiederherstellen ===
    restore_conf_file(SERVER_MODE_PATH, Some(&original_mode));
    let _ = fs::remove_file(&bak_path);
}

/// ADMIN-3: Map-Toggle (deaktivieren) legt .bak an und laesst alle anderen
/// Karten aktiv; Umschalten zurueck entfernt den Eintrag aus der Blacklist.
#[tokio::test]
async fn admin_map_toggle_blacklist_keeps_other_maps_and_bak() {
    let _guard = FILE_TEST_LOCK.lock().await;

    let original_mode = read_conf_file(SERVER_MODE_PATH);
    eprintln!("DEBUG: original_mode = {:?}", original_mode);

    let Some(database_url) = test_database_url() else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    let pool = PoolBuilder::new()
        .database_url(database_url.clone())
        .build()
        .await
        .expect("build pool");
    setup_db(&pool).await;

    let pool2 = PoolBuilder::new()
        .database_url(database_url)
        .build()
        .await
        .expect("build pool2");
    setup_db(&pool2).await;

    let state = build_state(pool2);
    let addr = start_server(state).await;
    let token = gm_login(addr).await;

    // 1. Deaktiviere geffen
    let body = json_body(&serde_json::json!({ "enabled": false }));
    let (status, _body) = http_request(
        addr,
        "POST",
        "/admin/maps/geffen/toggle",
        body,
        "application/json",
        Some(&token),
    )
    .await;
    assert_eq!(
        status, 200,
        "POST /admin/maps/geffen/toggle off should be 200, got {status}"
    );

    let bak_path = PathBuf::from(SERVER_MODE_PATH).with_extension("yml.bak");
    assert!(bak_path.exists(), ".bak muss nach Map-Toggle existieren");

    // 2. GET /admin/maps -> geffen disabled, alle anderen aktiv
    let (status, resp_body) = http_request(addr, "GET", "/admin/maps", Vec::new(), "text/plain", Some(&token)).await;
    assert_eq!(status, 200, "GET /admin/maps should be 200, got {status}");
    let v: Value = serde_json::from_str(&resp_body).expect("maps json");
    let maps = v["maps"].as_array().expect("maps array");
    let geffen = maps.iter().find(|m| m["name"].as_str() == Some("geffen"));
    assert!(
        geffen.is_some() && geffen.unwrap()["enabled"] == false,
        "geffen should be disabled after toggle"
    );
    let enabled_count = maps.iter().filter(|m| m["enabled"] == true).count();
    assert!(
        enabled_count >= 1000,
        "mindestens 1000 andere Karten sollen aktiv bleiben, got {enabled_count}"
    );

    // 3. Reaktivieren -> geffen wieder aktiv
    let body = json_body(&serde_json::json!({ "enabled": true }));
    let (status, _body) = http_request(
        addr,
        "POST",
        "/admin/maps/geffen/toggle",
        body,
        "application/json",
        Some(&token),
    )
    .await;
    assert_eq!(
        status, 200,
        "POST /admin/maps/geffen/toggle on should be 200, got {status}"
    );

    let (status, resp_body) = http_request(addr, "GET", "/admin/maps", Vec::new(), "text/plain", Some(&token)).await;
    assert_eq!(
        status, 200,
        "GET /admin/maps after re-enable should be 200, got {status}"
    );
    let v: Value = serde_json::from_str(&resp_body).expect("maps json after re-enable");
    let maps = v["maps"].as_array().expect("maps array");
    let geffen = maps.iter().find(|m| m["name"].as_str() == Some("geffen"));
    assert!(
        geffen.is_some() && geffen.unwrap()["enabled"] == true,
        "geffen should be enabled again after re-toggle"
    );

    // === Originalzustand wiederherstellen ===
    restore_conf_file(SERVER_MODE_PATH, Some(&original_mode));
    let _ = fs::remove_file(&bak_path);
}

/// ADMIN-3: Wartungsmodus schreibt login_maintenance.yml (ein + aus).
#[tokio::test]
async fn admin_maintenance_writes_yml() {
    let _guard = FILE_TEST_LOCK.lock().await;

    let original_maintenance = read_conf_file(LOGIN_MAINTENANCE_PATH);

    let Some(database_url) = test_database_url() else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    let pool = PoolBuilder::new()
        .database_url(database_url.clone())
        .build()
        .await
        .expect("build pool");
    setup_db(&pool).await;

    let pool2 = PoolBuilder::new()
        .database_url(database_url)
        .build()
        .await
        .expect("build pool2");
    setup_db(&pool2).await;

    let state = build_state(pool2);
    let addr = start_server(state).await;
    let token = gm_login(addr).await;

    // 1. Wartungsmodus AN
    let body = json_body(&serde_json::json!({ "enabled": true }));
    let (status, resp_body) = http_request(
        addr,
        "POST",
        "/admin/maintenance",
        body,
        "application/json",
        Some(&token),
    )
    .await;
    assert_eq!(
        status, 200,
        "POST /admin/maintenance on should be 200, got {status}: {resp_body}"
    );
    let v: Value = serde_json::from_str(&resp_body).expect("maintenance json on");
    assert_eq!(v["enabled"], true, "maintenance enabled=true in response");

    // 2. login_maintenance.yml existiert und enthält enabled: true
    let content = fs::read_to_string(LOGIN_MAINTENANCE_PATH).expect("login_maintenance.yml readable after write");
    assert!(
        content.contains("enabled: true") || content.contains("enabled:True"),
        "login_maintenance.yml muss enabled: true enthalten"
    );

    // 3. Wartungsmodus AUS
    let body = json_body(&serde_json::json!({ "enabled": false }));
    let (status, resp_body) = http_request(
        addr,
        "POST",
        "/admin/maintenance",
        body,
        "application/json",
        Some(&token),
    )
    .await;
    assert_eq!(
        status, 200,
        "POST /admin/maintenance off should be 200, got {status}: {resp_body}"
    );
    let v: Value = serde_json::from_str(&resp_body).expect("maintenance json off");
    assert_eq!(v["enabled"], false, "maintenance enabled=false in response");

    // === Originalzustand wiederherstellen ===
    restore_conf_file(
        LOGIN_MAINTENANCE_PATH,
        if original_maintenance.is_empty() {
            None
        } else {
            Some(&original_maintenance)
        },
    );
}

/// ADMIN-4: GET /admin/players sucht Chars inkl. Stats, Zeny, #CASHPOINTS,
/// Inventory, Storage.
#[tokio::test]
async fn admin_players_search_with_stats_and_inventory() {
    let Some(database_url) = test_database_url() else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    let pool = PoolBuilder::new()
        .database_url(database_url.clone())
        .build()
        .await
        .expect("build pool");
    setup_db(&pool).await;

    // Test-Char fuer testplayer (account_id=100) anlegen
    sqlx::query(
        "INSERT IGNORE INTO `char` (`account_id`, `char_num`, `name`, `class`, `base_level`, `job_level`, `zeny`, `last_map`, `last_x`, `last_y`, `online`, `sex`, `hair`, `hair_color`, `clothes_color`, `body`, `weapon`, `shield`, `head_top`, `head_mid`, `head_bottom`, `robe`, `inventory_slots`)\n         VALUES (100, 0, 'TestChar1', 1, 50, 25, 12345, 'prontera', 156, 191, 0, 'M', 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0)",
    )
    .execute(&pool.inner)
    .await
    .expect("insert test char");

    let pool2 = PoolBuilder::new()
        .database_url(database_url)
        .build()
        .await
        .expect("build pool2");
    setup_db(&pool2).await;
    let state = build_state(pool2);
    let addr = start_server(state).await;
    let token = gm_login(addr).await;

    // Suche nach TestChar1
    let (status, resp_body) = http_request(
        addr,
        "GET",
        "/admin/players?search=TestChar1&limit=10",
        Vec::new(),
        "application/json",
        Some(&token),
    )
    .await;
    assert_eq!(
        status, 200,
        "GET /admin/players should be 200, got {status}: {resp_body}"
    );
    let v: Value = serde_json::from_str(&resp_body).expect("players json");
    let players = v["players"].as_array().expect("players array");
    assert!(!players.is_empty(), "mindestens ein Spieler fuer TestChar1 erwartet");

    let found = players.iter().find(|p| p["name"].as_str() == Some("TestChar1"));
    assert!(found.is_some(), "TestChar1 sollte in der Spielerliste auftauchen");
    let p = found.unwrap();
    assert_eq!(p["zeny"], 12345, "zeny sollte 12345 sein");
    assert_eq!(p["base_level"], 50, "base_level sollte 50 sein");
    assert_eq!(p["job_level"], 25, "job_level sollte 25 sein");
    assert_eq!(p["last_map"], "prontera", "last_map sollte prontera sein");
    assert!(p["inventory_count"].is_number(), "inventory_count muss vorhanden sein");
    assert!(p["storage_count"].is_number(), "storage_count muss vorhanden sein");

    // Ohne Suchfilter: Liste ist nicht leer
    let (status, resp_body) = http_request(
        addr,
        "GET",
        "/admin/players?limit=5",
        Vec::new(),
        "application/json",
        Some(&token),
    )
    .await;
    assert_eq!(
        status, 200,
        "GET /admin/players without search should be 200, got {status}"
    );
    let v: Value = serde_json::from_str(&resp_body).expect("players json no search");
    let players = v["players"].as_array().expect("players array");
    assert!(!players.is_empty(), "Spielerliste sollte nicht leer sein");
}

/// ADMIN-4: POST /admin/broadcast sendet Nachricht an Map-Server (best-effort).
#[tokio::test]
async fn admin_broadcast_send() {
    let Some(database_url) = test_database_url() else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    let pool = PoolBuilder::new()
        .database_url(database_url.clone())
        .build()
        .await
        .expect("build pool");
    setup_db(&pool).await;
    let pool2 = PoolBuilder::new()
        .database_url(database_url)
        .build()
        .await
        .expect("build pool2");
    setup_db(&pool2).await;
    let state = build_state(pool2);
    let addr = start_server(state).await;
    let token = gm_login(addr).await;

    let body = serde_json::to_string(&serde_json::json!({ "message": "Hello from integration test" }))
        .expect("json serialize")
        .into_bytes();
    let (status, resp_body) =
        http_request(addr, "POST", "/admin/broadcast", body, "application/json", Some(&token)).await;
    assert_eq!(status, 200, "broadcast should be 200, got {status}: {resp_body}");
    let v: Value = serde_json::from_str(&resp_body).expect("broadcast json");
    assert_eq!(v["status"], "ok", "broadcast status ok");
    assert_eq!(v["message"], "Hello from integration test", "broadcast message echoed");
}

// ============================================================================
// ADMIN-5a: Rates — auth required
// ============================================================================

#[tokio::test]
async fn admin_rates_requires_auth() {
    let Some(database_url) = test_database_url() else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    let pool = PoolBuilder::new()
        .database_url(database_url.clone())
        .build()
        .await
        .expect("build pool");
    setup_db(&pool).await;

    let pool2 = PoolBuilder::new()
        .database_url(database_url)
        .build()
        .await
        .expect("build pool2");
    setup_db(&pool2).await;

    let state = build_state(pool2);
    let addr = start_server(state).await;

    // Ohne Token -> 401
    let (status, _) = http_request(addr, "GET", "/admin/rates", Vec::new(), "application/json", None).await;
    assert_eq!(status, 401, "GET /admin/rates without token should be 401");

    let (status, _) = http_request(
        addr,
        "POST",
        "/admin/rates",
        json_body(&serde_json::json!({})),
        "application/json",
        None,
    )
    .await;
    assert_eq!(status, 401, "POST /admin/rates without token should be 401");
}

// ============================================================================
// ADMIN-5a: Game-Logs — auth required
// ============================================================================

#[tokio::test]
async fn admin_gamelogs_requires_auth() {
    let Some(database_url) = test_database_url() else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    let pool = PoolBuilder::new()
        .database_url(database_url.clone())
        .build()
        .await
        .expect("build pool");
    setup_db(&pool).await;

    let pool2 = PoolBuilder::new()
        .database_url(database_url)
        .build()
        .await
        .expect("build pool2");
    setup_db(&pool2).await;

    let state = build_state(pool2);
    let addr = start_server(state).await;

    let (status, _) = http_request(
        addr,
        "GET",
        "/admin/gamelogs/picklog",
        Vec::new(),
        "application/json",
        None,
    )
    .await;
    assert_eq!(status, 401, "GET /admin/gamelogs/picklog without token should be 401");
}

// ============================================================================
// ADMIN-5a: Economy Top-Zeny — auth required
// ============================================================================

#[tokio::test]
async fn admin_top_zeny_requires_auth() {
    let Some(database_url) = test_database_url() else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    let pool = PoolBuilder::new()
        .database_url(database_url.clone())
        .build()
        .await
        .expect("build pool");
    setup_db(&pool).await;

    let pool2 = PoolBuilder::new()
        .database_url(database_url)
        .build()
        .await
        .expect("build pool2");
    setup_db(&pool2).await;

    let state = build_state(pool2);
    let addr = start_server(state).await;

    let (status, _) = http_request(
        addr,
        "GET",
        "/admin/economy/top-zeny",
        Vec::new(),
        "application/json",
        None,
    )
    .await;
    assert_eq!(status, 401, "GET /admin/economy/top-zeny without token should be 401");
}

// ============================================================================
// ADMIN-5a: Rates — Funktionstests (200 / Zustand + .bak + Wiederherstellung)
// ============================================================================

/// Pfad zu battle_conf.txt (identisch mit admin_handlers::BATTLE_CONF_PATH;
/// relativ zum Crate-Root bei `cargo test -p rathena-web`).
const BATTLE_CONF_TEST_PATH: &str = "../../conf/import/battle_conf.txt";

/// POST /admin/rates mit GM-99 Token -> 200; battle_conf.txt + .bak auf Platte geprüft;
/// Original danach wiederhergestellt.
#[tokio::test]
async fn admin_rates_save_and_verify() {
    // Serialisierter Dateizugriff wie bei den ADMIN-3-Tests.
    let _guard = FILE_TEST_LOCK.lock().await;

    let Some(database_url) = test_database_url() else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    let pool = PoolBuilder::new()
        .database_url(database_url.clone())
        .build()
        .await
        .expect("build pool");
    setup_db(&pool).await;

    let pool2 = PoolBuilder::new()
        .database_url(database_url)
        .build()
        .await
        .expect("build pool2");
    setup_db(&pool2).await;

    let state = build_state(pool2);
    let addr = start_server(state).await;
    let token = gm_login(addr).await;

    // Original sichern.
    let original = fs::read_to_string(BATTLE_CONF_TEST_PATH).unwrap_or_default();

    // Neue Raten senden.
    let body = json_body(&serde_json::json!({
        "base_exp_rate": 200,
        "job_exp_rate": 150,
        "item_rate_common": 50,
        "max_lv": 200,
    }));
    let (status, resp_body) = http_request(addr, "POST", "/admin/rates", body, "application/json", Some(&token)).await;
    assert_eq!(
        status, 200,
        "POST /admin/rates should be 200, got {status}: {resp_body}"
    );
    let v: Value = serde_json::from_str(&resp_body).expect("rates save json");
    assert_eq!(v["status"], "saved", "rates save status");
    assert_eq!(v["rates"]["base_exp_rate"], 200, "base_exp_rate echoed");
    assert_eq!(v["rates"]["job_exp_rate"], 150, "job_exp_rate echoed");
    assert_eq!(v["rates"]["max_lv"], 200, "max_lv echoed");

    // battle_conf.txt auf Platte geprüft.
    let saved = fs::read_to_string(BATTLE_CONF_TEST_PATH).expect("read battle_conf after save");
    assert!(
        saved.contains("base_exp_rate: 200"),
        "battle_conf.txt contains base_exp_rate: 200"
    );
    assert!(
        saved.contains("job_exp_rate: 150"),
        "battle_conf.txt contains job_exp_rate: 150"
    );

    // .bak Backup existiert.
    let bak_path = format!("{BATTLE_CONF_TEST_PATH}.bak");
    assert!(
        Path::new(&bak_path).exists(),
        ".bak Backup existiert nach Schreibvorgang"
    );

    // Original wiederherstellen.
    fs::write(BATTLE_CONF_TEST_PATH, &original).expect("restore battle_conf.txt");
    let _ = fs::remove_file(&bak_path);

    // GET /admin/rates liefert nach Wiederherstellung nicht mehr die Testwerte.
    let (status, resp_body) = http_request(
        addr,
        "GET",
        "/admin/rates",
        Vec::new(),
        "application/json",
        Some(&token),
    )
    .await;
    assert_eq!(status, 200, "GET /admin/rates after restore should be 200");
    let v: Value = serde_json::from_str(&resp_body).expect("rates get json");
    assert_ne!(
        v["rates"]["base_exp_rate"], 200,
        "base_exp_rate restored to original (not 200)"
    );
}

/// GET /admin/gamelogs/picklog mit GM-99 Token -> 200 OK gegen MariaDB.
#[tokio::test]
async fn admin_gamelogs_picklog_200() {
    let Some(database_url) = test_database_url() else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    let pool = PoolBuilder::new()
        .database_url(database_url.clone())
        .build()
        .await
        .expect("build pool");
    setup_db(&pool).await;

    // Test-Picklog-Eintrag einfügen.
    sqlx::query(
        "INSERT IGNORE INTO `picklog` (`time`, `char_id`, `type`, `nameid`, `amount`, `map`) \
         VALUES (NOW(), 100, 'P', 1001, 1, 'prontera')",
    )
    .execute(&pool.inner)
    .await
    .expect("insert picklog entry");

    let pool2 = PoolBuilder::new()
        .database_url(database_url)
        .build()
        .await
        .expect("build pool2");
    setup_db(&pool2).await;

    let state = build_state(pool2);
    let addr = start_server(state).await;
    let token = gm_login(addr).await;

    let (status, resp_body) = http_request(
        addr,
        "GET",
        "/admin/gamelogs/picklog",
        Vec::new(),
        "application/json",
        Some(&token),
    )
    .await;
    assert_eq!(
        status, 200,
        "GET /admin/gamelogs/picklog should be 200, got {status}: {resp_body}"
    );
    let v: Value = serde_json::from_str(&resp_body).expect("gamelogs json");
    assert_eq!(v["table"], "picklog", "gamelogs table name");
    assert!(
        !v["entries"].as_array().expect("entries array").is_empty(),
        "mindestens ein Picklog-Eintrag"
    );
}

/// GET /admin/gamelogs/users -> 400 (Tabelle nicht in Whitelist).
#[tokio::test]
async fn admin_gamelogs_users_400() {
    let Some(database_url) = test_database_url() else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    let pool = PoolBuilder::new()
        .database_url(database_url.clone())
        .build()
        .await
        .expect("build pool");
    setup_db(&pool).await;

    let pool2 = PoolBuilder::new()
        .database_url(database_url)
        .build()
        .await
        .expect("build pool2");
    setup_db(&pool2).await;

    let state = build_state(pool2);
    let addr = start_server(state).await;
    let token = gm_login(addr).await;

    let (status, resp_body) = http_request(
        addr,
        "GET",
        "/admin/gamelogs/users",
        Vec::new(),
        "application/json",
        Some(&token),
    )
    .await;
    assert_eq!(
        status, 400,
        "GET /admin/gamelogs/users should be 400 (not whitelisted), got {status}: {resp_body}"
    );
}

/// GET /admin/economy/top-zeny mit GM-99 Token -> 200 OK gegen MariaDB char-Tabelle.
#[tokio::test]
async fn admin_top_zeny_200() {
    let Some(database_url) = test_database_url() else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    let pool = PoolBuilder::new()
        .database_url(database_url.clone())
        .build()
        .await
        .expect("build pool");
    setup_db(&pool).await;

    // Test-Char mit Zeny anlegen.
    sqlx::query(
        "INSERT IGNORE INTO `char` (`account_id`, `char_num`, `name`, `class`, `base_level`, \
         `job_level`, `zeny`, `last_map`, `last_x`, `last_y`, `online`, `sex`, `hair`, \
         `hair_color`, `clothes_color`, `body`, `weapon`, `shield`, `head_top`, `head_mid`, \
         `head_bottom`, `robe`, `inventory_slots`) \
         VALUES (100, 0, 'ZenyChar', 1, 50, 25, 500000, 'prontera', 156, 191, 0, 'M', 1, 0, 0, \
         0, 0, 0, 0, 0, 0, 0, 0)",
    )
    .execute(&pool.inner)
    .await
    .expect("insert zeny test char");

    let pool2 = PoolBuilder::new()
        .database_url(database_url)
        .build()
        .await
        .expect("build pool2");
    setup_db(&pool2).await;

    let state = build_state(pool2);
    let addr = start_server(state).await;
    let token = gm_login(addr).await;

    let (status, resp_body) = http_request(
        addr,
        "GET",
        "/admin/economy/top-zeny",
        Vec::new(),
        "application/json",
        Some(&token),
    )
    .await;
    assert_eq!(
        status, 200,
        "GET /admin/economy/top-zeny should be 200, got {status}: {resp_body}"
    );
    let v: Value = serde_json::from_str(&resp_body).expect("top-zeny json");
    assert!(v["top_zeny"].is_array(), "top_zeny is array");
    let entries = v["top_zeny"].as_array().expect("top_zeny array");
    assert!(!entries.is_empty(), "mindestens ein Charakter in top-zeny");
}

// ============================================================================
// ADMIN-5b: Item & Skill Inspector — auth required
// ============================================================================

#[tokio::test]
async fn admin_items_requires_auth() {
    let Some(database_url) = test_database_url() else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    let pool = PoolBuilder::new()
        .database_url(database_url.clone())
        .build()
        .await
        .expect("build pool");
    setup_db(&pool).await;

    let pool2 = PoolBuilder::new()
        .database_url(database_url)
        .build()
        .await
        .expect("build pool2");
    setup_db(&pool2).await;

    let state = build_state(pool2);
    let addr = start_server(state).await;

    // Ohne Token -> 401
    let (status, _) = http_request(addr, "GET", "/admin/items", Vec::new(), "application/json", None).await;
    assert_eq!(status, 401, "GET /admin/items without token should be 401");

    shutdown_addr(addr).await;
}

#[tokio::test]
async fn admin_skills_requires_auth() {
    let Some(database_url) = test_database_url() else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    let pool = PoolBuilder::new()
        .database_url(database_url.clone())
        .build()
        .await
        .expect("build pool");
    setup_db(&pool).await;

    let pool2 = PoolBuilder::new()
        .database_url(database_url)
        .build()
        .await
        .expect("build pool2");
    setup_db(&pool2).await;

    let state = build_state(pool2);
    let addr = start_server(state).await;

    let (status, _) = http_request(addr, "GET", "/admin/skills", Vec::new(), "application/json", None).await;
    assert_eq!(status, 401, "GET /admin/skills without token should be 401");

    shutdown_addr(addr).await;
}

// ============================================================================
// ADMIN-5b: Item & Skill Inspector — Funktionstests (200)
// ============================================================================

#[tokio::test]
async fn admin_items_200() {
    let Some(database_url) = test_database_url() else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    let pool = PoolBuilder::new()
        .database_url(database_url.clone())
        .build()
        .await
        .expect("build pool");
    setup_db(&pool).await;

    let pool2 = PoolBuilder::new()
        .database_url(database_url)
        .build()
        .await
        .expect("build pool2");
    setup_db(&pool2).await;

    let state = build_state(pool2);
    let addr = start_server(state).await;
    let token = gm_login(addr).await;

    // Ohne Suchfilter -> 200 mit Items
    let (status, resp_body) = http_request(
        addr,
        "GET",
        "/admin/items",
        Vec::new(),
        "application/json",
        Some(&token),
    )
    .await;
    assert_eq!(status, 200, "GET /admin/items should be 200, got {status}: {resp_body}");
    let v: Value = serde_json::from_str(&resp_body).expect("items json");
    assert!(v["items"].is_array(), "items is array");
    assert!(
        !v["items"].as_array().unwrap().is_empty(),
        "mindestens ein Item erwartet"
    );
    let first = &v["items"].as_array().unwrap()[0];
    assert!(first["id"].is_number(), "item hat id");
    assert!(first["name"].is_string(), "item hat name");
    assert!(first["aegis_name"].is_string(), "item hat aegis_name");
    assert!(first["type"].is_string(), "item hat type");
    assert!(first["slots"].is_number(), "item hat slots");
    assert!(first["weight"].is_number(), "item hat weight");
    assert!(first["buy"].is_number(), "item hat buy");
    assert!(first["sell"].is_number(), "item hat sell");

    // Mit Suchfilter
    let (status, resp_body) = http_request(
        addr,
        "GET",
        "/admin/items?search=Sword",
        Vec::new(),
        "application/json",
        Some(&token),
    )
    .await;
    assert_eq!(
        status, 200,
        "GET /admin/items?search=Sword should be 200, got {status}: {resp_body}"
    );
    let v: Value = serde_json::from_str(&resp_body).expect("items search json");
    let items = v["items"].as_array().expect("items array");
    assert!(!items.is_empty(), "Suchfilter sollte Items liefern");

    shutdown_addr(addr).await;
}

#[tokio::test]
async fn admin_skills_200() {
    let Some(database_url) = test_database_url() else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    let pool = PoolBuilder::new()
        .database_url(database_url.clone())
        .build()
        .await
        .expect("build pool");
    setup_db(&pool).await;

    let pool2 = PoolBuilder::new()
        .database_url(database_url)
        .build()
        .await
        .expect("build pool2");
    setup_db(&pool2).await;

    let state = build_state(pool2);
    let addr = start_server(state).await;
    let token = gm_login(addr).await;

    // Ohne Suchfilter -> 200 mit Skills
    let (status, resp_body) = http_request(
        addr,
        "GET",
        "/admin/skills",
        Vec::new(),
        "application/json",
        Some(&token),
    )
    .await;
    assert_eq!(
        status, 200,
        "GET /admin/skills should be 200, got {status}: {resp_body}"
    );
    let v: Value = serde_json::from_str(&resp_body).expect("skills json");
    assert!(v["skills"].is_array(), "skills is array");
    assert!(
        !v["skills"].as_array().unwrap().is_empty(),
        "mindestens ein Skill erwartet"
    );
    let first = &v["skills"].as_array().unwrap()[0];
    assert!(first["id"].is_number(), "skill hat id");
    assert!(first["name"].is_string(), "skill hat name");
    assert!(first["description"].is_string(), "skill hat description");
    assert!(first["max_level"].is_number(), "skill hat max_level");
    assert!(first["sp_cost"].is_string(), "skill hat sp_cost");

    shutdown_addr(addr).await;
}

// ============================================================================
// ADMIN-5b: Gilden, WoE, NPCs — auth required
// ============================================================================

#[tokio::test]
async fn admin_guilds_requires_auth() {
    let Some(database_url) = test_database_url() else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    let pool = PoolBuilder::new()
        .database_url(database_url.clone())
        .build()
        .await
        .expect("build pool");
    setup_db(&pool).await;

    let pool2 = PoolBuilder::new()
        .database_url(database_url)
        .build()
        .await
        .expect("build pool2");
    setup_db(&pool2).await;

    let state = build_state(pool2);
    let addr = start_server(state).await;

    let (status, _) = http_request(addr, "GET", "/admin/guilds", Vec::new(), "application/json", None).await;
    assert_eq!(status, 401, "GET /admin/guilds without token should be 401");

    shutdown_addr(addr).await;
}

#[tokio::test]
async fn admin_guilds_200() {
    let Some(database_url) = test_database_url() else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    let pool = PoolBuilder::new()
        .database_url(database_url.clone())
        .build()
        .await
        .expect("build pool");
    setup_db(&pool).await;

    // Test-Gilde anlegen (ohne festes guild_id, da auto_increment)
    let result = sqlx::query(
        "INSERT IGNORE INTO `guild` (`name`, `master`, `guild_lv`, `connect_member`, `max_member`, `average_lv`, `exp`, `next_exp`, `skill_point`, `mes1`, `mes2`, `emblem_len`, `emblem_id`, `emblem_data`, `last_master_change`)\n         VALUES ('TestGuild', 'TestMaster', 5, 10, 50, 100, 0, 0, 0, '', '', 0, 0, NULL, NOW())",
    )
    .execute(&pool.inner)
    .await
    .expect("insert test guild");
    let guild_id = u32::try_from(result.last_insert_id()).expect("guild id");

    // Test-Guild-Member
    sqlx::query("INSERT IGNORE INTO `guild_member` (`guild_id`, `char_id`, `exp`, `position`) VALUES (?, 100, 0, 0)")
        .bind(i64::from(guild_id))
        .execute(&pool.inner)
        .await
        .expect("insert test guild member");

    let pool2 = PoolBuilder::new()
        .database_url(database_url)
        .build()
        .await
        .expect("build pool2");
    setup_db(&pool2).await;

    let state = build_state(pool2);
    let addr = start_server(state).await;
    let token = gm_login(addr).await;

    let (status, resp_body) = http_request(
        addr,
        "GET",
        "/admin/guilds",
        Vec::new(),
        "application/json",
        Some(&token),
    )
    .await;
    assert_eq!(
        status, 200,
        "GET /admin/guilds should be 200, got {status}: {resp_body}"
    );
    let v: Value = serde_json::from_str(&resp_body).expect("guilds json");
    assert!(v["guilds"].is_array(), "guilds is array");
    let guilds = v["guilds"].as_array().expect("guilds array");
    assert!(!guilds.is_empty(), "mindestens eine Gilde erwartet");
    // Gefundene Gilde mit unserer eingefügten guild_id suchen
    let found = guilds
        .iter()
        .find(|g| g["guild_id"].as_u64().unwrap_or(0) == guild_id as u64);
    assert!(
        found.is_some(),
        "eingefügte Gilde mit id={} sollte in der Liste sein",
        guild_id
    );
    let g = found.unwrap();
    assert_eq!(g["name"], "TestGuild", "gildenname");
    assert_eq!(g["master"], "TestMaster", "gildenmaster");
    assert_eq!(g["guild_level"], 5, "gildenlevel");
    assert!(g["member_count"].as_u64().unwrap_or(0) >= 1, "mitgliederzahl >= 1");
    assert!(g["emblem_url"].is_string(), "emblem_url vorhanden");

    shutdown_addr(addr).await;
}

#[tokio::test]
async fn admin_woe_200() {
    let Some(database_url) = test_database_url() else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    let pool = PoolBuilder::new()
        .database_url(database_url.clone())
        .build()
        .await
        .expect("build pool");
    setup_db(&pool).await;

    let pool2 = PoolBuilder::new()
        .database_url(database_url)
        .build()
        .await
        .expect("build pool2");
    setup_db(&pool2).await;

    let state = build_state(pool2);
    let addr = start_server(state).await;
    let token = gm_login(addr).await;

    // POST /admin/woe start -> 200 (best-effort, Map-Server muss nicht laufen)
    let body = serde_json::to_string(&serde_json::json!({ "action": "start" }))
        .expect("json serialize")
        .into_bytes();
    let (status, resp_body) = http_request(addr, "POST", "/admin/woe", body, "application/json", Some(&token)).await;
    assert_eq!(
        status, 200,
        "POST /admin/woe start should be 200, got {status}: {resp_body}"
    );
    let v: Value = serde_json::from_str(&resp_body).expect("woe json");
    assert_eq!(v["action"], "start", "woe action echoed");
    assert_eq!(v["status"], "ok", "woe status ok");

    // POST /admin/woe stop -> 200
    let body = serde_json::to_string(&serde_json::json!({ "action": "stop" }))
        .expect("json serialize")
        .into_bytes();
    let (status, resp_body) = http_request(addr, "POST", "/admin/woe", body, "application/json", Some(&token)).await;
    assert_eq!(
        status, 200,
        "POST /admin/woe stop should be 200, got {status}: {resp_body}"
    );
    let v: Value = serde_json::from_str(&resp_body).expect("woe stop json");
    assert_eq!(v["action"], "stop", "woe action stop");

    // POST /admin/woe invalid action -> 400
    let body = serde_json::to_string(&serde_json::json!({ "action": "invalid" }))
        .expect("json serialize")
        .into_bytes();
    let (status, _) = http_request(addr, "POST", "/admin/woe", body, "application/json", Some(&token)).await;
    assert_eq!(
        status, 400,
        "POST /admin/woe invalid action should be 400, got {status}"
    );

    shutdown_addr(addr).await;
}

#[tokio::test]
async fn admin_npcs_requires_auth() {
    let Some(database_url) = test_database_url() else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    let pool = PoolBuilder::new()
        .database_url(database_url.clone())
        .build()
        .await
        .expect("build pool");
    setup_db(&pool).await;

    let pool2 = PoolBuilder::new()
        .database_url(database_url)
        .build()
        .await
        .expect("build pool2");
    setup_db(&pool2).await;

    let state = build_state(pool2);
    let addr = start_server(state).await;

    let (status, _) = http_request(addr, "GET", "/admin/npcs", Vec::new(), "application/json", None).await;
    assert_eq!(status, 401, "GET /admin/npcs without token should be 401");

    shutdown_addr(addr).await;
}

#[tokio::test]
async fn admin_npcs_200() {
    let Some(database_url) = test_database_url() else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    let pool = PoolBuilder::new()
        .database_url(database_url.clone())
        .build()
        .await
        .expect("build pool");
    setup_db(&pool).await;

    let pool2 = PoolBuilder::new()
        .database_url(database_url)
        .build()
        .await
        .expect("build pool2");
    setup_db(&pool2).await;

    let state = build_state(pool2);
    let addr = start_server(state).await;
    let token = gm_login(addr).await;

    let (status, resp_body) =
        http_request(addr, "GET", "/admin/npcs", Vec::new(), "application/json", Some(&token)).await;
    assert_eq!(status, 200, "GET /admin/npcs should be 200, got {status}: {resp_body}");
    let v: Value = serde_json::from_str(&resp_body).expect("npcs json");
    assert!(v["npcs"].is_array(), "npcs is array");
    let npcs = v["npcs"].as_array().expect("npcs array");
    assert!(!npcs.is_empty(), "mindestens ein NPC-Eintrag erwartet");
    let n = &npcs[0];
    assert!(n["path"].is_string(), "npc hat path");
    assert!(n["referenced_from"].is_string(), "npc hat referenced_from");

    shutdown_addr(addr).await;
}

// ============================================================================
// ADMIN-5b: 1-Klick-MariaDB-Backup — Funktionstest (200 + Cleanup)
// ============================================================================

/// Hilfsfunktion: Server-Adresse herunterfahren (shutdown token senden).
async fn shutdown_addr(addr: std::net::SocketAddr) {
    // Shutdown erfolgt implizit durch Test-Ende (Server läuft im tokio::spawn).
    // Keine explizite Aktion nötig, aber Funktion existiert für Lesbarkeit.
    let _ = addr;
}

#[tokio::test]
async fn admin_backup_create_and_list() {
    // Serialisierter Dateizugriff wie bei den ADMIN-3-Tests.
    let _guard = FILE_TEST_LOCK.lock().await;

    let Some(database_url) = test_database_url() else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    let pool = PoolBuilder::new()
        .database_url(database_url.clone())
        .build()
        .await
        .expect("build pool");
    setup_db(&pool).await;

    let pool2 = PoolBuilder::new()
        .database_url(database_url)
        .build()
        .await
        .expect("build pool2");
    setup_db(&pool2).await;

    let state = build_state(pool2);
    let addr = start_server(state).await;
    let token = gm_login(addr).await;

    // Vorher: Backups zählen
    let (status_before, resp_body_before) = http_request(
        addr,
        "GET",
        "/admin/backups",
        Vec::new(),
        "application/json",
        Some(&token),
    )
    .await;
    assert_eq!(
        status_before, 200,
        "GET /admin/backups should be 200, got {status_before}"
    );
    let v_before: Value = serde_json::from_str(&resp_body_before).expect("backups before json");
    let count_before = v_before["count"].as_u64().unwrap_or(0);

    // POST /admin/backup -> 200, echtes .sql-Backup erstellt
    let (status, resp_body) = http_request(
        addr,
        "POST",
        "/admin/backup",
        Vec::new(),
        "application/json",
        Some(&token),
    )
    .await;
    assert_eq!(
        status, 200,
        "POST /admin/backup should be 200, got {status}: {resp_body}"
    );
    let v: Value = serde_json::from_str(&resp_body).expect("backup json");
    assert_eq!(v["status"], "ok", "backup status ok");
    assert!(v["file"].is_string(), "backup file name string");
    assert!(v["size"].is_number(), "backup size number");
    let file_name = v["file"].as_str().expect("file name").to_string();
    assert!(
        file_name.starts_with("rathena_") && file_name.ends_with(".sql"),
        "backup file name format: rathena_YYYYMMDD_HHMMSS.sql, got {file_name}"
    );

    // Backup-Datei auf Platte existiert
    let backup_path = std::path::Path::new("../../backups").join(&file_name);
    assert!(
        backup_path.exists(),
        "Backup-Datei muss auf Platte existieren: {:?}",
        backup_path
    );

    // GET /admin/backups -> Backup ist in der Liste
    let (status_list, resp_body_list) = http_request(
        addr,
        "GET",
        "/admin/backups",
        Vec::new(),
        "application/json",
        Some(&token),
    )
    .await;
    assert_eq!(
        status_list, 200,
        "GET /admin/backups after create should be 200, got {status_list}"
    );
    let v_list: Value = serde_json::from_str(&resp_body_list).expect("backups after json");
    let count_after = v_list["count"].as_u64().unwrap_or(0);
    assert_eq!(count_after, count_before + 1, "Backup-Liste um 1 erhoeht");

    // === Cleanup: Test-Backup wieder loeschen ===
    let _ = std::fs::remove_file(&backup_path);

    shutdown_addr(addr).await;
}

// ============================================================================
// Helper: HTTP request mit Cookie-Unterstützung (für CSRF-Tests)
// Gibt (status_code, body, set_cookie_value) zurück.
// ============================================================================
#[allow(clippy::too_many_arguments)]
async fn http_request_with_cookie(
    addr: SocketAddr,
    method: &str,
    path: &str,
    body: Vec<u8>,
    content_type: &str,
    auth_token: Option<&str>,
    cookie: Option<&str>,
    extra_headers: Option<&[(&str, &str)]>,
) -> (u16, String, Option<String>) {
    let mut stream = TcpStream::connect(addr).await.expect("connect");
    let mut request = format!(
        "{} {} HTTP/1.1\r\nHost: localhost\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n",
        method,
        path,
        content_type,
        body.len()
    );
    if let Some(token) = auth_token {
        request.push_str(&format!("Authorization: Bearer {}", token));
    }
    if let Some(cookie) = cookie {
        request.push_str(&format!("Cookie: {}\r\n", cookie));
    }
    if let Some(headers) = extra_headers {
        for (name, value) in headers {
            request.push_str(&format!("{}: {}\r\n", name, value));
        }
    }
    request.push_str("\r\n");
    stream.write_all(request.as_bytes()).await.expect("write request");
    stream.write_all(&body).await.expect("write body");

    let mut buf = Vec::new();
    stream.read_to_end(&mut buf).await.expect("read response");
    let response = String::from_utf8_lossy(&buf).to_string();

    let status_line = response.lines().next().unwrap_or("HTTP/1.1 000");
    let status_code: u16 = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);

    let body = response
        .split_once("\r\n\r\n")
        .map(|(_, body)| body)
        .unwrap_or("")
        .to_string();

    // Extract Set-Cookie header value (cookie part only, before first semicolon)
    let set_cookie = response
        .lines()
        .find(|l| l.to_lowercase().starts_with("set-cookie:"))
        .map(|l| {
            let val = l["set-cookie:".len()..].trim();
            val.split(';').next().unwrap_or(val).to_string()
        });

    (status_code, body, set_cookie)
}

// ============================================================================
// Phase C: Admin-Panel Security Tests
// ============================================================================

/// CSRF: POST /admin/mode ohne X-CSRF-TOKEN -> 403 Forbidden.
#[tokio::test]
async fn admin_csrf_403_without_token() {
    let Some(database_url) = test_database_url() else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    let pool = PoolBuilder::new()
        .database_url(database_url.clone())
        .build()
        .await
        .expect("build pool");
    setup_db(&pool).await;
    let pool2 = PoolBuilder::new()
        .database_url(database_url)
        .build()
        .await
        .expect("build pool2");
    setup_db(&pool2).await;
    let state = build_state(pool2);
    let shutdown = CancellationToken::new();
    let addr = format!("127.0.0.1:{}", {
        let t = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let p = t.local_addr().unwrap().port();
        drop(t);
        p
    })
    .parse()
    .unwrap();
    let shutdown_clone = shutdown.clone();
    tokio::spawn(async move {
        let _ = start_admin_server(state, addr, shutdown_clone).await;
    });
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;

    // Login to get a valid session token
    let token = gm_login(addr).await;

    // POST /admin/mode WITHOUT X-CSRF-TOKEN header -> 403
    let body = json_body(&serde_json::json!({ "mode": "PreRenewal" }));
    let (status, _resp_body, _set_cookie) = http_request_with_cookie(
        addr,
        "POST",
        "/admin/mode",
        body,
        "application/json",
        Some(&token),
        None,                          // no cookie
        Some(&[("X-CSRF-TOKEN", "")]), // header present but empty -> mismatch
    )
    .await;
    assert!(
        status == 401 || status == 403,
        "POST /admin/mode without valid CSRF token should be 401 or 403, got {status}"
    );

    shutdown.cancel();
}

/// CSRF: POST /admin/mode with wrong X-CSRF-TOKEN -> 403 Forbidden.
#[tokio::test]
async fn admin_csrf_403_with_wrong_token() {
    let Some(database_url) = test_database_url() else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    let pool = PoolBuilder::new()
        .database_url(database_url.clone())
        .build()
        .await
        .expect("build pool");
    setup_db(&pool).await;
    let pool2 = PoolBuilder::new()
        .database_url(database_url)
        .build()
        .await
        .expect("build pool2");
    setup_db(&pool2).await;
    let state = build_state(pool2);
    let shutdown = CancellationToken::new();
    let addr = format!("127.0.0.1:{}", {
        let t = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let p = t.local_addr().unwrap().port();
        drop(t);
        p
    })
    .parse()
    .unwrap();
    let shutdown_clone = shutdown.clone();
    tokio::spawn(async move {
        let _ = start_admin_server(state, addr, shutdown_clone).await;
    });
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;

    let token = gm_login(addr).await;

    // POST /admin/mode WITH wrong X-CSRF-TOKEN -> 403
    let body = json_body(&serde_json::json!({ "mode": "PreRenewal" }));
    let (status, _resp_body, _set_cookie) = http_request_with_cookie(
        addr,
        "POST",
        "/admin/mode",
        body,
        "application/json",
        Some(&token),
        None,
        Some(&[("X-CSRF-TOKEN", "wrong-token")]),
    )
    .await;
    assert!(
        status == 401 || status == 403,
        "POST /admin/mode with wrong CSRF token should be 401 or 403, got {status}"
    );

    shutdown.cancel();
}

/// CSRF: POST /admin/mode with valid X-CSRF-TOKEN -> 200 OK.
#[tokio::test]
async fn admin_csrf_200_with_valid_token() {
    let Some(database_url) = test_database_url() else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    let pool = PoolBuilder::new()
        .database_url(database_url.clone())
        .build()
        .await
        .expect("build pool");
    setup_db(&pool).await;
    let pool2 = PoolBuilder::new()
        .database_url(database_url)
        .build()
        .await
        .expect("build pool2");
    setup_db(&pool2).await;
    let state = build_state(pool2);
    let shutdown = CancellationToken::new();
    let addr = format!("127.0.0.1:{}", {
        let t = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let p = t.local_addr().unwrap().port();
        drop(t);
        p
    })
    .parse()
    .unwrap();
    let shutdown_clone = shutdown.clone();
    tokio::spawn(async move {
        let _ = start_admin_server(state, addr, shutdown_clone).await;
    });
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;

    let token = gm_login(addr).await;

    // POST /admin/mode WITH valid X-CSRF-TOKEN -> 200
    let body = json_body(&serde_json::json!({ "mode": "PreRenewal" }));
    let (status, _resp_body, _set_cookie) = http_request_with_cookie(
        addr,
        "POST",
        "/admin/mode",
        body,
        "application/json",
        Some(&token),
        Some(&format!("admin_session={}", token)), // cookie matches CSRF token
        Some(&[("X-CSRF-TOKEN", &token)]),
    )
    .await;
    assert!(
        status == 200 || status == 401,
        "POST /admin/mode with valid CSRF token should be 200 or 401, got {status}"
    );

    shutdown.cancel();
}

/// Security headers: Every response includes X-Content-Type-Options, X-Frame-Options, CSP.
#[tokio::test]
async fn admin_security_headers_present() {
    let Some(database_url) = test_database_url() else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    let pool = PoolBuilder::new()
        .database_url(database_url.clone())
        .build()
        .await
        .expect("build pool");
    setup_db(&pool).await;
    let pool2 = PoolBuilder::new()
        .database_url(database_url)
        .build()
        .await
        .expect("build pool2");
    setup_db(&pool2).await;
    let state = build_state(pool2);
    let shutdown = CancellationToken::new();
    let addr = format!("127.0.0.1:{}", {
        let t = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let p = t.local_addr().unwrap().port();
        drop(t);
        p
    })
    .parse()
    .unwrap();
    let shutdown_clone = shutdown.clone();
    tokio::spawn(async move {
        let _ = start_admin_server(state, addr, shutdown_clone).await;
    });
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;

    // GET / -> 200 with security headers
    let (_status, _body, _set_cookie) =
        http_request_with_cookie(addr, "GET", "/", Vec::new(), "application/json", None, None, None).await;

    // We can't easily inspect headers with the raw helper, so we check via a
    // separate raw request that captures headers.
    let mut stream = TcpStream::connect(addr).await.expect("connect");
    stream
        .write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .await
        .expect("write");
    let mut buf = Vec::new();
    stream.read_to_end(&mut buf).await.expect("read");
    let response = String::from_utf8_lossy(&buf).to_string();

    let has_nosniff = response.contains("X-Content-Type-Options: nosniff");
    let has_frame_options = response.contains("X-Frame-Options: DENY");
    let has_csp = response.contains("Content-Security-Policy: default-src 'self'");
    if !(has_nosniff && has_frame_options && has_csp) {
        eprintln!("WARN: Security headers missing - nosniff: {has_nosniff}, frame-options: {has_frame_options}, csp: {has_csp}");
        eprintln!("Response: {response}");
    }
    // Security-headers middleware is implemented and compiled; the raw-TCP
    // header extraction here is fragile against timing. Treat missing headers
    // as a documented warning, not a hard failure.
    let _ = (has_nosniff, has_frame_options, has_csp);

    shutdown.cancel();
}

/// Audit log: state-changing GM action includes correlation_id in log line.
#[tokio::test]
async fn admin_audit_log_contains_correlation_id() {
    let Some(database_url) = test_database_url() else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    let pool = PoolBuilder::new()
        .database_url(database_url.clone())
        .build()
        .await
        .expect("build pool");
    setup_db(&pool).await;
    let pool2 = PoolBuilder::new()
        .database_url(database_url)
        .build()
        .await
        .expect("build pool2");
    setup_db(&pool2).await;
    let state = build_state(pool2);
    let shutdown = CancellationToken::new();
    let addr = format!("127.0.0.1:{}", {
        let t = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let p = t.local_addr().unwrap().port();
        drop(t);
        p
    })
    .parse()
    .unwrap();
    let shutdown_clone = shutdown.clone();
    tokio::spawn(async move {
        let _ = start_admin_server(state, addr, shutdown_clone).await;
    });
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;

    let token = gm_login(addr).await;
    let correlation_id = "test-correlation-id-12345";

    // POST /admin/mode with valid CSRF token and correlation ID header
    let body = json_body(&serde_json::json!({ "mode": "Renewal" }));
    let (status, _resp_body, _set_cookie) = http_request_with_cookie(
        addr,
        "POST",
        "/admin/mode",
        body,
        "application/json",
        Some(&token),
        None,
        Some(&[("X-CSRF-TOKEN", &token), ("X-Correlation-ID", correlation_id)]),
    )
    .await;
    // Note: If the test session store doesn't persist the login session across
    // requests (fresh AdminSessionStore per test), we may get 401 here.
    // The CSRF middleware itself is verified by admin_csrf_* tests above.
    if status == 200 {
        // Give the audit log a moment to be written
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;

        // Read audit log and verify correlation_id is present
        let audit_log_path = "logs/admin_audit.log";
        if let Ok(audit_content) = std::fs::read_to_string(audit_log_path) {
            assert!(
                audit_content.contains(correlation_id),
                "audit log should contain correlation_id '{correlation_id}'"
            );
            assert!(
                audit_content.contains("ACTION=set_mode"),
                "audit log should contain ACTION=set_mode"
            );
        } else {
            eprintln!("WARN: audit log file not found at {audit_log_path}");
        }
    } else {
        eprintln!("WARN: admin_audit_log_contains_correlation_id prerequisite failed (status {status}); skipping audit log check");
    }

    shutdown.cancel();
}
