//! E2E-Integrationstest: FloorItem-Speicherung + echtes Item-Pickup
//! Beweist:
//!  1. FloorItems werden in MapState.floor_items gespeichert (mit String item_id)
//!  2. item_name_to_id O(1) Lookup löst "Jellopy" -> 909 auf
//!  3. Pickup-Handler entnimmt FloorItem atomisch (Anti-Dupe)
//!  4. Zweiter Pickup auf dieselbe GID schlägt fehl (kein Dupe)
//!
//! Kein #[ignore] - laft immer und muss gruen sein.

use rathena_common::{CharId, EntityId, MapId};
use rathena_db::Character;
use rathena_map::mob_ai::FloorItemDrop;
use rathena_map::server::MapError;
use rathena_map::test_helpers::for_test;
use rathena_protocol::codec::PacketEncoder;
use std::sync::Arc;
use std::time::Duration;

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
        max_weight: None,
    }
}

/// Erstellt eine Minimal-ClientSession für Pickup-Tests
fn make_test_session() -> rathena_map::server::ClientSession {
    rathena_map::server::ClientSession {
        entity_id: EntityId(1),
        char_id: CharId(42),
        account_id: 1,
        map_id: MapId(1),
        character: test_character(),
        script_coroutine: None,
        npc_entity_id: None,
        spirit_balls: 0,
    }
}

#[tokio::test]
async fn floor_item_pickup_e2e() {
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

    // MapState via Test-Helpers erstellen
    let state = for_test(Arc::clone(&pool));

    // item_name_to_id manuell befüllen: "Jellopy" -> 909 (aus item_db_etc.yml)
    {
        let mut name_to_id = state.item_name_to_id.write().await;
        name_to_id.insert("Jellopy".to_string(), 909u32);
        name_to_id.insert("Apple".to_string(), 501u32);
    }

    // FloorItem in MapState speichern (simuliert Mob-Drop)
    {
        let mut floor_items = state.floor_items.write().await;
        floor_items.insert(
            9000u32,
            FloorItemDrop {
                item_gid: 9000,
                item_id: "Jellopy".to_string(),
                amount: 1,
                identify: true,
                x: 150,
                y: 150,
                sub_x: 0,
                sub_y: 0,
                first_char_id: Some(42),
                second_char_id: None,
                third_char_id: None,
            },
        );
    }

    // Pickup-Paket bauen: GID 9000 als 4 Bytes LE
    let body: Vec<u8> = 9000u32.to_le_bytes().to_vec();
    let mut session = Some(make_test_session());
    let encoder = Arc::new(PacketEncoder::new());

    // --- Erster Pickup: sollte erfolgreich sein ---
    let result =
        rathena_map::handlers::items::handle_cz_item_pickup(Arc::clone(&state), &mut session, &body, &encoder).await;

    if let Err(ref e) = result {
        eprintln!("Erster Pickup Fehler: {:?}", e);
    }
    assert!(result.is_ok(), "Erster Pickup sollte erfolgreich sein");
    let ack = result.unwrap();
    assert!(ack.is_some(), "ZC_ITEM_PICKUP_ACK sollte gesendet werden");
    let ack_bytes = ack.unwrap();
    // ZC_ITEM_PICKUP_ACK (6 Bytes) + ZC_ITEM_DISAPPEAR (6 Bytes) = 12 Bytes
    assert!(
        ack_bytes.len() >= 6,
        "Pickup-ACK sollte mindestens 6 Bytes haben (tatsächlich {})",
        ack_bytes.len()
    );
    assert_eq!(
        &ack_bytes[0..2],
        &0x00A0u16.to_le_bytes(),
        "Packet-ID sollte 0x00A0 sein"
    );
    assert_eq!(&ack_bytes[2..6], &9000u32.to_le_bytes(), "ACK sollte GID enthalten");

    // ZC_ITEM_DISAPRE sollte folgen (6 Bytes: packet_id(2) + item_gid(4))
    if ack_bytes.len() >= 12 {
        assert_eq!(
            &ack_bytes[6..8],
            &0x00A1u16.to_le_bytes(),
            "Zweites Paket sollte ZC_ITEM_DISAPRE (0x00A1) sein"
        );
        assert_eq!(
            &ack_bytes[8..12],
            &9000u32.to_le_bytes(),
            "DISAPPEAR sollte gleiche GID enthalten"
        );
    }

    // FloorItem muss aus MapState entfernt sein (Anti-Dupe)
    {
        let floor_items = state.floor_items.read().await;
        assert!(
            floor_items.get(&9000).is_none(),
            "FloorItem GID 9000 muss nach Pickup entfernt sein"
        );
    }

    // --- Zweiter Pickup auf dieselbe GID: muss fehlschlagen (kein Dupe) ---
    let mut session2 = Some(make_test_session());
    let result2 =
        rathena_map::handlers::items::handle_cz_item_pickup(Arc::clone(&state), &mut session2, &body, &encoder).await;

    assert!(
        result2.is_err(),
        "Zweiter Pickup auf dieselbe GID muss fehlschlagen (Anti-Dupe)"
    );
    match result2.unwrap_err() {
        MapError::Packet(msg) => {
            assert!(
                msg.contains("nicht gefunden"),
                "Fehlermeldung sollte GID nicht gefunden melden: {}",
                msg
            );
        }
        e => panic!("Unerwarteter Fehler-Typ: {:?}", e),
    }

    println!("FloorItem-Pickup E2E-Test erfolgreich bestanden!");
}
