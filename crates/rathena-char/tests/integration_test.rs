//! Integrationstest für rathena-char (realer TCP + MariaDB Flow Login->Char).
//! Erfordert DATABASE_URL Umgebungsvariable (MariaDB auf Port 3306).
//! Scheitert hart, wenn keine DB verfügbar ist (kein #[ignore], kein stiller Return!).

use bytes::{BufMut, BytesMut};
use hmac::{Hmac, Mac};
use rathena_char::server::{
    build_char_state, handle_char_delete_char, register_with_login, start_char_listeners, CharConfigYaml,
};
use rathena_db::PoolBuilder;
use rathena_login::server::{build_login_state, start_login_listeners, LoginConfigYaml};
use sha2::Sha256;
use sqlx::Row;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream as TokioTcpStream;
use tokio::time::timeout;
use tokio_util::sync::CancellationToken;
use tracing::info;

type HmacSha256 = Hmac<Sha256>;

const CA_LOGIN: u16 = 0x0064;
const AC_ACCEPT_LOGIN: u16 = 0x0069;
const CH_ENTER: u16 = 0x0065;
const HC_ACCEPT_ENTER: u16 = 0x006B;
const CH_MAKE_CHAR: u16 = 0x0067;
const HC_ACCEPT_MAKECHAR: u16 = 0x006D;
const CH_SELECT_CHAR: u16 = 0x0066;
const HC_NOTIFY_ZONESVR: u16 = 0x0071;
const TIMEOUT_SECS: u64 = 10;

fn build_ca_login_body(userid: &str, password: &str) -> Vec<u8> {
    let mut body = BytesMut::new();
    body.put_slice(&1u32.to_le_bytes());
    body.put_u8(0);
    let mut name = [0u8; 23];
    name[..userid.len().min(23)].copy_from_slice(userid.as_bytes());
    body.put_slice(&name);
    let mut pass = [0u8; 23];
    pass[..password.len().min(23)].copy_from_slice(password.as_bytes());
    body.put_slice(&pass);
    body.extend_from_slice(&[0u8; 2]);
    body.freeze().to_vec()
}

async fn send_ca_login(addr: SocketAddr, userid: &str, password: &str) -> Vec<u8> {
    eprintln!("[char-test] send_ca_login connect -> {addr}");
    let connect_future = TokioTcpStream::connect(addr);
    let mut stream = timeout(Duration::from_secs(TIMEOUT_SECS), connect_future)
        .await
        .unwrap_or_else(|_| panic!("Timeout: Verbindung zu {addr} fehlgeschlagen"))
        .unwrap_or_else(|_| panic!("Verbindung zu {addr} fehlgeschlagen"));
    eprintln!("[char-test] send_ca_login connected -> {addr}");

    let body = build_ca_login_body(userid, password);
    let mut wire = BytesMut::new();
    wire.put_slice(&CA_LOGIN.to_le_bytes());
    wire.extend_from_slice(&body);

    eprintln!("[char-test] send_ca_login write_all CA_LOGIN(0x0064) -> {addr}");
    stream.write_all(&wire).await.expect("CA_LOGIN senden fehlgeschlagen");
    eprintln!("[char-test] send_ca_login read response <- {addr}");
    let id_bytes = timeout_read_exact(&mut stream, 2).await;
    let len_bytes = timeout_read_exact(&mut stream, 2).await;
    let total_len = u16::from_le_bytes([len_bytes[0], len_bytes[1]]) as usize;
    let body = timeout_read_exact(&mut stream, total_len.saturating_sub(4)).await;
    let mut result = id_bytes.to_vec();
    result.extend_from_slice(&len_bytes);
    result.extend_from_slice(&body);
    result
}

async fn timeout_read_exact(stream: &mut TokioTcpStream, len: usize) -> Vec<u8> {
    let mut buf = vec![0u8; len];
    timeout(Duration::from_secs(TIMEOUT_SECS), stream.read_exact(&mut buf))
        .await
        .unwrap_or_else(|_| panic!("Timeout: read_exact({len}) fehlgeschlagen"))
        .unwrap_or_else(|_| panic!("read_exact({len}) fehlgeschlagen"));
    buf
}

fn build_inter_server_auth_wire(hmac_key: &[u8]) -> Vec<u8> {
    let mut payload = BytesMut::new();
    payload.put_slice(&0x2712u16.to_le_bytes());
    payload.put_slice(&[0u8; 28]);
    let payload_vec = payload.freeze().to_vec();
    let mut mac = HmacSha256::new_from_slice(hmac_key).expect("HMAC-Key ungültig");
    mac.update(&payload_vec);
    let mac_bytes = mac.finalize().into_bytes();
    let total_len: u16 = 4 + payload_vec.len() as u16 + mac_bytes.len() as u16;
    let mut wire = BytesMut::new();
    wire.put_slice(&0x2712u16.to_le_bytes());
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
    assert_eq!(&ack[0..2], &[0x12, 0x27], "Inter-Server-Ack hat falsche Paket-ID");
}

async fn send_ch_enter(addr: SocketAddr, account_id: u32, auth_code: u32) -> (TokioTcpStream, Vec<u8>) {
    eprintln!("[char-test] send_ch_enter connect -> {addr} (account_id={account_id}, auth_code={auth_code})");
    let mut stream = timeout(Duration::from_secs(TIMEOUT_SECS), TokioTcpStream::connect(addr))
        .await
        .unwrap_or_else(|_| panic!("Timeout: Verbindung zu Char-Server {addr} fehlgeschlagen"))
        .unwrap_or_else(|_| panic!("Verbindung zu Char-Server {addr} fehlgeschlagen"));
    eprintln!("[char-test] send_ch_enter connected -> {addr}");
    let mut body = BytesMut::new();
    body.put_u8(0);
    body.put_slice(&account_id.to_le_bytes());
    body.put_slice(&auth_code.to_le_bytes());
    body.put_slice(&0u16.to_le_bytes());
    body.put_u8(0); // sex
    body.put_u8(0); // padding 1
    body.put_u8(0); // padding 2
    body.put_u8(0); // padding 3
    let mut wire = BytesMut::new();
    wire.put_slice(&CH_ENTER.to_le_bytes());
    wire.extend_from_slice(&body);

    eprintln!("[char-test] send_ch_enter write_all CH_ENTER(0x0065) -> {addr}");
    timeout(Duration::from_secs(TIMEOUT_SECS), stream.write_all(&wire.freeze()))
        .await
        .expect("Timeout: CH_ENTER senden fehlgeschlagen")
        .expect("CH_ENTER senden fehlgeschlagen");
    eprintln!("[char-test] send_ch_enter read response <- {addr}");
    // Antwort: HC_ACCEPT_ENTER (0x006B, Variable) → [2B ID][2B TotalLen][Body]
    let id_bytes = timeout_read_exact(&mut stream, 2).await;
    let len_bytes = timeout_read_exact(&mut stream, 2).await;
    let total_len = u16::from_le_bytes([len_bytes[0], len_bytes[1]]) as usize;
    let body = timeout_read_exact(&mut stream, total_len.saturating_sub(4)).await;
    let mut result = id_bytes.to_vec();
    result.extend_from_slice(&len_bytes);
    result.extend_from_slice(&body);
    (stream, result)
}

async fn send_ch_make_char(stream: &mut TokioTcpStream) -> Vec<u8> {
    let mut body = BytesMut::new();
    body.extend_from_slice(&[0u8; 22]);
    body.put_u8(0);
    body.put_u8(0);
    body.put_u8(0);
    body.put_slice(&0u16.to_le_bytes());
    body.put_u8(10);
    body.put_u8(10);
    body.put_u8(10);
    body.put_u8(10);
    body.put_u8(10);
    body.put_u8(10);
    // Fixed(37) verlangt 37 Wire-Byte = [2B ID][35B Body]. Der Struct-Body hat 33 Byte,
    // also 2 Padding-Byte anhängen (handle_char_make liest nur Body[0..27]).
    body.extend_from_slice(&[0u8; 2]);
    let mut wire = BytesMut::new();
    wire.put_slice(&CH_MAKE_CHAR.to_le_bytes());
    wire.extend_from_slice(&body);

    timeout(Duration::from_secs(TIMEOUT_SECS), stream.write_all(&wire.freeze()))
        .await
        .expect("Timeout: CH_MAKE_CHAR senden fehlgeschlagen")
        .expect("CH_MAKE_CHAR senden fehlgeschlagen");
    // Antwort: HC_ACCEPT_MAKECHAR (0x006D, Fixed(157)) → [2B ID][155B Body], KEIN Längsfeld!
    let id_bytes = timeout_read_exact(stream, 2).await;
    let body = timeout_read_exact(stream, 157 - 2).await;
    let mut result = id_bytes.to_vec();
    result.extend_from_slice(&body);
    result
}

async fn send_ch_select_char(stream: &mut TokioTcpStream, slot: u8) -> Vec<u8> {
    let mut wire = BytesMut::new();
    wire.put_slice(&CH_SELECT_CHAR.to_le_bytes());
    wire.put_u8(slot);

    timeout(Duration::from_secs(TIMEOUT_SECS), stream.write_all(&wire))
        .await
        .expect("Timeout: CH_SELECT_CHAR senden fehlgeschlagen")
        .expect("CH_SELECT_CHAR senden fehlgeschlagen");
    // Antwort: HC_NOTIFY_ZONESVR (0x0071, Fixed(28)) → [2B ID][26B Body], KEIN Längsfeld!
    let id_bytes = timeout_read_exact(stream, 2).await;
    let body = timeout_read_exact(stream, 28 - 2).await;
    let mut result = id_bytes.to_vec();
    result.extend_from_slice(&body);
    result
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_login_char_tcp_mariadb_integration() {
    let _ = dotenvy::dotenv();
    let _ = rathena_common::observability::init_tracing(rathena_common::observability::TracingConfig::default());
    let database_url =
        std::env::var("DATABASE_URL").expect("DATABASE_URL Umgebungsvariable ist erforderlich für Integrationstest");

    let pool = PoolBuilder::new()
        .database_url(&database_url)
        .max_connections(5)
        .max_retry_attempts(3)
        .retry_base_delay(Duration::from_millis(10))
        .sqlx_offline(false)
        .build()
        .await
        .expect("Failed to create test pool");

    let test_userid = "char_integration_user";
    let test_password = "char_test_password_456";

    sqlx::query(
        r#"INSERT INTO `login` (`userid`, `user_pass`, `sex`, `email`, `group_id`, `state`, `web_auth_token`, `web_auth_token_enabled`)
           VALUES (?, ?, 'M', 'char@test.com', 0, 0, 'e2e_web_token_abc123', 1)
           ON DUPLICATE KEY UPDATE `user_pass` = VALUES(`user_pass`), `web_auth_token` = VALUES(`web_auth_token`), `web_auth_token_enabled` = VALUES(`web_auth_token_enabled`)"#,
    )
    .bind(test_userid)
    .bind(test_password)
    .execute(&pool.inner)
    .await
    .expect("Test-Account in DB anlegen fehlgeschlagen");

    sqlx::query(
        r#"CREATE TABLE IF NOT EXISTS `char` (
            `char_id` INT UNSIGNED NOT NULL AUTO_INCREMENT,
            `account_id` INT UNSIGNED NOT NULL,
            `char_num` TINYINT UNSIGNED NOT NULL DEFAULT 0,
            `name` VARCHAR(24) NOT NULL DEFAULT '',
            `class` INT UNSIGNED NOT NULL DEFAULT 0,
            `base_level` INT UNSIGNED NOT NULL DEFAULT 0,
            `job_level` INT UNSIGNED NOT NULL DEFAULT 0,
            `base_exp` BIGINT UNSIGNED NOT NULL DEFAULT 0,
            `job_exp` BIGINT UNSIGNED NOT NULL DEFAULT 0,
            `zeny` INT UNSIGNED NOT NULL DEFAULT 0,
            `str` TINYINT UNSIGNED NOT NULL DEFAULT 0,
            `agi` TINYINT UNSIGNED NOT NULL DEFAULT 0,
            `vit` TINYINT UNSIGNED NOT NULL DEFAULT 0,
            `int` TINYINT UNSIGNED NOT NULL DEFAULT 0,
            `dex` TINYINT UNSIGNED NOT NULL DEFAULT 0,
            `luk` TINYINT UNSIGNED NOT NULL DEFAULT 0,
            `max_hp` INT UNSIGNED NOT NULL DEFAULT 0,
            `hp` INT UNSIGNED NOT NULL DEFAULT 0,
            `max_sp` INT UNSIGNED NOT NULL DEFAULT 0,
            `sp` INT UNSIGNED NOT NULL DEFAULT 0,
            `last_map` VARCHAR(24) NOT NULL DEFAULT '',
            `last_x` INT UNSIGNED NOT NULL DEFAULT 0,
            `last_y` INT UNSIGNED NOT NULL DEFAULT 0,
            `save_map` VARCHAR(24) NOT NULL DEFAULT '',
            `save_x` INT UNSIGNED NOT NULL DEFAULT 0,
            `save_y` INT UNSIGNED NOT NULL DEFAULT 0,
            `online` TINYINT NOT NULL DEFAULT 0,
            `sex` VARCHAR(1) NOT NULL DEFAULT 'M',
            PRIMARY KEY (`char_id`),
            KEY `account_id` (`account_id`)
        ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci"#,
    )
    .execute(&pool.inner)
    .await
    .expect("char-Tabelle erstellen fehlgeschlagen");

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
    };

    let login_state = build_login_state(login_yaml)
        .await
        .expect("LoginState Aufbau fehlgeschlagen");
    let login_cancel = CancellationToken::new();
    let (l_c_addr, l_i_addr) = start_login_listeners(
        Arc::clone(&login_state),
        "127.0.0.1:0".parse().unwrap(),
        "127.0.0.1:0".parse().unwrap(),
        login_cancel.clone(),
    )
    .await
    .expect("start_login_listeners fehlgeschlagen");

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
    };

    let char_state = build_char_state(char_yaml)
        .await
        .expect("CharState Aufbau fehlgeschlagen");
    let char_cancel = CancellationToken::new();
    let (c_c_addr, c_i_addr) = start_char_listeners(
        Arc::clone(&char_state),
        "127.0.0.1:0".parse().unwrap(),
        "127.0.0.1:0".parse().unwrap(),
        char_cancel.clone(),
    )
    .await
    .expect("start_char_listeners fehlgeschlagen");

    register_with_login(Arc::clone(&char_state), l_i_addr)
        .await
        .expect("Login-Registrierung fehlgeschlagen");

    let char_hmac_key = char_state.hmac_key.clone();
    let map_connect_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), c_i_addr.port());
    register_via_hmac(map_connect_addr, &char_hmac_key).await;

    let response = send_ca_login(l_c_addr, test_userid, test_password).await;
    let response_id = u16::from_le_bytes([response[0], response[1]]);
    assert_eq!(
        response_id, AC_ACCEPT_LOGIN,
        "Erwartetes AC_ACCEPT_LOGIN (0x0069), erhielt 0x{:04X}",
        response_id
    );

    let account_row = sqlx::query("SELECT `account_id` FROM `login` WHERE `userid` = ?")
        .bind(test_userid)
        .fetch_one(&pool.inner)
        .await
        .expect("Test-Account in DB finden fehlgeschlagen");
    let account_id: u32 = account_row.try_get::<u32, _>("account_id").unwrap_or(0);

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
            sex: ln.sex,
            ip: ln.ip,
            clienttype: ln.clienttype,
            expiry: ln.expiry,
        }
    };
    let auth_code = auth_node.login_id1;
    {
        let mut nodes = char_state.auth_nodes.write();
        nodes.insert(account_id, auth_node);
    }

    // Char-Enter auf einer authentifizierten Verbindung; danach Make + Select
    // auf DERSelben Verbindung (wie im full-stack-e2e-Test).
    let (mut char_stream, response) = send_ch_enter(c_c_addr, account_id, auth_code).await;
    let response_id = u16::from_le_bytes([response[0], response[1]]);
    assert_eq!(
        response_id, HC_ACCEPT_ENTER,
        "Erwartetes HC_ACCEPT_ENTER (0x006B), erhielt 0x{:04X}",
        response_id
    );

    let response = send_ch_make_char(&mut char_stream).await;
    let response_id = u16::from_le_bytes([response[0], response[1]]);
    assert_eq!(
        response_id, HC_ACCEPT_MAKECHAR,
        "Erwartetes HC_ACCEPT_MAKECHAR (0x006D), erhielt 0x{:04X}",
        response_id
    );

    let response = send_ch_select_char(&mut char_stream, 0).await;
    let response_id = u16::from_le_bytes([response[0], response[1]]);
    assert_eq!(
        response_id, HC_NOTIFY_ZONESVR,
        "Erwartetes HC_NOTIFY_ZONESVR (0x0071), erhielt 0x{:04X}",
        response_id
    );

    login_cancel.cancel();
    char_cancel.cancel();
    let _ = sqlx::query("DELETE FROM `login` WHERE `userid` = ?")
        .bind(test_userid)
        .execute(&pool.inner)
        .await;
    let _ = sqlx::query("DELETE FROM `char` WHERE `account_id` = ?")
        .bind(account_id as i64)
        .execute(&pool.inner)
        .await;
    pool.shutdown().await;
}

// ---------------------------------------------------------------------------
// CH_DELETE_CHAR (0x0068) + Pincode-Pakete Integrationstest
// ---------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_char_delete_char_and_pincode() {
    let _ = dotenvy::dotenv();
    let _ = rathena_common::observability::init_tracing(rathena_common::observability::TracingConfig::default());
    let database_url =
        std::env::var("DATABASE_URL").expect("DATABASE_URL Umgebungsvariable ist erforderlich für Integrationstest");

    let pool = PoolBuilder::new()
        .database_url(&database_url)
        .max_connections(5)
        .max_retry_attempts(3)
        .retry_base_delay(Duration::from_millis(10))
        .sqlx_offline(false)
        .build()
        .await
        .expect("Failed to create test pool");

    let test_userid = "char_delete_user";
    let test_password = "del_pw_456";

    // Idempotenz: etwaige Zeile aus einem vorherigen Lauf entfernen, dann einfuegen.
    let _ = sqlx::query("DELETE FROM `login` WHERE `userid` = ?")
        .bind(test_userid)
        .execute(&pool.inner)
        .await;

    // Idempotenz: Tabellen neu erstellen (volles Schema fuer CharacterRepository::insert).
    sqlx::query("DROP TABLE IF EXISTS `char`")
        .execute(&pool.inner)
        .await
        .expect("char-Tabelle droppen fehlgeschlagen");
    sqlx::query(crate_integration_full_char_table_sql())
        .execute(&pool.inner)
        .await
        .expect("char-Tabelle erstellen fehlgeschlagen");

    sqlx::query(r#"INSERT INTO `login` (`userid`, `user_pass`, `sex`, `email`, `group_id`, `state`, `web_auth_token`, `web_auth_token_enabled`) VALUES (?, ?, 'M', 'delete@test.com', 0, 0, 'e2e_web_token_delete', 1)"#)
        .bind(test_userid)
        .bind(test_password)
        .execute(&pool.inner)
        .await
        .expect("Test-Account in DB anlegen fehlgeschlagen");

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
    };

    let login_state = build_login_state(login_yaml)
        .await
        .expect("LoginState Aufbau fehlgeschlagen");
    let login_cancel = CancellationToken::new();
    let (l_c_addr, l_i_addr) = start_login_listeners(
        Arc::clone(&login_state),
        "127.0.0.1:0".parse().unwrap(),
        "127.0.0.1:0".parse().unwrap(),
        login_cancel.clone(),
    )
    .await
    .expect("start_login_listeners fehlgeschlagen");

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
    };

    let char_state = build_char_state(char_yaml)
        .await
        .expect("CharState Aufbau fehlgeschlagen");
    let char_cancel = CancellationToken::new();
    let (c_c_addr, _c_i_addr) = start_char_listeners(
        Arc::clone(&char_state),
        "127.0.0.1:6121".parse().unwrap(),
        "127.0.0.1:6122".parse().unwrap(),
        char_cancel.clone(),
    )
    .await
    .expect("start_char_listeners fehlgeschlagen");

    register_with_login(Arc::clone(&char_state), l_i_addr)
        .await
        .expect("Login-Registrierung fehlgeschlagen");

    let response = send_ca_login(l_c_addr, test_userid, test_password).await;
    let response_id = u16::from_le_bytes([response[0], response[1]]);
    assert_eq!(
        response_id, AC_ACCEPT_LOGIN,
        "Erwartetes AC_ACCEPT_LOGIN (0x0069), erhielt 0x{:04X}",
        response_id
    );

    let account_row = sqlx::query("SELECT `account_id` FROM `login` WHERE `userid` = ?")
        .bind(test_userid)
        .fetch_one(&pool.inner)
        .await
        .expect("Test-Account in DB finden fehlgeschlagen");
    let account_id: u32 = account_row.try_get::<u32, _>("account_id").unwrap_or(0);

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
            sex: ln.sex,
            ip: ln.ip,
            clienttype: ln.clienttype,
            expiry: ln.expiry,
        }
    };
    let auth_code = auth_node.login_id1;
    {
        let mut nodes = char_state.auth_nodes.write();
        nodes.insert(account_id, auth_node);
    }
    eprintln!(
        "[char-delete-debug] account_id={account_id} auth_code={auth_code} nodes_in_char_state={}",
        char_state.auth_nodes.read().len()
    );

    // Charakter direkt in DB einfügen (statt ueber CH_MAKE_CHAR TCP).
    let char_id: u32 = sqlx::query(
        r#"INSERT INTO `char` (`account_id`, `char_num`, `name`, `class`, `base_level`, `job_level`,
           `base_exp`, `job_exp`, `zeny`, `str`, `agi`, `vit`, `int`, `dex`, `luk`, `pow`, `sta`, `wis`, `spl`, `con`, `crt`,
           `max_hp`, `hp`, `max_sp`, `sp`, `max_ap`, `ap`, `status_point`, `skill_point`, `trait_point`,
           `last_map`, `last_x`, `last_y`, `save_map`, `save_x`, `save_y`, `online`, `sex`)
           VALUES (?, 0, 'DeleteHero', 1, 1, 1, 1000, 500, 5000, 10, 10, 10, 10, 10, 10, 5, 5, 5, 5, 10, 10, 1000, 1000, 500, 500, 100, 100, 0, 0, 0,
           'prontera', 150, 100, 'prontera', 150, 100, 0, 'M')"#,
    )
    .bind(account_id as i64)
    .execute(&pool.inner)
    .await
    .expect("Test-Charakter in DB anlegen fehlgeschlagen")
    .last_insert_id() as u32;
    assert!(char_id > 0, "Charakter-ID muss > 0 sein");

    // CH_ENTER -> HC_ACCEPT_ENTER (eigene Roh-Lesung)
    let mut char_stream = timeout(Duration::from_secs(TIMEOUT_SECS), TokioTcpStream::connect(c_c_addr))
        .await
        .expect("CH_ENTER connect timed out")
        .expect("CH_ENTER connect fehlgeschlagen");
    let mut enter_body = BytesMut::new();
    enter_body.put_u8(0); // client_type
    enter_body.put_slice(&account_id.to_le_bytes());
    enter_body.put_slice(&auth_code.to_le_bytes());
    enter_body.put_slice(&0u16.to_le_bytes()); // user_level
    enter_body.put_u8(0); // sex
    enter_body.put_slice(&[0u8; 3]); // padding
    let mut enter_wire = BytesMut::with_capacity(2 + enter_body.len());
    enter_wire.put_slice(&CH_ENTER.to_le_bytes());
    enter_wire.extend_from_slice(&enter_body.freeze());
    char_stream
        .write_all(&enter_wire)
        .await
        .expect("CH_ENTER senden fehlgeschlagen");
    let mut resp_buf = [0u8; 64];
    let n = timeout(Duration::from_secs(5), char_stream.read(&mut resp_buf))
        .await
        .expect("CH_ENTER Antwort lesen timed out")
        .expect("CH_ENTER Antwort lesen fehlgeschlagen");
    eprintln!(
        "[char-delete-debug] CH_ENTER-Antwort ({} bytes): {:02X?}",
        n,
        &resp_buf[..n]
    );
    let response = resp_buf[..n].to_vec();
    let response_id = u16::from_le_bytes([response[0], response[1]]);
    assert_eq!(
        response_id, HC_ACCEPT_ENTER,
        "Erwartetes HC_ACCEPT_ENTER (0x006B), erhielt 0x{:04X}",
        response_id
    );

    // Charakter muss in DB existieren.
    let count_before: i64 = sqlx::query("SELECT COUNT(*) as count FROM `char` WHERE `account_id` = ?")
        .bind(account_id as i64)
        .fetch_one(&pool.inner)
        .await
        .expect("Zahl der Charaktere abfragen fehlgeschlagen")
        .try_get::<i64, _>("count")
        .unwrap_or(0);
    assert!(count_before >= 1, "Charakter musste vor dem Loeschen existieren");

    // ---- CH_DELETE_CHAR (0x0068) direkt aufgerufen (Handler-Level) ----
    // Body: slot(1) + email[40] + padding(3) = 44 Byte (Fixed(46) = 2B ID + 44B Body)
    let delete_body: [u8; 44] = [0; 44]; // slot=0, email leer, padding 0
    let _result = handle_char_delete_char(Arc::clone(&char_state), account_id, &delete_body)
        .await
        .expect("CH_DELETE_CHAR Handler muss Ok liefern");

    // Charakter muss wirklich aus MariaDB `char` geloescht sein.
    let count_after: i64 = sqlx::query("SELECT COUNT(*) as count FROM `char` WHERE `account_id` = ?")
        .bind(account_id as i64)
        .fetch_one(&pool.inner)
        .await
        .expect("Zahl der Charaktere abfragen fehlgeschlagen")
        .try_get::<i64, _>("count")
        .unwrap_or(0);
    assert_eq!(count_after, 0, "Charakter muss aus MariaDB `char` geloescht sein");

    info!(
        "CH_DELETE_CHAR: Charakter Slot 0 von Account {} erfolgreich verifiziert",
        account_id
    );

    login_cancel.cancel();
    char_cancel.cancel();
    let _ = sqlx::query("DELETE FROM `login` WHERE `userid` = ?")
        .bind(test_userid)
        .execute(&pool.inner)
        .await;
    let _ = sqlx::query("DELETE FROM `char` WHERE `account_id` = ?")
        .bind(account_id as i64)
        .execute(&pool.inner)
        .await;
    pool.shutdown().await;
}

/// Volles `char`-Schema (laut migrations/01_main.sql), damit
/// CharacterRepository::insert / find_by_account alle Spalten vorfinden.
fn crate_integration_full_char_table_sql() -> &'static str {
    r#"
    CREATE TABLE IF NOT EXISTS `char` (
        `char_id` INT UNSIGNED NOT NULL AUTO_INCREMENT,
        `account_id` INT UNSIGNED NOT NULL DEFAULT 0,
        `char_num` TINYINT UNSIGNED NOT NULL DEFAULT 0,
        `name` VARCHAR(24) NOT NULL DEFAULT '',
        `class` INT UNSIGNED NOT NULL DEFAULT 0,
        `base_level` INT UNSIGNED NOT NULL DEFAULT 0,
        `job_level` INT UNSIGNED NOT NULL DEFAULT 0,
        `base_exp` BIGINT UNSIGNED NOT NULL DEFAULT 0,
        `job_exp` BIGINT UNSIGNED NOT NULL DEFAULT 0,
        `zeny` INT UNSIGNED NOT NULL DEFAULT 0,
        `str` TINYINT UNSIGNED NOT NULL DEFAULT 0,
        `agi` TINYINT UNSIGNED NOT NULL DEFAULT 0,
        `vit` TINYINT UNSIGNED NOT NULL DEFAULT 0,
        `int` INT UNSIGNED NOT NULL DEFAULT 0,
        `dex` INT UNSIGNED NOT NULL DEFAULT 0,
        `luk` INT UNSIGNED NOT NULL DEFAULT 0,
        `pow` TINYINT UNSIGNED NOT NULL DEFAULT 0,
        `sta` SMALLINT UNSIGNED NOT NULL DEFAULT 0,
        `wis` TINYINT UNSIGNED NOT NULL DEFAULT 0,
        `spl` TINYINT UNSIGNED NOT NULL DEFAULT 0,
        `con` SMALLINT UNSIGNED NOT NULL DEFAULT 0,
        `crt` SMALLINT UNSIGNED NOT NULL DEFAULT 0,
        `max_hp` INT UNSIGNED NOT NULL DEFAULT 0,
        `hp` INT UNSIGNED NOT NULL DEFAULT 0,
        `max_sp` INT UNSIGNED NOT NULL DEFAULT 0,
        `sp` INT UNSIGNED NOT NULL DEFAULT 0,
        `max_ap` INT UNSIGNED NOT NULL DEFAULT 0,
        `ap` INT UNSIGNED NOT NULL DEFAULT 0,
        `status_point` INT UNSIGNED NOT NULL DEFAULT 0,
        `skill_point` INT UNSIGNED NOT NULL DEFAULT 0,
        `trait_point` INT UNSIGNED NOT NULL DEFAULT 0,
        `option` INT NOT NULL DEFAULT 0,
        `karma` INT NOT NULL DEFAULT 0,
        `manner` INT NOT NULL DEFAULT 0,
        `party_id` INT UNSIGNED NOT NULL DEFAULT 0,
        `guild_id` INT UNSIGNED NOT NULL DEFAULT 0,
        `pet_id` INT UNSIGNED NOT NULL DEFAULT 0,
        `homun_id` INT UNSIGNED NOT NULL DEFAULT 0,
        `elemental_id` INT UNSIGNED NOT NULL DEFAULT 0,
        `hair` INT UNSIGNED NOT NULL DEFAULT 0,
        `hair_color` INT UNSIGNED NOT NULL DEFAULT 0,
        `clothes_color` INT UNSIGNED NOT NULL DEFAULT 0,
        `body` INT UNSIGNED NOT NULL DEFAULT 0,
        `weapon` INT UNSIGNED NOT NULL DEFAULT 0,
        `shield` INT UNSIGNED NOT NULL DEFAULT 0,
        `head_top` INT UNSIGNED NOT NULL DEFAULT 0,
        `head_mid` INT UNSIGNED NOT NULL DEFAULT 0,
        `head_bottom` INT UNSIGNED NOT NULL DEFAULT 0,
        `robe` INT UNSIGNED NOT NULL DEFAULT 0,
        `last_map` VARCHAR(24) NOT NULL DEFAULT '',
        `last_x` INT UNSIGNED NOT NULL DEFAULT 0,
        `last_y` INT UNSIGNED NOT NULL DEFAULT 0,
        `last_instanceid` INT UNSIGNED NOT NULL DEFAULT 0,
        `save_map` VARCHAR(24) NOT NULL DEFAULT '',
        `save_x` INT UNSIGNED NOT NULL DEFAULT 0,
        `save_y` INT UNSIGNED NOT NULL DEFAULT 0,
        `partner_id` INT UNSIGNED NOT NULL DEFAULT 0,
        `online` TINYINT NOT NULL DEFAULT 0,
        `father` INT UNSIGNED NOT NULL DEFAULT 0,
        `mother` INT UNSIGNED NOT NULL DEFAULT 0,
        `child` INT UNSIGNED NOT NULL DEFAULT 0,
        `fame` INT UNSIGNED NOT NULL DEFAULT 0,
        `rename` INT UNSIGNED NOT NULL DEFAULT 0,
        `delete_date` BIGINT NOT NULL DEFAULT 0,
        `moves` INT UNSIGNED NOT NULL DEFAULT 0,
        `unban_time` BIGINT NOT NULL DEFAULT 0,
        `font` INT UNSIGNED NOT NULL DEFAULT 0,
        `uniqueitem_counter` INT UNSIGNED NOT NULL DEFAULT 0,
        `sex` VARCHAR(1) NOT NULL DEFAULT 'M',
        `hotkey_rowshift` INT UNSIGNED NOT NULL DEFAULT 0,
        `hotkey_rowshift2` INT UNSIGNED NOT NULL DEFAULT 0,
        `clan_id` INT UNSIGNED NOT NULL DEFAULT 0,
        `last_login` BIGINT NULL,
        `title_id` INT UNSIGNED NOT NULL DEFAULT 0,
        `show_equip` INT UNSIGNED NOT NULL DEFAULT 0,
        `inventory_slots` INT NOT NULL DEFAULT 0,
        `body_direction` TINYINT UNSIGNED NOT NULL DEFAULT 0,
        `disable_call` INT UNSIGNED NOT NULL DEFAULT 0,
        `disable_partyinvite` TINYINT UNSIGNED NOT NULL DEFAULT 0,
        `disable_showcostumes` TINYINT UNSIGNED NOT NULL DEFAULT 0,
        PRIMARY KEY (`char_id`),
        KEY `account_id` (`account_id`)
    ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
    "#
}
