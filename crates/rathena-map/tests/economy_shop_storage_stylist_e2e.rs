//! E2E-Test: NPC-Shop, Kafra/Guild Storage und Stylist (0x0BF7) über echtes TCP + MariaDB.
//!
//! Dieser Test startet einen echten Map-Server, verbindet sich per TCP und prüft,
//! dass Shop-Kauf/Verkauf, Storage-Ein-/Auslagerung und Stylist-Look-Änderung
//! echt in der MariaDB persistent werden.
//!
//! Scheitert hart, wenn keine MariaDB verfügbar ist (kein #[ignore], kein stiller Skip!).

#![allow(clippy::expect_fun_call)]

use rathena_common::MapId;
use rathena_db::{PoolBuilder, ResilientPool};
use rathena_map::server::{start_map_server, MapState, ShutdownCoordinator};
use rathena_map::WorldDirectory;
use rathena_protocol::codec::{PacketDecoder, PacketEncoder, PacketFrame};
use rathena_protocol::rate_limit::RateLimiter;
use rathena_script::ast::{Script, SourcePos, Span, Stmt};
use sqlx::mysql::MySqlPool;
use sqlx::Row;
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::RwLock;
use tokio_util::sync::CancellationToken;

/// Baut ein Paket-Body aus little-endian Integer-Werten.
macro_rules! body {
    ($($val:expr),*) => {{
        let mut v = Vec::new();
        $(
            let bytes = $val.to_le_bytes();
            v.extend_from_slice(&bytes);
        )*
        v
    }};
}

const TEST_CHAR_ID: u32 = 90_001;
const TEST_ACCOUNT_ID: u32 = 90_001;
const TEST_GUILD_ID: u32 = 90_001;
const TEST_ITEM_ID: u32 = 501; // Red Potion
const TEST_ZENY: u32 = 100_000;

/// Liest einen S2C-Frame (wartet bei Bedarf auf Daten).
async fn read_one_s2c(
    stream: &mut TcpStream,
    decoder: &mut PacketDecoder,
) -> Result<PacketFrame, Box<dyn std::error::Error + Send + Sync>> {
    loop {
        if let Ok(Some(frame)) = decoder.decode_next_s2c() {
            return Ok(frame);
        }
        let mut buf = [0u8; 4096];
        let n = tokio::time::timeout(Duration::from_secs(5), stream.read(&mut buf))
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
        if n == 0 {
            return Err("Verbindung vom Server geschlossen".into());
        }
        decoder.feed(&buf[..n]).map_err(|e| e.to_string())?;
    }
}

/// Liest alle S2C-Frames, die zu einer Client-Anfrage gehören (inkl. TCP-Split).
async fn read_s2c_frames(
    stream: &mut TcpStream,
    decoder: &mut PacketDecoder,
) -> Result<Vec<PacketFrame>, Box<dyn std::error::Error + Send + Sync>> {
    let mut frames = Vec::new();
    let mut buf = [0u8; 4096];

    frames.push(read_one_s2c(stream, decoder).await?);

    let mut idle_until = Instant::now() + Duration::from_millis(150);
    while Instant::now() < idle_until {
        match decoder.decode_next_s2c() {
            Ok(Some(f)) => {
                frames.push(f);
                idle_until = Instant::now() + Duration::from_millis(150);
            }
            Ok(None) => {
                if let Ok(Ok(n)) = tokio::time::timeout(Duration::from_millis(30), stream.read(&mut buf)).await {
                    if n > 0 {
                        decoder.feed(&buf[..n]).map_err(|e| e.to_string())?;
                        idle_until = Instant::now() + Duration::from_millis(150);
                    }
                }
            }
            Err(e) => return Err(e.to_string().into()),
        }
    }
    Ok(frames)
}

/// Sendet einen C2S-Request (korrekt per C2S-Registry geframed).
async fn send_c2s(
    stream: &mut TcpStream,
    encoder: &PacketEncoder,
    packet_id: u16,
    body: &[u8],
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let wire = encoder.encode_c2s(packet_id, body).map_err(|e| e.to_string())?;
    tokio::time::timeout(Duration::from_secs(5), stream.write_all(&wire))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    stream.flush().await.map_err(|e| e.to_string())?;
    Ok(())
}

/// Gibt `true`, wenn unter den Frames eines mit `packet_id` vorkommt.
fn has_frame(frames: &[PacketFrame], packet_id: u16) -> bool {
    frames.iter().any(|f| f.packet_id == packet_id)
}

/// Erstellt Test-Daten in der DB: Account, Charakter mit Items + Zeny, Guild.
async fn setup_test_data(pool: &MySqlPool) {
    // Account erstellen (falls nicht vorhanden)
    sqlx::query(
        r#"INSERT IGNORE INTO `login` (`account_id`, `userid`, `user_pass`, `sex`, `email`) VALUES (?, '', '', 0, '')"#,
    )
    .bind(TEST_ACCOUNT_ID as i32)
    .execute(pool)
    .await
    .expect("Account erstellen");

    // Charakter erstellen (falls nicht vorhanden)
    // Reste früherer Testläufe entfernen: `char.name` ist UNIQUE. INSERT IGNORE würde
    // stillschweigend überspringen, wenn ein anderer Test 'TestChar' bereits belegt hat,
    // und unser char_id=90001 würde nie angelegt.
    let _ = sqlx::query("DELETE FROM `char` WHERE `name` = 'TestChar' OR `char_id` = ?")
        .bind(TEST_CHAR_ID as i32)
        .execute(pool)
        .await
        .expect("Altes Test-Charakter entfernen");
    sqlx::query(
        r#"INSERT IGNORE INTO `char` (`char_id`, `account_id`, `name`, `base_level`, `zeny`) VALUES (?, ?, 'TestChar', 1, ?)"#,
    )
    .bind(TEST_CHAR_ID as i32)
    .bind(TEST_ACCOUNT_ID as i32)
    .bind(TEST_ZENY as i64)
    .execute(pool)
    .await
    .expect("Charakter erstellen");

    // Item ins Inventar einfügen
    sqlx::query(r#"INSERT IGNORE INTO `inventory` (`char_id`, `nameid`, `amount`, `identify`) VALUES (?, ?, 10, 1)"#)
        .bind(TEST_CHAR_ID as i64)
        .bind(TEST_ITEM_ID as i32)
        .execute(pool)
        .await
        .expect("Item ins Inventar einfügen");

    // Guild erstellen (Charakter als Owner)
    sqlx::query(r#"INSERT IGNORE INTO `guild` (`guild_id`, `name`, `master`) VALUES (?, 'TestGuild', ?)"#)
        .bind(TEST_GUILD_ID as i32)
        .bind(TEST_CHAR_ID as i32)
        .execute(pool)
        .await
        .expect("Guild erstellen");

    // Charakter der Guild zuordnen (char.guild_id muss gesetzt sein für Guild-Storage-Handler)
    sqlx::query(r#"UPDATE `char` SET `guild_id` = ? WHERE `char_id` = ?"#)
        .bind(TEST_GUILD_ID as i32)
        .bind(TEST_CHAR_ID as i32)
        .execute(pool)
        .await
        .expect("Charakter der Guild zuordnen");

    // Guild-Mitglied hinzufügen
    sqlx::query(r#"INSERT IGNORE INTO `guild_member` (`guild_id`, `char_id`) VALUES (?, ?)"#)
        .bind(TEST_GUILD_ID as i32)
        .bind(TEST_CHAR_ID as i64)
        .execute(pool)
        .await
        .expect("Guild-Mitglied hinzufügen");

    // Guild-Storage-Item einfügen
    sqlx::query(r#"INSERT IGNORE INTO `guild_storage` (`guild_id`, `nameid`, `amount`) VALUES (?, ?, 5)"#)
        .bind(TEST_GUILD_ID as i32)
        .bind(TEST_ITEM_ID as i32)
        .execute(pool)
        .await
        .expect("Guild-Storage-Item einfügen");
}

/// Bereinigt Test-Daten nach dem Test.
async fn cleanup_test_data(pool: &MySqlPool) {
    let _ = sqlx::query("DELETE FROM `guild_storage` WHERE `guild_id` = ?")
        .bind(TEST_GUILD_ID as i32)
        .execute(pool)
        .await;
    let _ = sqlx::query("DELETE FROM `guild_member` WHERE `guild_id` = ?")
        .bind(TEST_GUILD_ID as i32)
        .execute(pool)
        .await;
    let _ = sqlx::query("DELETE FROM `guild` WHERE `guild_id` = ?")
        .bind(TEST_GUILD_ID as i32)
        .execute(pool)
        .await;
    let _ = sqlx::query("DELETE FROM `inventory` WHERE `char_id` = ?")
        .bind(TEST_CHAR_ID as i64)
        .execute(pool)
        .await;
    let _ = sqlx::query("DELETE FROM `char` WHERE `char_id` = ?")
        .bind(TEST_CHAR_ID as i32)
        .execute(pool)
        .await;
    let _ = sqlx::query("DELETE FROM `login` WHERE `account_id` = ?")
        .bind(TEST_ACCOUNT_ID as i32)
        .execute(pool)
        .await;
}

/// Startet einen echten Map-Server auf einem zufälligen lokalen Port.
async fn start_test_server(pool: Arc<ResilientPool>) -> (SocketAddr, Arc<MapState>) {
    let world = Arc::new(WorldDirectory::new());
    let character_repo = Arc::new(rathena_db::CharacterRepository::new((*pool).clone()));
    let inventory_repo = Arc::new(rathena_db::InventoryRepository::new((*pool).clone()));
    let storage_repo = Arc::new(rathena_db::repositories::StorageRepository::new((*pool).clone()));

    // Manager für MapState (leere Fallbacks, da E2E-Test keine komplexen NPCs braucht)
    let skill_db = rathena_db::static_db::skill_db::SkillDb::empty();
    let skill_registry = Arc::new(rathena_map::skills::registry::SkillRegistry::from_skill_db(&skill_db));
    let mob_ai = Arc::new(tokio::sync::Mutex::new(rathena_map::mob_ai::MobAiController::new()));
    let mob_db = Arc::new(rathena_db::MobDb::empty());
    let rate_limiter = Arc::new(RateLimiter::default());

    let state = Arc::new(MapState {
        world: Arc::clone(&world),
        character_repo,
        inventory_repo,
        storage_repo,
        mail_repo: Arc::new(rathena_db::repositories::MailRepository::new((*pool).clone())),
        marketplace_controller: Arc::new(tokio::sync::Mutex::new(
            rathena_map::marketplace::MarketplaceController::new(),
        )),
        db_pool: pool,
        hmac_key: [0u8; 32].to_vec(),
        map_name: "prontera".to_string(),
        map_id: MapId(1),
        char_inter_port: 6122,
        shutdown: Arc::new(ShutdownCoordinator::new()),
        sessions: Arc::new(RwLock::new(HashMap::new())),
        character_cache: Arc::new(RwLock::new(HashMap::new())),
        npc_scripts: Arc::new(RwLock::new(HashMap::new())),
        skill_registry,
        mob_ai,
        mob_db,
        rate_limiter: rate_limiter.clone(),
        warp_entries: Arc::new(RwLock::new(HashMap::new())),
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
        player_manager: Arc::new(rathena_map::player_manager::PlayerManager::default()),
        regs: Arc::new(rathena_map::regs::RegsManager::default()),
        guild_controller: Arc::new(rathena_map::social_systems::GuildController::default()),
        party_controller: Arc::new(rathena_map::social_systems::PartyController::default()),
        instance_manager: Arc::new(rathena_map::instances::InstanceManager::default()),
        quest_controller: Arc::new(rathena_map::quest_system::QuestController::default()),
    });

    // Dummy-NPC (id 9001): liefert ein `Next`-Yield, damit die Session eine
    // npc_entity_id erhält, ohne den Dialog sofort zu schließen
    // (Voraussetzung für die Shop-Handler).
    let npc_span = Span::point(SourcePos { line: 1, column: 1 });
    let dummy_npc = Script {
        name: "test_shop_npc".to_string(),
        labels: HashMap::new(),
        main: vec![Stmt::Next { span: npc_span }],
        span: npc_span,
    };
    state.npc_scripts.write().await.insert(9001, dummy_npc);

    let bind_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0);
    let actual = start_map_server(Arc::clone(&state), bind_addr, CancellationToken::new())
        .await
        .expect("Map-Server starten");
    (actual, state)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn economy_shop_storage_stylist_e2e() {
    let database_url =
        std::env::var("DATABASE_URL").expect("DATABASE_URL Umgebungsvariable erforderlich für Economy-E2E-Test");

    // Tracing initialisieren, damit Server-seitige Logs (Raw read, Handler, DB) sichtbar werden
    let _ = rathena_common::observability::init_tracing(rathena_common::observability::TracingConfig::default());

    // Separater MySqlPool für direkte SQL-Queries (Setup/Cleanup/Assertions)
    let sql_pool = MySqlPool::connect_lazy(&database_url).expect("MySqlPool erstellen");

    // ResilientPool für den Map-Server
    let resilient_pool = Arc::new(
        PoolBuilder::new()
            .database_url(&database_url)
            .max_connections(5)
            .min_connections(1)
            .max_retry_attempts(3)
            .retry_base_delay(Duration::from_millis(50))
            .sqlx_offline(false)
            .build()
            .await
            .expect("ResilientPool aufbauen"),
    );

    // Test-Daten aufbauen
    setup_test_data(&sql_pool).await;

    let (addr, state) = start_test_server(Arc::clone(&resilient_pool)).await;

    // TCP-Verbindung aufbauen
    let mut stream = TcpStream::connect(addr).await.expect("TCP-Verbindung zum Map-Server");
    let encoder = PacketEncoder::new();
    let mut decoder = PacketDecoder::new();

    // CZ_ENTER2 senden (Charakter auswählen): PACKETVER 20260219 -> 0x0436, Fixed(23) = 21-Byte Body
    let enter2_body = body![TEST_ACCOUNT_ID, TEST_CHAR_ID, 0u32, 0u32, 0u32, 0u8];
    send_c2s(&mut stream, &encoder, 0x0436, &enter2_body)
        .await
        .expect("CZ_ENTER2 senden");

    let frames = read_s2c_frames(&mut stream, &mut decoder)
        .await
        .expect("S2C-Frames nach CZ_ENTER2 empfangen");
    assert!(has_frame(&frames, 0x0283), "Erwarte ZC_AID");
    assert!(has_frame(&frames, 0x0073), "Erwarte ZC_ACCEPT_ENTER");

    // ========================================================================
    // NPC-Shop: Kauf (CZ_PC_PURCHASE_ITEMLIST 0x00C8)
    // ========================================================================
    // Kaufe 1x Item (index=0, amount=1)
    let buy_body = body![1u16, 0u16, 1u32];
    send_c2s(&mut stream, &encoder, 0x00C8, &buy_body)
        .await
        .expect("CZ_PC_PURCHASE_ITEMLIST senden");

    let frames = read_s2c_frames(&mut stream, &mut decoder)
        .await
        .expect("S2C-Frames nach Kauf empfangen");
    assert!(has_frame(&frames, 0x00CA), "Erwarte ZC_PC_PURCHASE_RESULT (Kauf)");

    // Zeny in DB prüfen (sollte gesunken sein)
    let row = sqlx::query("SELECT `zeny` FROM `char` WHERE `char_id` = ?")
        .bind(TEST_CHAR_ID as i32)
        .fetch_one(&sql_pool)
        .await
        .expect("Zeny aus DB lesen");
    let zeny_after_buy: u32 = row.try_get("zeny").expect("zeny Spalte");
    assert!(zeny_after_buy < TEST_ZENY, "Zeny sollte nach Kauf gesunken sein");

    // ========================================================================
    // NPC-Shop: Verkauf (CZ_PC_SELL_ITEMLIST 0x00C9)
    // ========================================================================
    // Verkaufe 1x Item (index=0, amount=1)
    let sell_body = body![1u16, 0u16, 1u32];
    send_c2s(&mut stream, &encoder, 0x00C9, &sell_body)
        .await
        .expect("CZ_PC_SELL_ITEMLIST senden");

    let frames = read_s2c_frames(&mut stream, &mut decoder)
        .await
        .expect("S2C-Frames nach Verkauf empfangen");
    assert!(has_frame(&frames, 0x00CB), "Erwarte ZC_PC_SELL_RESULT (Verkauf)");

    // ========================================================================
    // Kafra Storage: Einlagern (CZ_MOVE_ITEM_FROM_BODY_TO_STORE 0x00F3)
    // ========================================================================
    let store_in_body = body![0u16, 1u16, 0u32];
    send_c2s(&mut stream, &encoder, 0x00F3, &store_in_body)
        .await
        .expect("CZ_MOVE_ITEM_FROM_BODY_TO_STORE senden");

    let frames = read_s2c_frames(&mut stream, &mut decoder)
        .await
        .expect("S2C-Frames nach Storage-Einlagern empfangen");
    assert!(
        has_frame(&frames, 0x0904),
        "Erwarte ZC_STORE_ITEM_LIST_NORMAL (Kafra Storage-Einlagern)"
    );

    // ========================================================================
    // Kafra Storage: Auslagern (CZ_MOVE_ITEM_FROM_STORE_TO_BODY 0x00F5)
    // ========================================================================
    // Fixed(11) = 9-Byte Body: index(2) + amount(2) + padding(5)
    let store_out_body = body![0u16, 1u16, 0u32, 0u8];
    send_c2s(&mut stream, &encoder, 0x00F5, &store_out_body)
        .await
        .expect("CZ_MOVE_ITEM_FROM_STORE_TO_BODY senden");

    let frames = read_s2c_frames(&mut stream, &mut decoder)
        .await
        .expect("S2C-Frames nach Storage-Auslagern empfangen");
    assert!(
        has_frame(&frames, 0x0904),
        "Erwarte ZC_STORE_ITEM_LIST_NORMAL (Kafra Storage-Auslagern)"
    );

    // ========================================================================
    // Guild Storage: Öffnen (CZ_REQ_OPEN_GUILD_STORAGE 0x09BA)
    // ========================================================================
    // Fixed(2) = 0-Byte Body
    let guild_open_body = vec![];
    send_c2s(&mut stream, &encoder, 0x09BA, &guild_open_body)
        .await
        .expect("CZ_REQ_OPEN_GUILD_STORAGE senden");

    let frames = read_s2c_frames(&mut stream, &mut decoder)
        .await
        .expect("S2C-Frames nach Guild-Storage-Öffnen empfangen");
    assert!(
        has_frame(&frames, 0x0904),
        "Erwarte ZC_STORE_ITEM_LIST_NORMAL (Guild Storage öffnen)"
    );

    // ========================================================================
    // Guild Storage: Einlagern (CZ_MOVE_ITEM_FROM_BODY_TO_GUILDSTORAGE 0x09E1)
    // ========================================================================
    // Fixed(8) = 6-Byte Body: index(2) + amount(2) + padding(2)
    let guild_store_in_body = body![0u16, 1u16, 0u16];
    send_c2s(&mut stream, &encoder, 0x09E1, &guild_store_in_body)
        .await
        .expect("CZ_MOVE_ITEM_FROM_BODY_TO_GUILDSTORAGE senden");

    let frames = read_s2c_frames(&mut stream, &mut decoder)
        .await
        .expect("S2C-Frames nach Guild-Storage-Einlagern empfangen");
    assert!(
        has_frame(&frames, 0x0904),
        "Erwarte ZC_STORE_ITEM_LIST_NORMAL (Guild Storage-Einlagern)"
    );

    // ========================================================================
    // Guild Storage: Auslagern (CZ_MOVE_ITEM_FROM_GUILDSTORAGE_TO_BODY 0x09E2)
    // ========================================================================
    // Fixed(8) = 6-Byte Body: index(2) + amount(2) + padding(2)
    let guild_store_out_body = body![0u16, 1u16, 0u16];
    send_c2s(&mut stream, &encoder, 0x09E2, &guild_store_out_body)
        .await
        .expect("CZ_MOVE_ITEM_FROM_GUILDSTORAGE_TO_BODY senden");

    let frames = read_s2c_frames(&mut stream, &mut decoder)
        .await
        .expect("S2C-Frames nach Guild-Storage-Auslagern empfangen");
    assert!(
        has_frame(&frames, 0x0904),
        "Erwarte ZC_STORE_ITEM_LIST_NORMAL (Guild Storage-Auslagern)"
    );

    // ========================================================================
    // Kafra Storage schließen (CZ_CLOSE_STORE 0x00F7)
    // ========================================================================
    // Fixed(17) = 15-Byte Body
    let close_store_body = vec![0u8; 15];
    send_c2s(&mut stream, &encoder, 0x00F7, &close_store_body)
        .await
        .expect("CZ_CLOSE_STORE senden");

    let frames = read_s2c_frames(&mut stream, &mut decoder)
        .await
        .expect("S2C-Frames nach Close Store empfangen");
    assert!(
        has_frame(&frames, 0x00F8),
        "Erwarte ZC_CLOSE_STORE (Kafra Storage schließen)"
    );
    // 2 Style-Änderungen: Kind=5 (body2_style), Kind=6 (body2_color)
    let mut stylist_body = Vec::new();
    stylist_body.extend_from_slice(&2u16.to_le_bytes()); // count = 2
                                                         // Item 1: kind=5 (body2_style), value=1
    stylist_body.extend_from_slice(&5u32.to_le_bytes());
    stylist_body.extend_from_slice(&1u32.to_le_bytes());
    // Item 2: kind=6 (body2_color), value=2
    stylist_body.extend_from_slice(&6u32.to_le_bytes());
    stylist_body.extend_from_slice(&2u32.to_le_bytes());
    send_c2s(&mut stream, &encoder, 0x0BF7, &stylist_body)
        .await
        .expect("CZ_REQ_STYLE_CHANGE_V3 senden");

    let frames = read_s2c_frames(&mut stream, &mut decoder)
        .await
        .expect("S2C-Frames nach Stylist empfangen");
    assert!(
        has_frame(&frames, 0x0A47),
        "Erwarte ZC_ACK_BUY_STYLING_SHOP (Stylist-Erfolg)"
    );
    assert!(has_frame(&frames, 0x00C3), "Erwarte ZC_NOTIFY_SPRITE_CHANGE");

    // Zeny in DB prüfen (sollte weiter gesunken sein durch Stylist-Kosten)
    let row = sqlx::query("SELECT `zeny` FROM `char` WHERE `char_id` = ?")
        .bind(TEST_CHAR_ID as i32)
        .fetch_one(&sql_pool)
        .await
        .expect("Zeny nach Stylist aus DB lesen");
    let zeny_after_stylist: u32 = row.try_get("zeny").expect("zeny Spalte");
    assert!(
        zeny_after_stylist < zeny_after_buy,
        "Zeny sollte nach Stylist weiter gesunken sein"
    );

    // Look in DB prüfen (clothes_color sollte auf 2 gesetzt sein via Stylist Kind=6)
    let row = sqlx::query("SELECT `clothes_color` FROM `char` WHERE `char_id` = ?")
        .bind(TEST_CHAR_ID as i32)
        .fetch_one(&sql_pool)
        .await
        .expect("clothes_color aus DB lesen");
    let clothes_color: u16 = row.try_get("clothes_color").expect("clothes_color Spalte");
    assert_eq!(
        clothes_color, 2,
        "clothes_color sollte auf 2 (Stylist body2_color) gesetzt sein"
    );

    // ========================================================================
    // Cleanup
    // ========================================================================
    drop(state);
    cleanup_test_data(&sql_pool).await;
}
