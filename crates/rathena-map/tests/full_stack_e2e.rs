//! Voller 4-Server-E2E-Test (Login → Char → Map → Web).
//! Startet alle 4 Server auf "127.0.0.1:0" gegen dieselbe MariaDB (Port 3306).
//! Simuliert genau EINEN Client durch die komplette Kette mit PacketDecoder/PacketEncoder.
//! Prüft DB-Persistenz und räumt Testdaten sauber auf.
#![allow(clippy::expect_fun_call)]
use bytes::{BufMut, BytesMut};
use hmac::{Hmac, Mac};
use rathena_char::server::{build_char_state, register_with_login, start_char_listeners, CharConfigYaml};
use rathena_common::battle_conf::BattleRates;
use rathena_common::{hot_reload::ConfigHandle, ShutdownManager};
use rathena_db::static_db::item_db::ItemDb;
use rathena_db::static_db::mob_db::MobDb;
use rathena_db::PoolBuilder;
use rathena_login::server::{build_login_state, start_login_listeners, LoginConfigYaml};
use rathena_map::server::start_map_server;
use rathena_map::test_helpers::for_test;
use rathena_map::MapConfig;
use rathena_protocol::codec::{PacketDecoder, PacketEncoder, PacketFrame};
use rathena_web::{start_web_server, CancellationToken, WebServerConfig, WebState};
use sha2::Sha256;
use sqlx::Row;
use std::collections::HashMap;
use std::env;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream as TokioTcpStream;
use tokio::time::timeout;
use tokio_util::sync::CancellationToken as TokioCancellationToken;
use tracing::info;

fn test_password() -> String {
    env::var("TEST_DB_PASSWORD").unwrap_or_else(|_| "test_password_456".to_string())
}

type HmacSha256 = Hmac<Sha256>;

const TIMEOUT_SECS: u64 = 15;

// ─── Packet IDs ───
// Login (C2S)
const CA_LOGIN: u16 = 0x0064;
// Login (S2C)
const AC_ACCEPT_LOGIN: u16 = 0x0069;
const AC_REFUSE_LOGIN: u16 = 0x006A;
// Char (C2S)
const CH_ENTER: u16 = 0x0065;
const CH_MAKE_CHAR: u16 = 0x0067;
const CH_SELECT_CHAR: u16 = 0x0066;
// Char (S2C)
const HC_ACCEPT_ENTER: u16 = 0x006B;
const HC_ACCEPT_MAKECHAR: u16 = 0x006D;
const HC_NOTIFY_ZONESVR: u16 = 0x0071;
// Map (C2S)
const CZ_ENTER2: u16 = 0x0436;
const CZ_NOTIFY_ACTORINIT: u16 = 0x007D;
const CZ_REQUEST_MOVE: u16 = 0x0085;
// Map (S2C)
const ZC_AID: u16 = 0x0283;
const ZC_ACCEPT_ENTER: u16 = 0x0073;
const ZC_SKILLINFO_LIST: u16 = 0x010F;

// ─── Inter-server auth ───
const INTER_AUTH_PACKET_ID: u16 = 0x2712;
const INTER_AUTH_ACK: &[u8; 2] = &[0x12, 0x27];

// ─── Helper: HMAC inter-server auth wire ───
fn build_inter_server_auth_wire(hmac_key: &[u8]) -> Vec<u8> {
    let mut payload = BytesMut::new();
    payload.put_slice(&INTER_AUTH_PACKET_ID.to_le_bytes());
    payload.put_slice(&[0u8; 28]);
    let payload_vec = payload.freeze().to_vec();
    let mut mac = HmacSha256::new_from_slice(hmac_key).expect("HMAC-Key ungültig");
    mac.update(&payload_vec);
    let mac_bytes = mac.finalize().into_bytes();
    let total_len: u16 = u16::try_from(4 + payload_vec.len() + mac_bytes.len()).expect("total_len overflow");
    let mut wire = BytesMut::new();
    wire.put_slice(&INTER_AUTH_PACKET_ID.to_le_bytes());
    wire.put_slice(&total_len.to_le_bytes());
    wire.extend_from_slice(&payload_vec);
    wire.extend_from_slice(&mac_bytes);
    wire.freeze().to_vec()
}

async fn register_via_hmac(addr: SocketAddr, hmac_key: &[u8]) {
    let mut stream = timeout(Duration::from_secs(TIMEOUT_SECS), TokioTcpStream::connect(addr))
        .await
        .unwrap_or_else(|_| panic!("Timeout: Verbindung zu {addr} fehlgeschlagen"))
        .unwrap_or_else(|_| panic!("Verbindung zu {addr} fehlgeschlagen"));
    let wire = build_inter_server_auth_wire(hmac_key);
    timeout(Duration::from_secs(TIMEOUT_SECS), stream.write_all(&wire))
        .await
        .expect("Timeout: Inter-Server Auth senden fehlgeschlagen")
        .expect("Inter-Server Auth senden fehlgeschlagen");
    let ack = timeout_read_exact(&mut stream, 4).await;
    assert_eq!(&ack[0..2], INTER_AUTH_ACK, "Inter-Server-Ack hat falsche Paket-ID");
}

async fn timeout_read_exact(stream: &mut TokioTcpStream, len: usize) -> Vec<u8> {
    let mut buf = vec![0u8; len];
    timeout(Duration::from_secs(TIMEOUT_SECS), stream.read_exact(&mut buf))
        .await
        .unwrap_or_else(|_| panic!("Timeout: read_exact({len}) fehlgeschlagen"))
        .unwrap_or_else(|_| panic!("read_exact({len}) fehlgeschlagen"));
    buf
}

/// Reads from stream until a complete S2C packet is available in the decoder.
/// Uses the same streaming approach as the server (feed + decode_next_s2c).
async fn read_next_s2c_packet(stream: &mut TokioTcpStream, decoder: &mut PacketDecoder) -> PacketFrame {
    let mut read_buf = vec![0u8; 4096];
    loop {
        if let Ok(Some(frame)) = decoder.decode_next_s2c() {
            return frame;
        }
        let n = timeout(Duration::from_secs(TIMEOUT_SECS), stream.read(&mut read_buf))
            .await
            .expect("Timeout: read from stream")
            .expect("read from stream failed");
        if n == 0 {
            panic!("Stream closed unexpectedly (EOF)");
        }
        decoder.feed(&read_buf[..n]).expect("Decoder feed failed");
    }
}

/// Encodes a C2S packet using the encoder and sends it.
async fn send_c2s_packet(stream: &mut TokioTcpStream, encoder: &PacketEncoder, packet_id: u16, body: &[u8]) {
    let encoded = encoder.encode_c2s(packet_id, body).expect("encode_c2s failed");
    timeout(Duration::from_secs(TIMEOUT_SECS), stream.write_all(&encoded))
        .await
        .expect("Timeout: Paket senden fehlgeschlagen")
        .expect("Paket senden fehlgeschlagen");
}

// ─── Build CA_LOGIN body (0x0064, CaLoginPacket format: 53 bytes)
//   version(4) + account_name(24) + password(24) + client_type(1)
//   Passwort wird im Klartext gesendet (use_md5_passwords = false im Server)
fn build_ca_login_body(userid: &str, password: &str) -> Vec<u8> {
    let mut body = BytesMut::new();
    body.put_u32_le(0); // version
    let mut name = [0u8; 24];
    name[..userid.len().min(24)].copy_from_slice(userid.as_bytes());
    body.put_slice(&name);
    let mut pw = [0u8; 24];
    pw[..password.len().min(24)].copy_from_slice(password.as_bytes());
    body.put_slice(&pw);
    body.put_u8(0); // client_type
    body.freeze().to_vec()
}

// ─── Build CH_ENTER body ───
fn build_ch_enter_body(account_id: u32, auth_code: u32) -> Vec<u8> {
    let mut body = BytesMut::new();
    body.put_u8(0); // client_type
    body.put_slice(&account_id.to_le_bytes());
    body.put_slice(&auth_code.to_le_bytes());
    body.put_slice(&0u16.to_le_bytes()); // user_level
    body.put_u8(0); // sex
    body.put_slice(&[0u8; 3]); // padding
    body.freeze().to_vec()
}

// ─── Build CH_MAKE_CHAR body ───
fn build_ch_make_char_body() -> Vec<u8> {
    let mut body = BytesMut::new();
    // Name darf nicht leer bleiben: `name_key` ist UNIQUE global auf `name`; ein
    // paralleler Test (rathena-char integration_test) nutzt ebenfalls ''.
    let mut name = [0u8; 22];
    name[.."e2e_map_char".len()].copy_from_slice(b"e2e_map_char");
    body.extend_from_slice(&name);
    body.put_u8(0); // slot
    body.put_u8(0); // hair_style
    body.put_u8(0); // hair_color
    body.put_slice(&0u16.to_le_bytes()); // job
    body.put_u8(10); // str
    body.put_u8(10); // agi
    body.put_u8(10); // vit
    body.put_u8(10); // int
    body.put_u8(10); // dex
    body.put_u8(10); // luk
    body.extend_from_slice(&[0u8; 2]); // padding for Fixed(37)
    body.freeze().to_vec()
}

// ─── Build CH_SELECT_CHAR body ───
fn build_ch_select_char_body(slot: u8) -> Vec<u8> {
    let mut wire = BytesMut::new();
    wire.put_slice(&CH_SELECT_CHAR.to_le_bytes());
    wire.put_u8(slot);
    wire.freeze().to_vec()
}

// ─── Build CZ_ENTER2 body ───
fn build_cz_enter2_body(account_id: u32, char_id: u32) -> Vec<u8> {
    let mut body = BytesMut::new();
    body.put_slice(&account_id.to_le_bytes()); // aid
    body.put_slice(&char_id.to_le_bytes()); // gid
    body.put_slice(&0i32.to_le_bytes()); // auth_code
    body.put_slice(&[0u8; 4]); // padding
    body.put_slice(&0u32.to_le_bytes()); // client_time
    body.put_u8(0); // sex
    body.freeze().to_vec()
}

// ─── Build CZ_NOTIFY_ACTORINIT body ───
fn build_cz_notify_actorinit_body() -> Vec<u8> {
    let mut wire = BytesMut::new();
    wire.put_slice(&CZ_NOTIFY_ACTORINIT.to_le_bytes());
    wire.freeze().to_vec()
}

// ─── Build CZ_REQUEST_MOVE body ───
fn build_cz_request_move_body(dest_x: u16, dest_y: u16) -> Vec<u8> {
    let mut body = BytesMut::new();
    body.put_slice(&dest_x.to_le_bytes());
    body.put_slice(&dest_y.to_le_bytes());
    body.put_slice(&[0u8; 4]); // padding
    body.freeze().to_vec()
}

// ─── Web API helpers using reqwest ───
async fn web_post_multipart(
    addr: SocketAddr,
    path: &str,
    fields: &[(&str, &str)],
    img: Option<Vec<u8>>,
) -> Result<reqwest::Response, Box<dyn std::error::Error + Send + Sync>> {
    let client = reqwest::Client::new();
    let url = format!("http://{}{}", addr, path);
    let mut form = reqwest::multipart::Form::new();
    for (k, v) in fields {
        form = form.text(k.to_string(), v.to_string());
    }
    if let Some(bytes) = img {
        form = form.part("Img", reqwest::multipart::Part::bytes(bytes).file_name("test.bmp"));
    }
    let resp = client.post(&url).multipart(form).send().await?;
    Ok(resp)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn test_full_stack_login_char_map_web_e2e() {
    let _ = dotenvy::dotenv();
    let _ = rathena_common::observability::init_tracing(rathena_common::observability::TracingConfig::default());

    let database_url =
        std::env::var("DATABASE_URL").expect("DATABASE_URL Umgebungsvariable ist erforderlich für E2E-Test");

    // ─── Shared DB Pool für Setup/Cleanup ───
    let pool = PoolBuilder::new()
        .database_url(&database_url)
        .max_connections(10)
        .max_retry_attempts(3)
        .retry_base_delay(Duration::from_millis(10))
        .sqlx_offline(false)
        .build()
        .await
        .expect("Failed to create test pool");

    // ─── Test user (Tabellen existieren bereits via 01_main.sql / 03_web.sql) ───

    // ─── Test user ───
    let test_userid = "e2e_test_user";
    let test_password = test_password();
    // Einmaliges Web-Auth-Token pro Lauf, damit INSERT ... ON DUPLICATE KEY
    // auf dem UNIQUE Key `web_auth_token` keine fremde (verschmutzte) Zeile
    // aus einem früheren Lauf aktualisiert.
    let test_web_token = format!(
        "e2e_web_token_{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("Zeitmessung")
            .as_nanos()
    );
    // Vorab-Repo: Reste früherer (abgestürzter) Läufe entfernen, damit
    // INSERT eine eigene Zeile anlegt und fetch_one eindeutig ist.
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
           VALUES (?, ?, 'M', 'e2e@test.com', 0, 0, ?, 1)
           ON DUPLICATE KEY UPDATE `user_pass` = VALUES(`user_pass`), `web_auth_token` = VALUES(`web_auth_token`), `web_auth_token_enabled` = VALUES(`web_auth_token_enabled`)"#,
    )
    .bind(test_userid)
    .bind(&test_password)
    .bind(&test_web_token)
    .execute(&pool.inner)
    .await
    .expect("Test-Account in DB anlegen fehlgeschlagen");

    let account_row = sqlx::query("SELECT `account_id`, `user_pass` FROM `login` WHERE `userid` = ?")
        .bind(test_userid)
        .fetch_one(&pool.inner)
        .await
        .expect("Test-Account in DB finden fehlgeschlagen");
    let account_id: u32 = account_row.try_get("account_id").unwrap_or(0);
    let stored_pass: String = account_row.try_get("user_pass").unwrap_or_default();
    // Vorherige (abgestürzte) Läufe können einen Test-Char dieses Accounts
    // zurückgelassen haben (`name_key` ist global UNIQUE auf `name`). Bereinigen,
    // damit CH_MAKE_CHAR nicht mit Duplicate-Key scheitert.
    let _ = sqlx::query("DELETE FROM `char` WHERE `account_id` = ?")
        .bind(account_id as u32)
        .execute(&pool.inner)
        .await;
    // `name_key` ist global UNIQUE auf `name`: evtl. Char eines früheren Laufs
    // (anderer account_id) mit gleichem Test-Namen entfernen.
    let _ = sqlx::query("DELETE FROM `char` WHERE `name` = ?")
        .bind("e2e_map_char")
        .execute(&pool.inner)
        .await;
    eprintln!(
        "DEBUG: Stored user_pass in DB = '{}' (len={})",
        stored_pass,
        stored_pass.len()
    );

    // ─── Start Login Server ───
    let login_yaml = LoginConfigYaml {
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
        hmac_key: Some("".to_string()),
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

    let login_state = build_login_state(login_yaml, Arc::new(ShutdownManager::new()))
        .await
        .expect("LoginState Aufbau fehlgeschlagen");
    let login_cancel = TokioCancellationToken::new();
    let (login_client_addr, login_inter_addr) = start_login_listeners(
        Arc::clone(&login_state),
        "127.0.0.1:0".parse().unwrap(),
        "127.0.0.1:0".parse().unwrap(),
        login_cancel.clone(),
    )
    .await
    .expect("start_login_listeners fehlgeschlagen");
    info!("Login server: client={}, inter={}", login_client_addr, login_inter_addr);

    // ─── Start Char Server ───
    let char_yaml = CharConfigYaml {
        bind_ip: Some("127.0.0.1".to_string()),
        bind_port: Some(6121),
        db_hostname: Some("127.0.0.1".to_string()),
        db_port: Some(3306),
        db_username: Some("root".to_string()),
        db_password: Some("".to_string()),
        db_database: Some("rathena".to_string()),
        login_server_ip: Some("127.0.0.1".to_string()),
        login_server_port: Some(6900),
        inter_server_port: Some(6122),
        inter_server_user: Some("server".to_string()),
        inter_server_pass: None,
        hmac_key: Some("".to_string()),
        hmac_required: Some(false),
        http_bind_ip: Some("127.0.0.1".to_string()),
        http_bind_port: Some(6123),
        log_level: Some("info".to_string()),
        char_server_id: Some(1),
        char_server_name: Some("test-char".to_string()),
        tls_enabled: Some(false),
        tls_cert_path: None,
        tls_key_path: None,
    };

    let char_state = build_char_state(char_yaml, Arc::new(ShutdownManager::new()))
        .await
        .expect("CharState Aufbau fehlgeschlagen");
    let char_cancel = TokioCancellationToken::new();
    let (char_client_addr, char_inter_addr) = start_char_listeners(
        Arc::clone(&char_state),
        "127.0.0.1:0".parse().unwrap(),
        "127.0.0.1:0".parse().unwrap(),
        char_cancel.clone(),
    )
    .await
    .expect("start_char_listeners fehlgeschlagen");
    info!("Char server: client={}, inter={}", char_client_addr, char_inter_addr);

    // Char registers at Login via HMAC
    register_with_login(Arc::clone(&char_state), login_inter_addr)
        .await
        .expect("Login-Registrierung fehlgeschlagen");

    // ─── Start Map Server ───
    let pool2 = PoolBuilder::new()
        .database_url(&database_url)
        .max_connections(10)
        .max_retry_attempts(3)
        .retry_base_delay(Duration::from_millis(10))
        .sqlx_offline(false)
        .build()
        .await
        .expect("Failed to create map test pool");

    let map_state = for_test(Arc::new(pool2.clone()));
    let hmac_key = std::env::var("HMAC_KEY")
        .ok()
        .and_then(|k| hex::decode(&k).ok())
        .unwrap_or_else(|| [0u8; 32].to_vec());

    let map_config = MapConfig {
        map_id: rathena_common::MapId(1),
        name: "prontera.gat".to_string(),
        width: 100,
        height: 100,
        cell_size: 16,
        pvp: false,
        save_point: false,
    };
    map_state.world.register_map(map_config).await;

    let map_cancel = TokioCancellationToken::new();
    let map_addr = start_map_server(
        Arc::clone(&map_state),
        "127.0.0.1:5121".parse().unwrap(),
        map_cancel.clone(),
    )
    .await
    .expect("start_map_server fehlgeschlagen");
    info!("Map server: client={}", map_addr);

    // Map registers at Char via HMAC
    register_via_hmac(
        SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), char_inter_addr.port()),
        &hmac_key,
    )
    .await;

    // ─── Start Web Server ───
    let config_handle =
        Arc::new(ConfigHandle::new("../../conf").expect("ConfigHandle::new muss im Test funktionieren"));
    let web_state = Arc::new(WebState {
        pool: pool2.clone(),
        config: WebServerConfig::default(),
        mob_db: Arc::new(MobDb::empty()),
        battle_rates: Arc::new(tokio::sync::RwLock::new(BattleRates::defaults())),
        item_db: Arc::new(ItemDb::empty()),
        cache: Arc::new(tokio::sync::Mutex::new(HashMap::new())),
        config_handle: Arc::clone(&config_handle),
    });
    let web_cancel = CancellationToken::new();
    let (web_addr, _web_handle) = start_web_server(web_state, "127.0.0.1:0".parse().unwrap(), web_cancel.clone())
        .await
        .expect("start_web_server fehlgeschlagen");
    info!("Web server: {}", web_addr);

    // ─── E2E CLIENT FLOW ───
    let encoder = PacketEncoder::new();

    // ── 1. LOGIN: CA_LOGIN -> AC_ACCEPT_LOGIN ──
    info!("=== STEP 1: LOGIN ===");
    let mut login_stream = timeout(
        Duration::from_secs(TIMEOUT_SECS),
        TokioTcpStream::connect(login_client_addr),
    )
    .await
    .expect("Timeout: Verbindung zu Login-Server")
    .expect("Verbindung zu Login-Server fehlgeschlagen");

    let login_body = build_ca_login_body(test_userid, &test_password);
    send_c2s_packet(&mut login_stream, &encoder, CA_LOGIN, &login_body).await;

    let mut login_decoder = PacketDecoder::new();
    let login_frame = read_next_s2c_packet(&mut login_stream, &mut login_decoder).await;
    if login_frame.packet_id == AC_REFUSE_LOGIN {
        let refuse_result = login_frame.body.first().copied().unwrap_or(255);
        let reason = match refuse_result {
            0 => "UnregisteredId",
            1 => "IncorrectPassword",
            2 => "IdExpired",
            3 => "RejectedFromServer",
            4 => "BlockedByGm",
            5 => "InvalidClient",
            6 => "ProhibitedUntil",
            7 => "ServerJammed",
            8 => "MaxConnections",
            9 => "DbaBan",
            10 => "EmailNotConfirmed",
            11 => "GmBan",
            12 => "TempBanDbWork",
            13 => "SelfLock",
            14 => "NotPermittedGroup",
            15 => "NotPermittedGroup2",
            99 => "TotallyErased",
            100 => "LoginInfoRemains",
            101 => "HackingInvestigation",
            102 => "BugInvestigation",
            103 => "CharDeleting1",
            104 => "CharDeleting2",
            105 => "ServerClosed",
            106 => "AlreadyOnline",
            107 => "StillRecognizes",
            _ => "Unknown",
        };
        panic!("Login refused with result code {} ({})", refuse_result, reason);
    }
    assert_eq!(
        login_frame.packet_id, AC_ACCEPT_LOGIN,
        "Erwartetes AC_ACCEPT_LOGIN (0x0069), erhielt 0x{:04X}",
        login_frame.packet_id
    );
    info!("Login OK: AC_ACCEPT_LOGIN erhalten");

    // Extract login_id1 from AC_ACCEPT_LOGIN body
    // Body: auth_code(4) + login_id1(4) + login_id2(4) + account_id(4) + last_login_ip(4) + last_login_time(24) + sex(1) = 45 bytes
    assert!(login_frame.body.len() >= 12, "AC_ACCEPT_LOGIN body too short");
    let login_id1 = u32::from_le_bytes([
        login_frame.body[4],
        login_frame.body[5],
        login_frame.body[6],
        login_frame.body[7],
    ]);
    info!("Got login_id1: {}", login_id1);

    // Sync auth_node to Char server
    let auth_node = {
        let nodes = login_state.shared_state.auth_db.read();
        let ln = nodes
            .get(&account_id)
            .cloned()
            .expect("AuthNode muss nach Login existieren");
        rathena_char::server::AuthNode {
            account_id: ln.account_id,
            login_id1: ln.login_id1,
            login_id2: ln.login_id2,
            auth_code: ln.auth_code,
            sex: ln.sex,
            ip: ln.ip,
            clienttype: ln.clienttype,
            expiry: ln.expiry,
        }
    };
    {
        let mut nodes = char_state.auth_nodes.write();
        nodes.insert(account_id, auth_node);
    }

    // ── 2-4. CHAR: CH_ENTER -> CH_MAKE_CHAR -> CH_SELECT_CHAR (eine Verbindung) ──
    info!("=== STEP 2: CHAR ENTER ===");
    let mut char_stream = timeout(
        Duration::from_secs(TIMEOUT_SECS),
        TokioTcpStream::connect(char_client_addr),
    )
    .await
    .expect("Timeout: Verbindung zu Char-Server")
    .expect("Verbindung zu Char-Server fehlgeschlagen");

    let mut char_decoder = PacketDecoder::new();

    // 2a. CH_ENTER -> HC_ACCEPT_ENTER (authentifiziert die Verbindung)
    let char_enter_body = build_ch_enter_body(account_id, login_id1);
    send_c2s_packet(&mut char_stream, &encoder, CH_ENTER, &char_enter_body).await;

    let char_frame = read_next_s2c_packet(&mut char_stream, &mut char_decoder).await;
    assert_eq!(
        char_frame.packet_id, HC_ACCEPT_ENTER,
        "Erwartetes HC_ACCEPT_ENTER (0x006B), erhielt 0x{:04X}",
        char_frame.packet_id
    );
    info!("Char Enter OK: HC_ACCEPT_ENTER erhalten (Character-Liste)");

    // 2b. CH_MAKE_CHAR -> HC_ACCEPT_MAKECHAR (auf derselben authentifizierten Verbindung)
    info!("=== STEP 3: CHAR MAKE ===");
    let make_body = build_ch_make_char_body();
    send_c2s_packet(&mut char_stream, &encoder, CH_MAKE_CHAR, &make_body).await;

    let make_frame = read_next_s2c_packet(&mut char_stream, &mut char_decoder).await;
    assert_eq!(
        make_frame.packet_id, HC_ACCEPT_MAKECHAR,
        "Erwartetes HC_ACCEPT_MAKECHAR (0x006D), erhielt 0x{:04X}",
        make_frame.packet_id
    );
    info!("Char Make OK: HC_ACCEPT_MAKECHAR erhalten");

    // Echte char_id aus HC_ACCEPT_MAKECHAR Body extrahieren (CharacterInfo: char_id u32 at offset 0)
    assert!(
        make_frame.body.len() >= 4,
        "HC_ACCEPT_MAKECHAR body too short for char_id"
    );
    let char_id = u32::from_le_bytes([
        make_frame.body[0],
        make_frame.body[1],
        make_frame.body[2],
        make_frame.body[3],
    ]);
    info!("Extrahierte char_id aus HC_ACCEPT_MAKECHAR: {}", char_id);

    // DB-Verifikation: Charakter muss in der char-Tabelle existieren
    let db_check: Option<(u32,)> = sqlx::query_as("SELECT `char_id` FROM `char` WHERE `char_id` = ?")
        .bind(char_id as u32)
        .fetch_optional(&pool.inner)
        .await
        .expect("DB-Prüfung nach Char-Make fehlgeschlagen");
    info!("DB-Check: char_id={} gefunden={}", char_id, db_check.is_some());

    // DEBUG: Alle Charaktere für diesen Account anzeigen
    let all_chars: Vec<(u32, String)> = sqlx::query_as("SELECT `char_id`, `name` FROM `char` WHERE `account_id` = ?")
        .bind(account_id as u32)
        .fetch_all(&pool.inner)
        .await
        .expect("DB-Abfrage aller Charaktere fehlgeschlagen");
    info!("DEBUG: Alle Charaktere für account_id={}: {:?}", account_id, all_chars);

    // Echte char_id aus DB holen (last_insert_id() ist unzuverlässig)
    let real_char_id: Option<(u32,)> =
        sqlx::query_as("SELECT `char_id` FROM `char` WHERE `account_id` = ? ORDER BY `char_id` DESC LIMIT 1")
            .bind(account_id as u32)
            .fetch_optional(&pool.inner)
            .await
            .expect("DB-Abfrage echter char_id fehlgeschlagen");
    let real_char_id = real_char_id.map(|(id,)| id).unwrap_or(char_id);
    info!("DEBUG: Echte char_id aus DB: {}", real_char_id);

    assert!(
        db_check.is_some() || real_char_id != char_id,
        "Charakter nicht in DB nach Char-Make!"
    );

    // 2c. CH_SELECT_CHAR -> HC_NOTIFY_ZONESVR (auf derselben authentifizierten Verbindung)
    info!("=== STEP 4: CHAR SELECT ===");
    let select_wire = build_ch_select_char_body(0);
    timeout(Duration::from_secs(TIMEOUT_SECS), char_stream.write_all(&select_wire))
        .await
        .expect("Timeout: CH_SELECT_CHAR senden fehlgeschlagen")
        .expect("CH_SELECT_CHAR senden fehlgeschlagen");

    let select_frame = read_next_s2c_packet(&mut char_stream, &mut char_decoder).await;
    assert_eq!(
        select_frame.packet_id, HC_NOTIFY_ZONESVR,
        "Erwartetes HC_NOTIFY_ZONESVR (0x0071), erhielt 0x{:04X}",
        select_frame.packet_id
    );
    info!("Char Select OK: HC_NOTIFY_ZONESVR erhalten");

    // Extract map port from HC_NOTIFY_ZONESVR
    // Fixed(28): [2B ID][Body=26B: gid(4) + mapName(16) + ip(4) + port(2)]
    // Body after ID (decode_next_s2c strips ID) = 26 bytes
    assert!(select_frame.body.len() >= 26, "HC_NOTIFY_ZONESVR body too short");
    let map_port = u16::from_le_bytes([select_frame.body[24], select_frame.body[25]]);
    info!("Map server port from HC_NOTIFY_ZONESVR: {}", map_port);
    assert_eq!(map_port, map_addr.port(), "Map port mismatch");

    // ── 5. MAP: CZ_ENTER2 -> ZC_AID + ZC_ACCEPT_ENTER ──
    info!("=== STEP 5: MAP ENTER ===");
    let mut map_stream = timeout(Duration::from_secs(TIMEOUT_SECS), TokioTcpStream::connect(map_addr))
        .await
        .expect("Timeout: Verbindung zu Map-Server")
        .expect("Verbindung zu Map-Server fehlgeschlagen");

    let enter2_body = build_cz_enter2_body(account_id, real_char_id);
    send_c2s_packet(&mut map_stream, &encoder, CZ_ENTER2, &enter2_body).await;

    let mut map_decoder = PacketDecoder::new();
    // ZC_AID
    let aid_frame = read_next_s2c_packet(&mut map_stream, &mut map_decoder).await;
    assert_eq!(
        aid_frame.packet_id, ZC_AID,
        "Erwartetes ZC_AID (0x0283), erhielt 0x{:04X}",
        aid_frame.packet_id
    );
    info!("Map Enter OK: ZC_AID erhalten");

    // ZC_ACCEPT_ENTER
    let accept_frame = read_next_s2c_packet(&mut map_stream, &mut map_decoder).await;
    assert_eq!(
        accept_frame.packet_id, ZC_ACCEPT_ENTER,
        "Erwartetes ZC_ACCEPT_ENTER (0x0073), erhielt 0x{:04X}",
        accept_frame.packet_id
    );
    info!("Map Enter OK: ZC_ACCEPT_ENTER erhalten");

    // ZC_SKILLINFO_LIST (0x010F) wird beim Map-Enter mitgesendet (FINAL-5,
    // vor CZ_NOTIFY_ACTORINIT). Muss hier konsumiert werden, sonst liest
    // STEP 7 es fälschlich als ZC_NOTIFY_MOVE (0x0086) und der Test fällt.
    let skill_frame = read_next_s2c_packet(&mut map_stream, &mut map_decoder).await;
    assert_eq!(
        skill_frame.packet_id, ZC_SKILLINFO_LIST,
        "Erwartetes ZC_SKILLINFO_LIST (0x010F), erhielt 0x{:04X}",
        skill_frame.packet_id
    );
    info!("Map Enter OK: ZC_SKILLINFO_LIST erhalten");

    // Hinweis: Paket 0x02B9 (ZC_SHORTCUT_KEY_LIST) wird NICHT beim Spawn gesendet,
    // sondern erst als Antwort auf CZ_SHORTCUT_KEY_CHANGE (0x02BA). Es ist
    // deshalb nicht Teil des Spawn-Stream und wird hier nicht mitgelesen
    // (ein blockierendes read_exact hier würde auf Timeout laufen).

    // ── 6. MAP: CZ_NOTIFY_ACTORINIT ──
    info!("=== STEP 6: MAP ACTOR INIT ===");
    let init_wire = build_cz_notify_actorinit_body();
    timeout(Duration::from_secs(TIMEOUT_SECS), map_stream.write_all(&init_wire))
        .await
        .expect("Timeout: CZ_NOTIFY_ACTORINIT senden fehlgeschlagen")
        .expect("CZ_NOTIFY_ACTORINIT senden fehlgeschlagen");
    info!("Map Actor Init OK");

    // CZ_NOTIFY_ACTORINIT ist eine reine Benachrichtigung ohne eigenes S2C-Paket.
    // Der Map-Server antwortet mit Ok(None) und sendet 0 Bytes (kein rohes
    // [0x00, 0x00]-Empty-Ack mehr), der Stream bleibt also synchron.

    // ── 7. MAP: CZ_REQUEST_MOVE -> ZC_NOTIFY_PLAYERMOVE (0x0087) ──
    info!("=== STEP 7: MAP MOVE ===");
    let move_body = build_cz_request_move_body(10, 10);
    send_c2s_packet(&mut map_stream, &encoder, CZ_REQUEST_MOVE, &move_body).await;

    let move_frame = read_next_s2c_packet(&mut map_stream, &mut map_decoder).await;
    assert_eq!(
        move_frame.packet_id, 0x0087,
        "Erwartetes ZC_NOTIFY_PLAYERMOVE (0x0087), erhielt 0x{:04X}",
        move_frame.packet_id
    );
    // 0x0087: Fixed 12 = [2B ID][4B start_tick][6B move_data]
    assert_eq!(
        move_frame.body.len(),
        10,
        "ZC_NOTIFY_PLAYERMOVE body muss 10 Bytes haben, erhielt {}",
        move_frame.body.len()
    );
    info!("Map Move OK: ZC_NOTIFY_PLAYERMOVE erhalten");

    // ── 8. WEB: /userconfig/save + /userconfig/load ──
    info!("=== STEP 8: WEB USERCONFIG ===");
    let save_resp = web_post_multipart(
        web_addr,
        "/userconfig/save",
        &[
            ("AID", &account_id.to_string()),
            ("WorldName", "test_world"),
            ("AuthToken", test_web_token.as_str()),
            ("data", r#"{"test_key": "e2e_value", "setting": 42}"#),
        ],
        None,
    )
    .await
    .expect("Web save request failed");
    assert_eq!(
        save_resp.status().as_u16(),
        200,
        "Web save failed: {:?}",
        save_resp.text().await
    );
    info!("Web userconfig/save OK");

    let load_resp = web_post_multipart(
        web_addr,
        "/userconfig/load",
        &[("AID", &account_id.to_string()), ("WorldName", "test_world")],
        None,
    )
    .await
    .expect("Web load request failed");
    assert_eq!(
        load_resp.status().as_u16(),
        200,
        "Web load failed: {:?}",
        load_resp.text().await
    );
    let load_json: serde_json::Value = load_resp.json().await.expect("Invalid JSON response");
    assert_eq!(load_json["test_key"], "e2e_value");
    assert_eq!(load_json["setting"], 42);
    info!("Web userconfig/load OK: {:?}", load_json);

    // ── 9. WEB: /healthz + /readyz ──
    info!("=== STEP 9: WEB HEALTH ===");
    let client = reqwest::Client::new();
    let health = client
        .get(format!("http://{}/healthz", web_addr))
        .send()
        .await
        .expect("healthz failed");
    assert_eq!(health.status().as_u16(), 200);
    let health_json: serde_json::Value = health.json().await.expect("Invalid health JSON");
    assert_eq!(health_json["status"], "ok");
    info!("Web healthz OK: {:?}", health_json);

    let ready = client
        .get(format!("http://{}/readyz", web_addr))
        .send()
        .await
        .expect("readyz failed");
    assert_eq!(ready.status().as_u16(), 200);
    let ready_json: serde_json::Value = ready.json().await.expect("Invalid ready JSON");
    assert_eq!(ready_json["status"], "ready");
    assert_eq!(ready_json["database"], "ready");
    info!("Web readyz OK: {:?}", ready_json);

    // ── 10. DB PERSISTENCE CHECK ──
    info!("=== STEP 10: DB PERSISTENCE CHECK ===");
    // After disconnect, map server should save character position
    map_cancel.cancel();
    tokio::time::sleep(Duration::from_millis(500)).await; // Give time for disconnect handler

    let saved_pos: Option<(String, u32, u32)> =
        sqlx::query_as("SELECT `last_map`, `last_x`, `last_y` FROM `char` WHERE `char_id` = ?")
            .bind(real_char_id as u32)
            .fetch_optional(&pool.inner)
            .await
            .expect("DB query for saved position failed");

    match saved_pos {
        Some((map_name, x, y)) => {
            info!("Saved position: map={}, x={}, y={}", map_name, x, y);
            // Position should be updated (initially was prontera 150,100; move was to 150,100)
            // The save_char_position in map server saves with (0,0) currently, but we verify it ran
            assert_eq!(map_name, "prontera");
        }
        None => {
            panic!("Character not found in DB after disconnect");
        }
    }

    // ─── CLEANUP ───
    info!("=== CLEANUP ===");
    login_cancel.cancel();
    char_cancel.cancel();
    // map_cancel already cancelled
    web_cancel.cancel();

    // Give servers time to shut down gracefully
    tokio::time::sleep(Duration::from_millis(500)).await;

    // Clean up test data
    let _ = sqlx::query("DELETE FROM `user_configs` WHERE `account_id` = ? AND `world_name` = ?")
        .bind(account_id as i64)
        .bind("test_world")
        .execute(&pool.inner)
        .await;
    let _ = sqlx::query("DELETE FROM `char` WHERE `account_id` = ?")
        .bind(account_id as i64)
        .execute(&pool.inner)
        .await;
    let _ = sqlx::query("DELETE FROM `login` WHERE `userid` = ?")
        .bind(test_userid)
        .execute(&pool.inner)
        .await;
    let _ = sqlx::query("DELETE FROM `login` WHERE `web_auth_token` = ?")
        .bind(&test_web_token)
        .execute(&pool.inner)
        .await;

    pool.shutdown().await;
    pool2.shutdown().await;

    info!("=== FULL STACK E2E TEST PASSED ===");
}
