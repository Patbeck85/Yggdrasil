//! NPC E2E-Test: echter TCP-Map-Server + MariaDB + NPC-Dialog.
//!
//! Durchläuft den kompletten Dialog-Flow und verifiziert die MariaDB-Nebenwirkungen.
//!
//!   CZ_ENTER2 → ZC_AID/ZC_ACCEPT_ENTER → CZ_NOTIFY_ACTORINIT →
//!   CZ_CONTACTNPC → ZC_SAY_DIALOG/ZC_WAIT_DIALOG → CZ_REQ_NEXT_SCRIPT →
//!   ZC_MENU_LIST → CZ_CHOOSE_MENU
//!
//! Danach wird geprüft: Item im `inventory`, neue Position im `char`.
//!
//! Hinweis: Dieser Test benötigt eine laufende MariaDB (DATABASE_URL).

use rathena_common::MapId;
use rathena_db::{CharacterRepository, InventoryRepository, PoolBuilder, ResilientPool};
use rathena_map::instances::InstanceManager;
use rathena_map::player_manager::PlayerManager;
use rathena_map::quest_system::QuestController;
use rathena_map::regs::RegsManager;
use rathena_map::server::{start_map_server, MapState, ShutdownCoordinator};
use rathena_map::social_systems::{GuildController, PartyController};
use rathena_map::WorldDirectory;
use rathena_protocol::codec::{PacketDecoder, PacketEncoder, PacketFrame};
use rathena_protocol::rate_limit::RateLimiter;
use rathena_script::{Lexer, Parser, Script, TopLevel};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::RwLock;
use tokio_util::sync::CancellationToken;

const NPC_ENTITY_ID: u32 = 10_000;
const TEST_CHAR_ID: u64 = 1;
const TEST_ITEM_ID: u32 = 501; // Red Potion

/// Lädt das echte .txt-NPC-Testskript und liefert den geparsten `Script`-Hauptteil.
fn load_test_script() -> Script {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/npc_e2e_test.txt");
    let content = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("NPC-Testskript lesen ({path}): {e}"));
    let lexer = Lexer::new(content.as_str());
    let mut parser = Parser::from_lexer(lexer);
    let tops = parser
        .parse_script()
        .unwrap_or_else(|e| panic!("NPC-Skript parsen: {e}"));
    for top in tops {
        if let TopLevel::Script { script, .. } = top {
            return script;
        }
    }
    panic!("Kein Script-TopLevel im NPC-Testskript gefunden");
}

/// Startet einen echten Map-Server auf einem zufälligen lokalen Port.
async fn start_test_server(db_pool: Arc<ResilientPool>) -> (SocketAddr, Arc<MapState>) {
    let world = Arc::new(WorldDirectory::new());
    let character_repo = Arc::new(CharacterRepository::new((*db_pool).clone()));
    let inventory_repo = Arc::new(InventoryRepository::new((*db_pool).clone()));

    // Skill-Registry und Mob-DB für MapState (leere Fallbacks, da NPC-Test keine Skills/Mobs braucht)
    let skill_db = rathena_db::static_db::skill_db::SkillDb::empty();
    let skill_registry = Arc::new(rathena_map::skills::registry::SkillRegistry::from_skill_db(&skill_db));
    let mob_ai = Arc::new(tokio::sync::Mutex::new(rathena_map::mob_ai::MobAiController::new()));
    let mob_db = Arc::new(rathena_db::MobDb::empty());

    let state = Arc::new(MapState {
        world: Arc::clone(&world),
        character_repo,
        inventory_repo,
        db_pool: Arc::clone(&db_pool),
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
        rate_limiter: Arc::new(RateLimiter::default()),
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
        storage_repo: Arc::new(rathena_db::repositories::StorageRepository::new((*db_pool).clone())),
        player_manager: Arc::new(PlayerManager::default()),
        regs: Arc::new(RegsManager::default()),
        guild_controller: Arc::new(GuildController::default()),
        party_controller: Arc::new(PartyController::default()),
        instance_manager: Arc::new(InstanceManager::default()),
        quest_controller: Arc::new(QuestController::default()),
        marketplace_controller: Arc::new(tokio::sync::Mutex::new(
            rathena_map::marketplace::MarketplaceController::new(),
        )),
        mail_repo: Arc::new(rathena_db::repositories::MailRepository::new((*db_pool).clone())),
    });

    // NPC-Script direkt im State registrieren (Dialog-Lookup über entity_id).
    let script = load_test_script();
    state.npc_scripts.write().await.insert(NPC_ENTITY_ID, script);

    let bind_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0);
    let actual = start_map_server(Arc::clone(&state), bind_addr, CancellationToken::new())
        .await
        .expect("Map-Server starten");
    (actual, state)
}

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

    // Erstes Frame abwarten (nutzt read_one_s2c).
    frames.push(read_one_s2c(stream, decoder).await?);

    // Zusätzliche Frames sammeln, die kurz darauf eintreffen (TCP-Split).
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

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn npc_dialog_e2e() {
    let _ = rathena_common::observability::init_tracing(rathena_common::observability::TracingConfig::default());
    let database_url =
        std::env::var("DATABASE_URL").expect("DATABASE_URL Umgebungsvariable erforderlich für NPC-E2E-Test");

    let pool = Arc::new(
        PoolBuilder::new()
            .database_url(&database_url)
            .max_connections(5)
            .min_connections(1)
            .max_retry_attempts(3)
            .retry_base_delay(Duration::from_millis(50))
            .sqlx_offline(false)
            .build()
            .await
            .expect("DB-Pool aufbauen"),
    );

    // ---------------- Test-Charakter in MariaDB anlegen / sicherstellen ----------------
    sqlx::query("DELETE FROM `char` WHERE `char_id` = 1")
        .execute(&pool.inner)
        .await
        .expect("char aufräumen");
    sqlx::query(
        "INSERT INTO `char` (`char_id`, `account_id`, `name`, `sex`, `last_map`, `last_x`, `last_y`, \
         `save_map`, `save_x`, `save_y`) \
         VALUES (1, 1, 'E2E-Test', 'M', 'prontera', 150, 150, 'prontera', 150, 150)",
    )
    .execute(&pool.inner)
    .await
    .expect("Test-Charakter anlegen");
    sqlx::query("DELETE FROM `inventory` WHERE `char_id` = 1 AND `nameid` = 501")
        .execute(&pool.inner)
        .await
        .expect("inventory aufräumen");

    // ---------------- Map-Server starten ----------------
    let (addr, state) = start_test_server(Arc::clone(&pool)).await;

    // ---------------- TCP-Client verbindet ----------------
    let mut stream = TcpStream::connect(addr).await.expect("Verbindung zum Map-Server");
    let mut decoder = PacketDecoder::new();
    let encoder = PacketEncoder::new();

    // 1. CZ_ENTER2 (0x0436): aid=1, gid=1 -> ZC_AID + ZC_ACCEPT_ENTER
    let mut enter2_body = [0u8; 21];
    enter2_body[0..4].copy_from_slice(&1u32.to_le_bytes()); // aid
    enter2_body[4..8].copy_from_slice(&1u32.to_le_bytes()); // gid (char_id)
    send_c2s(&mut stream, &encoder, 0x0436, &enter2_body)
        .await
        .expect("CZ_ENTER2 senden");

    let frames = read_s2c_frames(&mut stream, &mut decoder)
        .await
        .expect("Antwort auf CZ_ENTER2");
    assert!(has_frame(&frames, 0x0283), "ZC_AID erwartet");
    assert!(has_frame(&frames, 0x0073), "ZC_ACCEPT_ENTER erwartet");

    // 2. CZ_NOTIFY_ACTORINIT (0x007D)
    send_c2s(&mut stream, &encoder, 0x007D, &[])
        .await
        .expect("CZ_NOTIFY_ACTORINIT senden");

    // 3. CZ_CONTACTNPC (0x0090): npc_id = 10000, type = 0 -> ZC_SAY_DIALOG + ZC_WAIT_DIALOG
    let mut contact_body = [0u8; 5];
    contact_body[0..4].copy_from_slice(&NPC_ENTITY_ID.to_le_bytes());
    contact_body[4] = 0;
    send_c2s(&mut stream, &encoder, 0x0090, &contact_body)
        .await
        .expect("CZ_CONTACTNPC senden");

    let frames = read_s2c_frames(&mut stream, &mut decoder)
        .await
        .expect("Antwort auf CZ_CONTACTNPC");
    assert!(has_frame(&frames, 0x00B4), "ZC_SAY_DIALOG erwartet nach CZ_CONTACTNPC");
    assert!(has_frame(&frames, 0x00B5), "ZC_WAIT_DIALOG erwartet (next)");

    // 4. CZ_REQ_NEXT_SCRIPT (0x00B9) -> ZC_MENU_LIST
    let mut next_body = [0u8; 4];
    next_body.copy_from_slice(&0u32.to_le_bytes());
    send_c2s(&mut stream, &encoder, 0x00B9, &next_body)
        .await
        .expect("CZ_REQ_NEXT_SCRIPT senden");

    let frames = read_s2c_frames(&mut stream, &mut decoder)
        .await
        .expect("Antwort auf CZ_REQ_NEXT_SCRIPT");
    assert!(has_frame(&frames, 0x00B7), "ZC_MENU_LIST erwartet");

    // 5. CZ_CHOOSE_MENU (0x00B8): select = 0 (erste Option "Item geben")
    //    Script führt aus: mes, heal, getitem, warp, close2 ->
    //    ZC_SAY_DIALOG + ZC_NPCACK_MAPMOVE + ZC_CLOSE_DIALOG
    let mut choose_body = [0u8; 5];
    choose_body[0..4].copy_from_slice(&NPC_ENTITY_ID.to_le_bytes());
    choose_body[4] = 0;
    send_c2s(&mut stream, &encoder, 0x00B8, &choose_body)
        .await
        .expect("CZ_CHOOSE_MENU senden");

    let frames = read_s2c_frames(&mut stream, &mut decoder)
        .await
        .expect("Antwort auf CZ_CHOOSE_MENU");
    assert!(has_frame(&frames, 0x00B4), "ZC_SAY_DIALOG nach Menu-Wahl erwartet");
    assert!(has_frame(&frames, 0x0091), "ZC_NPCACK_MAPMOVE erwartet (Warp)");
    assert!(has_frame(&frames, 0x00B6), "ZC_CLOSE_DIALOG erwartet");

    // ---------------- MariaDB-Asserts ----------------
    // Item liegt echt im Inventory
    let items = state
        .inventory_repo
        .find_by_char_and_nameid(TEST_CHAR_ID, TEST_ITEM_ID)
        .await
        .expect("Inventory-Lesung");
    assert!(
        items.iter().any(|i| i.amount >= 1),
        "Item {TEST_ITEM_ID} muss im Inventory von char {TEST_CHAR_ID} sein"
    );

    // Neue Warp-Position steht echt in der char-Tabelle
    let character = state
        .character_repo
        .find_by_id(TEST_CHAR_ID)
        .await
        .expect("Char-Lesung")
        .expect("Char {TEST_CHAR_ID} muss existieren");
    assert_eq!(character.last_map, "prontera", "Warp-Ziel-Map");
    assert_eq!(character.last_x, 200, "Warp-X");
    assert_eq!(character.last_y, 100, "Warp-Y");
}
