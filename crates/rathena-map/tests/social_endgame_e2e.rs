//! E2E-Integrationstest: Quest, Achievement, Attendance, Battleground über TCP + MariaDB.
//! Erfordert DATABASE_URL (MariaDB auf Port 3306). Scheitert hart bei Fehlern (kein #[ignore]!).
//!
//! Test-Flow:
//!  1. Map-Server auf zufälligem lokalen Port (127.0.0.1:0) starten -> keine Port-Kollision
//!  2. TCP-Client verbindet, CZ_ENTER2 -> ZC_AID + ZC_ACCEPT_ENTER
//!  3. Quest: CZ_QUEST_STATUS_REQ -> ZC_ALL_QUEST_LIST3 empfängt
//!  4. Battleground: CZ_BATTLE_FIELD_LIST -> ZC_BATTLE_FIELD_LIST
//!  5. Battleground: CZ_JOIN_BATTLE_FIELD -> ZC_JOIN_BATTLE_FIELD (success)
//!  6. Battleground: CZ_CANCEL_BATTLE_FIELD -> ZC_CANCEL_BATTLE_FIELD
//!  7. Battleground: CZ_REQ_BATTLE_STATE_MONITOR -> ZC_ACK_BATTLE_STATE_MONITOR
//!  8. Achievement: CZ_REQ_ACH_REWARD -> ZC_REQ_ACH_REWARD_ACK
//!  9. Attendance: CZ_CHECK_ATTENDANCE -> ZC_ACK_CHECK_ATTENDANCE
//!  10. Mob-Kill: CZ_USE_SKILL auf Test-Mob (Poring) -> server ruft
//!      update_quest_kill_counter + update_achievement_kill_counter
//!  11. MariaDB: quest.count1 / achievement.count1 hochgezählt

use bytes::{BufMut, BytesMut};
use rathena_common::{EntityId, GridCoord, MapId};
use rathena_db::{
    repositories::{CharacterRepository, NewCharacter},
    PoolBuilder,
};
use rathena_map::{map_actor::MapActor, mob_ai::MobData, server::start_map_server, test_helpers::for_test};
use rathena_protocol::codec::{PacketDecoder, PacketEncoder, PacketFrame};
use sqlx::{query, Row};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_util::sync::CancellationToken;

// === Packet-IDs (verifiziert gegen vendor/rodecomp-ref/PacketId.h) ===
const CZ_ENTER2: u16 = 0x0436;
const CZ_USE_SKILL: u16 = 0x0113;

const ZC_AID: u16 = 0x0283;
const ZC_ACCEPT_ENTER: u16 = 0x0073;
const ZC_USESKILL_ACK: u16 = 0x013E;

const CZ_QUEST_STATUS_REQ: u16 = 0x0BF3;
const ZC_ALL_QUEST_LIST3: u16 = 0x09F8;

const CZ_REQ_ACH_REWARD: u16 = 0x0A25;
const ZC_REQ_ACH_REWARD_ACK: u16 = 0x0A26;

const CZ_CHECK_ATTENDANCE: u16 = 0x0AEF;
const ZC_ACK_CHECK_ATTENDANCE: u16 = 0x0AF0;

const CZ_BATTLE_FIELD_LIST: u16 = 0x07EA;
const ZC_BATTLE_FIELD_LIST: u16 = 0x07EB;
const CZ_JOIN_BATTLE_FIELD: u16 = 0x07EC;
const ZC_JOIN_BATTLE_FIELD: u16 = 0x07ED;
const CZ_CANCEL_BATTLE_FIELD: u16 = 0x07EE;
const ZC_CANCEL_BATTLE_FIELD: u16 = 0x07EF;
const CZ_REQ_BATTLE_STATE_MONITOR: u16 = 0x07F0;
const ZC_ACK_BATTLE_STATE_MONITOR: u16 = 0x07F1;

// Mob-Kill via CZ_USE_SKILL: nicht registrierte Skill-ID -> Fallback-Schaden (9999) tötet den Mob
const SKILL_ID_REGISTERED: u16 = 62; // KN_BOWLINGBASH — in skill_db.yml registriert
const TEST_MOB_ENTITY: u32 = 5_000;
const TEST_MOB_ID: u32 = 1_002; // Poring
const TEST_QUEST_ID: u32 = 7;
const TEST_ACHIEVEMENT_ID: u32 = 7;

fn build_cz_enter2_body(aid: u32, gid: u32) -> Vec<u8> {
    let mut body = BytesMut::new();
    body.put_slice(&aid.to_le_bytes());
    body.put_slice(&gid.to_le_bytes());
    body.put_slice(&[0u8; 13]);
    body.freeze().to_vec()
}

/// Liest einen S2C-Frame (wartet bei Bedarf auf Daten).
/// Gibt `None` zurück, wenn innerhalb des Timeouts kein vollständiges Frame empfangen wurde.
async fn read_one_s2c(
    stream: &mut TcpStream,
    decoder: &mut PacketDecoder,
) -> Result<Option<PacketFrame>, Box<dyn std::error::Error + Send + Sync>> {
    loop {
        if let Ok(Some(frame)) = decoder.decode_next_s2c() {
            return Ok(Some(frame));
        }
        let mut buf = [0u8; 4096];
        match tokio::time::timeout(Duration::from_secs(1), stream.read(&mut buf)).await {
            Ok(Ok(n)) => {
                if n == 0 {
                    return Err("Verbindung vom Server geschlossen".into());
                }
                decoder.feed(&buf[..n]).map_err(|e| e.to_string())?;
            }
            Ok(Err(e)) => return Err(e.to_string().into()),
            Err(_) => return Ok(None), // Timeout: kein weiteres Paket verfügbar
        }
    }
}

/// Liest alle S2C-Frames, die zu einer Client-Anfrage gehören (inkl. TCP-Split/Coalescing).
async fn read_s2c_frames(
    stream: &mut TcpStream,
    decoder: &mut PacketDecoder,
) -> Result<Vec<PacketFrame>, Box<dyn std::error::Error + Send + Sync>> {
    let mut frames = Vec::new();
    let mut buf = [0u8; 4096];

    // Erstes Frame abwarten (kurzer Timeout, damit der Test nicht hängen bleibt,
    // falls der Server keine oder eine unvollständige Antwort sendet).
    match tokio::time::timeout(Duration::from_secs(3), read_one_s2c(stream, decoder)).await {
        Ok(Ok(Some(frame))) => frames.push(frame),
        Ok(Ok(None)) => return Ok(frames), // Timeout: kein erstes Frame
        Ok(Err(e)) => return Err(e),
        Err(_) => return Ok(frames), // Äußerer Timeout: kein erstes Frame innerhalb 3s
    }

    // Zusätzliche Frames sammeln, die kurz darauf eintreffen.
    let mut idle_until = Instant::now() + Duration::from_millis(150);
    while Instant::now() < idle_until {
        match decoder.decode_next_s2c() {
            Ok(Some(f)) => {
                frames.push(f);
                idle_until = Instant::now() + Duration::from_millis(150);
            }
            Ok(None) => {
                match tokio::time::timeout(Duration::from_millis(30), stream.read(&mut buf)).await {
                    Ok(Ok(n)) => {
                        if n > 0 {
                            decoder.feed(&buf[..n]).map_err(|e| e.to_string())?;
                            idle_until = Instant::now() + Duration::from_millis(150);
                        }
                    }
                    Ok(Err(e)) => return Err(e.to_string().into()),
                    Err(_) => break, // Timeout: keine weiteren Daten mehr
                }
            }
            Err(e) => return Err(e.to_string().into()),
        }
    }
    Ok(frames)
}

/// Gibt `true`, wenn unter den Frames eines mit `packet_id` vorkommt.
fn has_frame(frames: &[PacketFrame], packet_id: u16) -> bool {
    frames.iter().any(|f| f.packet_id == packet_id)
}

/// Sendet einen C2S-Request (Framing erfolgt über die C2S-Packet-Registry).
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

/// Sendet C2S und sammelt alle dazugehörigen S2C-Frames. Panics, wenn die
/// erwartete Antwort-ID nicht erscheint.
async fn send_and_collect(
    stream: &mut TcpStream,
    encoder: &PacketEncoder,
    decoder: &mut PacketDecoder,
    packet_id: u16,
    body: &[u8],
    expected_id: u16,
) -> Vec<PacketFrame> {
    send_c2s(stream, encoder, packet_id, body)
        .await
        .expect("C2S-Paket senden fehlgeschlagen");
    let frames = read_s2c_frames(stream, decoder)
        .await
        .expect("S2C-Antwort auf C2S-Paket fehlt");
    assert!(
        has_frame(&frames, expected_id),
        "Erwartetes S2C 0x{:04X} nicht erhalten, empfangen: {:?}",
        expected_id,
        frames.iter().map(|f| f.packet_id).collect::<Vec<u16>>()
    );
    frames
}

#[tokio::test]
async fn social_endgame_e2e() {
    dotenvy::dotenv().ok();
    let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL must be set for E2E test");

    let pool = Arc::new(
        PoolBuilder::new()
            .database_url(&database_url)
            .max_connections(5)
            .max_retry_attempts(3)
            .sqlx_offline(false)
            .build()
            .await
            .expect("Failed to create test pool"),
    );

    // ---------------- Test-Charakter in MariaDB anlegen ----------------
    let test_aid: u32 = 888_888;
    let char_repo = Arc::new(CharacterRepository::new((*pool).clone()));
    let character = {
        let unique_name = format!(
            "TestSocial_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("SystemTime")
                .as_millis()
                % 1_000_000
        );
        let new_char = NewCharacter {
            account_id: test_aid,
            char_num: 0,
            name: unique_name.clone(),
            class: 1,
            base_level: 50,
            job_level: 10,
            base_exp: 0,
            job_exp: 0,
            zeny: 10000,
            str: 50,
            agi: 50,
            vit: 50,
            int: 50,
            dex: 50,
            luk: 50,
            pow: 0,
            sta: 0,
            wis: 0,
            spl: 0,
            con: 0,
            crt: 0,
            max_hp: 1000,
            hp: 1000,
            max_sp: 500,
            sp: 500,
            max_ap: 0,
            ap: 0,
            status_point: 0,
            skill_point: 0,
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
            last_x: 53,
            last_y: 111,
            last_instanceid: 0,
            save_map: "prontera".to_string(),
            save_x: 53,
            save_y: 111,
            partner_id: 0,
            online: 0,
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
            last_login: Some(0),
            title_id: 0,
            show_equip: 0,
            inventory_slots: 100,
            body_direction: 0,
            disable_call: 0,
            disable_partyinvite: 0,
            disable_showcostumes: 0,
        };
        let inserted_id = char_repo.insert(&new_char).await.expect("Failed to insert test char");
        char_repo
            .find_by_id(inserted_id)
            .await
            .expect("DB query failed")
            .expect("Char not found after insert")
    };
    let test_char_id: u32 = character.char_id;

    // Quest- und Achievement-Row voranlegen, damit der Mob-Tod messbare
    // Kill-Counter-Nebenwirkungen in der DB erzeugt (PK: char_id + quest_id / id).
    query(
        "INSERT INTO `quest` (`char_id`, `quest_id`, `state`, `time`, `count1`, `count2`, `count3`)
         VALUES (?, ?, '0', 0, 0, 0, 0)
         ON DUPLICATE KEY UPDATE `count1` = 0",
    )
    .bind(test_char_id.cast_signed())
    .bind(TEST_QUEST_ID.cast_signed())
    .execute(pool.pool())
    .await
    .expect("Quest Pre-Insert fehlgeschlagen");

    query(
        "INSERT INTO `achievement` (`char_id`, `id`, `count1`, `count2`, `count3`, `count4`, `count5`,
             `count6`, `count7`, `count8`, `count9`, `count10`)
         VALUES (?, ?, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0)
         ON DUPLICATE KEY UPDATE `count1` = 0",
    )
    .bind(test_char_id.cast_signed())
    .bind(TEST_ACHIEVEMENT_ID.cast_signed())
    .execute(pool.pool())
    .await
    .expect("Achievement Pre-Insert fehlgeschlagen");

    // ---------------- MapState + Map-Server (zufälliger lokaler Port 127.0.0.1:0) ----------------
    let state = for_test(Arc::clone(&pool));
    let bind_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0);
    let shutdown = CancellationToken::new();
    let actual_addr = start_map_server(Arc::clone(&state), bind_addr, shutdown.clone())
        .await
        .expect("Map server start failed");

    // Kurze Wartezeit für Server-Initialisierung
    tokio::time::sleep(Duration::from_millis(500)).await;

    // Test-Mob (Poring, 50 HP) auf der Server-Map spawnen
    {
        let world = Arc::clone(&state.world);
        let mob_ai = Arc::clone(&state.mob_ai);
        let map = world.get_map(MapId(1)).await.expect("Map prontera nicht gefunden");
        let mut poring = MapActor::new_mob(EntityId(TEST_MOB_ENTITY), MapId(1), "Poring".to_string());
        poring.set_position(GridCoord::new(100, 100));
        map.add_actor(poring).await;
        {
            let mut guard = mob_ai.lock().await;
            guard.register_mob(MobData::new(
                EntityId(TEST_MOB_ENTITY),
                TEST_MOB_ID,
                MapId(1),
                GridCoord::new(100, 100),
                1, // 1 HP — ein registrierter Skill-Treffer tötet den Mob
            ));
        }
    }

    // ---------------- TCP-Client verbindet ----------------
    let mut stream = TcpStream::connect(actual_addr)
        .await
        .expect("TCP connect to map server failed");
    let mut decoder = PacketDecoder::new();
    let encoder = PacketEncoder::new();

    // === 1. CZ_ENTER2 ====================================================
    let enter2_body = build_cz_enter2_body(test_aid, character.char_id);
    let frames = send_and_collect(&mut stream, &encoder, &mut decoder, CZ_ENTER2, &enter2_body, ZC_AID).await;
    assert!(
        has_frame(&frames, ZC_ACCEPT_ENTER),
        "ZC_ACCEPT_ENTER erwartet nach CZ_ENTER2"
    );

    // === 2. Quest: CZ_QUEST_STATUS_REQ ===================================
    send_and_collect(
        &mut stream,
        &encoder,
        &mut decoder,
        CZ_QUEST_STATUS_REQ,
        &[0u8, 0u8],
        ZC_ALL_QUEST_LIST3,
    )
    .await;

    // === 3. Battleground: CZ_BATTLE_FIELD_LIST ===========================
    send_and_collect(
        &mut stream,
        &encoder,
        &mut decoder,
        CZ_BATTLE_FIELD_LIST,
        &[],
        ZC_BATTLE_FIELD_LIST,
    )
    .await;

    // === 4. Battleground: CZ_JOIN_BATTLE_FIELD ============================
    // Body: [2B bg_id][4B char_id] (Registry Fixed(8) = 6 Byte Body)
    let mut bg_join_body = Vec::new();
    bg_join_body.extend_from_slice(&1u16.to_le_bytes());
    bg_join_body.extend_from_slice(&character.char_id.to_le_bytes());
    let join_frames = send_and_collect(
        &mut stream,
        &encoder,
        &mut decoder,
        CZ_JOIN_BATTLE_FIELD,
        &bg_join_body,
        ZC_JOIN_BATTLE_FIELD,
    )
    .await;
    let join_body = join_frames
        .iter()
        .find(|f| f.packet_id == ZC_JOIN_BATTLE_FIELD)
        .map(|f| &f.body)
        .expect("ZC_JOIN_BATTLE_FIELD Frame");
    assert_eq!(
        join_body.len(),
        8,
        "ZC_JOIN_BATTLE_FIELD muss 8 Byte Body haben (Fixed(10) minus 2B ID)"
    );
    assert_eq!(join_body.first().copied(), Some(1), "BG-Join sollte erfolgreich sein");

    // === 5. Battleground: CZ_CANCEL_BATTLE_FIELD ==========================
    let cancel_frames = send_and_collect(
        &mut stream,
        &encoder,
        &mut decoder,
        CZ_CANCEL_BATTLE_FIELD,
        &[0u8; 4],
        ZC_CANCEL_BATTLE_FIELD,
    )
    .await;
    let cancel_body = cancel_frames
        .iter()
        .find(|f| f.packet_id == ZC_CANCEL_BATTLE_FIELD)
        .map(|f| &f.body)
        .expect("ZC_CANCEL_BATTLE_FIELD Frame");
    assert_eq!(
        cancel_body.len(),
        6,
        "ZC_CANCEL_BATTLE_FIELD muss 6 Byte Body haben (Fixed(8) minus 2B ID)"
    );
    assert_eq!(
        cancel_body.first().copied(),
        Some(1),
        "BG-Cancel sollte erfolgreich sein"
    );

    // === 6. Battleground: CZ_REQ_BATTLE_STATE_MONITOR ======================
    let monitor_frames = send_and_collect(
        &mut stream,
        &encoder,
        &mut decoder,
        CZ_REQ_BATTLE_STATE_MONITOR,
        &[0u8; 4],
        ZC_ACK_BATTLE_STATE_MONITOR,
    )
    .await;
    let monitor_body = monitor_frames
        .iter()
        .find(|f| f.packet_id == ZC_ACK_BATTLE_STATE_MONITOR)
        .map(|f| &f.body)
        .expect("ZC_ACK_BATTLE_STATE_MONITOR Frame");
    assert_eq!(
        monitor_body.len(),
        16,
        "ZC_ACK_BATTLE_STATE_MONITOR muss 16 Byte Body haben (Fixed(18) minus 2B ID)"
    );

    // === 7. Achievement: CZ_REQ_ACH_REWARD =================================
    // Body: [4B achievement_id] (Registry Fixed 6 = 2B ID + 4 body)
    let ach_reward_body: [u8; 4] = [1, 0, 0, 0]; // achievement_id = 1
    send_and_collect(
        &mut stream,
        &encoder,
        &mut decoder,
        CZ_REQ_ACH_REWARD,
        &ach_reward_body,
        ZC_REQ_ACH_REWARD_ACK,
    )
    .await;

    // === 8. Attendance: CZ_CHECK_ATTENDANCE ================================
    send_and_collect(
        &mut stream,
        &encoder,
        &mut decoder,
        CZ_CHECK_ATTENDANCE,
        &[],
        ZC_ACK_CHECK_ATTENDANCE,
    )
    .await;

    // === 9. Mob-Kill: CZ_USE_SKILL (registrierte Skill -> ZC_USESKILL_ACK) =====
    // Body: [2B skill_id][2B level][4B target_id][15B Padding] (Registry Fixed 25 = 23 Body-Byte)
    let mut kill_body = Vec::with_capacity(23);
    kill_body.extend_from_slice(&SKILL_ID_REGISTERED.to_le_bytes()); // skill_id
    kill_body.extend_from_slice(&1u16.to_le_bytes()); // level
    kill_body.extend_from_slice(&TEST_MOB_ENTITY.to_le_bytes()); // target_id
    kill_body.extend_from_slice(&[0u8; 15]); // Padding auf 23 Body-Byte (Registry Fixed 25)
    send_and_collect(
        &mut stream,
        &encoder,
        &mut decoder,
        CZ_USE_SKILL,
        &kill_body,
        ZC_USESKILL_ACK,
    )
    .await;

    // === 10. MariaDB: Quest/Achievement Kill-Counter hochgezählt? ==========
    let quest_row = query("SELECT `count1` FROM `quest` WHERE `char_id` = ? AND `quest_id` = ?")
        .bind(test_char_id.cast_signed())
        .bind(TEST_QUEST_ID.cast_signed())
        .fetch_one(pool.pool())
        .await
        .expect("Quest kill counter query failed");
    let quest_raw: u32 = quest_row.get("count1");
    let quest_kills: u16 = u16::try_from(quest_raw).expect("quest count1 in u16 range");
    assert_eq!(quest_kills, 1, "Quest-Kill-Counter muss nach Mob-Tod hochgezählt sein");

    let ach_row = query("SELECT `count1` FROM `achievement` WHERE `char_id` = ? AND `id` = ?")
        .bind(test_char_id.cast_signed())
        .bind(TEST_ACHIEVEMENT_ID.cast_signed())
        .fetch_one(pool.pool())
        .await
        .expect("Achievement kill counter query failed");
    let ach_raw: u32 = ach_row.get("count1");
    let ach_kills: u16 = u16::try_from(ach_raw).expect("achievement count1 in u16 range");
    assert_eq!(
        ach_kills, 1,
        "Achievement-Kill-Counter muss nach Mob-Tod hochgezählt sein"
    );

    // ---------------- Shutdown ----------------
    shutdown.cancel();
    tokio::time::sleep(Duration::from_millis(300)).await;

    drop(stream);
}
