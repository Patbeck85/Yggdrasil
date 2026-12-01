//! Integrationstest für rathena-map (realer TCP + MariaDB Flow Char->Map).
//! Erfordert DATABASE_URL Umgebungsvariable (MariaDB auf Port 3306).
//! Scheitert hart, wenn keine DB verfügbar ist (kein #[ignore], kein stiller Skip!).
#![allow(clippy::expect_fun_call)]

use bytes::{BufMut, BytesMut};
use hmac::{Hmac, Mac};
use rathena_char::server::{build_char_state, start_char_listeners, CharConfigYaml};
use rathena_common::MapId;
use rathena_db::PoolBuilder;
use rathena_map::instances::InstanceManager;
use rathena_map::player_manager::PlayerManager;
use rathena_map::quest_system::QuestController;
use rathena_map::regs::RegsManager;
use rathena_map::server::{start_map_server, MapState, ShutdownCoordinator};
use rathena_map::social_systems::{GuildController, PartyController};
use rathena_map::{MapConfig, WorldDirectory};
use rathena_protocol::codec::{PacketDecoder, PacketEncoder, PacketFrame};
use rathena_protocol::rate_limit::RateLimiter;
use sha2::Sha256;
use sqlx::Row;
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream as TokioTcpStream;
use tokio::sync::RwLock;
use tokio::time::timeout;
use tokio_util::sync::CancellationToken;
use tracing::info;

type HmacSha256 = Hmac<Sha256>;

const CZ_ENTER2: u16 = 0x0436;
const ZC_AID: u16 = 0x0283;
const ZC_ACCEPT_ENTER: u16 = 0x0073;
const CZ_NOTIFY_ACTORINIT: u16 = 0x007D;
const CZ_REQUEST_MOVE: u16 = 0x0085;
const ZC_NOTIFY_MOVE: u16 = 0x0086;
const TIMEOUT_SECS: u64 = 10;

fn build_inter_server_auth_wire(hmac_key: &[u8]) -> Vec<u8> {
    let mut payload = BytesMut::new();
    payload.put_slice(&0x2712u16.to_le_bytes());
    payload.put_slice(&[0u8; 28]);
    let payload_vec = payload.freeze().to_vec();
    let mut mac = HmacSha256::new_from_slice(hmac_key).expect("HMAC-Key ungültig");
    mac.update(&payload_vec);
    let mac_bytes = mac.finalize().into_bytes();
    let total_len: u16 = u16::try_from(4 + payload_vec.len() + mac_bytes.len()).expect("total_len overflow");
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

async fn timeout_read_exact(stream: &mut TokioTcpStream, len: usize) -> Vec<u8> {
    let mut buf = vec![0u8; len];
    timeout(Duration::from_secs(TIMEOUT_SECS), stream.read_exact(&mut buf))
        .await
        .expect(&format!("Timeout: read_exact({len}) fehlgeschlagen"))
        .expect(&format!("read_exact({len}) fehlgeschlagen"));
    buf
}

/// Reads from stream until a complete S2C packet is available in the decoder.
/// Uses the same streaming approach as the server (feed + decode_next_s2c).
async fn read_next_s2c_packet(stream: &mut TokioTcpStream, decoder: &mut PacketDecoder) -> PacketFrame {
    let mut read_buf = vec![0u8; 4096];
    loop {
        // Try to decode first (maybe we already have enough buffered)
        if let Ok(Some(frame)) = decoder.decode_next_s2c() {
            return frame;
        }
        // Need more data - read from stream
        let n = timeout(Duration::from_secs(TIMEOUT_SECS), stream.read(&mut read_buf))
            .await
            .expect("Timeout: read from stream")
            .expect("read from stream failed");
        if n == 0 {
            panic!("Stream closed unexpectedly (EOF)");
        }
        decoder.feed(&read_buf[..n]).expect("Decoder feed failed");
        // Loop continues, will try decode_next_s2c() again
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_map_tcp_mariadb_integration() {
    let _ = dotenvy::dotenv();
    let _ = rathena_common::observability::init_tracing(rathena_common::observability::TracingConfig::default());
    let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL Umgebungsvariable ist erforderlich");

    let pool = PoolBuilder::new()
        .database_url(&database_url)
        .max_connections(5)
        .max_retry_attempts(3)
        .retry_base_delay(Duration::from_millis(10))
        .sqlx_offline(false)
        .build()
        .await
        .expect("Failed to create test pool");

    // Create accounts and char tables.
    sqlx::query(
        r#"CREATE TABLE IF NOT EXISTS `accounts` (
            `account_id` INT UNSIGNED NOT NULL AUTO_INCREMENT,
            `userid` VARCHAR(24) NOT NULL,
            `user_pass` VARCHAR(255) NOT NULL,
            `sex` VARCHAR(1) NOT NULL DEFAULT 'M',
            `email` VARCHAR(255) NOT NULL DEFAULT '',
            `group_id` INT UNSIGNED NOT NULL DEFAULT 0,
            `state` INT NOT NULL DEFAULT 0,
            `unban_time` BIGINT NOT NULL DEFAULT 0,
            `expiration_time` BIGINT NOT NULL DEFAULT 0,
            `logincount` INT UNSIGNED NOT NULL DEFAULT 0,
            `lastlogin` DATETIME DEFAULT NULL,
            `last_ip` VARCHAR(46) NOT NULL DEFAULT '',
            `vip_time` BIGINT NOT NULL DEFAULT 0,
            `old_group` INT UNSIGNED NOT NULL DEFAULT 0,
            `character_slots` TINYINT UNSIGNED NOT NULL DEFAULT 0,
            `pincode` VARCHAR(13) NOT NULL DEFAULT '',
            `pincode_change` BIGINT NOT NULL DEFAULT 0,
            `last_mac` VARCHAR(17) NOT NULL DEFAULT '',
            `last_ip2` VARCHAR(46) NOT NULL DEFAULT '',
            `web_auth_token` VARCHAR(32) NOT NULL DEFAULT '',
            PRIMARY KEY (`account_id`),
            UNIQUE KEY `userid` (`userid`)
        ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci"#,
    )
    .execute(&pool.inner)
    .await
    .expect("accounts-Tabelle erstellen fehlgeschlagen");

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
            `online` TINYINT UNSIGNED NOT NULL DEFAULT 0,
            `sex` VARCHAR(1) NOT NULL DEFAULT 'M',
            PRIMARY KEY (`char_id`),
            KEY `account_id` (`account_id`)
        ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci"#,
    )
    .execute(&pool.inner)
    .await
    .expect("char-Tabelle erstellen fehlgeschlagen");

    let test_userid = "map_integration_user";
    let test_password = "map_test_password_456";

    sqlx::query(
        r#"INSERT INTO `accounts` (`userid`, `user_pass`, `sex`, `email`, `group_id`, `state`)
           VALUES (?, ?, 'M', 'map@test.com', 0, 0)
           ON DUPLICATE KEY UPDATE `user_pass` = VALUES(`user_pass`)"#,
    )
    .bind(test_userid)
    .bind(test_password)
    .execute(&pool.inner)
    .await
    .expect("Test-Account in DB anlegen fehlgeschlagen");

    let account_row = sqlx::query("SELECT `account_id` FROM `accounts` WHERE `userid` = ?")
        .bind(test_userid)
        .fetch_one(&pool.inner)
        .await
        .expect("Test-Account in DB finden fehlgeschlagen");
    let account_id: u32 = account_row.try_get::<u32, _>("account_id").unwrap_or(0);

    let char_name = format!("MapHero_{}", &uuid::Uuid::new_v4().simple().to_string()[..8]);

    // Insert character and get char_id.
    let char_id: u32 = sqlx::query(
        r#"INSERT INTO `char` (`account_id`, `char_num`, `name`, `class`, `base_level`, `job_level`,
           `zeny`, `str`, `agi`, `vit`, `int`, `dex`, `luk`, `max_hp`, `hp`, `max_sp`, `sp`,
           `last_map`, `last_x`, `last_y`, `save_map`, `save_x`, `save_y`, `online`, `sex`)
           VALUES (?, 0, ?, 1, 1, 1, 0, 10, 10, 10, 10, 10, 10, 100, 100, 50, 50,
           'prontera', 150, 100, 'prontera', 150, 100, 0, 'M')"#,
    )
    .bind(account_id as i64)
    .bind(&char_name)
    .execute(&pool.inner)
    .await
    .expect("Test-Charakter in DB anlegen fehlgeschlagen")
    .last_insert_id() as u32;

    // Start Char server (inter-listener on port 6122).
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
    let (_c_c_addr, c_i_addr) = start_char_listeners(
        Arc::clone(&char_state),
        "127.0.0.1:6121".parse().unwrap(),
        "127.0.0.1:6122".parse().unwrap(),
        char_cancel.clone(),
    )
    .await
    .expect("start_char_listeners fehlgeschlagen");

    let char_hmac_key = char_state.hmac_key.clone();
    let map_connect_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), c_i_addr.port());
    register_via_hmac(map_connect_addr, &char_hmac_key).await;

    // Build MapState directly for the test.
    let pool2 = PoolBuilder::new()
        .database_url(&database_url)
        .max_connections(5)
        .max_retry_attempts(3)
        .retry_base_delay(Duration::from_millis(10))
        .sqlx_offline(false)
        .build()
        .await
        .expect("Failed to create map test pool");

    // Verify pool connectivity.
    sqlx::query("SELECT 1")
        .execute(&pool2.inner)
        .await
        .expect("Pool connectivity test failed");

    let character_repo = Arc::new(rathena_db::repositories::CharacterRepository::new(pool2.clone()));

    let hmac_key = std::env::var("HMAC_KEY")
        .ok()
        .and_then(|k| hex::decode(&k).ok())
        .unwrap_or_else(|| [0u8; 32].to_vec());

    // Skill-Registry, Mob-AI und Mob-DB für MapState
    let skill_db = rathena_db::static_db::skill_db::SkillDb::empty();
    let skill_registry = Arc::new(rathena_map::skills::registry::SkillRegistry::from_skill_db(&skill_db));
    let mob_ai = Arc::new(tokio::sync::Mutex::new(rathena_map::mob_ai::MobAiController::new()));
    let mob_db = Arc::new(rathena_db::MobDb::empty());

    let map_state = Arc::new(MapState {
        world: Arc::new(WorldDirectory::new()),
        character_repo,
        inventory_repo: Arc::new(rathena_db::repositories::InventoryRepository::new(pool2.clone())),
        db_pool: Arc::new(pool2.clone()),
        hmac_key,
        map_name: "prontera.gat".to_string(),
        map_id: MapId(1),
        char_inter_port: 6122,
        shutdown: Arc::new(ShutdownCoordinator::new()),
        sessions: Arc::new(RwLock::new(HashMap::new())),
        character_cache: Arc::new(RwLock::new(HashMap::new())),
        npc_scripts: Arc::new(RwLock::new(HashMap::new())),
        skill_registry,
        mob_ai,
        mob_db,
        battle_config: rathena_map::battle_formula::BattleConfig::default(),
        battle_conf_rates: Arc::new(RwLock::new(rathena_common::battle_conf::BattleRates::default())),
        server_status: Arc::new(tokio::sync::RwLock::new(rathena_common::server_mode::ServerStatus {
            mode: rathena_common::server_mode::ServerMode::PreRenewal,
            active_maps: 0,
            active_mobs: 0,
            active_skills: 0,
            active_npcs: 0,
        })),
        broadcast_tx: Arc::new(tokio::sync::broadcast::channel(64).0),
        kick_tx: Arc::new(tokio::sync::broadcast::channel(64).0),
        storage_repo: Arc::new(rathena_db::repositories::StorageRepository::new(pool2.clone())),
        player_manager: Arc::new(PlayerManager::default()),
        regs: Arc::new(RegsManager::default()),
        guild_controller: Arc::new(GuildController::default()),
        party_controller: Arc::new(PartyController::default()),
        instance_manager: Arc::new(InstanceManager::default()),
        quest_controller: Arc::new(QuestController::default()),
        marketplace_controller: Arc::new(tokio::sync::Mutex::new(
            rathena_map::marketplace::MarketplaceController::new(),
        )),
        mail_repo: Arc::new(rathena_db::repositories::MailRepository::new(pool2.clone())),
        rate_limiter: Arc::new(RateLimiter::default()),
        warp_entries: Arc::new(RwLock::new(HashMap::new())),
    });

    // Register map.
    let map_config = MapConfig {
        map_id: MapId(1),
        name: "prontera.gat".to_string(),
        width: 100,
        height: 100,
        cell_size: 16,
        pvp: false,
        save_point: false,
    };
    map_state.world.register_map(map_config).await;

    let map_cancel = CancellationToken::new();
    let map_addr = start_map_server(
        Arc::clone(&map_state),
        "127.0.0.1:0".parse().unwrap(),
        map_cancel.clone(),
    )
    .await
    .expect("start_map_server fehlgeschlagen");

    info!("Map server listening on {}", map_addr);

    // Connect TCP client to map server.
    let mut stream = timeout(Duration::from_secs(TIMEOUT_SECS), TokioTcpStream::connect(map_addr))
        .await
        .unwrap_or_else(|_| panic!("Timeout: Verbindung zu Map-Server {map_addr} fehlgeschlagen"))
        .unwrap_or_else(|_| panic!("Verbindung zu Map-Server {map_addr} fehlgeschlagen"));

    let mut decoder = PacketDecoder::new();
    let _encoder = PacketEncoder::new();

    // --- CZ_ENTER2 (0x0436, Fixed 23) ---
    // Packet format: [PacketID: u16][Body: 21 bytes] — NO length field for fixed packets.
    let mut enter_body = BytesMut::new();
    enter_body.put_slice(&account_id.to_le_bytes()); // aid
    enter_body.put_slice(&char_id.to_le_bytes()); // gid
    enter_body.put_slice(&0i32.to_le_bytes()); // auth_code
    enter_body.put_slice(&[0u8; 4]); // padding
    enter_body.put_slice(&0u32.to_le_bytes()); // client_time
    enter_body.put_u8(0); // sex
    let mut enter_wire = BytesMut::with_capacity(2 + enter_body.len());
    enter_wire.put_slice(&CZ_ENTER2.to_le_bytes());
    enter_wire.extend_from_slice(&enter_body.freeze());

    stream
        .write_all(&enter_wire)
        .await
        .expect("CZ_ENTER2 senden fehlgeschlagen");

    // Read ZC_AID + ZC_ACCEPT_ENTER (two fixed packets back-to-back).
    // Use S2C decoder for server->client packets. Read from stream until packet available.
    let aid_frame = read_next_s2c_packet(&mut stream, &mut decoder).await;
    assert_eq!(
        aid_frame.packet_id, ZC_AID,
        "Expected ZC_AID (0x0283), got 0x{:04X}",
        aid_frame.packet_id
    );
    assert_eq!(
        aid_frame.body.len(),
        4,
        "ZC_AID body should be 4 bytes (Fixed(6) total = 2 ID + 4 body), was {}",
        aid_frame.body.len()
    );

    let accept_frame = read_next_s2c_packet(&mut stream, &mut decoder).await;
    assert_eq!(
        accept_frame.packet_id, ZC_ACCEPT_ENTER,
        "Expected ZC_ACCEPT_ENTER (0x0073), got 0x{:04X}",
        accept_frame.packet_id
    );

    // --- CZ_NOTIFY_ACTORINIT (0x007D, Fixed 2) ---
    // Packet format: [PacketID: u16] — no body, no length field.
    let mut init_wire = BytesMut::with_capacity(2);
    init_wire.put_slice(&CZ_NOTIFY_ACTORINIT.to_le_bytes());
    stream
        .write_all(&init_wire)
        .await
        .expect("CZ_NOTIFY_ACTORINIT senden fehlgeschlagen");

    // --- CZ_REQUEST_MOVE (0x0085, Fixed 10) ---
    // Packet format: [PacketID: u16][Body: 8 bytes] — no length field.
    let mut move_body = BytesMut::new();
    move_body.put_slice(&150u16.to_le_bytes()); // dest_x
    move_body.put_slice(&100u16.to_le_bytes()); // dest_y
    move_body.put_slice(&[0u8; 4]); // padding
    let mut move_wire = BytesMut::with_capacity(2 + move_body.len());
    move_wire.put_slice(&CZ_REQUEST_MOVE.to_le_bytes());
    move_wire.extend_from_slice(&move_body.freeze());

    stream
        .write_all(&move_wire)
        .await
        .expect("CZ_REQUEST_MOVE senden fehlgeschlagen");

    // Read ZC_NOTIFY_MOVE.
    let move_frame = read_next_s2c_packet(&mut stream, &mut decoder).await;
    assert_eq!(
        move_frame.packet_id, ZC_NOTIFY_MOVE,
        "Erwartetes ZC_NOTIFY_MOVE (0x0086)"
    );

    info!("Map integration test: CZ_ENTER2 -> ZC_AID + ZC_ACCEPT_ENTER -> CZ_NOTIFY_ACTORINIT -> CZ_REQUEST_MOVE -> ZC_NOTIFY_MOVE OK");

    // Cleanup.
    map_cancel.cancel();
    char_cancel.cancel();
    let _ = sqlx::query("DELETE FROM `char` WHERE `account_id` = ?")
        .bind(account_id as i64)
        .execute(&pool.inner)
        .await;
    let _ = sqlx::query("DELETE FROM `accounts` WHERE `userid` = ?")
        .bind(test_userid)
        .execute(&pool.inner)
        .await;
    pool.shutdown().await;
    pool2.shutdown().await;
}
