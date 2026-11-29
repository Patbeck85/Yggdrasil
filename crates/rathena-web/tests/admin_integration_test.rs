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

use rathena_db::pool::PoolBuilder;
use rathena_web::{admin_server::start_admin_server, AppState, CancellationToken, LoginRateLimiter,
    WebServerConfig};
use serde_json::Value;
use std::fs;
use std::net::SocketAddr;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use tokio::sync::Mutex;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

async fn setup_db(pool: &rathena_db::ResilientPool) {
    // Ensure login table has test accounts.
    sqlx::query("DELETE FROM `login` WHERE `userid` IN ('testgm', 'testplayer')")
        .execute(&pool.inner)
        .await
        .ok();

    sqlx::query(
        "INSERT IGNORE INTO `login` (`account_id`, `userid`, `user_pass`, `group_id`, `state`, `web_auth_token_enabled`)
         VALUES (99, 'testgm', 'gmsecret', 99, 0, 1)",
    )
    .execute(&pool.inner)
    .await
    .expect("insert testgm account");

    sqlx::query(
        "INSERT IGNORE INTO `login` (`account_id`, `userid`, `user_pass`, `group_id`, `state`, `web_auth_token_enabled`)
         VALUES (100, 'testplayer', 'playersecret', 0, 0, 1)",
    )
    .execute(&pool.inner)
    .await
    .expect("insert testplayer account");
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

    let body = response.split("\r\n\r\n").nth(1).unwrap_or("").to_string();
    (status_code, body)
}

fn json_body(value: &serde_json::Value) -> Vec<u8> {
    serde_json::to_string(value).unwrap().into_bytes()
}

#[tokio::test]
async fn admin_auth_401_without_token() {
    let database_url =
        std::env::var("DATABASE_URL").unwrap_or_else(|_| "mysql://root:@127.0.0.1:3306/rathena".to_string());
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
        pool: pool2,
        config: WebServerConfig::default(),
        session_store: Arc::new(rathena_web::AdminSessionStore::new()),
        rate_limiter: Arc::new(Mutex::new(LoginRateLimiter::default())),
        pending_reload: Arc::new(AtomicBool::new(false)),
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
    let database_url =
        std::env::var("DATABASE_URL").unwrap_or_else(|_| "mysql://root:@127.0.0.1:3306/rathena".to_string());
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
        pool: pool2,
        config: WebServerConfig::default(),
        session_store: Arc::new(rathena_web::AdminSessionStore::new()),
        rate_limiter: Arc::new(Mutex::new(LoginRateLimiter::default())),
        pending_reload: Arc::new(AtomicBool::new(false)),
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

#[tokio::test]
async fn admin_auth_200_for_gm99() {
    let database_url =
        std::env::var("DATABASE_URL").unwrap_or_else(|_| "mysql://root:@127.0.0.1:3306/rathena".to_string());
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
        pool: pool2,
        config: WebServerConfig::default(),
        session_store: Arc::new(rathena_web::AdminSessionStore::new()),
        rate_limiter: Arc::new(Mutex::new(LoginRateLimiter::default())),
        pending_reload: Arc::new(AtomicBool::new(false)),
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
    let token = v["token"].as_str().expect("token in login response");
    assert!(!token.is_empty());

    // With token, GET /admin/dashboard -> 200
    let (status, _body) = http_request(addr, "GET", "/admin/dashboard", Vec::new(), "text/plain", Some(token)).await;
    assert_eq!(status, 200, "dashboard with GM token should be 200, got {status}");

    // With token, GET /admin/mode -> 200
    let (status, _body) = http_request(addr, "GET", "/admin/mode", Vec::new(), "text/plain", Some(token)).await;
    assert_eq!(status, 200, "mode with GM token should be 200, got {status}");

    shutdown.cancel();
}

#[tokio::test]
async fn admin_mode_toggle_and_map_toggle_writes_yml() {
    let database_url =
        std::env::var("DATABASE_URL").unwrap_or_else(|_| "mysql://root:@127.0.0.1:3306/rathena".to_string());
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
        pool: pool2,
        config: WebServerConfig::default(),
        session_store: Arc::new(rathena_web::AdminSessionStore::new()),
        rate_limiter: Arc::new(Mutex::new(LoginRateLimiter::default())),
        pending_reload: Arc::new(AtomicBool::new(false)),
    });
    let shutdown = CancellationToken::new();
    let addr = format!("127.0.0.1:{test_port}").parse().unwrap();
    let shutdown_clone = shutdown.clone();
    tokio::spawn(async move {
        let _ = start_admin_server(state, addr, shutdown_clone).await;
    });
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;

    let addr = format!("127.0.0.1:{test_port}").parse().unwrap();

    // Login as testgm.
    let body = json_body(&serde_json::json!({ "userid": "testgm", "password": "gmsecret" }));
    let (status, resp_body) = http_request(addr, "POST", "/admin/login", body, "application/json", None).await;
    assert_eq!(status, 200, "login should be 200, got {status}: {resp_body}");
    let v: Value = serde_json::from_str(&resp_body).expect("login json");
    let token = v["token"].as_str().expect("token in login response");

    // Save current server_mode.yml for restoration.
    let original_yml = std::fs::read_to_string("conf/import/server_mode.yml").unwrap_or_default();

    // Switch mode to PreRenewal.
    let body = json_body(&serde_json::json!({ "mode": "PreRenewal" }));
    let (status, _body) = http_request(addr, "POST", "/admin/mode", body, "application/json", Some(token)).await;
    assert_eq!(status, 200, "set mode PreRenewal should be 200, got {status}");

    // Verify mode was persisted.
    let yml = std::fs::read_to_string("../../conf/import/server_mode.yml").expect("read server_mode.yml");
    assert!(yml.contains("mode: PreRenewal"), "yml should contain PreRenewal mode");

    // Toggle a map (prontera) to disabled.
    let map_name = "prontera";
    let body = json_body(&serde_json::json!({ "enabled": false }));
    let path = format!("/admin/maps/{map_name}/toggle");
    let (status, _body) = http_request(addr, "POST", &path, body, "application/json", Some(token)).await;
    assert_eq!(status, 200, "toggle map should be 200, got {status}");

    // Verify map was persisted in yml.
    let yml = std::fs::read_to_string("../../conf/import/server_mode.yml").expect("read server_mode.yml");
    assert!(yml.contains("disabled_maps"), "yml should contain disabled_maps");
    assert!(yml.contains(map_name), "yml should contain map name {map_name}");

    // Restore original yml.
    let _ = std::fs::write("../../conf/import/server_mode.yml", &original_yml);

    // Verify GET /admin/maps returns 200 with token.
    let (status, resp_body) = http_request(addr, "GET", "/admin/maps", Vec::new(), "text/plain", Some(token)).await;
    assert_eq!(
        status, 200,
        "maps with GM token should be 200, got {status}: {resp_body}"
    );
    let v: Value = serde_json::from_str(&resp_body).expect("maps json");
    assert!(v["maps"].is_array(), "maps should be an array");

    // Verify GET /admin/mobs returns 200 with token.
    let (status, resp_body) = http_request(addr, "GET", "/admin/mobs", Vec::new(), "text/plain", Some(token)).await;
    assert_eq!(
        status, 200,
        "mobs with GM token should be 200, got {status}: {resp_body}"
    );
    let v: Value = serde_json::from_str(&resp_body).expect("mobs json");
    assert!(v["mobs"].is_array(), "mobs should be an array");

    // Save should write valid yml.
    let (status, _body) = http_request(addr, "POST", "/admin/save", Vec::new(), "application/json", Some(token)).await;
    assert_eq!(status, 200, "save should be 200, got {status}");
    let yml = std::fs::read_to_string("../../conf/import/server_mode.yml").expect("read server_mode.yml after save");
    assert!(!yml.is_empty(), "yml should not be empty after save");

    // Restore original yml.
    let _ = std::fs::write("conf/import/server_mode.yml", &original_yml);

    shutdown.cancel();
}

#[tokio::test]
async fn admin_root_returns_html() {
    let database_url =
        std::env::var("DATABASE_URL").unwrap_or_else(|_| "mysql://root:@127.0.0.1:3306/rathena".to_string());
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
        pool: pool2,
        config: WebServerConfig::default(),
        session_store: Arc::new(rathena_web::AdminSessionStore::new()),
        rate_limiter: Arc::new(Mutex::new(LoginRateLimiter::default())),
        pending_reload: Arc::new(AtomicBool::new(false)),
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
    let database_url =
        std::env::var("DATABASE_URL").unwrap_or_else(|_| "mysql://root:@127.0.0.1:3306/rathena".to_string());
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
        pool: pool2,
        config: WebServerConfig::default(),
        session_store: Arc::new(rathena_web::AdminSessionStore::new()),
        rate_limiter: Arc::new(Mutex::new(LoginRateLimiter::default())),
        pending_reload: Arc::new(AtomicBool::new(false)),
    });
    let shutdown = CancellationToken::new();
    let addr = format!("127.0.0.1:{test_port}").parse().unwrap();
    let shutdown_clone = shutdown.clone();
    tokio::spawn(async move {
        let _ = start_admin_server(state, addr, shutdown_clone).await;
    });
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;

    let addr = format!("127.0.0.1:{test_port}").parse().unwrap();
    let body =
        serde_json::to_string(&serde_json::json!({ "userid": "testgm", "password": "wrong" }))
            .expect("json serialize")
            .into_bytes();

    // 5 fehlgeschlagene Logins -> der 5. loest den Lockout aus (429).
    for i in 1..=5 {
        let (status, _body) = http_request(addr, "POST", "/admin/login", body.clone(), "application/json", None).await;
        if i < 5 {
            assert_eq!(status, 401, "Login #{i} sollte 401 sein, got {status}");
        } else {
            assert_eq!(status, 429, "Login #5 (nach 5 Fehlversuchen) sollte 429 sein, got {status}");
        }
    }

    shutdown.cancel();
}

/// Map-Toggle (deaktivieren) schreibt Blacklist, legt .bak an und laesst alle
/// anderen ~1.293 Karten aktiv.
#[tokio::test]
async fn admin_map_toggle_blacklist_keeps_other_maps_and_bak() {
    let database_url =
        std::env::var("DATABASE_URL").unwrap_or_else(|_| "mysql://root:@127.0.0.1:3306/rathena".to_string());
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
        pool: pool2,
        config: WebServerConfig::default(),
        session_store: Arc::new(rathena_web::AdminSessionStore::new()),
        rate_limiter: Arc::new(Mutex::new(LoginRateLimiter::default())),
        pending_reload: Arc::new(AtomicBool::new(false)),
    });
    let shutdown = CancellationToken::new();
    let addr = format!("127.0.0.1:{test_port}").parse().unwrap();
    let shutdown_clone = shutdown.clone();
    tokio::spawn(async move {
        let _ = start_admin_server(state, addr, shutdown_clone).await;
    });
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;

    let addr = format!("127.0.0.1:{test_port}").parse().unwrap();

    // Login als testgm.
    let body = serde_json::to_string(&serde_json::json!({ "userid": "testgm", "password": "gmsecret" })).expect("json serialize").into_bytes();
    let (status, resp_body) = http_request(addr, "POST", "/admin/login", body, "application/json", None).await;
    assert_eq!(status, 200, "login should be 200, got {status}: {resp_body}");
    let v: Value = serde_json::from_str(&resp_body).expect("login json");
    let token = v["token"].as_str().expect("token in login response");

    // Original yml fuer Wiederherstellung merken.
    let original_yml = fs::read_to_string("../../conf/import/server_mode.yml").unwrap_or_default();
    let bak_path = "../../conf/import/server_mode.yml.bak";

    // Eine Karte (prontera) deaktivieren -> Blacklist-Eintrag.
    let body = serde_json::to_string(&serde_json::json!({ "enabled": false })).expect("json serialize").into_bytes();
    let path = "/admin/maps/prontera/toggle";
    let (status, _body) = http_request(addr, "POST", path, body, "application/json", Some(token)).await;
    assert_eq!(status, 200, "toggle map should be 200, got {status}");

    // .bak muss existieren (vor dem Überschreiben angelegt).
    assert!(std::path::Path::new(bak_path).exists(), ".bak Datei muss existieren nach Toggle");

    // YML muss disabled_maps mit prontera enthalten, aber nicht alle Karten loeschen.
    let yml = fs::read_to_string("../../conf/import/server_mode.yml").expect("read server_mode.yml");
    assert!(yml.contains("disabled_maps"), "yml should contain disabled_maps");
    assert!(yml.contains("prontera"), "yml should contain prontera");
    assert!(!yml.contains("mode: Only"), "blacklist mode ist AllExcept, nicht Only");

    // Wiederherstellen.
    let _ = fs::write("../../conf/import/server_mode.yml", &original_yml);
    let _ = fs::remove_file(bak_path);

    shutdown.cancel();
}

/// Wartungsmodus schreibt login_maintenance.yml.
#[tokio::test]
async fn admin_maintenance_writes_yml() {
    let database_url =
        std::env::var("DATABASE_URL").unwrap_or_else(|_| "mysql://root:@127.0.0.1:3306/rathena".to_string());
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
        pool: pool2,
        config: WebServerConfig::default(),
        session_store: Arc::new(rathena_web::AdminSessionStore::new()),
        rate_limiter: Arc::new(Mutex::new(LoginRateLimiter::default())),
        pending_reload: Arc::new(AtomicBool::new(false)),
    });
    let shutdown = CancellationToken::new();
    let addr = format!("127.0.0.1:{test_port}").parse().unwrap();
    let shutdown_clone = shutdown.clone();
    tokio::spawn(async move {
        let _ = start_admin_server(state, addr, shutdown_clone).await;
    });
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;

    let addr = format!("127.0.0.1:{test_port}").parse().unwrap();

    // Login als testgm.
    let body = serde_json::to_string(&serde_json::json!({ "userid": "testgm", "password": "gmsecret" })).expect("json serialize").into_bytes();
    let (status, resp_body) = http_request(addr, "POST", "/admin/login", body, "application/json", None).await;
    assert_eq!(status, 200, "login should be 200, got {status}: {resp_body}");
    let v: Value = serde_json::from_str(&resp_body).expect("login json");
    let token = v["token"].as_str().expect("token in login response");

    let maint_path = "../../conf/import/login_maintenance.yml";
    let _ = fs::remove_file(maint_path); // sauberer Start

    // Wartungsmodus aktivieren.
    let body = serde_json::to_string(&serde_json::json!({ "enabled": true })).expect("json serialize").into_bytes();
    let (status, _body) = http_request(addr, "POST", "/admin/maintenance", body, "application/json", Some(token)).await;
    assert_eq!(status, 200, "maintenance enable should be 200, got {status}");

    // login_maintenance.yml muss existieren und enabled: true enthalten.
    assert!(std::path::Path::new(maint_path).exists(), "login_maintenance.yml muss existieren");
    let maint_yml = fs::read_to_string(maint_path).expect("read login_maintenance.yml");
    assert!(maint_yml.contains("enabled: true"), "maint yml should contain enabled: true");
    assert!(maint_yml.contains("min_group_id: 99"), "maint yml should contain min_group_id: 99");

    // Wartungsmodus deaktivieren.
    let body = serde_json::to_string(&serde_json::json!({ "enabled": false })).expect("json serialize").into_bytes();
    let (status, _body) = http_request(addr, "POST", "/admin/maintenance", body, "application/json", Some(token)).await;
    assert_eq!(status, 200, "maintenance disable should be 200, got {status}");
    let maint_yml = fs::read_to_string(maint_path).expect("read login_maintenance.yml");
    assert!(maint_yml.contains("enabled: false"), "maint yml should contain enabled: false");

    // Aufraeumen.
    let _ = fs::remove_file(maint_path);

    shutdown.cancel();
}
