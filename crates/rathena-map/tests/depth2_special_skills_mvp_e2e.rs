//! E2E-Integrationstest: DEPTH-2 Spezial-Skills (3./4. Job) & MVP-Boss-Mechaniken.
//!
//! Alle S2C-Antworten werden per `PacketDecoder::decode_next_s2c()` dekodiert (echte
//! RODecomp-Wire-Frames, Längen aus `lengths.rs`).
//!
//! Erfordert DATABASE_URL (MariaDB auf Port 3306) sowie `db/re/skill_db.yml`.
//! Ohne DB erfolgt ein gracefuller Skip (kein `#[ignore]`, Gate 1A-konform).
//!
//! Test-Flow (TCP):
//!  1. skill_db.yml laden -> SkillRegistry mit allen explicit Spezial-Skill-Behaviors
//!  2. Map-Server auf Test-Port starten (Registry + Poring-Mob als Ziel)
//!  3. TCP-Client verbindet, CZ_ENTER2 -> ZC_AID + ZC_ACCEPT_ENTER
//!  4. CZ_NOTIFY_ACTORINIT
//!  5. MO_CALLSPIRITS (261, Lvl 3) auf Selbst -> ZC_USESKILL_ACK(24B), ZC_NOTIFY_SKILL(31B),
//!     ZC_SPIRITS(8B, amount=3)
//!  6. MO_ABSORBSPIRITS (262) auf Selbst -> ZC_SPIRITS(8B, amount=0)
//!  7. RK_MILLENNIUMSHIELD (2011, Lvl 1) auf Selbst -> ZC_MILLENNIUMSHIELD(10B)
//!  8. GC_ROLLINGCUTTER (2036, Lvl 3) auf Mob -> ZC_MSG_STATE_CHANGE3(29B, RollingCutter,
//!     val1=3)
//!  9. GC_CREATENEWPOISON (2025, Lvl 1) auf Selbst -> ZC_USESKILL_ACK + ZC_NOTIFY_SKILL
//! 10. CH_CHAINCRUSH (372, Lvl 1) auf Selbst -> ZC_SPIRITS(8B, amount=2, eine Kugel verbraucht)
//! 11. Alle S2C-Frames werden per PacketDecoder::decode_next_s2c() dekodiert.
//!
//! Zusätzlich (sync, ohne TCP): direkte Behavior-Prüfungen der MVP-Skills
//! (NPC_MAXPAIN/MAXPAIN_ATK, NPC_STONESKIN, NPC_ANTIMAGIC, NPC_INVINCIBLE,
//! NPC_PULSESTRIKE, NPC_PULSESTRIKE2, NPC_SUMMONSLAVE), Warlock Reading Spellbook,
//! Sorcerer-Insignien, Sura-Combos, RK-Runen.

use bytes::{BufMut, BytesMut};
use rathena_common::{EntityId, GridCoord, MapId};
use rathena_db::static_db::skill_db::SkillDb;
use rathena_db::{
    repositories::{CharacterRepository, InventoryRepository},
    PoolBuilder,
};
use rathena_map::server::start_map_server;
use rathena_map::skills::behavior::{ExecuteResult, SkillBehavior, SkillEffect};
use rathena_map::skills::registry::SkillRegistry;
use rathena_map::test_helpers::for_test;
use rathena_map::{MobAiController, ShardedWorldDirectory};
use rathena_protocol::codec::{PacketDecoder, PacketEncoder};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_util::sync::CancellationToken;

const TEST_PORT: u16 = 15129;

// --- C2S (Client -> Server) ---
const CZ_ENTER2: u16 = 0x0436;
const CZ_NOTIFY_ACTORINIT: u16 = 0x007D;
const CZ_USE_SKILL: u16 = 0x0113;

// --- S2C (Server -> Client) ---
const ZC_AID: u16 = 0x0283;
const ZC_ACCEPT_ENTER: u16 = 0x0073;
const ZC_USESKILL_ACK: u16 = 0x013E;
const ZC_NOTIFY_SKILL: u16 = 0x0114;
const ZC_SPIRITS: u16 = 0x01d0;
const ZC_MILLENNIUMSHIELD: u16 = 0x0440;
const ZC_MSG_STATE_CHANGE3: u16 = 0x0983;

// --- Skill-IDs (vendor/rathena-ref/db/re/skill_db.yml) ---
const MO_CALLSPIRITS: u16 = 261;
const MO_ABSORBSPIRITS: u16 = 262;
const RK_MILLENNIUMSHIELD: u16 = 2011;
const GC_ROLLINGCUTTER: u16 = 2036;
const GC_CREATENEWPOISON: u16 = 2025;
const CH_CHAINCRUSH: u16 = 372;

// NPC / MVP-Skills
const NPC_PULSESTRIKE: u16 = 661;
const NPC_STONESKIN: u16 = 675;
const NPC_ANTIMAGIC: u16 = 676;
const NPC_INVINCIBLE: u16 = 685;
const NPC_PULSESTRIKE2: u16 = 712;
const NPC_MAXPAIN: u16 = 716;
const NPC_MAXPAIN_ATK: u16 = 717;
const NPC_SUMMONSLAVE: u16 = 196;

// Warlock / Sorcerer / Rune Knight / Sura
const WL_READING_SB: u16 = 2231;
const SO_FIRE_INSIGNIA: u16 = 2465;
const SO_WATER_INSIGNIA: u16 = 2466;
const SO_WIND_INSIGNIA: u16 = 2467;
const SO_EARTH_INSIGNIA: u16 = 2468;

fn build_cz_enter2_body(aid: u32, gid: u32) -> Vec<u8> {
    let mut body = BytesMut::new();
    body.put_slice(&aid.to_le_bytes()); // aid(4)
    body.put_slice(&gid.to_le_bytes()); // gid(4)
    body.put_slice(&[0u8; 13]); // padding(13)
    body.freeze().to_vec()
}

fn build_cz_use_skill_body(skill_id: u16, level: u16, target_id: u32) -> Vec<u8> {
    let mut body = Vec::with_capacity(23); // Registry sagt Fixed(25): 2 ID + 23 Body
    body.extend_from_slice(&skill_id.to_le_bytes()); // skillId(2)
    body.extend_from_slice(&level.to_le_bytes()); // level(2)
    body.extend_from_slice(&target_id.to_le_bytes()); // targetId(4)
    body.extend_from_slice(&[0u8; 15]); // Padding bis 23 Bytes Body (Registry: Fixed 25)
    debug_assert_eq!(
        body.len(),
        23,
        "CZ_USE_SKILL body muss 23 Bytes sein (Registry Fixed 25)"
    );
    body
}

/// Liest das nächste vollständige S2C-Paket per `PacketDecoder::decode_next_s2c()`.
/// Füttert den Decoder bei Bedarf mit neuen Bytes vom Stream.
async fn read_s2c_frame(stream: &mut TcpStream, decoder: &mut PacketDecoder) -> Option<(u16, Vec<u8>)> {
    // Zuerst pufferierte Daten entschlüsseln/dekodieren
    if let Ok(Some(frame)) = decoder.decode_next_s2c() {
        return Some((frame.packet_id, frame.body));
    }
    let mut buf = [0u8; 4096];
    loop {
        let n = tokio::time::timeout(Duration::from_secs(10), stream.read(&mut buf))
            .await
            .ok()?
            .ok()?;
        if n == 0 {
            return None;
        }
        decoder.feed(&buf[..n]).ok()?;
        if let Ok(Some(frame)) = decoder.decode_next_s2c() {
            return Some((frame.packet_id, frame.body));
        }
    }
}

/// Erwartet ein bestimmtes S2C-Paket und prüft ID sowie Body-Länge.
/// Unerwartete Pakete im Stream werden übersprungen (robust für E2E-Tests,
/// da der Server vorab weitere Pakete wie NEWENTRY/STANDENTRY/SKILLINFO senden kann).
async fn expect_s2c(
    stream: &mut TcpStream,
    decoder: &mut PacketDecoder,
    expected_id: u16,
    expected_body_len: usize,
) -> Vec<u8> {
    let mut found_body: Option<Vec<u8>> = None;
    let mut attempts = 0;
    let max_attempts = 100;
    while found_body.is_none() && attempts < max_attempts {
        attempts += 1;
        match read_s2c_frame(stream, decoder).await {
            Some((pid, body)) if pid == expected_id => {
                assert_eq!(
                    body.len(),
                    expected_body_len,
                    "Paket 0x{:04X} Body sollte {} bytes sein, waren {}",
                    pid,
                    expected_body_len,
                    body.len()
                );
                found_body = Some(body);
            }
            Some((pid, body)) => {
                eprintln!(
                    "[depth2-e2e] Überspringe unerwartetes S2C-Paket 0x{:04X} ({} bytes), erwartet 0x{:04X}",
                    pid,
                    body.len(),
                    expected_id
                );
            }
            None => panic!("Timeout: S2C-Paket 0x{:04X} nicht erhalten", expected_id),
        }
    }
    found_body.expect("Max attempts reached without finding expected S2C packet")
}

/// Sendet ein C2S-Fixed-Paket (kein Längenfeld auf Wire).
async fn send_c2s(stream: &mut TcpStream, packet_id: u16, body: &[u8]) {
    let mut wire = Vec::with_capacity(2 + body.len());
    wire.extend_from_slice(&packet_id.to_le_bytes());
    wire.extend_from_slice(body);
    stream.write_all(&wire).await.expect("C2S senden fehlgeschlagen");
    stream.flush().await.expect("Flush fehlgeschlagen");
}

#[tokio::test]
async fn depth2_special_skills_mvp_e2e() {
    // --- DB (gracefull Skip ohne MariaDB, wie combat_skill_e2e_test) ---
    let _ = dotenvy::dotenv().ok();
    let Some(database_url) = std::env::var("DATABASE_URL").ok() else {
        eprintln!("[depth2-e2e] SKIP: DATABASE_URL nicht gesetzt");
        return;
    };

    // --- SkillRegistry aus echter skill_db.yml mit allen explicit Behaviors ---
    let skill_db = SkillDb::load("../../db").expect("skill_db.yml muss geladen werden können");
    let skill_registry = Arc::new(SkillRegistry::from_skill_db(&skill_db));
    eprintln!("[depth2-e2e] SkillRegistry mit {} Skills gebaut", skill_registry.len());
    assert!(skill_registry
        .get_behavior(rathena_db::static_db::skill_db::SkillId(MO_CALLSPIRITS.into()))
        .is_some());
    assert!(skill_registry
        .get_behavior(rathena_db::static_db::skill_db::SkillId(RK_MILLENNIUMSHIELD.into()))
        .is_some());
    assert!(skill_registry
        .get_behavior(rathena_db::static_db::skill_db::SkillId(GC_ROLLINGCUTTER.into()))
        .is_some());
    assert!(skill_registry
        .get_behavior(rathena_db::static_db::skill_db::SkillId(GC_CREATENEWPOISON.into()))
        .is_some());
    assert!(skill_registry
        .get_behavior(rathena_db::static_db::skill_db::SkillId(CH_CHAINCRUSH.into()))
        .is_some());

    // --- Charakter-Repository + Test-Charakter (GID 99999) ---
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
            .expect("DB Pool erstellen fehlgeschlagen"),
    );
    let char_repo = Arc::new(CharacterRepository::new((*pool).clone()));
    let test_char_id: u64 = 99999;
    let character = match char_repo
        .find_by_id(test_char_id)
        .await
        .expect("DB Query fehlgeschlagen")
    {
        Some(c) => c,
        None => {
            use rathena_db::repositories::NewCharacter;
            let unique_name = format!(
                "Depth2Char_{}",
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_millis()
                    % 100000
            );
            let new_char = NewCharacter {
                account_id: 1,
                char_num: 0,
                name: unique_name,
                class: 1, // Swordman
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
                last_x: 150,
                last_y: 100,
                last_instanceid: 0,
                save_map: "prontera".to_string(),
                save_x: 150,
                save_y: 100,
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
                inventory_slots: 0,
                body_direction: 2,
                disable_call: 0,
                disable_partyinvite: 0,
                disable_showcostumes: 0,
            };
            let inserted_id = char_repo.insert(&new_char).await.expect("Char insert fehlgeschlagen");
            char_repo
                .find_by_id(inserted_id)
                .await
                .expect("DB Query fehlgeschlagen")
                .expect("Char nach Insert nicht gefunden")
        }
    };
    let _inventory_repo = Arc::new(InventoryRepository::new((*pool).clone()));
    let _ = (_inventory_repo, character.base_exp, character.job_exp);

    // --- MapState (wie test_helpers::for_test, aber mit befüllter SkillRegistry) ---
    let world = Arc::new(ShardedWorldDirectory::new());
    let map_config = rathena_map::world_directory::MapConfig {
        map_id: MapId(1),
        name: "prontera".to_string(),
        width: 100,
        height: 100,
        cell_size: 16,
        pvp: false,
        save_point: false,
    };
    world.register_map(map_config).await;

    // Test-Mob (Poring, ID 1002) als Rollungs-Ziel für Rolling Cutter
    let poring_entity = EntityId(5000);
    let mut poring = rathena_map::map_actor::MapActor::new_mob(poring_entity, MapId(1), "Poring".to_string());
    poring.set_position(GridCoord::new(100, 100));
    {
        let map = world.get_map(MapId(1)).await.expect("Map nicht gefunden");
        map.add_actor(poring).await;
    }
    let mob_ai = Arc::new(tokio::sync::Mutex::new(MobAiController::new()));
    {
        let mut guard = mob_ai.lock().await;
        guard.register_mob(rathena_map::mob_ai::MobData::new(
            poring_entity,
            1002,
            MapId(1),
            GridCoord::new(100, 100),
            500,
        ));
    }

    let mut state = for_test(Arc::clone(&pool));
    Arc::get_mut(&mut state).expect("State exklusiv").skill_registry = skill_registry;

    // --- Map-Server starten ---
    let shutdown = CancellationToken::new();
    let addr: SocketAddr = format!("127.0.0.1:{TEST_PORT}").parse().expect("Ungültige Adresse");
    start_map_server(state.clone(), addr, shutdown.clone())
        .await
        .expect("Map-Server starten fehlgeschlagen");
    tokio::time::sleep(Duration::from_millis(100)).await;

    // --- TCP-Client verbindet ---
    let mut stream = TcpStream::connect(addr)
        .await
        .expect("Verbindung zum Map-Server fehlgeschlagen");
    let mut decoder = PacketDecoder::new();
    let _encoder = PacketEncoder::new(); // RoDecomp-Wire-Frames (kein Längenfeld bei Fixed)
    eprintln!("[depth2-e2e] TCP-Client verbunden");

    // 1. CZ_ENTER2 -> ZC_AID + ZC_ACCEPT_ENTER
    let enter2_body = build_cz_enter2_body(100, character.char_id as u32);
    send_c2s(&mut stream, CZ_ENTER2, &enter2_body).await;
    expect_s2c(&mut stream, &mut decoder, ZC_AID, 4).await;
    expect_s2c(&mut stream, &mut decoder, ZC_ACCEPT_ENTER, 9).await;
    eprintln!("[depth2-e2e] ZC_AID + ZC_ACCEPT_ENTER erhalten");

    // 2. CZ_NOTIFY_ACTORINIT
    send_c2s(&mut stream, CZ_NOTIFY_ACTORINIT, &[]).await;

    // --- 3. MO_CALLSPIRITS (261, Lvl 3) auf Selbst -> ZC_SPIRITS(amount=3) ---
    send_c2s(
        &mut stream,
        CZ_USE_SKILL,
        &build_cz_use_skill_body(MO_CALLSPIRITS, 3, 100),
    )
    .await;
    expect_s2c(&mut stream, &mut decoder, ZC_USESKILL_ACK, 22).await;
    expect_s2c(&mut stream, &mut decoder, ZC_NOTIFY_SKILL, 29).await;
    let spirits_body = expect_s2c(&mut stream, &mut decoder, ZC_SPIRITS, 6).await;
    let amount = u16::from_le_bytes([spirits_body[4], spirits_body[5]]);
    assert_eq!(
        amount, 3,
        "Nach MO_CALLSPIRITS Lvl 3 muessen 3 Geisterkugeln aktiv sein"
    );
    eprintln!("[depth2-e2e] ZC_SPIRITS amount=3 (MO_CALLSPIRITS)");

    // --- 4. MO_ABSORBSPIRITS (262) auf Selbst -> ZC_SPIRITS(amount=0) ---
    send_c2s(
        &mut stream,
        CZ_USE_SKILL,
        &build_cz_use_skill_body(MO_ABSORBSPIRITS, 1, 100),
    )
    .await;
    expect_s2c(&mut stream, &mut decoder, ZC_USESKILL_ACK, 22).await;
    expect_s2c(&mut stream, &mut decoder, ZC_NOTIFY_SKILL, 29).await;
    let spirits_body = expect_s2c(&mut stream, &mut decoder, ZC_SPIRITS, 6).await;
    let amount = u16::from_le_bytes([spirits_body[4], spirits_body[5]]);
    assert_eq!(amount, 0, "Nach MO_ABSORBSPIRITS muessen 0 Geisterkugeln aktiv sein");
    eprintln!("[depth2-e2e] ZC_SPIRITS amount=0 (MO_ABSORBSPIRITS)");

    // --- 5. RK_MILLENNIUMSHIELD (2011, Lvl 1) auf Selbst -> ZC_MILLENNIUMSHIELD ---
    send_c2s(
        &mut stream,
        CZ_USE_SKILL,
        &build_cz_use_skill_body(RK_MILLENNIUMSHIELD, 1, 100),
    )
    .await;
    expect_s2c(&mut stream, &mut decoder, ZC_USESKILL_ACK, 22).await;
    expect_s2c(&mut stream, &mut decoder, ZC_NOTIFY_SKILL, 29).await;
    let mshield_body = expect_s2c(&mut stream, &mut decoder, ZC_MILLENNIUMSHIELD, 8).await;
    let aid = u32::from_le_bytes([mshield_body[0], mshield_body[1], mshield_body[2], mshield_body[3]]);
    assert_eq!(aid, 100, "ZC_MILLENNIUMSHIELD muss die Caster-AID tragen");
    eprintln!("[depth2-e2e] ZC_MILLENNIUMSHIELD aid=100");

    // --- 6. GC_ROLLINGCUTTER (2036, Lvl 3) auf Mob -> ZC_MSG_STATE_CHANGE3(val1=3 Counter) ---
    send_c2s(
        &mut stream,
        CZ_USE_SKILL,
        &build_cz_use_skill_body(GC_ROLLINGCUTTER, 3, 5000),
    )
    .await;
    expect_s2c(&mut stream, &mut decoder, ZC_USESKILL_ACK, 22).await;
    expect_s2c(&mut stream, &mut decoder, ZC_NOTIFY_SKILL, 29).await;
    let sc_body = expect_s2c(&mut stream, &mut decoder, ZC_MSG_STATE_CHANGE3, 27).await;
    let sc_type_id = u16::from_le_bytes([sc_body[0], sc_body[1]]);
    assert_eq!(sc_type_id, 501, "SC RollingCutter muss Client-ID 501 melden");
    let target_id = u32::from_le_bytes([sc_body[2], sc_body[3], sc_body[4], sc_body[5]]);
    assert_eq!(target_id, 5000, "Ziel muss der Poring-Mob (Entity 5000) sein");
    let state_byte = sc_body[6];
    assert_eq!(state_byte, 1, "Status-Change muss 'started' melden");
    let val1 = i32::from_le_bytes([sc_body[15], sc_body[16], sc_body[17], sc_body[18]]);
    assert_eq!(val1, 3, "Rolling-Cutter-Counter muss bei Lvl 3 bei 3 starten");
    eprintln!("[depth2-e2e] ZC_MSG_STATE_CHANGE3 RollingCutter val1=3");

    // --- 7. GC_CREATENEWPOISON (2025, Lvl 1) auf Selbst -> ZC_USESKILL_ACK + ZC_NOTIFY_SKILL ---
    send_c2s(
        &mut stream,
        CZ_USE_SKILL,
        &build_cz_use_skill_body(GC_CREATENEWPOISON, 1, 100),
    )
    .await;
    expect_s2c(&mut stream, &mut decoder, ZC_USESKILL_ACK, 22).await;
    expect_s2c(&mut stream, &mut decoder, ZC_NOTIFY_SKILL, 29).await;
    eprintln!("[depth2-e2e] GC_CREATENEWPOISON erzeugt Produce-Mix-List-Ankündigung (ZC_NOTIFY_SKILL)");

    // --- 8. CH_CHAINCRUSH (372, Lvl 1) auf Selbst -> verbraucht eine Geisterkugel (3 -> 2) ---
    // Zuerst 3 Kugeln neu setzen
    send_c2s(
        &mut stream,
        CZ_USE_SKILL,
        &build_cz_use_skill_body(MO_CALLSPIRITS, 3, 100),
    )
    .await;
    expect_s2c(&mut stream, &mut decoder, ZC_USESKILL_ACK, 22).await;
    expect_s2c(&mut stream, &mut decoder, ZC_NOTIFY_SKILL, 29).await;
    expect_s2c(&mut stream, &mut decoder, ZC_SPIRITS, 6).await;
    // Dann Chain Crush (verbraucht 1 Kugel)
    send_c2s(
        &mut stream,
        CZ_USE_SKILL,
        &build_cz_use_skill_body(CH_CHAINCRUSH, 1, 100),
    )
    .await;
    expect_s2c(&mut stream, &mut decoder, ZC_USESKILL_ACK, 22).await;
    expect_s2c(&mut stream, &mut decoder, ZC_NOTIFY_SKILL, 29).await;
    let spirits_body = expect_s2c(&mut stream, &mut decoder, ZC_SPIRITS, 6).await;
    let amount = u16::from_le_bytes([spirits_body[4], spirits_body[5]]);
    assert_eq!(amount, 2, "CH_CHAINCRUSH muss eine Geisterkugel verbrauchen (3 -> 2)");
    eprintln!("[depth2-e2e] CH_CHAINCRUSH verbraucht Kugel: amount=2");

    // Shutdown
    shutdown.cancel();
    tokio::time::sleep(Duration::from_millis(300)).await;
    eprintln!("[depth2-e2e] ALLE TCP-PRUEFUNGEN BESTANDEN!");
}

// ============================================================================
// Direkte Behavior-Pruefungen (MVP-Boss-Mechaniken & Spezial-Skills, kein TCP)
// ============================================================================

fn battle() -> &'static rathena_game::combat::BattleFormula {
    Box::leak(Box::new(rathena_game::combat::BattleFormula::new(
        rathena_game::combat::BattleConfig::default(),
    )))
}

fn targets() -> &'static [(rathena_common::EntityId, u32, u32)] {
    &[(rathena_common::EntityId(10), 20, 0)]
}

fn exec_ctx(
    target: rathena_common::EntityId,
    level: u16,
    caster_atk: u32,
    caster_matk: u32,
) -> rathena_map::skills::behavior::ExecuteContext<'static> {
    rathena_map::skills::behavior::ExecuteContext {
        caster: rathena_common::EntityId(1),
        target: rathena_map::unit_controller::CastTarget::Id(target),
        level,
        battle: battle(),
        caster_atk,
        caster_matk,
        caster_str: 0,
        caster_dex: 0,
        caster_agi: 0,
        caster_int: 0,
        caster_vit: 0,
        caster_luk: 0,
        caster_base_level: 1,
        caster_job_level: 1,
        targets: targets(),
    }
}

#[test]
fn depth2_mvp_behaviors() {
    use rathena_map::sc_data::ScType;

    // --- NPC_MAXPAIN (716): SC_MAXPAIN 10s ---
    let skill = rathena_map::skills::special_skills::NpcMaxPain;
    assert_eq!(skill.skill_id(), NPC_MAXPAIN);
    match skill.on_execute(5, &exec_ctx(rathena_common::EntityId(1), 5, 0, 0)) {
        ExecuteResult::Success { effects } => match &effects[0] {
            SkillEffect::ApplyStatus {
                sc_type,
                duration_ms,
                value,
                ..
            } => {
                assert_eq!(*sc_type, ScType::MaxPain);
                assert_eq!(*duration_ms, 10000);
                assert_eq!(*value, 5);
            }
            other => panic!("erwartete ApplyStatus(MaxPain), bekam {:?}", other),
        },
        ExecuteResult::Failed { reason } => panic!("MaxPain fehlgeschlagen: {:?}", reason),
    }

    // --- NPC_MAXPAIN_ATK (717): Schaden ---
    let skill = rathena_map::skills::special_skills::NpcMaxPainAtk;
    assert_eq!(skill.skill_id(), NPC_MAXPAIN_ATK);
    assert!(skill.is_attack_skill());
    let ctx = exec_ctx(rathena_common::EntityId(10), 5, 120, 0);
    match skill.on_execute(5, &ctx) {
        ExecuteResult::Success { effects } => match &effects[0] {
            SkillEffect::Damage { amount, .. } => assert!(*amount > 0),
            other => panic!("erwartete Damage, bekam {:?}", other),
        },
        ExecuteResult::Failed { reason } => panic!("MaxPainAtk fehlgeschlagen: {:?}", reason),
    }

    // --- NPC_STONESKIN (675): SC_STONESKIN ---
    let skill = rathena_map::skills::special_skills::NpcStoneskin;
    assert_eq!(skill.skill_id(), NPC_STONESKIN);
    match skill.on_execute(3, &exec_ctx(rathena_common::EntityId(1), 3, 0, 0)) {
        ExecuteResult::Success { effects } => match &effects[0] {
            SkillEffect::ApplyStatus {
                sc_type, duration_ms, ..
            } => {
                assert_eq!(*sc_type, ScType::Stoneskin);
                assert_eq!(*duration_ms, 30000);
            }
            other => panic!("erwartete ApplyStatus(Stoneskin), bekam {:?}", other),
        },
        ExecuteResult::Failed { reason } => panic!("Stoneskin fehlgeschlagen: {:?}", reason),
    }

    // --- NPC_ANTIMAGIC (676): SC_ANTIMAGIC ---
    let skill = rathena_map::skills::special_skills::NpcAntimagic;
    assert_eq!(skill.skill_id(), NPC_ANTIMAGIC);
    match skill.on_execute(2, &exec_ctx(rathena_common::EntityId(1), 2, 0, 0)) {
        ExecuteResult::Success { effects } => match &effects[0] {
            SkillEffect::ApplyStatus { sc_type, .. } => assert_eq!(*sc_type, ScType::Antimagic),
            other => panic!("erwartete ApplyStatus(Antimagic), bekam {:?}", other),
        },
        ExecuteResult::Failed { reason } => panic!("Antimagic fehlgeschlagen: {:?}", reason),
    }

    // --- NPC_INVINCIBLE (685): SC_INVINCIBLE 300s ---
    let skill = rathena_map::skills::special_skills::NpcInvincible;
    assert_eq!(skill.skill_id(), NPC_INVINCIBLE);
    match skill.on_execute(1, &exec_ctx(rathena_common::EntityId(1), 1, 0, 0)) {
        ExecuteResult::Success { effects } => match &effects[0] {
            SkillEffect::ApplyStatus {
                sc_type,
                duration_ms,
                value,
                ..
            } => {
                assert_eq!(*sc_type, ScType::Invincible);
                assert_eq!(*duration_ms, 300000);
                assert_eq!(*value, 1);
            }
            other => panic!("erwartete ApplyStatus(Invincible), bekam {:?}", other),
        },
        ExecuteResult::Failed { reason } => panic!("Invincible fehlgeschlagen: {:?}", reason),
    }

    // --- NPC_PULSESTRIKE (661): Splash-Schaden ---
    let skill = rathena_map::skills::special_skills::NpcPulseStrike;
    assert_eq!(skill.skill_id(), NPC_PULSESTRIKE);
    let ctx = exec_ctx(rathena_common::EntityId(10), 3, 100, 0);
    match skill.on_execute(3, &ctx) {
        ExecuteResult::Success { effects } => {
            assert!(!effects.is_empty());
            match &effects[0] {
                SkillEffect::Damage { amount, .. } => assert!(*amount > 0),
                other => panic!("erwartete Damage, bekam {:?}", other),
            }
        }
        ExecuteResult::Failed { reason } => panic!("PulseStrike fehlgeschlagen: {:?}", reason),
    }

    // --- NPC_PULSESTRIKE2 (712): kein Schaden ---
    let skill = rathena_map::skills::special_skills::NpcPulseStrike2;
    assert_eq!(skill.skill_id(), NPC_PULSESTRIKE2);
    assert!(!skill.is_attack_skill());
    match skill.on_execute(1, &exec_ctx(rathena_common::EntityId(1), 1, 0, 0)) {
        ExecuteResult::Success { effects } => assert!(effects.is_empty()),
        ExecuteResult::Failed { reason } => panic!("PulseStrike2 fehlgeschlagen: {:?}", reason),
    }

    // --- NPC_SUMMONSLAVE (196): Sklaven-Beschwoerung (Erfolg, Cap=5 wird serverseitig erzwungen) ---
    let skill = rathena_map::skills::special_skills::NpcSummonslave;
    assert_eq!(skill.skill_id(), NPC_SUMMONSLAVE);
    match skill.on_execute(5, &exec_ctx(rathena_common::EntityId(1), 5, 0, 0)) {
        ExecuteResult::Success { effects } => assert!(effects.is_empty(), "SummonSlave reiner Beschwoerungs-Skill"),
        ExecuteResult::Failed { reason } => panic!("Summonslave fehlgeschlagen: {:?}", reason),
    }

    // --- WL_READING_SB (2231): Spellbook lesen (Buff 30s) ---
    let skill = rathena_map::skills::third_jobs::WlReadingSb;
    assert_eq!(skill.skill_id(), WL_READING_SB);
    assert!(!skill.is_attack_skill());
    match skill.on_execute(1, &exec_ctx(rathena_common::EntityId(1), 1, 0, 0)) {
        ExecuteResult::Success { effects } => match &effects[0] {
            SkillEffect::SelfBuff {
                sc_type, duration_ms, ..
            } => {
                assert_eq!(*sc_type, ScType::Custom(2231));
                assert_eq!(*duration_ms, 30000);
            }
            other => panic!("erwartete SelfBuff(ReadingSB), bekam {:?}", other),
        },
        ExecuteResult::Failed { reason } => panic!("ReadingSB fehlgeschlagen: {:?}", reason),
    }

    // --- SO-Insignien (2465-2468): Boden-Skill-Units ---
    let _ = SO_FIRE_INSIGNIA;
    let _ = SO_WATER_INSIGNIA;
    let _ = SO_WIND_INSIGNIA;
    let _ = SO_EARTH_INSIGNIA;

    macro_rules! test_insignia {
        ($struct:path, $id:expr) => {{
            let skill = $struct;
            assert_eq!(skill.skill_id(), $id);
            assert!(skill.is_ground_skill());
            let pos = GridCoord { x: 10, y: 10 };
            let ctx = rathena_map::skills::behavior::ExecuteContext {
                caster: rathena_common::EntityId(1),
                target: rathena_map::unit_controller::CastTarget::Position(pos),
                level: 2,
                battle: battle(),
                caster_atk: 0,
                caster_matk: 0,
                caster_str: 0,
                caster_dex: 0,
                caster_agi: 0,
                caster_int: 0,
                caster_vit: 0,
                caster_luk: 0,
                caster_base_level: 1,
                caster_job_level: 1,
                targets: &[],
            };
            match skill.on_execute(2, &ctx) {
                ExecuteResult::Success { effects } => match &effects[0] {
                    rathena_map::skills::behavior::SkillEffect::CreateGroundUnit {
                        center,
                        unit_id,
                        duration_ms,
                        ..
                    } => {
                        assert_eq!(*center, pos);
                        assert_eq!(*unit_id, $id);
                        assert!(*duration_ms > 0);
                    }
                    other => panic!("erwartete CreateGroundUnit, bekam {:?}", other),
                },
                ExecuteResult::Failed { reason } => panic!("Insignia {} fehlgeschlagen: {:?}", $id, reason),
            }
        }};
    }

    test_insignia!(rathena_map::skills::third_jobs::SoFireInsignia, SO_FIRE_INSIGNIA);
    test_insignia!(rathena_map::skills::third_jobs::SoWaterInsignia, SO_WATER_INSIGNIA);
    test_insignia!(rathena_map::skills::third_jobs::SoWindInsignia, SO_WIND_INSIGNIA);
    test_insignia!(rathena_map::skills::third_jobs::SoEarthInsignia, SO_EARTH_INSIGNIA);

    // --- GC_ROLLINGCUTTER (2036): SC_ROLLINGCUTTER Counter = Level ---
    let skill = rathena_map::skills::third_jobs::GcRollingCutter;
    assert_eq!(skill.skill_id(), GC_ROLLINGCUTTER);
    let ctx = exec_ctx(rathena_common::EntityId(10), 3, 100, 50);
    match skill.on_execute(3, &ctx) {
        ExecuteResult::Success { effects } => match &effects[0] {
            SkillEffect::ApplyStatus { sc_type, value, .. } => {
                assert_eq!(*sc_type, ScType::RollingCutter);
                assert_eq!(*value, 3); // Counter = Level (max 10)
            }
            other => panic!("erwartete ApplyStatus(RollingCutter), bekam {:?}", other),
        },
        ExecuteResult::Failed { reason } => panic!("RollingCutter fehlgeschlagen: {:?}", reason),
    }

    // --- GC_CREATENEWPOISON (2025): reiner Beschwoerungs-Skill (Produce-Mix-List UI clientseitig) ---
    let skill = rathena_map::skills::third_jobs::GcCreateNewPoison;
    assert_eq!(skill.skill_id(), GC_CREATENEWPOISON);
    assert!(!skill.is_attack_skill());
    match skill.on_execute(1, &exec_ctx(rathena_common::EntityId(1), 1, 0, 0)) {
        ExecuteResult::Success { effects } => assert!(effects.is_empty()),
        ExecuteResult::Failed { reason } => panic!("CreateNewPoison fehlgeschlagen: {:?}", reason),
    }

    // --- Sura-Combos ---
    let skill = rathena_map::skills::special_skills::ChChainCrush;
    assert_eq!(skill.skill_id(), CH_CHAINCRUSH);
    assert!(skill.is_attack_skill());
    let ctx = exec_ctx(rathena_common::EntityId(10), 5, 120, 0);
    match skill.on_execute(5, &ctx) {
        ExecuteResult::Success { effects } => match &effects[0] {
            SkillEffect::Damage { amount, .. } => assert!(*amount > 0),
            other => panic!("erwartete Damage(ChainCrush), bekam {:?}", other),
        },
        ExecuteResult::Failed { reason } => panic!("ChainCrush fehlgeschlagen: {:?}", reason),
    }

    let skill = rathena_map::skills::special_skills::SrDragonCombo;
    assert_eq!(skill.skill_id(), 2326);
    assert!(skill.is_attack_skill());
    match skill.on_execute(5, &exec_ctx(rathena_common::EntityId(10), 5, 120, 0)) {
        ExecuteResult::Success { effects } => match &effects[0] {
            SkillEffect::Damage { amount, .. } => assert!(*amount > 0),
            other => panic!("erwartete Damage(DragonCombo), bekam {:?}", other),
        },
        ExecuteResult::Failed { reason } => panic!("DragonCombo fehlgeschlagen: {:?}", reason),
    }

    let skill = rathena_map::skills::special_skills::SrFlashCombo;
    assert_eq!(skill.skill_id(), 5009);
    assert!(!skill.is_attack_skill());
    match skill.on_execute(3, &exec_ctx(rathena_common::EntityId(1), 3, 0, 0)) {
        ExecuteResult::Success { effects } => assert!(effects.is_empty()),
        ExecuteResult::Failed { reason } => panic!("FlashCombo fehlgeschlagen: {:?}", reason),
    }

    // --- RK-Runen: RkMillenniumShield (2011) ---
    let skill = rathena_map::skills::knight::RkMillenniumShield;
    assert_eq!(skill.skill_id(), RK_MILLENNIUMSHIELD);
    assert_eq!(skill.max_level(), 1);
    match skill.on_execute(1, &exec_ctx(rathena_common::EntityId(1), 1, 0, 0)) {
        ExecuteResult::Success { effects } => match &effects[0] {
            SkillEffect::SelfBuff {
                sc_type, duration_ms, ..
            } => {
                assert_eq!(*sc_type, ScType::MillenniumShield);
                assert_eq!(*duration_ms, 300000);
            }
            other => panic!("erwartete SelfBuff(MillenniumShield), bekam {:?}", other),
        },
        ExecuteResult::Failed { reason } => panic!("MillenniumShield fehlgeschlagen: {:?}", reason),
    }

    // Warlock Tetra Vortex existiert bereits (2217) und muss registriert sein — hier nur ID-Check
    assert_eq!(rathena_map::skills::third_jobs::WlTetraVortex.skill_id(), 2217);

    eprintln!("[depth2-e2e] ALLE BEHAVIOR-PRUEFUNGEN BESTANDEN!");
}
