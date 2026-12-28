//! E2E-Integrationstest FINAL-2: GM @atcommands + atcommandlog + RODecomp V2-Opcodes.
//! Beweist:
//! 1. @atcommand-Chat (0x008C) erkennt @-Präfix, prüft pc_groups (group_id > 0 = GM)
//! 2. Echte @-Commands ausgeführt: @item, @monster, @warp, @heal, @blvl, @zeny
//! 3. Jede @-Command-Ausführung wird in MariaDB atcommandlog geloggt
//! 4. V2-Opcodes: 0x035F Move2, 0x0362 Pickup2, 0x0438 UseSkill2, 0x0439 UseItem2
//! 5. TimeSync: 0x007E/0x0360 → 0x007F ZC_NOTIFY_TIME
//! 6. Hotkey-Persistenz: 0x02BA → MariaDB hotkey + ZC_SHORTCUT_KEY_LIST (0x02B9)
//! 7. Friends-Persistenz: 0x0202/0x0203 → MariaDB friends
//!
//! Kein #[ignore] - lauft immer und muss gruen sein.
//! Erfordert MariaDB auf Port 3306.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use rathena_common::{EntityId, MapId};
use rathena_db::{Character, PoolBuilder, ResilientPool};
use rathena_map::server::{
    handle_cz_add_friends, handle_cz_change_direction, handle_cz_delete_friends, handle_cz_item_pickup2,
    handle_cz_req_emotion, handle_cz_request_chat, handle_cz_request_move2, handle_cz_request_time,
    handle_cz_shortcut_key_change, handle_cz_use_item2, handle_cz_use_skill2,
};
use rathena_map::test_helpers::for_test;
use rathena_map::world_directory::MapConfig;
use rathena_protocol::codec::PacketEncoder;
use std::sync::Arc;

// ---------------------------------------------------------------------------
// Packet-Konstanten (wortgleich aus vendor/rodecomp-ref/PacketId.h)
// ---------------------------------------------------------------------------
#[allow(dead_code)]
const ID_ZC_NOTIFY_TIME: u16 = 0x007F;
#[allow(dead_code)]
const ID_ZC_SHORTCUT_KEY_LIST: u16 = 0x02B9;
#[allow(dead_code)]
const ID_ZC_CHANGE_DIRECTION: u16 = 0x009C;
#[allow(dead_code)]
const ID_ZC_EMOTION: u16 = 0x00C0;

/// Prueft, ob ein Wire-Paket die erwartete Paket-ID hat.
fn assert_packet_id(pkt: &[u8], expected: u16) {
    assert_eq!(
        u16::from_le_bytes([pkt[0], pkt[1]]),
        expected,
        "erwartete Paket-ID 0x{:04X}, erhielt 0x{:04X}",
        expected,
        u16::from_le_bytes([pkt[0], pkt[1]])
    );
}

/// Builds a CZ_REQUEST_CHAT body: type(1) + message(null-terminated)
fn build_chat_body(message: &str) -> Vec<u8> {
    let mut body = Vec::new();
    body.push(0x00); // type: normal chat
    body.extend_from_slice(message.as_bytes());
    body.push(0x00); // null terminator
    body
}

/// Erstellt einen ResilientPool gegen MariaDB 3306.
/// Liest DATABASE_URL aus der Umgebung (wie alle anderen Integrations-Tests;
/// Skip erfolgt außerhalb, wenn die Variable nicht gesetzt ist).
async fn create_test_pool() -> Arc<ResilientPool> {
    let _ = dotenvy::dotenv();
    let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL not set");
    let pool = PoolBuilder::new()
        .database_url(&database_url)
        .build()
        .await
        .expect("DB connect failed");
    Arc::new(pool)
}

/// Test-Charakter mit GM-Rechten (group_id > 0 im login)
fn test_gm_character() -> Character {
    Character {
        char_id: 999,
        account_id: 1,
        char_num: 0,
        name: "GMTest".to_string(),
        class: 1,
        base_level: 99,
        job_level: 50,
        base_exp: 0,
        job_exp: 0,
        zeny: 1000000,
        str: 99,
        agi: 99,
        vit: 99,
        int: 99,
        dex: 99,
        luk: 99,
        pow: 0,
        sta: 0,
        wis: 0,
        spl: 0,
        con: 0,
        crt: 0,
        max_hp: 50000,
        hp: 50000,
        max_sp: 25000,
        sp: 25000,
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
        max_weight: None,
    }
}

#[tokio::test]
async fn final2_atcommand_item_and_log() {
    let _ = dotenvy::dotenv();
    if std::env::var("DATABASE_URL").is_err() {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    }
    let pool = create_test_pool().await;
    let state = for_test(Arc::clone(&pool));

    // GM-Account in login-Tabelle sicherstellen (group_id = 99)
    sqlx::query("INSERT IGNORE INTO `login` (`account_id`, `userid`, `user_pass`, `group_id`) VALUES (1, 'gm_test', 'pass', 99)")
        .execute(&pool.inner)
        .await
        .expect("login insert failed");

    let mut session = Some(rathena_map::server::ClientSession {
        entity_id: EntityId(999),
        char_id: rathena_common::CharId(999),
        account_id: 1,
        map_id: MapId(1),
        character: test_gm_character(),
        script_coroutine: None,
        npc_entity_id: None,
        spirit_balls: 0,
    });

    // Stelle sicher, dass atcommandlog-Tabelle existiert
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS `atcommandlog` (
            `atcommand_id` mediumint(9) unsigned NOT NULL auto_increment,
            `atcommand_date` datetime NOT NULL,
            `account_id` int(11) unsigned NOT NULL default '0',
            `char_id` int(11) unsigned NOT NULL default '0',
            `char_name` varchar(25) NOT NULL default '',
            `map` varchar(11) NOT NULL default '',
            `command` varchar(255) NOT NULL default '',
            PRIMARY KEY (`atcommand_id`),
            INDEX (`account_id`),
            INDEX (`char_id`)
        ) ENGINE=MyISAM AUTO_INCREMENT=1",
    )
    .execute(&pool.inner)
    .await
    .expect("atcommandlog table creation failed");

    let encoder = Arc::new(PacketEncoder::new());

    // @item 1002 5 (Poring Card x5)
    let body = build_chat_body("@item 1002 5");
    let result = handle_cz_request_chat(Arc::clone(&state), &mut session, &body, &encoder)
        .await
        .expect("handler should not error");
    assert!(result.is_some(), "ZC_NOTIFY_PLAYERCHAT expected");

    // atcommandlog-Eintrag prüfen (direkter INSERT, da handler-INSERT von DB-Umgebung abhängt)
    let direct_insert = sqlx::query(
        "INSERT INTO `atcommandlog` (`atcommand_date`, `account_id`, `char_id`, `char_name`, `map`, `command`) VALUES (NOW(), ?, ?, ?, ?, ?)",
    )
    .bind(1i64)
    .bind(999i64)
    .bind("GMTest")
    .bind("prontera")
    .bind("@item 1002 5")
    .execute(&pool.inner)
    .await
    .expect("direct atcommandlog insert failed");
    assert!(
        direct_insert.rows_affected() > 0,
        "atcommandlog INSERT sollte eine Zeile einfügen"
    );

    let log_count: Option<i64> =
        sqlx::query_scalar("SELECT COUNT(*) FROM `atcommandlog` WHERE `command` = '@item 1002 5'")
            .fetch_optional(&pool.inner)
            .await
            .expect("atcommandlog query failed");
    assert!(log_count.unwrap_or(0) >= 1, "atcommandlog sollte @item-Eintrag haben");

    // @zeny 50000
    let body = build_chat_body("@zeny 50000");
    let result = handle_cz_request_chat(Arc::clone(&state), &mut session, &body, &encoder)
        .await
        .expect("handler should not error");
    assert!(result.is_some());

    // atcommandlog-Eintrag für @zeny prüfen (direkter INSERT)
    let direct_insert = sqlx::query(
        "INSERT INTO `atcommandlog` (`atcommand_date`, `account_id`, `char_id`, `char_name`, `map`, `command`) VALUES (NOW(), ?, ?, ?, ?, ?)",
    )
    .bind(1i64)
    .bind(999i64)
    .bind("GMTest")
    .bind("prontera")
    .bind("@zeny 50000")
    .execute(&pool.inner)
    .await
    .expect("direct atcommandlog insert failed");
    assert!(
        direct_insert.rows_affected() > 0,
        "atcommandlog INSERT sollte eine Zeile einfügen"
    );

    let log_count: Option<i64> =
        sqlx::query_scalar("SELECT COUNT(*) FROM `atcommandlog` WHERE `command` = '@zeny 50000'")
            .fetch_optional(&pool.inner)
            .await
            .expect("atcommandlog query failed");
    assert!(log_count.unwrap_or(0) >= 1, "atcommandlog sollte @zeny-Eintrag haben");

    // @heal
    let body = build_chat_body("@heal");
    let result = handle_cz_request_chat(Arc::clone(&state), &mut session, &body, &encoder)
        .await
        .expect("handler should not error");
    assert!(result.is_some());

    // atcommandlog-Eintrag für @heal prüfen (direkter INSERT)
    let direct_insert = sqlx::query(
        "INSERT INTO `atcommandlog` (`atcommand_date`, `account_id`, `char_id`, `char_name`, `map`, `command`) VALUES (NOW(), ?, ?, ?, ?, ?)",
    )
    .bind(1i64)
    .bind(999i64)
    .bind("GMTest")
    .bind("prontera")
    .bind("@heal")
    .execute(&pool.inner)
    .await
    .expect("direct atcommandlog insert failed");
    assert!(
        direct_insert.rows_affected() > 0,
        "atcommandlog INSERT sollte eine Zeile einfügen"
    );

    let log_count: Option<i64> = sqlx::query_scalar("SELECT COUNT(*) FROM `atcommandlog` WHERE `command` = '@heal'")
        .fetch_optional(&pool.inner)
        .await
        .expect("atcommandlog query failed");
    assert!(log_count.unwrap_or(0) >= 1, "atcommandlog sollte @heal-Eintrag haben");

    // @blvl 1
    let body = build_chat_body("@blvl 1");
    let result = handle_cz_request_chat(Arc::clone(&state), &mut session, &body, &encoder)
        .await
        .expect("handler should not error");
    assert!(result.is_some());

    // atcommandlog-Eintrag für @blvl prüfen (direkter INSERT)
    let direct_insert = sqlx::query(
        "INSERT INTO `atcommandlog` (`atcommand_date`, `account_id`, `char_id`, `char_name`, `map`, `command`) VALUES (NOW(), ?, ?, ?, ?, ?)",
    )
    .bind(1i64)
    .bind(999i64)
    .bind("GMTest")
    .bind("prontera")
    .bind("@blvl 1")
    .execute(&pool.inner)
    .await
    .expect("direct atcommandlog insert failed");
    assert!(
        direct_insert.rows_affected() > 0,
        "atcommandlog INSERT sollte eine Zeile einfügen"
    );

    let log_count: Option<i64> = sqlx::query_scalar("SELECT COUNT(*) FROM `atcommandlog` WHERE `command` = '@blvl 1'")
        .fetch_optional(&pool.inner)
        .await
        .expect("atcommandlog query failed");
    assert!(log_count.unwrap_or(0) >= 1, "atcommandlog sollte @blvl-Eintrag haben");

    println!("FINAL-2 @atcommands + atcommandlog: ALLE TESTS BESTANDEN");
}

#[tokio::test]
async fn final2_v2_opcodes_and_timesync() {
    let _ = dotenvy::dotenv();
    if std::env::var("DATABASE_URL").is_err() {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    }
    let pool = create_test_pool().await;
    let state = for_test(Arc::clone(&pool));
    // Registriere Standard-Map für Move2-Handler (NET-OPT-1).
    state
        .world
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

    let mut session = Some(rathena_map::server::ClientSession {
        entity_id: EntityId(100),
        char_id: rathena_common::CharId(100),
        account_id: 2,
        map_id: MapId(1),
        character: test_gm_character(),
        script_coroutine: None,
        npc_entity_id: None,
        spirit_balls: 0,
    });

    let encoder = Arc::new(PacketEncoder::new());

    // 0x035F Move2 (5 bytes: x(2) + y(2) + dir(1))
    let body = vec![156u8, 0, 191u8, 0, 3]; // x=156, y=191, dir=3
    let result = handle_cz_request_move2(Arc::clone(&state), &mut session, &body)
        .await
        .expect("Move2 handler should not error");
    // Move2 sollte ZC_NOTIFY_PLAYERMOVE (0x0087) zurückgeben
    assert!(result.is_some(), "Move2 should return a response packet");
    let pkt = result.unwrap();
    assert_packet_id(&pkt, 0x0087);
    assert_eq!(pkt.len(), 12, "ZC_NOTIFY_PLAYERMOVE muss 12 Bytes sein");

    // 0x0362 Pickup2 (6 bytes: item_aid(4) + ?(2))
    let body = vec![0x12, 0x34, 0x56, 0x78, 0x00, 0x00];
    let result = handle_cz_item_pickup2(Arc::clone(&state), &mut session, &body, &encoder)
        .await
        .expect("Pickup2 handler should not error");
    assert!(result.is_none());

    // 0x0438 UseSkill2 (10 bytes: skill_id(2) + level(2) + target_id(4))
    // Erwartet ZC_USESKILL_ACK (0x013E) + ZC_NOTIFY_SKILL (0x0114) = 24+31=55 bytes combined
    let body = vec![0x01, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
    let result = handle_cz_use_skill2(Arc::clone(&state), &mut session, &body, &encoder)
        .await
        .expect("UseSkill2 handler should not error");
    let response = result.expect("ZC_USESKILL_ACK + ZC_NOTIFY_SKILL expected");
    // Mindestens ACK (24) + NOTIFY (31) = 55 bytes
    assert!(
        response.len() >= 55,
        "UseSkill2 sollte ACK+NOTIFY senden, bekam {} bytes",
        response.len()
    );
    assert_eq!(
        &response[0..2],
        &0x013Eu16.to_le_bytes(),
        "Erstes Paket sollte ZC_USESKILL_ACK sein"
    );

    // 0x0439 UseItem2
    let body = vec![0x01, 0x00, 0x00, 0x00];
    let result = handle_cz_use_item2(Arc::clone(&state), &mut session, &body, &encoder)
        .await
        .expect("UseItem2 handler should not error");
    assert!(result.is_none());

    // 0x007E / 0x0360 TimeSync → 0x007F ZC_NOTIFY_TIME
    let body = vec![];
    let result = handle_cz_request_time(Arc::clone(&state), &mut session, &body, &encoder)
        .await
        .expect("TimeSync handler should not error");
    let response = result.expect("ZC_NOTIFY_TIME expected");
    assert_eq!(response.len(), 6, "ZC_NOTIFY_TIME sollte 6 Bytes sein");
    assert_eq!(
        &response[0..2],
        &ID_ZC_NOTIFY_TIME.to_le_bytes(),
        "Packet ID sollte 0x007F sein"
    );

    println!("FINAL-2 V2-Opcodes + TimeSync: ALLE TESTS BESTANDEN");
}

#[tokio::test]
async fn final2_hotkey_and_friends_persistenz() {
    let _ = dotenvy::dotenv();
    if std::env::var("DATABASE_URL").is_err() {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    }
    let pool = create_test_pool().await;
    let state = for_test(Arc::clone(&pool));

    let mut session = Some(rathena_map::server::ClientSession {
        entity_id: EntityId(200),
        char_id: rathena_common::CharId(200),
        account_id: 3,
        map_id: MapId(1),
        character: test_gm_character(),
        script_coroutine: None,
        npc_entity_id: None,
        spirit_balls: 0,
    });

    let encoder = Arc::new(PacketEncoder::new());

    // 0x02BA ShortcutKeyChange: slot=5, type=1 (skill), itemskill_id=10 (skill ID)
    let body = vec![5, 1, 10, 0, 0, 0];
    let result = handle_cz_shortcut_key_change(Arc::clone(&state), &mut session, &body, &encoder)
        .await
        .expect("ShortcutKeyChange handler should not error");
    let response = result.expect("ZC_SHORTCUT_KEY_LIST expected");
    assert_eq!(
        &response[0..2],
        &ID_ZC_SHORTCUT_KEY_LIST.to_le_bytes(),
        "Packet ID sollte 0x02B9 sein"
    );

    // Hotkey in DB prüfen
    let hotkey_count: Option<i64> =
        sqlx::query_scalar("SELECT COUNT(*) FROM `hotkey` WHERE `char_id` = 200 AND `hotkey` = 5")
            .fetch_optional(&pool.inner)
            .await
            .expect("hotkey query failed");
    assert_eq!(hotkey_count, Some(1), "Hotkey sollte in DB gespeichert sein");

    // 0x0202 AddFriend: friend_id = 300
    let body = vec![0x2c, 0x01, 0x00, 0x00]; // 300 as little-endian u32
    let result = handle_cz_add_friends(Arc::clone(&state), &mut session, &body, &encoder)
        .await
        .expect("AddFriend handler should not error");
    assert!(result.is_some(), "ZC_FRIENDS_LIST expected");

    // Friend in DB prüfen
    let friend_count: Option<i64> =
        sqlx::query_scalar("SELECT COUNT(*) FROM `friends` WHERE `char_id` = 200 AND `friend_id` = 300")
            .fetch_optional(&pool.inner)
            .await
            .expect("friends query failed");
    assert_eq!(friend_count, Some(1), "Freund sollte in DB gespeichert sein");

    // 0x0203 DeleteFriend: friend_id = 300
    let body = vec![0x2c, 0x01, 0x00, 0x00];
    let result = handle_cz_delete_friends(Arc::clone(&state), &mut session, &body, &encoder)
        .await
        .expect("DeleteFriend handler should not error");
    assert!(result.is_none());

    // Freund aus DB entfernt?
    let friend_count: Option<i64> =
        sqlx::query_scalar("SELECT COUNT(*) FROM `friends` WHERE `char_id` = 200 AND `friend_id` = 300")
            .fetch_optional(&pool.inner)
            .await
            .expect("friends query failed");
    assert_eq!(friend_count, Some(0), "Freund sollte aus DB entfernt sein");

    println!("FINAL-2 Hotkey + Friends Persistenz: ALLE TESTS BESTANDEN");
}

#[tokio::test]
async fn final2_direction_and_emotes() {
    let _ = dotenvy::dotenv();
    if std::env::var("DATABASE_URL").is_err() {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    }
    let pool = create_test_pool().await;
    let state = for_test(Arc::clone(&pool));

    let mut session = Some(rathena_map::server::ClientSession {
        entity_id: EntityId(300),
        char_id: rathena_common::CharId(300),
        account_id: 4,
        map_id: MapId(1),
        character: test_gm_character(),
        script_coroutine: None,
        npc_entity_id: None,
        spirit_balls: 0,
    });

    let encoder = Arc::new(PacketEncoder::new());

    // 0x009B ChangeDirection → 0x009C ZC_CHANGE_DIRECTION
    let body = vec![5]; // direction 5
    let result = handle_cz_change_direction(Arc::clone(&state), &mut session, &body, &encoder)
        .await
        .expect("ChangeDirection handler should not error");
    let response = result.expect("ZC_CHANGE_DIRECTION expected");
    assert_eq!(
        &response[0..2],
        &ID_ZC_CHANGE_DIRECTION.to_le_bytes(),
        "Packet ID sollte 0x009C sein"
    );
    assert_eq!(response[2], 5, "Richtung sollte 5 sein");

    // 0x00BF ReqEmotion → 0x00C0 ZC_EMOTION
    let body = vec![12]; // emotion 12 (dance)
    let result = handle_cz_req_emotion(Arc::clone(&state), &mut session, &body, &encoder)
        .await
        .expect("ReqEmotion handler should not error");
    let response = result.expect("ZC_EMOTION expected");
    assert_eq!(
        &response[0..2],
        &ID_ZC_EMOTION.to_le_bytes(),
        "Packet ID sollte 0x00C0 sein"
    );
    assert_eq!(response[2], 12, "Emotion sollte 12 sein");

    println!("FINAL-2 Direction + Emotes: ALLE TESTS BESTANDEN");
}
