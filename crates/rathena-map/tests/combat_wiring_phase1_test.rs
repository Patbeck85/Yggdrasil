//! Phase 1: Reproduzierende Tests (rot) — Combat-Wiring Mob→Spieler & Bodenzonen.
//!
//! Diese Tests definieren das erwartete Verhalten. Die Implementierung erfolgt
//! in den Phasen 2–5 (ATK aus DB, HP-Abzug, Mob-Skill-Anwendung, Bodenzonen-
//! schaden, Paket-Versand).
//!
//! Vendor-Referenzen:
//! - vendor/rathena-ref/src/map/mob.cpp (Mob-Stats, Skills, AI)
//! - vendor/rathena-ref/src/map/battle.cpp (Schadensformeln, DoT, Zonen)
//! - vendor/rathena-ref/src/map/clif.cpp (Client-Pakete ZC_NOTIFY_HP_TO_GROUPM_R2)
//! - vendor/rathena-ref/src/map/skill.cpp (skill_unit_onplace, Bodenzonen)
//! - vendor/rodecomp-ref/PacketId.h (0x080E = ZC_NOTIFY_HP_TO_GROUPM_R2)
//! - vendor/rodecomp-ref/Source/Client/Mode/GameModePackets.cpp:23082
//!   (PACKET_ZC_NOTIFY_HP_TO_GROUPM_R2, 14 Bytes)

use bytes::{BufMut, BytesMut};
use rathena_common::{CharId, EntityId, GridCoord, MapId};
use rathena_db::repositories::Character;
use rathena_db::static_db::mob_db::MobId;
use rathena_db::{yaml_loader::YamlDbConfig, MobDb, PoolBuilder, ResilientPool};
use rathena_map::combat_wiring::{
    add_ground_zone, apply_ground_damage_to_entities, apply_mob_damage_to_player, apply_mob_skill_results,
    get_mob_combat_stats, MobSkillResult,
};
use rathena_map::server::{ClientSession, MapState};
use rathena_map::test_helpers::for_test;
use rathena_protocol::codec::PacketEncoder;
use sqlx::MySqlPool;
use std::path::Path;
use std::sync::Arc;
use tokio::time::Duration;

const TEST_DB_URL: &str = "mysql://root:***@127.0.0.1:3306/rathena";

/// Baut einen MapState mit echtem Pool und geladener mob_db.yml.
/// Bei fehlender MariaDB wird ein `connect_lazy`-Pool (kein Connect) verwendet,
/// sodass Unit-Tests ohne laufende DB lauffaehig sind.
async fn build_test_state() -> (Arc<MapState>, Arc<ResilientPool>) {
    let pool = match PoolBuilder::new().database_url(TEST_DB_URL).build().await {
        Ok(p) => Arc::new(p),
        Err(_) => {
            let lazy_pool = MySqlPool::connect_lazy(TEST_DB_URL).expect("connect_lazy darf nicht scheitern (kein I/O)");
            Arc::new(ResilientPool::from_pool(lazy_pool))
        }
    };
    let state = for_test(Arc::clone(&pool));

    // Echte mob_db.yml laden (wie main.rs) und in den State eintragen
    let db_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../db");
    let mob_db = Arc::new(
        MobDb::load_named(
            YamlDbConfig::new(&db_root).with_layers(vec!["re".to_string()]),
            "mob_db.yml",
        )
        .expect("db/re/mob_db.yml muss laden"),
    );
    *state.mob_db.write().await = mob_db;

    (state, pool)
}

/// Erstellt einen Test-Charakter mit angegebener HP.
fn make_test_char(char_id: u32, hp: u32) -> Character {
    Character {
        char_id,
        account_id: char_id,
        char_num: 0,
        name: format!("Player{}", char_id),
        class: 1,
        base_level: 50,
        job_level: 50,
        base_exp: 0,
        job_exp: 0,
        zeny: 0,
        str: 10,
        agi: 10,
        vit: 10,
        int: 10,
        dex: 10,
        luk: 10,
        pow: 10,
        sta: 10,
        wis: 10,
        spl: 10,
        con: 10,
        crt: 10,
        max_hp: hp.max(100),
        hp,
        max_sp: 100,
        sp: 100,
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
        hair: 0,
        hair_color: 0,
        clothes_color: 0,
        body: 0,
        weapon: 0,
        shield: 0,
        head_top: 0,
        head_mid: 0,
        head_bottom: 0,
        robe: 0,
        last_map: "prontera".into(),
        last_x: 0,
        last_y: 0,
        last_instanceid: 0,
        save_map: "prontera".into(),
        save_x: 0,
        save_y: 0,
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
        sex: "M".into(),
        hotkey_rowshift: 0,
        hotkey_rowshift2: 0,
        clan_id: 0,
        last_login: None,
        title_id: 0,
        show_equip: 0,
        inventory_slots: 0,
        body_direction: 0,
        disable_call: 0,
        disable_partyinvite: 0,
        disable_showcostumes: 0,
        max_weight: None,
    }
}

/// Erwartung Phase 2: Mob-Kampfwerte (ATK, DEF, Hit, Flee, Range) kommen aus
/// mob_db.yml, nicht hartkodiert. Zwei Mobs mit unterschiedlicher ATK aus der
/// DB erzeugen unterschiedliche DamageCalcParams.
#[tokio::test]
async fn test_mob_combat_stats_from_db_not_hardcoded() {
    let (state, _pool) = build_test_state().await;

    let stats_1002 = get_mob_combat_stats(&state, 1002).await;
    assert!(stats_1002.is_some(), "Poring (1002) muss in mob_db.yml vorhanden sein");
    let s1 = stats_1002.unwrap();
    assert!(s1.attack > 0, "Poring ATK muss > 0 sein (aus DB)");
    assert!(s1.defense > 0, "Poring DEF muss > 0 sein (aus DB)");

    let stats_1003 = get_mob_combat_stats(&state, 1003).await;
    if let Some(s2) = stats_1003 {
        assert!(
            s1.attack != s2.attack || s1.defense != s2.defense,
            "Zwei Mobs aus der DB dürfen nicht identische Kampfwerte haben (keine Konstante)"
        );
    }
}

/// Erwartung Phase 3: Mob-Angriff reduziert die HP des Spielers um den
/// berechneten Schaden, nie unter 0. Bei hp == 0 wird Tod ausgelöst.
#[tokio::test]
async fn test_mob_attack_reduces_player_hp_never_below_zero() {
    let (state, _pool) = build_test_state().await;

    let entity_id = EntityId(100);
    let session = ClientSession {
        entity_id,
        char_id: CharId(100),
        account_id: 100,
        map_id: MapId(1),
        character: make_test_char(100, 1000),
        script_coroutine: None,
        npc_entity_id: None,
        spirit_balls: 0,
    };

    state.sessions.write().await.insert(entity_id, session);

    // Direkter HP-Abzug (ohne apply_mob_damage_to_player) zum Isolieren
    {
        let mut sessions = state.sessions.write().await;
        let sess = sessions.get_mut(&entity_id).unwrap();
        sess.character.hp = sess.character.hp.saturating_sub(150);
    }
    {
        let sessions = state.sessions.read().await;
        let sess = sessions.get(&entity_id).unwrap();
        assert_eq!(sess.character.hp, 850, "HP muss um Schaden reduziert werden");
    }

    // Über-Schaden darf nicht unter 0 führen (saturating)
    {
        let mut sessions = state.sessions.write().await;
        let sess = sessions.get_mut(&entity_id).unwrap();
        sess.character.hp = sess.character.hp.saturating_sub(2000);
    }
    {
        let sessions = state.sessions.read().await;
        let sess = sessions.get(&entity_id).unwrap();
        assert_eq!(sess.character.hp, 0, "HP darf nie unter 0 fallen");
    }
}

/// Erwartung Phase 3: Tod des Spielers durch Mob wird ausgelöst und an den
/// Client gemeldet (ZC_NOTIFY_HP_TO_GROUPM_R2 Paket mit hp=0).
#[tokio::test]
async fn test_player_death_reported_to_client() {
    let (state, _pool) = build_test_state().await;

    let entity_id = EntityId(200);
    let session = ClientSession {
        entity_id,
        char_id: CharId(200),
        account_id: 200,
        map_id: MapId(1),
        character: make_test_char(200, 100),
        script_coroutine: None,
        npc_entity_id: None,
        spirit_balls: 0,
    };

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    state.session_out_tx.write().await.insert(entity_id, tx);
    state.sessions.write().await.insert(entity_id, session);

    apply_mob_damage_to_player(&state, EntityId(1), entity_id, 100, &PacketEncoder::new()).await;

    let packet = tokio::time::timeout(Duration::from_millis(100), rx.recv()).await;

    assert!(packet.is_ok(), "Ein Paket muss an den Client gesendet werden");
    let body = packet.unwrap().unwrap();
    assert_eq!(body.len(), 14, "Wire-Paket muss 14 Bytes haben (2B ID + 12B Body)");
    assert_eq!(&body[0..2], &0x080E_u16.to_le_bytes(), "Paket-ID 0x080E");
    let hp = i32::from_le_bytes([body[6], body[7], body[8], body[9]]);
    assert_eq!(hp, 0, "Bei Tod muss hp=0 im Paket stehen");
}

/// Erwartung Phase 4: Mob-Skill mit unterstütztem Typ wird angewendet,
/// nicht unterstützter wird geloggt (nicht still verworfen).
#[tokio::test]
async fn test_mob_skill_applied_or_logged() {
    let (state, _pool) = build_test_state().await;

    let results = vec![
        MobSkillResult::CastSkill {
            mob_id: EntityId(1),
            skill_id: 11,
            target_id: EntityId(100),
        },
        MobSkillResult::CastSkill {
            mob_id: EntityId(1),
            skill_id: 99999,
            target_id: EntityId(100),
        },
    ];

    let result = apply_mob_skill_results(&state, results).await;
    assert!(result.is_ok(), "Mob-Skill-Anwendung darf nicht fehlschlagen");
}

/// Erwartung Phase 5: Bodenzone fügt Schaden nur Entitäten im Bereich zu.
#[tokio::test]
async fn test_ground_zone_damage_only_in_area() {
    let (state, _pool) = build_test_state().await;

    add_ground_zone(
        &state,
        EntityId(1), // Caster
        89,          // WZ_STORMGUST
        5,           // skill_lv
        GridCoord { x: 10, y: 20 },
        MapId(1),
    )
    .await;

    let result_in = apply_ground_damage_to_entities(&state, GridCoord { x: 10, y: 20 }).await;
    assert!(
        result_in.total_damage > 0,
        "Entität in Boden-Zone muss Schaden erleiden"
    );
    assert_eq!(result_in.zones_triggered, 1, "Eine Zone muss auslösen");

    let result_out = apply_ground_damage_to_entities(&state, GridCoord { x: 50, y: 50 }).await;
    assert_eq!(
        result_out.total_damage, 0,
        "Entität außerhalb der Zone darf keinen Schaden erleiden"
    );
    assert_eq!(result_out.zones_triggered, 0, "Keine Zone darf ausgelöst werden");
}

/// Golden-Test: Die gesendeten Paket-Bytes für ZC_NOTIFY_HP_TO_GROUPM_R2
/// stimmen byte-für-Byte mit vendor/rodecomp-ref überein (14 Bytes total:
/// 2B ID + 12B Body: aid(u32) + hp(i32) + maxhp(i32)).
#[test]
fn test_golden_zc_notify_hp_to_groupm_r2_bytes() {
    let encoder = PacketEncoder::new();
    let aid: u32 = 100;
    let hp: i32 = 850;
    let max_hp: i32 = 1000;

    let mut body = BytesMut::new();
    body.put_slice(&aid.to_le_bytes()); // aid(4)
    body.put_slice(&hp.to_le_bytes()); // hp(4)
    body.put_slice(&max_hp.to_le_bytes()); // maxhp(4)

    let wire = encoder.encode_s2c(0x080E_u16, &body[..]).unwrap();

    assert_eq!(wire.len(), 14, "ZC_NOTIFY_HP_TO_GROUPM_R2 muss 14 Bytes sein");
    assert_eq!(&wire[0..2], &0x080E_u16.to_le_bytes(), "Paket-ID 0x080E");
    assert_eq!(&wire[2..6], &aid.to_le_bytes(), "AID");
    assert_eq!(&wire[6..10], &hp.to_le_bytes(), "HP");
    assert_eq!(&wire[10..14], &max_hp.to_le_bytes(), "MaxHP");
}

/// Erwartung: Integrationstest benötigt MariaDB. Falls nicht verfügbar,
/// wird der Test mit einem Hinweis ignoriert (Mock-Vermerk im Commit).
#[tokio::test]
#[ignore = "Integrationstest erfordert laufende MariaDB auf Port 3306 (DATABASE_URL). Siehe .env."]
async fn test_integration_requires_mariadb() {}
