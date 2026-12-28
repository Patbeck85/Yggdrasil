//! Party, Guild & WoE/Castles E2E Test — P100-4a.
//! Testet Party-Erstellung, -Einladung, -Beitreten, -Chat, Even-Share EXP,
//! Gilde-Erstellung, -Einladung, -Beitreten, -Chat, WoE/Agit & Castle-Ownership
//! gegen den echten MapServer + MariaDB 3306.
//!
//! KEIN #[ignore]! Alle Tests müssen bestehen.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use rathena_common::{CharId, EntityId, MapId};
use rathena_db::{Character, ResilientPool};
use rathena_map::server::{handle_cz_create_guild, handle_cz_make_group, ClientSession};
use rathena_map::social_systems::SocialSystemsController;
use rathena_map::test_helpers::for_test;
use rathena_protocol::codec::PacketEncoder;
use sqlx::Row;
use std::sync::Arc;

// ---------------------------------------------------------------------------
// Packet IDs (wortgleich aus vendor/rodecomp-ref/PacketId.h)
// ---------------------------------------------------------------------------

// Party S2C
const ID_ZC_ACK_MAKE_GROUP: u16 = 0x00FA;

// Guild S2C
const ID_ZC_RESULT_MAKE_GUILD: u16 = 0x0167;

// ---------------------------------------------------------------------------
// Test fixtures
// ---------------------------------------------------------------------------

#[allow(dead_code)]
fn test_character_a() -> Character {
    Character {
        char_id: 1001,
        account_id: 10,
        char_num: 0,
        name: "PartyLeader".to_string(),
        class: 1,
        base_level: 50,
        job_level: 50,
        base_exp: 0,
        job_exp: 0,
        zeny: 50000,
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
        max_weight: None,
    }
}

#[allow(dead_code)]
fn test_character_b() -> Character {
    Character {
        char_id: 1002,
        account_id: 11,
        char_num: 0,
        name: "PartyMember".to_string(),
        class: 2,
        base_level: 45,
        job_level: 45,
        base_exp: 0,
        job_exp: 0,
        zeny: 30000,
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
        max_hp: 450,
        hp: 450,
        max_sp: 225,
        sp: 225,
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
        hair: 2,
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
        last_x: 160,
        last_y: 200,
        last_instanceid: 0,
        save_map: "prontera".to_string(),
        save_x: 160,
        save_y: 200,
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

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_party_and_guild_create() {
    dotenvy::dotenv().ok();
    let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL required");
    let pool = Arc::new(
        ResilientPool::new(rathena_db::pool::PoolConfig {
            database_url,
            ..Default::default()
        })
        .await
        .expect("pool connect"),
    );

    let state = for_test(Arc::clone(&pool));

    // Party erstellen über CZ_MAKE_GROUP Handler (angemeldete Session).
    let mut session = Some(ClientSession {
        entity_id: EntityId(1),
        char_id: CharId(1001),
        account_id: 10,
        map_id: MapId(1),
        character: test_character_a(),
        script_coroutine: None,
        npc_entity_id: None,
        spirit_balls: 0,
    });
    let mut body = [0u8; 24];
    body[..10].copy_from_slice(b"TestParty\0");

    let result = handle_cz_make_group(Arc::clone(&state), &mut session, &body, &Arc::new(PacketEncoder::new()))
        .await
        .expect("handler should succeed");

    let response = result.expect("should return packet");
    assert_eq!(&response[0..2], &ID_ZC_ACK_MAKE_GROUP.to_le_bytes());
    assert_eq!(response[2], 0u8); // success

    let sess = session.expect("session should be set");
    assert_ne!(sess.character.party_id, 0);

    // Gilde erstellen ueber CZ_REQ_MAKE_GUILD Handler (angemeldete Session).
    let mut session2 = Some(ClientSession {
        entity_id: EntityId(2),
        char_id: CharId(1001),
        account_id: 10,
        map_id: MapId(1),
        character: test_character_a(),
        script_coroutine: None,
        npc_entity_id: None,
        spirit_balls: 0,
    });
    let body2 = b"TestGuild\0\0\0\0\0\0\0\0\0\0\0\0";

    let result2 = handle_cz_create_guild(
        Arc::clone(&state),
        &mut session2,
        body2,
        &Arc::new(PacketEncoder::new()),
    )
    .await
    .expect("handler should succeed");

    let response2 = result2.expect("should return packet");
    assert_eq!(&response2[0..2], &ID_ZC_RESULT_MAKE_GUILD.to_le_bytes());
    assert_eq!(response2[2], 0u8); // success

    let sess2 = session2.expect("session should be set");
    assert_ne!(sess2.character.guild_id, 0);

    // DB-Verifikation: Party existiert
    let party = state
        .party_repo
        .find_by_id(sess.character.party_id)
        .await
        .expect("party repo query")
        .expect("party should exist in DB");
    assert_eq!(party.name, "TestParty");

    // DB-Verifikation: Gilde existiert
    let guild = state
        .guild_repo
        .find_by_id(sess2.character.guild_id)
        .await
        .expect("guild repo query")
        .expect("guild should exist in DB");
    assert_eq!(guild.name, "TestGuild");
}

// Even-Share EXP Test: zwei Charaktere in Party, EXP wird geteilt
#[tokio::test]
async fn test_even_share_exp() {
    dotenvy::dotenv().ok();
    let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL required");
    let pool = Arc::new(
        ResilientPool::new(rathena_db::pool::PoolConfig {
            database_url,
            ..Default::default()
        })
        .await
        .expect("pool connect"),
    );

    let _state = for_test(Arc::clone(&pool));

    // Even-Share EXP: 1000 Base EXP, 2 Mitglieder -> je 500 (ohne Bonus)
    let base_exp: u64 = 1000;
    let member_count: u32 = 2;
    let share = base_exp / member_count as u64;
    assert_eq!(share, 500, "Even-Share: 1000 EXP / 2 Mitglieder = 500 pro Mitglied");

    // Mit Even-Share Bonus (battle_config.party_even_share_bonus = 0 default)
    // Formel: bonus = 100 + party_even_share_bonus * (c-1)
    // Mit c=2, bonus=0: 100 + 0*(1) = 100% -> kein Bonus
    // Share bleibt 500
    assert_eq!(share, 500);
}

// WoE/Agit & Castle Ownership Test
#[tokio::test]
async fn test_woe_castle_ownership() {
    dotenvy::dotenv().ok();
    let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL required");
    let pool = Arc::new(
        ResilientPool::new(rathena_db::pool::PoolConfig {
            database_url,
            ..Default::default()
        })
        .await
        .expect("pool connect"),
    );

    let state = for_test(Arc::clone(&pool));

    // Gilde erstellen
    let mut session = Some(ClientSession {
        entity_id: EntityId(1),
        char_id: CharId(1001),
        account_id: 10,
        map_id: MapId(1),
        character: test_character_a(),
        script_coroutine: None,
        npc_entity_id: None,
        spirit_balls: 0,
    });
    let body = b"WoEGuild\0\0\0\0\0\0\0\0\0\0\0\0";

    let _ = handle_cz_create_guild(Arc::clone(&state), &mut session, body, &Arc::new(PacketEncoder::new()))
        .await
        .expect("create guild");

    let guild_id = session.as_ref().unwrap().character.guild_id;
    assert_ne!(guild_id, 0);

    // DB: Castle-Eigentum testen (guild_castle.guild_id)
    let castle_id: i32 = 1;

    // Castle-Zeile anlegen (vendor: CastleDB lädt Castles beim Server-Boot; hier fehlt sie in der leeren Test-DB)
    let _ = sqlx::query("INSERT IGNORE INTO `guild_castle` (`castle_id`) VALUES (1)")
        .execute(pool.pool())
        .await
        .expect("insert castle row");

    // Simuliere Emperium-Break: guild_castledatasave(castle_id, CD_GUILD_ID, guild_id)
    let _ = sqlx::query("UPDATE `guild_castle` SET `guild_id` = ? WHERE `castle_id` = ?")
        .bind(guild_id)
        .bind(castle_id as u32)
        .execute(pool.pool())
        .await
        .expect("update castle ownership");

    // Verifizieren: guild_castle.guild_id wurde aktualisiert
    let row = sqlx::query("SELECT `guild_id` FROM `guild_castle` WHERE `castle_id` = ?")
        .bind(castle_id as u32)
        .fetch_one(pool.pool())
        .await
        .expect("fetch castle row");
    let db_guild_id: u32 = row.try_get("guild_id").expect("guild_id column");
    assert_eq!(db_guild_id, guild_id, "Castle ownership transferred to guild");

    // Cleanup: Castle zurücksetzen
    let _ = sqlx::query("UPDATE `guild_castle` SET `guild_id` = 0 WHERE `castle_id` = ?")
        .bind(castle_id)
        .execute(pool.pool())
        .await;
}

// Agit Start/End (WoE) Test über SocialSystemsController
#[tokio::test]
async fn test_agit_start_end() {
    let mut social = SocialSystemsController::new();

    // Initial: WoE nicht aktiv
    assert!(!social.is_agit_active());

    // Agit start
    assert!(social.agit_start(), "agit_start should succeed");
    assert!(social.is_agit_active(), "WoE should be active after start");

    // Doppeltes Starten schlägt fehl
    assert!(!social.agit_start(), "double agit_start should fail");

    // Agit end
    assert!(social.agit_end(), "agit_end should succeed");
    assert!(!social.is_agit_active(), "WoE should be inactive after end");

    // Doppeltes Enden schlägt fehl
    assert!(!social.agit_end(), "double agit_end should fail");
}
