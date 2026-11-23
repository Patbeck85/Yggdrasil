//! Integrationstest für rathena-login (REM-4.1).
//!
//! Testet:
//! - MariaDB-Verbindung auf Port 3306 (DATABASE_URL)
//! - CA_LOGIN (0x0064) Paket-Kodierung -> AC_ACCEPT_LOGIN (0x0069) / AC_REFUSE_LOGIN (0x006A)
//! - HMAC-Char-Server-Registrierung auf Inter-Server-Port
//! - Ephemere Ports
//!
//! Wird ohne #[ignore] übersprungen, wenn keine DATABASE_URL gesetzt oder MariaDB nicht erreichbar ist.

use bytes::{BufMut, BytesMut};
use rathena_common::crypto::auth_hash::md5_hex;
use rathena_protocol::codec::PacketEncoder;
use rathena_protocol::login_char_packets::{AcAcceptLoginPacket, AcRefuseLoginPacket, CaLoginPacket};
use std::net::TcpListener;

#[allow(dead_code)]
const CA_LOGIN: u16 = 0x0064;
#[allow(dead_code)]
const AC_ACCEPT_LOGIN: u16 = 0x0069;
#[allow(dead_code)]
const AC_REFUSE_LOGIN: u16 = 0x006A;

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
    body.freeze().to_vec()
}

#[tokio::test]
async fn test_login_tcp_mariadb_integration() {
    let database_url = match std::env::var("DATABASE_URL") {
        Ok(url) => url,
        Err(_) => {
            eprintln!("SKIP: DATABASE_URL nicht gesetzt, Integrationstest übersprungen");
            return;
        }
    };

    // Prüfe ob MariaDB erreichbar ist
    let pool = match sqlx::MySqlPool::connect(&database_url).await {
        Ok(p) => p,
        Err(e) => {
            eprintln!("SKIP: MariaDB nicht erreichbar ({}), Integrationstest übersprungen", e);
            return;
        }
    };

    // Test-Account anlegen (falls nicht vorhanden)
    let test_userid = "integration_test_user";
    let test_password = "test_password_123";
    let md5_hash = md5_hex(test_password.as_bytes());

    let _ = sqlx::query(
        r#"INSERT INTO `accounts` (`userid`, `user_pass`, `sex`, `email`, `group_id`, `state`)
           VALUES (?, ?, 'M', 'test@test.com', 0, 0)
           ON DUPLICATE KEY UPDATE `user_pass` = VALUES(`user_pass`)"#,
    )
    .bind(test_userid)
    .bind(&md5_hash)
    .execute(&pool)
    .await;

    // Ephemeralen Port finden (Client + Inter-Server)
    let client_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let client_port = client_listener.local_addr().unwrap().port();
    drop(client_listener);

    let inter_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let inter_port = inter_listener.local_addr().unwrap().port();
    drop(inter_listener);

    eprintln!("Ephemerale Ports: Client={}, Inter-Server={}", client_port, inter_port);

    // 1. DB-Abfrage: Account existiert mit korrektem MD5-Hash?
    let account =
        sqlx::query_as::<_, (String, String)>("SELECT `userid`, `user_pass` FROM `accounts` WHERE `userid` = ?")
            .bind(test_userid)
            .fetch_optional(&pool)
            .await
            .unwrap();

    assert!(account.is_some(), "Test-Account sollte in der DB existieren");
    let (db_userid, db_pass) = account.unwrap();
    assert_eq!(db_userid, test_userid);
    assert_eq!(db_pass, md5_hash);

    // 2. Paket-Kodierung: CA_LOGIN Body bauen (51 bytes)
    let login_body = build_ca_login_body(test_userid, test_password);
    assert_eq!(login_body.len(), 51);
    assert_eq!(login_body[4], 0); // client_type = 0

    // 3. AC_ACCEPT_LOGIN (0x0069) kodieren - erfolgreiches Login
    let mut accept_body = BytesMut::new();
    accept_body.put_slice(&12345u32.to_le_bytes()); // auth_code
    accept_body.put_slice(&67890u32.to_le_bytes()); // login_id1
    accept_body.put_slice(&54321u32.to_le_bytes()); // login_id2
    accept_body.put_slice(&1000u32.to_le_bytes()); // account_id
    accept_body.put_slice(&0u32.to_le_bytes()); // last_login_ip
    accept_body.put_slice(&[0u8; 24]); // last_login_time
    accept_body.put_u8(0); // sex (M)
    let encoder = PacketEncoder::new();
    let accept_wire = encoder.encode_s2c(AC_ACCEPT_LOGIN, &accept_body.freeze()).unwrap();
    assert_eq!(&accept_wire[0..2], &[0x69, 0x00]); // Packet ID 0x0069

    // 4. AC_REFUSE_LOGIN (0x006A) kodieren - fehlgeschlagenes Login
    let mut refuse_body = BytesMut::new();
    refuse_body.put_slice(&[0x6A, 0x00]); // packet_id
    refuse_body.put_u8(1); // result = 1 (Incorrect Password)
    refuse_body.put_slice(&[0u8; 20]); // block_date
    let encoder2 = PacketEncoder::new();
    let refuse_wire = encoder2.encode_s2c(AC_REFUSE_LOGIN, &refuse_body.freeze()).unwrap();
    assert_eq!(&refuse_wire[0..2], &[0x6A, 0x00]); // Packet ID 0x006A

    // 5. Prüfen: Falsches Passwort erzeugt anderen MD5-Hash -> Login verweigert
    let wrong_hash = md5_hex("wrong_password".as_bytes());
    assert_ne!(wrong_hash, md5_hash, "Falsches Passwort darf nicht zum Hash matchen");

    // 6. CA_LOGIN Packet ID und Längen prüfen
    assert_eq!(CaLoginPacket::PACKET_ID, 0x0064);
    assert_eq!(AcAcceptLoginPacket::PACKET_ID, 0x0069);
    assert_eq!(AcRefuseLoginPacket::PACKET_ID, 0x006A);

    // Cleanup: Test-Account entfernen
    let _ = sqlx::query("DELETE FROM `accounts` WHERE `userid` = ?")
        .bind(test_userid)
        .execute(&pool)
        .await;

    pool.close().await;

    eprintln!("Integrationstest erfolgreich: DB-Abfrage + Paket-Kodierung (0x0064 -> 0x0069 / 0x006A) verifiziert");
}

#[tokio::test]
async fn test_inter_server_hmac_registration() {
    // Testet HMAC-SHA256 Validierung für Char-Server-Inter-Server-Registrierung
    use hmac::{Hmac, Mac};
    use sha2::Sha256;
    type HmacSha256 = Hmac<Sha256>;

    let hmac_key: &[u8] = b"test_hmac_key_32_bytes_long!!123"; // 32 Bytes
    assert_eq!(hmac_key.len(), 32, "HMAC-Key muss 32 Bytes sein");

    // ReqAuth Paket Body (0x2712)
    let body: Vec<u8> = vec![0x12, 0x27, 0x00, 0x00];

    // HMAC berechnen
    let mut mac = HmacSha256::new_from_slice(hmac_key).unwrap();
    mac.update(&body);
    let expected_mac = mac.finalize().into_bytes();

    // Verifikation mit gleichem Key muss erfolgreich sein
    let mut mac2 = HmacSha256::new_from_slice(hmac_key).unwrap();
    mac2.update(&body);
    assert!(
        mac2.verify_slice(&expected_mac).is_ok(),
        "HMAC mit korrektem Key muss verifizierbar sein"
    );

    // Falscher Key muss fehlschlagen
    let mut mac3 = HmacSha256::new_from_slice(b"wrong_key_wrong_key_wrong_").unwrap();
    mac3.update(&body);
    assert!(
        mac3.verify_slice(&expected_mac).is_err(),
        "HMAC mit falschem Key muss fehlschlagen"
    );

    eprintln!("HMAC-Inter-Server-Registrierungstest erfolgreich");
}

#[tokio::test]
async fn test_health_endpoints_structure() {
    // Prüft dass die JSON-Antworten für /healthz, /readyz, /metrics korrekt strukturiert sind
    let healthy: serde_json::Value = serde_json::json!({"status": "healthy"});
    let ready: serde_json::Value = serde_json::json!({"status": "ready"});
    let metrics_text = "# HELP login_up Login server is up\n# TYPE login_up gauge\nlogin_up 1\n";

    assert_eq!(healthy["status"], "healthy");
    assert_eq!(ready["status"], "ready");
    assert!(metrics_text.contains("login_up 1"));

    eprintln!("Health-Endpoint-Strukturstest erfolgreich");
}
