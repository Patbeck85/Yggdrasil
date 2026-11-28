//! Integration test for rathena-web (REM-4.3a).
//! Starts `start_web_server` on a free 127.0.0.1 port against MariaDB Port 3306 and
//! sends real HTTP requests over TCP. No #[ignore], no silent skip.

use rathena_db::pool::PoolBuilder;
use rathena_web::{start_web_server, CancellationToken, WebServerConfig, WebState};
use serde_json::Value;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const MINI_BMP: &[u8] = &[
    0x42, 0x4D, // BM
    0x39, 0x00, 0x00, 0x00, // size = 57
    0x00, 0x00, // reserved
    0x00, 0x00, 0x36, 0x00, 0x00, 0x00, // offset = 54
    0x28, 0x00, 0x00, 0x00, // DIB header size = 40
    0x01, 0x00, 0x00, 0x00, // width = 1
    0x01, 0x00, 0x00, 0x00, // height = 1
    0x01, 0x00, // planes = 1
    0x18, 0x00, // bit count = 24
    0x00, 0x00, 0x00, 0x00, // compression = 0
    0x03, 0x00, 0x00, 0x00, // size image = 3
    0x00, 0x00, 0x00, 0x00, // x pixels per meter
    0x00, 0x00, 0x00, 0x00, // y pixels per meter
    0x00, 0x00, 0x00, 0x00, // clr used
    0x00, 0x00, 0x00, 0x00, // clr important
    0xFF, 0x00, 0xFF, // magenta pixel (BGR)
];

const TOO_LARGE: &[u8] = &[0u8; 50_001];

async fn setup_db(pool: &rathena_db::ResilientPool) {
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS `guild_emblems` (
            `world_name` varchar(32) NOT NULL,
            `guild_id` int(11) unsigned NOT NULL,
            `file_type` varchar(10) NOT NULL,
            `file_data` mediumblob NOT NULL,
            `version` int(11) unsigned NOT NULL DEFAULT '1',
            PRIMARY KEY (`world_name`, `guild_id`)
        ) ENGINE=MyISAM",
    )
    .execute(&pool.inner)
    .await
    .expect("create guild_emblems");
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS `user_configs` (
            `account_id` int(11) unsigned NOT NULL,
            `world_name` varchar(32) NOT NULL,
            `data` longtext NOT NULL,
            PRIMARY KEY (`account_id`, `world_name`)
        ) ENGINE=MyISAM",
    )
    .execute(&pool.inner)
    .await
    .expect("create user_configs");
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS `char_configs` (
            `account_id` int(11) unsigned NOT NULL,
            `char_id` int(11) unsigned NOT NULL,
            `world_name` varchar(32) NOT NULL,
            `data` longtext NOT NULL,
            PRIMARY KEY (`account_id`, `char_id`, `world_name`)
        ) ENGINE=MyISAM",
    )
    .execute(&pool.inner)
    .await
    .expect("create char_configs");
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS `merchant_configs` (
            `account_id` int(11) unsigned NOT NULL,
            `char_id` int(11) unsigned NOT NULL,
            `world_name` varchar(32) NOT NULL,
            `store_type` tinyint(3) unsigned NOT NULL,
            `data` longtext NOT NULL,
            PRIMARY KEY (`account_id`, `char_id`, `world_name`, `store_type`)
        ) ENGINE=MyISAM",
    )
    .execute(&pool.inner)
    .await
    .expect("create merchant_configs");

    sqlx::query("DELETE FROM `login` WHERE `userid` = 'webtest'")
        .execute(&pool.inner)
        .await
        .ok();
    sqlx::query(
        "INSERT INTO `login` (`account_id`, `userid`, `user_pass`, `web_auth_token`, `web_auth_token_enabled`)
         VALUES (1, 'webtest', 'pass', 'testtoken123', 1)",
    )
    .execute(&pool.inner)
    .await
    .expect("insert login account");

    sqlx::query("DELETE FROM `guild` WHERE `guild_id` = 999")
        .execute(&pool.inner)
        .await
        .ok();
    sqlx::query(
        "INSERT INTO `guild` (`guild_id`, `name`, `char_id`, `master`, `guild_lv`, `connect_member`, `max_member`)
         VALUES (999, 'TestGuild', 100, 'webtest', 1, 1, 20)",
    )
    .execute(&pool.inner)
    .await
    .expect("insert guild");

    sqlx::query("DELETE FROM `char` WHERE `char_id` = 100")
        .execute(&pool.inner)
        .await
        .ok();
    sqlx::query(
        "INSERT INTO `char` (`char_id`, `account_id`, `name`, `guild_id`)
         VALUES (100, 1, 'TestChar', 999)",
    )
    .execute(&pool.inner)
    .await
    .expect("insert char");

    sqlx::query("DELETE FROM `guild_member` WHERE `guild_id` = 999 AND `char_id` = 100")
        .execute(&pool.inner)
        .await
        .ok();
    sqlx::query(
        "INSERT INTO `guild_member` (`guild_id`, `char_id`, `position`)
         VALUES (999, 100, 0)",
    )
    .execute(&pool.inner)
    .await
    .expect("insert guild member");

    sqlx::query("DELETE FROM `party` WHERE `party_id` = 777")
        .execute(&pool.inner)
        .await
        .ok();
    sqlx::query(
        "INSERT INTO `party` (`party_id`, `name`, `leader_id`, `leader_char`)
         VALUES (777, 'TestParty', 1, 100)",
    )
    .execute(&pool.inner)
    .await
    .expect("insert party");

    sqlx::query("DELETE FROM `guild_emblems` WHERE `world_name` = 'testworld'")
        .execute(&pool.inner)
        .await
        .ok();
    sqlx::query("DELETE FROM `user_configs` WHERE `world_name` = 'testworld'")
        .execute(&pool.inner)
        .await
        .ok();
    sqlx::query("DELETE FROM `char_configs` WHERE `world_name` = 'testworld'")
        .execute(&pool.inner)
        .await
        .ok();
    sqlx::query("DELETE FROM `merchant_configs` WHERE `world_name` = 'testworld'")
        .execute(&pool.inner)
        .await
        .ok();
    sqlx::query("DELETE FROM `party_bookings` WHERE `world_name` = 'testworld'")
        .execute(&pool.inner)
        .await
        .ok();
}

async fn http_request(addr: SocketAddr, method: &str, path: &str, body: Vec<u8>, content_type: &str) -> (u16, String) {
    let mut stream = TcpStream::connect(addr).await.expect("connect");
    let request = format!(
        "{} {} HTTP/1.1\r\nHost: localhost\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        method,
        path,
        content_type,
        body.len()
    );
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

fn multipart_body(fields: &[(&str, &str)], file_name: Option<&str>, file_data: &[u8]) -> Vec<u8> {
    let boundary = "----WebKitFormBoundary7MA4YWxkTrZZ0gW";
    let mut body = Vec::new();
    for (name, value) in fields {
        body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        body.extend_from_slice(format!("Content-Disposition: form-data; name=\"{name}\"\r\n\r\n").as_bytes());
        body.extend_from_slice(value.as_bytes());
        body.extend_from_slice(b"\r\n");
    }
    if let Some(fn_) = file_name {
        body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        body.extend_from_slice(
            format!("Content-Disposition: form-data; name=\"Img\"; filename=\"{fn_}\"\r\n").as_bytes(),
        );
        body.extend_from_slice(b"Content-Type: application/octet-stream\r\n\r\n");
        body.extend_from_slice(file_data);
        body.extend_from_slice(b"\r\n");
    }
    body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    body
}

#[tokio::test]
async fn web_integration_round_trip() {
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

    let state = Arc::new(WebState {
        pool: pool2,
        config: WebServerConfig::default(),
    });
    let shutdown = CancellationToken::new();
    let sc_server = shutdown.clone();
    let addr = format!("127.0.0.1:{test_port}").parse().unwrap();
    tokio::spawn(async move {
        let _ = start_web_server(state, addr, sc_server).await;
    });
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;

    let addr = format!("127.0.0.1:{test_port}").parse().unwrap();

    // 1. /healthz
    let (status, body) = http_request(addr, "GET", "/healthz", Vec::new(), "text/plain").await;
    assert_eq!(status, 200, "healthz status: {body}");
    let v: Value = serde_json::from_str(&body).expect("healthz json");
    assert_eq!(v["status"], "ok");

    // 2. /readyz
    let (status, body) = http_request(addr, "GET", "/readyz", Vec::new(), "text/plain").await;
    assert_eq!(status, 200, "readyz status: {body}");
    let v: Value = serde_json::from_str(&body).expect("readyz json");
    assert_eq!(v["status"], "ready");

    // 3. /metrics
    let (status, _body) = http_request(addr, "GET", "/metrics", Vec::new(), "text/plain").await;
    assert_eq!(status, 200, "metrics status");

    // 4. Emblem upload (valid mini BMP).
    let fields = &[
        ("WorldName", "testworld"),
        ("GDID", "999"),
        ("ImgType", "BMP"),
        ("AuthToken", "testtoken123"),
    ];
    let body = multipart_body(fields, Some("test.bmp"), MINI_BMP);
    let (status, resp_body) = http_request(
        addr,
        "POST",
        "/emblem/upload",
        body,
        "multipart/form-data; boundary=----WebKitFormBoundary7MA4YWxkTrZZ0gW",
    )
    .await;
    assert_eq!(status, 200, "emblem upload status: {resp_body}");
    let v: Value = serde_json::from_str(&resp_body).expect("emblem upload json");
    assert_eq!(v["Type"], 1);
    assert_eq!(v["version"], 1);

    // 5. Emblem download.
    let body = multipart_body(fields, None, b"");
    let (status, resp_body) = http_request(
        addr,
        "POST",
        "/emblem/download",
        body,
        "multipart/form-data; boundary=----WebKitFormBoundary7MA4YWxkTrZZ0gW",
    )
    .await;
    assert_eq!(status, 200, "emblem download status: {resp_body}");
    assert!(!resp_body.is_empty(), "emblem download body empty");

    // 6. Emblem upload too large -> 413.
    let body = multipart_body(fields, Some("big.bmp"), TOO_LARGE);
    let (status, _) = http_request(
        addr,
        "POST",
        "/emblem/upload",
        body,
        "multipart/form-data; boundary=----WebKitFormBoundary7MA4YWxkTrZZ0gW",
    )
    .await;
    assert_eq!(status, 413, "emblem too large should be 413");

    // 7. Emblem upload invalid magic -> 400.
    let body = multipart_body(fields, Some("bad.bmp"), b"notabmp");
    let (status, _) = http_request(
        addr,
        "POST",
        "/emblem/upload",
        body,
        "multipart/form-data; boundary=----WebKitFormBoundary7MA4YWxkTrZZ0gW",
    )
    .await;
    assert_eq!(status, 400, "invalid BMP should be 400");

    // 8. Userconfig save + load.
    let fields = &[
        ("AID", "1"),
        ("WorldName", "testworld"),
        ("data", r#"{"key1": "val1"}"#),
        ("AuthToken", "testtoken123"),
    ];
    let body = multipart_body(fields, None, b"");
    let (status, resp_body) = http_request(
        addr,
        "POST",
        "/userconfig/save",
        body,
        "multipart/form-data; boundary=----WebKitFormBoundary7MA4YWxkTrZZ0gW",
    )
    .await;
    assert_eq!(status, 200, "userconfig save status: {resp_body}");
    let v: Value = serde_json::from_str(&resp_body).expect("userconfig save json");
    assert_eq!(v["key1"], "val1");

    let body = multipart_body(&[("AID", "1"), ("WorldName", "testworld")], None, b"");
    let (status, resp_body) = http_request(
        addr,
        "POST",
        "/userconfig/load",
        body,
        "multipart/form-data; boundary=----WebKitFormBoundary7MA4YWxkTrZZ0gW",
    )
    .await;
    assert_eq!(status, 200, "userconfig load status: {resp_body}");
    let v: Value = serde_json::from_str(&resp_body).expect("userconfig load json");
    assert_eq!(v["key1"], "val1");
    assert_eq!(v["Type"], 1);

    // 9. Charconfig save + load.
    let fields = &[
        ("AID", "1"),
        ("GID", "100"),
        ("WorldName", "testworld"),
        ("data", r#"{"skill": "fireball"}"#),
        ("AuthToken", "testtoken123"),
    ];
    let body = multipart_body(fields, None, b"");
    let (status, resp_body) = http_request(
        addr,
        "POST",
        "/charconfig/save",
        body,
        "multipart/form-data; boundary=----WebKitFormBoundary7MA4YWxkTrZZ0gW",
    )
    .await;
    assert_eq!(status, 200, "charconfig save status: {resp_body}");

    let body = multipart_body(&[("AID", "1"), ("GID", "100"), ("WorldName", "testworld")], None, b"");
    let (status, resp_body) = http_request(
        addr,
        "POST",
        "/charconfig/load",
        body,
        "multipart/form-data; boundary=----WebKitFormBoundary7MA4YWxkTrZZ0gW",
    )
    .await;
    assert_eq!(status, 200, "charconfig load status: {resp_body}");
    let v: Value = serde_json::from_str(&resp_body).expect("charconfig load json");
    assert_eq!(v["skill"], "fireball");

    // 10. MerchantStore save + load.
    let fields = &[
        ("AID", "1"),
        ("GID", "100"),
        ("WorldName", "testworld"),
        ("Type", "1"),
        ("data", r#"{"item": 501}"#),
        ("AuthToken", "testtoken123"),
    ];
    let body = multipart_body(fields, None, b"");
    let (status, _) = http_request(
        addr,
        "POST",
        "/MerchantStore/save",
        body,
        "multipart/form-data; boundary=----WebKitFormBoundary7MA4YWxkTrZZ0gW",
    )
    .await;
    assert_eq!(status, 200, "merchant save status");

    let body = multipart_body(
        &[("AID", "1"), ("GID", "100"), ("WorldName", "testworld"), ("Type", "1")],
        None,
        b"",
    );
    let (status, resp_body) = http_request(
        addr,
        "POST",
        "/MerchantStore/load",
        body,
        "multipart/form-data; boundary=----WebKitFormBoundary7MA4YWxkTrZZ0gW",
    )
    .await;
    assert_eq!(status, 200, "merchant load status: {resp_body}");

    // 11. PartyBooking add + get + list.
    let fields = &[
        ("AID", "1"),
        ("GID", "100"),
        ("WorldName", "testworld"),
        ("CharName", "TestChar"),
        ("Type", "2"), // Field
        ("Assist", "1"),
        ("Dealer", "0"),
        ("Healer", "1"),
        ("Tanker", "0"),
        ("MinLV", "50"),
        ("MaxLV", "99"),
        ("Memo", "test memo"),
        ("AuthToken", "testtoken123"),
    ];
    let body = multipart_body(fields, None, b"");
    let (status, resp_body) = http_request(
        addr,
        "POST",
        "/partybooking/add",
        body,
        "multipart/form-data; boundary=----WebKitFormBoundary7MA4YWxkTrZZ0gW",
    )
    .await;
    assert_eq!(status, 200, "partybooking add status: {resp_body}");

    let body = multipart_body(
        &[("WorldName", "testworld"), ("AID", "1"), ("AuthToken", "testtoken123")],
        None,
        b"",
    );
    let (status, resp_body) = http_request(
        addr,
        "POST",
        "/partybooking/get",
        body,
        "multipart/form-data; boundary=----WebKitFormBoundary7MA4YWxkTrZZ0gW",
    )
    .await;
    assert_eq!(status, 200, "partybooking get status: {resp_body}");
    let v: Value = serde_json::from_str(&resp_body).expect("partybooking get json");
    assert_eq!(v["Type"], 1);

    let body = multipart_body(&[("WorldName", "testworld"), ("AuthToken", "testtoken123")], None, b"");
    let (status, resp_body) = http_request(
        addr,
        "POST",
        "/partybooking/list",
        body,
        "multipart/form-data; boundary=----WebKitFormBoundary7MA4YWxkTrZZ0gW",
    )
    .await;
    assert_eq!(status, 200, "partybooking list status: {resp_body}");
    let v: Value = serde_json::from_str(&resp_body).expect("partybooking list json");
    assert_eq!(v["Type"], 1);

    // 12. SQL-injection test: WorldName = ' OR 1=1 -- must be safe (no 500).
    let fields = &[
        ("AID", "1"),
        ("GID", "100"),
        ("WorldName", "' OR 1=1 --"),
        ("CharName", "SqliChar"),
        ("Type", "1"),
        ("AuthToken", "testtoken123"),
    ];
    let body = multipart_body(fields, None, b"");
    let (status, resp_body) = http_request(
        addr,
        "POST",
        "/partybooking/add",
        body,
        "multipart/form-data; boundary=----WebKitFormBoundary7MA4YWxkTrZZ0gW",
    )
    .await;
    assert_ne!(status, 500, "SQLi must not cause 500: {resp_body}");

    shutdown.cancel();
}
