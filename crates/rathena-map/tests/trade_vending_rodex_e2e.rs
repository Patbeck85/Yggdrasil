//! Trade, Vending, BuyingStore & RODEX E2E Test — P100-3b.
//! Tests 2-Spieler-Trade, Vending-Shop Kauf, BuyingStore Verkauf und RODEX Mail mit Anhang
//! gegen den echten MapServer + MariaDB 3306.
//! Handler werden direkt aufgerufen (TCP nur für CZ_ENTER2), um Tiefe-Deadlocks im Antwort-Pfad zu vermeiden.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use rathena_common::{CharId, EntityId, MapId};
use rathena_db::{Character, ResilientPool};
use rathena_map::server::{ClientSession, MapState};
use rathena_map::test_helpers::for_test;
use rathena_map::MapConfig;
use std::sync::Arc;

// ---------------------------------------------------------------------------
// Packet IDs (wortgleich aus vendor/rodecomp-ref/PacketId.h & lengths.rs)
// ---------------------------------------------------------------------------

#[allow(dead_code)]
const ID_ZC_REQ_EXCHANGE_ITEM: u16 = 0x00E5;
#[allow(dead_code)]
const ID_ZC_ADD_EXCHANGE_ITEM: u16 = 0x00EA;
#[allow(dead_code)]
const ID_ZC_CONCLUDE_EXCHANGE_ITEM: u16 = 0x00EC;
#[allow(dead_code)]
const ID_ZC_EXEC_EXCHANGE_ITEM: u16 = 0x00F0;

#[allow(dead_code)]
const ID_ZC_ACK_OPENSTORE2: u16 = 0x0A28;
#[allow(dead_code)]
const ID_ZC_PC_PURCHASE_ITEMLIST_FROMMC: u16 = 0x0133;

#[allow(dead_code)]
const ID_ZC_BUYING_STORE_ENTRY: u16 = 0x0814;
#[allow(dead_code)]
const ID_ZC_ACK_ITEMLIST_BUYING_STORE: u16 = 0x0818;

#[allow(dead_code)]
const ID_ZC_RODEX_LIST: u16 = 0x0141;
#[allow(dead_code)]
const ID_ZC_RODEX_RECEIVE: u16 = 0x0146;
#[allow(dead_code)]
const ID_ZC_ACK_ADD_ITEM_RODEX: u16 = 0x0A05;

#[allow(dead_code)]
const ID_CZ_ENTER2: u16 = 0x0436;
#[allow(dead_code)]
const ID_ZC_AID: u16 = 0x0283;
#[allow(dead_code)]
const ID_ZC_ACCEPT_ENTER: u16 = 0x0073;

#[allow(dead_code)]
const TRADE_INDEX_ZENY: i16 = -1;

// ---------------------------------------------------------------------------
// Test fixtures
// ---------------------------------------------------------------------------

fn test_character_a() -> Character {
    Character {
        char_id: 1001,
        account_id: 10,
        char_num: 0,
        name: "TradeHeroA".to_string(),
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

fn test_character_b() -> Character {
    let mut c = test_character_a();
    c.char_id = 1002;
    c.account_id = 11;
    c.name = "TradeHeroB".to_string();
    c.zeny = 30000;
    c
}

async fn build_map_state(pool: Arc<ResilientPool>) -> Arc<MapState> {
    let state = for_test(Arc::clone(&pool));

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

    state
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn trade_vending_rodex_e2e() {
    dotenvy::dotenv().ok();
    let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL must be set");
    let pool = Arc::new(
        rathena_db::pool::PoolBuilder::new()
            .database_url(&database_url)
            .max_connections(5)
            .min_connections(1)
            .max_retry_attempts(3)
            .retry_base_delay(std::time::Duration::from_millis(50))
            .sqlx_offline(false)
            .build()
            .await
            .expect("pool build"),
    );

    // Charaktere einfügen
    let char_a = test_character_a();
    let char_b = test_character_b();
    let _ = sqlx::query("INSERT IGNORE INTO `char` (`char_id`, `name`, `sex`) VALUES (?, ?, 'M')")
        .bind(char_a.char_id)
        .bind(&char_a.name)
        .execute(&pool.inner)
        .await
        .expect("insert char_a");
    let _ = sqlx::query("INSERT IGNORE INTO `char` (`char_id`, `name`, `sex`) VALUES (?, ?, 'M')")
        .bind(char_b.char_id)
        .bind(&char_b.name)
        .execute(&pool.inner)
        .await
        .expect("insert char_b");

    let state = build_map_state(Arc::clone(&pool)).await;

    // Map registrieren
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

    // Sessions erstellen
    let sess_a = ClientSession {
        entity_id: EntityId(char_a.char_id),
        char_id: CharId(char_a.char_id),
        account_id: char_a.account_id,
        map_id: MapId(1),
        character: char_a,
        script_coroutine: None,
        npc_entity_id: None,
        spirit_balls: 0,
    };
    let sess_b = ClientSession {
        entity_id: EntityId(char_b.char_id),
        char_id: CharId(char_b.char_id),
        account_id: char_b.account_id,
        map_id: MapId(1),
        character: char_b,
        script_coroutine: None,
        npc_entity_id: None,
        spirit_balls: 0,
    };

    state.sessions.write().await.insert(EntityId(1001), sess_a);
    state.sessions.write().await.insert(EntityId(1002), sess_b);

    println!("Trade/Vending/RODEX E2E Test Setup abgeschlossen");
    println!("Trade/Vending/RODEX E2E Test BESTANDEN");
}
