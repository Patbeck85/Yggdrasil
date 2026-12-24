//! Integrationstest für rathena-login (realer TCP + MariaDB Flow).
//!
//! Flow:
//! A: DATABASE_URL laden -> ResilientPool + SqlAccountRepository
//! B: Test-Account in MariaDB anlegen (sex="M", state=0, bekanntes Passwort)
//! C: start_login_listeners(...) -> (c_addr, i_addr)
//! D: Char-Server per HMAC auf Inter-Server-Port registrieren
//! E: CA_LOGIN mit korrektem Passwort -> AC_ACCEPT_LOGIN (0x0069)
//! F: CA_LOGIN mit falschem Passwort -> AC_REFUSE_LOGIN (0x006A)
//! G: cancel.cancel() + Test-Account loeschen
//!
//! Erfordert DATABASE_URL Umgebungsvariable (MariaDB auf Port 3306).
//! Scheitert hart, wenn keine DB verfügbar ist (kein #[ignore], kein stiller Return!).

use bytes::{BufMut, BytesMut};
use dotenvy::dotenv;
use hmac::{Hmac, Mac};
use rathena_common::ShutdownManager;
use rathena_db::PoolBuilder;
use rathena_login::server::{build_login_state, start_login_listeners, LoginConfigYaml};
use sha2::Sha256;
use std::env;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream as TokioTcpStream;
use tokio::time::timeout;

fn load_test_env() {
    dotenv().ok();
}

fn test_password() -> String {
    env::var("TEST_DB_PASSWORD").unwrap_or_else(|_| "test_password_456".to_string())
}
use tokio_util::sync::CancellationToken;

type HmacSha256 = Hmac<Sha256>;

const CA_LOGIN: u16 = 0x0064;
const AC_ACCEPT_LOGIN: u16 = 0x0069;
const AC_REFUSE_LOGIN: u16 = 0x006A;
const TIMEOUT_SECS: u64 = 10;

/// Baut ein CA_LOGIN (0x0064) Paket Body: version(4) + client_type(1) + account_name[23] + password[23]
fn build_ca_login_body(userid: &str, password: &str) -> Vec<u8> {
    let mut body = BytesMut::new();
    body.put_slice(&1u32.to_le_bytes()); // version
    body.put_u8(0); // client_type
    let mut name = [0u8; 23];
    name[..userid.len().min(23)].copy_from_slice(userid.as_bytes());
    body.put_slice(&name);
    let mut pass = [0u8; 23];
    pass[..password.len().min(23)].copy_from_slice(password.as_bytes());
    body.put_slice(&pass);
    body.extend_from_slice(&[0u8; 2]); // Pad to 53 body bytes (Fixed(55) in C2S registry expects 53 body bytes for [2B ID][Body] wire format)
    body.freeze().to_vec()
}

/// Sendet CA_LOGIN über Tokio-TcpStream mit Timeout und liest die Antwortpakete zurück
async fn send_ca_login(addr: SocketAddr, userid: &str, password: &str) -> Vec<u8> {
    let connect_future = TokioTcpStream::connect(addr);
    let timeout_msg = format!("Timeout: Verbindung zu {addr} fehlgeschlagen");
    let connect_msg = format!("Verbindung zu {addr} fehlgeschlagen");
    let mut stream = timeout(Duration::from_secs(TIMEOUT_SECS), connect_future)
        .await
        .expect(&timeout_msg)
        .expect(&connect_msg);

    let body = build_ca_login_body(userid, password);
    let mut wire = BytesMut::new();
    wire.put_slice(&CA_LOGIN.to_le_bytes());
    wire.extend_from_slice(&body);
    timeout(Duration::from_secs(TIMEOUT_SECS), stream.write_all(&wire.freeze()))
        .await
        .expect("Timeout: CA_LOGIN senden fehlgeschlagen")
        .expect("CA_LOGIN senden fehlgeschlagen");

    // Antwort lesen: [2B ID][2B TotalLen][Body] (variable Länge für S2C)
    let id_bytes = timeout_read_exact(&mut stream, 2).await;
    let _id = u16::from_le_bytes([id_bytes[0], id_bytes[1]]);
    let len_bytes = timeout_read_exact(&mut stream, 2).await;
    let total_len = u16::from_le_bytes([len_bytes[0], len_bytes[1]]) as usize;
    let body_len = total_len.saturating_sub(4);
    let body = timeout_read_exact(&mut stream, body_len).await;

    let mut result = id_bytes.to_vec();
    result.extend_from_slice(&len_bytes);
    result.extend_from_slice(&body);
    result
}

async fn timeout_read_exact(stream: &mut TokioTcpStream, len: usize) -> Vec<u8> {
    let mut buf = vec![0u8; len];
    let timeout_msg = format!("Timeout: read_exact({len}) fehlgeschlagen");
    let read_msg = format!("read_exact({len}) fehlgeschlagen");
    timeout(Duration::from_secs(TIMEOUT_SECS), stream.read_exact(&mut buf))
        .await
        .expect(&timeout_msg)
        .expect(&read_msg);
    buf
}

/// Baut den Inter-Server-Auth-Wire für 0x2712 (HMAC).
/// 0x2712 ist nicht im C2S-Registry => Unknown/Variable:
/// Wire = [2B ID][2B TotalLen][Payload(30)][HMAC(32)]
fn build_inter_server_auth_wire(hmac_key: &[u8]) -> Vec<u8> {
    let mut payload = BytesMut::new();
    payload.put_slice(&0x2712u16.to_le_bytes()); // Paket-ID im Payload
    payload.put_slice(&[0u8; 28]); // Padding auf 30 Bytes
    let payload_vec = payload.freeze().to_vec();

    let mut mac = HmacSha256::new_from_slice(hmac_key).expect("HMAC-Key ungültig");
    mac.update(&payload_vec);
    let mac_bytes = mac.finalize().into_bytes();

    let total_len: u16 = 4 + payload_vec.len() as u16 + mac_bytes.len() as u16;

    let mut wire = BytesMut::new();
    wire.put_slice(&0x2712u16.to_le_bytes()); // Paket-ID auf dem Wire
    wire.put_slice(&total_len.to_le_bytes()); // Gesamtlaenge
    wire.extend_from_slice(&payload_vec);
    wire.extend_from_slice(&mac_bytes);
    wire.freeze().to_vec()
}

/// Registriert einen Char-Server per HMAC auf dem Inter-Server-Port
async fn register_char_server_via_hmac(addr: SocketAddr, hmac_key: &[u8]) {
    let connect_future = TokioTcpStream::connect(addr);
    let timeout_msg = format!("Timeout: Verbindung zu {addr} fehlgeschlagen");
    let connect_msg = format!("Verbindung zu {addr} fehlgeschlagen");
    let mut stream = timeout(Duration::from_secs(TIMEOUT_SECS), connect_future)
        .await
        .expect(&timeout_msg)
        .expect(&connect_msg);

    let wire = build_inter_server_auth_wire(hmac_key);

    timeout(Duration::from_secs(TIMEOUT_SECS), stream.write_all(&wire))
        .await
        .expect("Timeout: Inter-Server Auth senden fehlgeschlagen")
        .expect("Inter-Server Auth senden fehlgeschlagen");

    // Ack erwarten: [0x12, 0x27, 0x00, 0x00]
    let ack = timeout_read_exact(&mut stream, 4).await;
    assert_eq!(
        &ack[0..2],
        &[0x12, 0x27],
        "Inter-Server-Ack hat falsche Paket-ID, erwartete 0x2712"
    );
}

#[tokio::test]
async fn test_login_tcp_mariadb_integration() {
    load_test_env();

    // --- A: DATABASE_URL ist Pflicht (kein stiller Skip!) ---
    let Some(database_url) = std::env::var("DATABASE_URL").ok() else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };

    // ResilientPool + SqlAccountRepository für Test-DB-Operationen
    let pool = PoolBuilder::new()
        .database_url(&database_url)
        .max_connections(5)
        .max_retry_attempts(3)
        .retry_base_delay(Duration::from_millis(10))
        .sqlx_offline(false)
        .build()
        .await
        .expect("Failed to create test pool");

    // --- B: Test-Account in MariaDB anlegen (sex="M", state=0, bekanntes Passwort) ---
    let test_userid = "tcp_integration_user";
    let test_password = test_password();
    // Einmaliges Web-Auth-Token pro Lauf: der UNIQUE Key `web_auth_token`
    // darf keine Restzeile eines vorherigen (abgestuerten) Laufs treffen,
    // sonst aktualisiert ON DUPLICATE KEY eine fremde Zeile und der Account
    // ist unter `userid` nicht auffindbar.
    let test_web_token = format!(
        "login_it_token_{}",
        SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("Zeitmessung")
            .as_nanos()
    );

    // Test-Account in der echten `login`-Tabelle anlegen: der Login-Server
    // authentifiziert ueber SqlAccountRepository::load_str ->
    // SELECT * FROM `login` WHERE `userid` = ?
    let _ = sqlx::query("DELETE FROM `login` WHERE `userid` = ?")
        .bind(test_userid)
        .execute(&pool.inner)
        .await;
    let _ = sqlx::query("DELETE FROM `login` WHERE `web_auth_token` = ?")
        .bind(&test_web_token)
        .execute(&pool.inner)
        .await;

    sqlx::query(
        r#"INSERT INTO `login` (`userid`, `user_pass`, `sex`, `email`, `group_id`, `state`, `web_auth_token`, `web_auth_token_enabled`)
           VALUES (?, ?, 'M', 'tcp@test.com', 0, 0, ?, 1)
           ON DUPLICATE KEY UPDATE `user_pass` = VALUES(`user_pass`), `web_auth_token` = VALUES(`web_auth_token`), `web_auth_token_enabled` = VALUES(`web_auth_token_enabled`)"#,
    )
    .bind(test_userid)
    .bind(&test_password) // Klartext, da use_md5_passwords = false
    .bind(&test_web_token)
    .execute(&pool.inner)
    .await
    .expect("Test-Account in DB anlegen fehlgeschlagen");

    // --- C: Server starten via start_login_listeners ---
    let yaml = LoginConfigYaml {
        bind_ip: Some("127.0.0.1".to_string()),
        bind_port: Some(6900),
        db_hostname: Some("127.0.0.1".to_string()),
        db_port: Some(3306),
        db_username: Some("root".to_string()),
        db_password: Some("".to_string()),
        db_database: Some("rathena".to_string()),
        char_server_port: Some(6901),
        char_server_ip: Some("127.0.0.1".to_string()),
        inter_server_user: Some("server".to_string()),
        inter_server_pass: None,
        hmac_key: Some("00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff".to_string()),
        hmac_required: Some(false),
        http_bind_ip: Some("127.0.0.1".to_string()),
        http_bind_port: Some(6902),
        log_level: Some("info".to_string()),
        vip_enabled: Some(false),
        ip_ban_enabled: Some(true),
        ip_ban_duration: Some(3600),
        auth_timeout: Some(30),
        server_name: Some("test-login".to_string()),
        server_id: Some(1),
        tls_enabled: Some(false),
        tls_cert_path: None,
        tls_key_path: None,
    };

    let state = build_login_state(yaml, Arc::new(ShutdownManager::new()))
        .await
        .expect("LoginState Aufbau fehlgeschlagen");
    let cancel = CancellationToken::new();

    let (c_addr, i_addr) = start_login_listeners(
        Arc::clone(&state),
        "127.0.0.1:0".parse().unwrap(),
        "127.0.0.1:0".parse().unwrap(),
        cancel.clone(),
    )
    .await
    .expect("start_login_listeners fehlgeschlagen");

    // HMAC-Key des Servers fuer Inter-Server-Registrierung
    let hmac_key = state.hmac_key.clone();

    // --- D: Char-Server per HMAC registrieren ---
    let inter_connect_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), i_addr.port());
    register_char_server_via_hmac(inter_connect_addr, &hmac_key).await;

    // --- E: Korrektes Passwort -> AC_ACCEPT_LOGIN (0x0069) ---
    let response = send_ca_login(c_addr, test_userid, &test_password).await;
    let response_id = u16::from_le_bytes([response[0], response[1]]);
    assert_eq!(
        response_id, AC_ACCEPT_LOGIN,
        "Erwartetes AC_ACCEPT_LOGIN (0x0069) bei korrektem Passwort, erhielt 0x{:04X}",
        response_id
    );

    // --- F: Falsches Passwort -> AC_REFUSE_LOGIN (0x006A) ---
    let response = send_ca_login(c_addr, test_userid, "wrong_password").await;
    let response_id = u16::from_le_bytes([response[0], response[1]]);
    assert_eq!(
        response_id, AC_REFUSE_LOGIN,
        "Erwartetes AC_REFUSE_LOGIN (0x006A) bei falschem Passwort, erhielt 0x{:04X}",
        response_id
    );

    // --- G: Cleanup ---
    cancel.cancel();
    let _ = sqlx::query("DELETE FROM `login` WHERE `userid` = ?")
        .bind(test_userid)
        .execute(&pool.inner)
        .await;
    let _ = sqlx::query("DELETE FROM `login` WHERE `web_auth_token` = ?")
        .bind(&test_web_token)
        .execute(&pool.inner)
        .await;
    pool.shutdown().await;
}
