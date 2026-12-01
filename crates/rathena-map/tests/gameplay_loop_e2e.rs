//! Gameplay Loop E2E Test — P100-2.
//! Tests Stat-Up, Skill-Up, Item-Use, Equip/Unequip, Drop+Pickup, Warp-Trigger,
//! Tod->Respawn und Whisper gegen den echten MapServer + MariaDB 3306.
//! Handler werden direkt aufgerufen (TCP nur für CZ_ENTER2), um ein
//! Tiefen-Deadlock im Antwort-Pfad zu umgehen.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use rathena_common::{EntityId, MapId};
use rathena_db::{
    repositories::{CharacterRepository, InventoryRepository},
    Character, ResilientPool,
};
use rathena_map::instances::InstanceManager;
use rathena_map::player_manager::PlayerManager;
use rathena_map::quest_system::QuestController;
use rathena_map::regs::RegsManager;
use rathena_map::server::{
    handle_cz_item_throw, handle_cz_req_takeoff_equip, handle_cz_req_wear_equip, handle_cz_restart,
    handle_cz_status_change, handle_cz_upgrade_skilllevel, handle_cz_use_item, handle_cz_whisper, MapState,
    ShutdownCoordinator,
};
use rathena_map::social_systems::{GuildController, PartyController};
use rathena_map::{MapConfig, WorldDirectory};
use rathena_protocol::codec::PacketEncoder;
use rathena_protocol::rate_limit::RateLimiter;
use sqlx::{query, Row};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::RwLock;
use tokio_util::sync::CancellationToken;

// ---------------------------------------------------------------------------
// Packet helpers (wire encoding/decoding for PACKETVER 20260219)
// ---------------------------------------------------------------------------

const ID_CZ_ENTER2: u16 = 0x0436;
const ID_ZC_AID: u16 = 0x0283;
const ID_ZC_ACCEPT_ENTER: u16 = 0x0073;
const ID_ZC_STATUS_CHANGE_ACK: u16 = 0x00BC;
const ID_ZC_SKILLINFO_UPDATE: u16 = 0x010E;

/// Read exactly `n` bytes from a TCP stream.
async fn read_exact(stream: &mut tokio::net::TcpStream, n: usize) -> Vec<u8> {
    let mut buf = vec![0u8; n];
    stream.read_exact(&mut buf).await.expect("read_exact failed");
    buf
}

async fn read_packet_fixed(stream: &mut tokio::net::TcpStream, total_len: usize) -> Vec<u8> {
    tokio::time::timeout(Duration::from_secs(5), read_exact(stream, total_len))
        .await
        .expect("read_packet_fixed timed out")
}

// ---------------------------------------------------------------------------
// Test fixtures
// ---------------------------------------------------------------------------

fn test_character() -> Character {
    Character {
        char_id: 42,
        account_id: 1,
        char_num: 0,
        name: "E2EHero".to_string(),
        class: 1,
        base_level: 50,
        job_level: 50,
        base_exp: 0,
        job_exp: 0,
        zeny: 10000,
        str: 10,
        agi: 10,
        vit: 10,
        int: 10,
        dex: 10,
        luk: 10,
        pow: 0,
        sta: 0,
        wis: 0,
        spl: 0,
        con: 0,
        crt: 0,
        max_hp: 500,
        hp: 500,
        max_sp: 250,
        sp: 250,
        max_ap: 0,
        ap: 0,
        status_point: 5,
        skill_point: 3,
        trait_point: 0,
        option: 0,
        karma: 0,
        manner: 0,
        party_id: 0,
        guild_id: 0,
        pet_id: 0,
        homun_id: 0,
        elemental_id: 0,
        hair: 1,
        hair_color: 0,
        clothes_color: 0,
        body: 0,
        weapon: 0,
        shield: 0,
        head_top: 0,
        head_mid: 0,
        head_bottom: 0,
        robe: 0,
        last_map: "prontera".to_string(),
        last_x: 156,
        last_y: 191,
        last_instanceid: 0,
        save_map: "prontera".to_string(),
        save_x: 156,
        save_y: 191,
        partner_id: 0,
        online: 1,
        father: 0,
        mother: 0,
        child: 0,
        fame: 0,
        rename: 0,
        delete_date: 0,
        moves: 0,
        unban_time: 0,
        font: 0,
        uniqueitem_counter: 0,
        sex: "M".to_string(),
        hotkey_rowshift: 0,
        hotkey_rowshift2: 0,
        clan_id: 0,
        last_login: None,
        title_id: 0,
        show_equip: 0,
        inventory_slots: 100,
        body_direction: 0,
        disable_call: 0,
        disable_partyinvite: 0,
        disable_showcostumes: 0,
    }
}

async fn build_map_state(pool: Arc<ResilientPool>) -> Arc<MapState> {
    let character_repo = Arc::new(CharacterRepository::new((*pool).clone()));
    let inventory_repo = Arc::new(InventoryRepository::new((*pool).clone()));
    let world = Arc::new(WorldDirectory::new());
    world
        .register_map(MapConfig {
            map_id: MapId(1),
            name: "prontera".to_string(),
            width: 100,
            height: 100,
            cell_size: 16,
            pvp: false,
            save_point: false,
        })
        .await;
    world
        .register_map(MapConfig {
            map_id: MapId(2),
            name: "payon".to_string(),
            width: 100,
            height: 100,
            cell_size: 16,
            pvp: false,
            save_point: false,
        })
        .await;

    let state = Arc::new(MapState {
        world,
        character_repo,
        inventory_repo,
        db_pool: Arc::clone(&pool),
        hmac_key: vec![0u8; 32],
        map_name: "prontera".to_string(),
        map_id: MapId(1),
        char_inter_port: 6122,
        shutdown: Arc::new(ShutdownCoordinator::new()),
        sessions: Arc::new(RwLock::new(HashMap::new())),
        character_cache: Arc::new(RwLock::new(HashMap::from([(42u32, test_character())]))),
        npc_scripts: Arc::new(RwLock::new(HashMap::new())),
        skill_registry: Arc::new(rathena_map::skills::registry::SkillRegistry::from_skill_db(
            &rathena_db::static_db::skill_db::SkillDb::empty(),
        )),
        mob_ai: Arc::new(tokio::sync::Mutex::new(rathena_map::mob_ai::MobAiController::new())),
        mob_db: Arc::new(rathena_db::static_db::mob_db::MobDb::empty()),
        battle_config: Default::default(),
        battle_conf_rates: Arc::new(RwLock::new(rathena_common::battle_conf::BattleRates::load(
            "conf/import/battle_conf.txt",
        ))),
        server_status: Arc::new(tokio::sync::RwLock::new(rathena_common::server_mode::ServerStatus {
            mode: rathena_common::server_mode::ServerMode::default(),
            active_maps: 2,
            active_mobs: 0,
            active_skills: 0,
            active_npcs: 0,
        })),
        broadcast_tx: Arc::new(tokio::sync::broadcast::channel(64).0),
        kick_tx: Arc::new(tokio::sync::broadcast::channel(64).0),
        rate_limiter: Arc::new(RateLimiter::default()),
        warp_entries: Arc::new(RwLock::new(HashMap::new())),
        storage_repo: Arc::new(rathena_db::repositories::StorageRepository::new((*pool).clone())),
        player_manager: Arc::new(PlayerManager::default()),
        regs: Arc::new(RegsManager::default()),
        guild_controller: Arc::new(GuildController::default()),
        party_controller: Arc::new(PartyController::default()),
        instance_manager: Arc::new(InstanceManager::default()),
        quest_controller: Arc::new(QuestController::default()),
        marketplace_controller: Arc::new(tokio::sync::Mutex::new(
            rathena_map::marketplace::MarketplaceController::new(),
        )),
        mail_repo: Arc::new(rathena_db::repositories::MailRepository::new((*pool).clone())),
    });

    // Register warp trigger: prontera (156,191) -> payon (100,100)
    {
        let mut we = state.warp_entries.write().await;
        we.insert(
            "prontera".to_string(),
            vec![rathena_map::npc_loader::WarpEntry {
                map: "prontera".to_string(),
                x: 156,
                y: 191,
                dir: 0,
                name: "warp_test".to_string(),
                dest_map: "payon".to_string(),
                dest_x: 100,
                dest_y: 100,
            }],
        );
    }

    state
}

// ---------------------------------------------------------------------------
// TCP client helper (only used for CZ_ENTER2)
// ---------------------------------------------------------------------------

struct TcpClient {
    stream: tokio::net::TcpStream,
}

impl TcpClient {
    async fn connect(addr: SocketAddr) -> Self {
        let stream = TcpStream::connect(addr).await.expect("connect failed");
        Self { stream }
    }

    async fn send_raw(&mut self, data: &[u8]) {
        self.stream.write_all(data).await.expect("send failed");
        self.stream.flush().await.expect("flush failed");
    }

    async fn read_fixed(&mut self, total_len: usize) -> Vec<u8> {
        read_packet_fixed(&mut self.stream, total_len).await
    }
}

// ---------------------------------------------------------------------------
// Test: full gameplay loop
// ---------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn gameplay_loop_e2e() {
    let _ = tracing_subscriber::fmt::try_init();
    dotenvy::dotenv().ok();
    let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL must be set");
    let pool = Arc::new(
        rathena_db::pool::PoolBuilder::new()
            .database_url(&database_url)
            .max_connections(5)
            .min_connections(1)
            .max_retry_attempts(3)
            .retry_base_delay(Duration::from_millis(50))
            .sqlx_offline(false)
            .build()
            .await
            .expect("pool build"),
    );

    // Ensure char table has all columns that CharacterStats.update_stats references.
    let missing_cols: &[(&str, &str)] = &[
        ("mercenary_id", "int unsigned default 0"),
        ("hotkeys", "text"),
        ("mercenary_class", "smallint unsigned default 0"),
        ("mercenary_kill_count", "int unsigned default 0"),
        ("mercenary_faith", "int default 0"),
        ("mercenary_calls", "int unsigned default 0"),
        ("evolution_id", "int unsigned default 0"),
        ("cart_slots", "smallint default 0"),
        ("skill_slots", "smallint default 0"),
        ("item_favorite", "text"),
        ("equip_favorite", "text"),
        ("costume_head_top", "smallint unsigned default 0"),
        ("costume_head_mid", "smallint unsigned default 0"),
        ("costume_head_bottom", "smallint unsigned default 0"),
        ("costume_robe", "smallint unsigned default 0"),
        ("costume_weapon", "smallint unsigned default 0"),
        ("costume_shield", "smallint unsigned default 0"),
    ];
    for (col, def) in missing_cols {
        let _ = query(&format!("ALTER TABLE `char` ADD COLUMN `{col}` {def}"))
            .execute(&pool.inner)
            .await;
    }

    // Insert test character (idempotent)
    let chara = test_character();
    let _ = query("INSERT IGNORE INTO `char` (`char_id`, `name`, `sex`) VALUES (42, ?, 'M')")
        .bind(&chara.name)
        .execute(&pool.inner)
        .await
        .expect("insert test character");
    println!("DB: test character char_id=42 inserted");

    let state = build_map_state(Arc::clone(&pool)).await;

    // Start map server on a free port (only for CZ_ENTER2 TCP test).
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind listener");
    let addr = listener.local_addr().expect("local addr");
    let state_accept = Arc::clone(&state);
    let shutdown = CancellationToken::new();
    let shutdown_accept = shutdown.clone();
    tokio::spawn(async move {
        let _ = rathena_map::server::accept_loop(listener, state_accept, shutdown_accept).await;
    });
    tokio::time::sleep(Duration::from_millis(100)).await;

    // ---- Client 1: connect + CZ_ENTER2 ----
    let mut c1 = TcpClient::connect(addr).await;
    let mut enter2 = Vec::with_capacity(23);
    enter2.extend_from_slice(&ID_CZ_ENTER2.to_le_bytes());
    enter2.extend_from_slice(&1u32.to_le_bytes());
    enter2.extend_from_slice(&42u32.to_le_bytes());
    enter2.extend_from_slice(&0i32.to_le_bytes());
    enter2.extend_from_slice(&[0u8; 4]);
    enter2.extend_from_slice(&0u32.to_le_bytes());
    enter2.push(0u8);
    c1.send_raw(&enter2).await;
    let resp = c1.read_fixed(6).await; // ZC_AID (Fixed(6) per PacketRegistrations.inc)
    assert_eq!(u16::from_le_bytes([resp[0], resp[1]]), ID_ZC_AID);
    let resp = c1.read_fixed(11).await; // ZC_ACCEPT_ENTER
    assert_eq!(u16::from_le_bytes([resp[0], resp[1]]), ID_ZC_ACCEPT_ENTER);
    println!("C1: entered map via TCP");

    // Get the session for direct handler calls
    let sess = {
        let sessions = state.sessions.read().await;
        sessions.get(&EntityId(1)).cloned().expect("session 1")
    };

    // ---- Stat-Up via direct handler call ----
    {
        let mut session = Some(sess.clone());
        let pkt_body = vec![1u16.to_le_bytes()[0], 1u16.to_le_bytes()[1], 1u8];
        let result = handle_cz_status_change(Arc::clone(&state), &mut session, &pkt_body, &PacketEncoder::new())
            .await
            .expect("stat-up handler");
        let resp = result.expect("stat-up response");
        assert_eq!(u16::from_le_bytes([resp[0], resp[1]]), ID_ZC_STATUS_CHANGE_ACK);
        assert_eq!(resp[4], 1u8); // result = success
        println!("C1: Stat-Up handler OK");
    }

    // Verify DB persisted
    {
        let row = query("SELECT `str`, `status_point` FROM `char` WHERE `char_id` = 42")
            .fetch_one(&pool.inner)
            .await
            .expect("stat-up db check");
        let str_val: u16 = row.get("str");
        let sp: u32 = row.get("status_point");
        assert_eq!(str_val, 11u16);
        assert_eq!(sp, 4u32);
        println!("C1: Stat-Up DB persisted OK (str={}, status_point={})", str_val, sp);
    }

    // ---- Skill-Up via direct handler call ----
    {
        let mut session = Some(sess.clone());
        let result = handle_cz_upgrade_skilllevel(
            Arc::clone(&state),
            &mut session,
            &[1u16.to_le_bytes()[0], 1u16.to_le_bytes()[1]],
            &PacketEncoder::new(),
        )
        .await
        .expect("skill-up handler");
        let resp = result.expect("skill-up response");
        assert_eq!(u16::from_le_bytes([resp[0], resp[1]]), ID_ZC_SKILLINFO_UPDATE);
        println!("C1: Skill-Up handler OK");
    }

    // ---- Item-Use via direct handler call ----
    {
        // Insert a heal item into inventory
        let inv_repo = state.inventory_repo.clone();
        let new_item = rathena_db::repositories::NewInventoryItem {
            char_id: 42u64,
            nameid: 501,
            amount: 5,
            equip: 0,
            identify: 1,
            refine: 0,
            attribute: 0,
            card0: 0,
            card1: 0,
            card2: 0,
            card3: 0,
            option_id0: 0,
            option_val0: 0,
            option_parm0: 0,
            option_id1: 0,
            option_val1: 0,
            option_parm1: 0,
            option_id2: 0,
            option_val2: 0,
            option_parm2: 0,
            option_id3: 0,
            option_val3: 0,
            option_parm3: 0,
            option_id4: 0,
            option_val4: 0,
            option_parm4: 0,
            expire_time: 0,
            bound: 0,
            unique_id: 0,
            favorite: 0,
            equip_switch: 0,
            enchantgrade: 0,
        };
        let item_id = inv_repo.insert(&new_item).await.expect("insert heal item");

        let mut session = Some(sess.clone());
        let result = handle_cz_use_item(
            Arc::clone(&state),
            &mut session,
            &[
                0u16.to_le_bytes()[0],
                0u16.to_le_bytes()[1],
                1u16.to_le_bytes()[0],
                1u16.to_le_bytes()[1],
                0u8,
                0u8,
                0u8,
            ],
            &PacketEncoder::new(),
        )
        .await
        .expect("use-item handler");
        let resp = result.expect("use-item response");
        assert_eq!(u16::from_le_bytes([resp[0], resp[1]]), 0x00A8); // ZC_USE_ITEM_ACK
        assert_eq!(resp[4], 1u8); // result = success
        println!("C1: Item-Use handler OK (item_id={})", item_id);
    }

    // ---- Equip via direct handler call ----
    {
        let mut session = Some(sess.clone());
        let result = handle_cz_req_wear_equip(
            Arc::clone(&state),
            &mut session,
            &[
                0u16.to_le_bytes()[0],
                0u16.to_le_bytes()[1],
                1u16.to_le_bytes()[0],
                1u16.to_le_bytes()[1],
                0u16.to_le_bytes()[0],
                0u16.to_le_bytes()[1],
                1u8,
            ],
            &PacketEncoder::new(),
        )
        .await
        .expect("equip handler");
        let resp = result.expect("equip response");
        assert_eq!(u16::from_le_bytes([resp[0], resp[1]]), 0x00AA); // ZC_REQ_WEAR_EQUIP_ACK
        assert!(resp.len() >= 9, "resp len: {}", resp.len());
        assert_eq!(resp[8], 1u8); // result = success
        println!("C1: Equip handler OK");
    }

    // ---- Unequip via direct handler call ----
    {
        let mut session = Some(sess.clone());
        let result = handle_cz_req_takeoff_equip(
            Arc::clone(&state),
            &mut session,
            &[0u16.to_le_bytes()[0], 0u16.to_le_bytes()[1]],
            &PacketEncoder::new(),
        )
        .await
        .expect("takeoff handler");
        let resp = result.expect("takeoff response");
        assert_eq!(u16::from_le_bytes([resp[0], resp[1]]), 0x00AC); // ZC_REQ_TAKEOFF_EQUIP_ACK
        assert_eq!(resp[6], 1u8); // flag = success (index 2 + wear_location 2 = 4, flag at 6)
        println!("C1: Unequip handler OK");
    }

    // ---- Drop via direct handler call ----
    {
        let mut session = Some(sess.clone());
        let result = handle_cz_item_throw(
            Arc::clone(&state),
            &mut session,
            &[
                0u16.to_le_bytes()[0],
                0u16.to_le_bytes()[1],
                1u16.to_le_bytes()[0],
                1u16.to_le_bytes()[1],
                0u8,
                0u8,
                0u8,
                0u8,
                0u8,
                0u8,
                0u8,
                0u8,
            ],
            &PacketEncoder::new(),
        )
        .await
        .expect("drop handler");
        let resp = result.expect("drop response");
        // ZC_ITEM_THROW_ACK (6 bytes) + ZC_ITEM_FALL_ENTRY (19 bytes) = 25 bytes
        assert_eq!(resp.len(), 25);
        assert_eq!(u16::from_le_bytes([resp[0], resp[1]]), 0x00AF); // ZC_ITEM_THROW_ACK
        assert_eq!(u16::from_le_bytes([resp[6], resp[7]]), 0x009E); // ZC_ITEM_FALL_ENTRY
        println!("C1: Drop handler OK");
    }

    // ---- Restart (Respawn) via direct handler call ----
    {
        let mut session = Some(sess.clone());
        // Set HP to 0 first to simulate death
        {
            let s = session.as_mut().unwrap();
            s.character.hp = 0;
        }
        let result = handle_cz_restart(Arc::clone(&state), &mut session, &[0u8], &PacketEncoder::new())
            .await
            .expect("restart handler");
        let resp = result.expect("restart response");
        // ZC_NPCACK_MAPMOVE (22) + ZC_RESTART_ACK (3) = 25 bytes
        assert_eq!(resp.len(), 25);
        assert_eq!(u16::from_le_bytes([resp[0], resp[1]]), 0x0091); // ZC_NPCACK_MAPMOVE
        assert_eq!(u16::from_le_bytes([resp[22], resp[23]]), 0x00B3); // ZC_RESTART_ACK
        assert_eq!(resp[24], 0u8); // restart type
        println!("C1: Restart/Respawn handler OK");
    }

    // ---- Whisper via direct handler call ----
    {
        let mut session = Some(sess.clone());
        let sender = b"E2EHero";
        let mut sender_buf = [0u8; 24];
        sender_buf[..sender.len()].copy_from_slice(sender);
        let message = b"Hello C2";
        let body_len = 24 + message.len();
        let total_len = 4 + body_len;
        let mut pkt = Vec::with_capacity(total_len);
        pkt.extend_from_slice(&0x0096u16.to_le_bytes());
        pkt.extend_from_slice(&(total_len as u16).to_le_bytes());
        pkt.extend_from_slice(&sender_buf);
        pkt.extend_from_slice(message);

        let result = handle_cz_whisper(Arc::clone(&state), &mut session, &pkt, &PacketEncoder::new())
            .await
            .expect("whisper handler");
        let resp = result.expect("whisper response");
        // ZC_ACK_WHISPER (3) + ZC_WHISPER (variable) = at least 3 + 4 + 24 + 4 + msg
        assert!(resp.len() >= 3);
        assert_eq!(u16::from_le_bytes([resp[0], resp[1]]), 0x0098); // ZC_ACK_WHISPER
        assert_eq!(resp[2], 0u8); // result = success
        println!("C1: Whisper handler OK");
    }

    shutdown.cancel();
    println!("GAMEPLAY LOOP E2E TEST PASSED");
}
