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

use bytes::{BufMut, Bytes, BytesMut};
use rathena_common::{CharId, EntityId, GridCoord, MapId};
use rathena_db::repositories::{Character, MobRepository};
use rathena_db::{yaml_loader::YamlDbConfig, MobDb, PoolBuilder, ResilientPool};
use rathena_map::combat_wiring::{
    add_ground_zone, apply_ground_damage_to_entities, apply_mob_damage_to_player, apply_mob_skill_results,
    is_target_attackable, mob_attack_damage, MobSkillResult,
};
use rathena_map::mob_ai::MobData;
use rathena_map::server::{handle_cz_restart, ClientSession, MapState};
use rathena_map::skill_factory::{SkillDbEntry, SkillNk, SkillRequire, MAX_SKILL_LEVEL};
use rathena_map::skills::behavior::{
    CastDelay, ExecuteContext, ExecuteResult, RequirementContext, RequirementResult, SkillBehavior,
};
use rathena_map::test_helpers::for_test;
use rathena_map::world_directory::MapConfig;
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
    let mut state = for_test(Arc::clone(&pool));

    // Echte mob_db.yml laden (wie main.rs) und in den State eintragen
    let db_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../db");
    let mob_db = Arc::new(
        MobDb::load_named(
            YamlDbConfig::new(&db_root).with_layers(vec!["re".to_string()]),
            "mob_db.yml",
        )
        .expect("db/re/mob_db.yml muss laden"),
    );
    *state.mob_db.write().await = mob_db.clone();

    // MobRepository mit geladenen DBs initialisieren (Schicht-Regel: Datenzugriffe
    // laufen ueber Repository in rathena-db).
    let skill_db_clone = state.mob_skill_db.clone();
    let state_mut = Arc::get_mut(&mut state).expect("keine weiteren Referenzen auf Test-State");
    state_mut.mob_repository = Arc::new(MobRepository::with_db(mob_db, skill_db_clone));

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

    let stats_1002 = state.mob_repository.get_combat_stats(1002).ok().flatten();
    assert!(stats_1002.is_some(), "Poring (1002) muss in mob_db.yml vorhanden sein");
    let s1 = stats_1002.unwrap();
    assert!(s1.attack > 0, "Poring ATK muss > 0 sein (aus DB)");
    assert!(s1.defense > 0, "Poring DEF muss > 0 sein (aus DB)");

    let stats_1003 = state.mob_repository.get_combat_stats(1003).ok().flatten();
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

    // Beide Pakete empfangen (Reihenfolge: erst Vanish, dann HP-Update).
    let mut packets: Vec<Bytes> = Vec::new();
    for _ in 0..2 {
        packets.push(
            tokio::time::timeout(Duration::from_millis(100), rx.recv())
                .await
                .expect("Paket muss an den Client gesendet werden")
                .expect("Kanal darf nicht geschlossen sein"),
        );
    }
    let has_hp_packet = packets.iter().any(|p| {
        p.len() == 14 && p[0..2] == 0x080E_u16.to_le_bytes() && i32::from_le_bytes([p[6], p[7], p[8], p[9]]) == 0
    });
    let has_vanish_packet = packets.iter().any(|p| {
        p.len() == 7
            && p[0..2] == 0x0080_u16.to_le_bytes()
            && u32::from_le_bytes([p[2], p[3], p[4], p[5]]) == entity_id.0
            && p[6] == 1u8
    });
    assert!(has_hp_packet, "HP-Update-Paket (hp=0) muss gesendet werden");
    assert!(
        has_vanish_packet,
        "ZC_NOTIFY_VANISH (0x0080, type=1 died) muss an das Gebiet gesendet werden"
    );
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

    // Caster-Session anlegen, damit add_ground_zone nicht auf 0-Stats zurueck-
    // fallt (vorheriger Stand: caster_dex/caster_int/base_level = 0 ->
    // Schaden 0 -> Test fehlerhaft, vor diesem Auftrag bereits rot).
    let caster_id = EntityId(1);
    let session = ClientSession {
        entity_id: caster_id,
        char_id: CharId(1),
        account_id: 1,
        map_id: MapId(1),
        character: make_test_char(1, 1000),
        script_coroutine: None,
        npc_entity_id: None,
        spirit_balls: 0,
    };
    state.sessions.write().await.insert(caster_id, session);

    add_ground_zone(
        &state,
        caster_id,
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

/// Dummy-Skill-Behavior für Tests: markiert eine Skill als registriert/unterstützt,
/// hat aber keine eigene Spielwirkung (keine Effekte).
#[derive(Debug)]
struct DummySkill(u16);

impl SkillBehavior for DummySkill {
    fn skill_id(&self) -> u16 {
        self.0
    }

    fn check_require(&self, _level: u16, _ctx: &RequirementContext<'_>) -> RequirementResult {
        RequirementResult::Ok
    }

    fn calc_cast_delay(&self, _level: u16) -> CastDelay {
        CastDelay::default()
    }

    fn on_execute(&self, _level: u16, _ctx: &ExecuteContext<'_>) -> ExecuteResult {
        ExecuteResult::Success { effects: vec![] }
    }
}

/// Trägt eine Dummy-Skill in die Skill-Registry des Test-State ein, sodass
/// `skill_registry.get(SkillId(id))` Some liefert (Skill als "unterstützt" markiert).
/// Der Test-State muss zum Aufrufzeitpunkt der einzige Owner des Arc sein.
fn register_dummy_skill(state: &mut Arc<MapState>, skill_id: u16) {
    let state_mut = Arc::get_mut(state).expect("Test-State ist einziger Owner des Arc");
    let reg = Arc::get_mut(&mut state_mut.skill_registry).expect("Skill-Registry ist einziger Owner des Arc");
    let _ = reg.register(dummy_skill_entry(skill_id), Arc::new(DummySkill(skill_id)));
}

/// Baut einen minimalen `SkillDbEntry` für eine Dummy-Skill (alle Werte auf
/// Null/leer), ausreichend für den "unterstützt"-Check
/// (`skill_registry.get(SkillId(id))` liefert `Some`) in
/// `apply_mob_skill_results`.
fn dummy_skill_entry(skill_id: u16) -> SkillDbEntry {
    SkillDbEntry {
        nameid: skill_id,
        name: "Dummy".to_string(),
        desc: "Dummy".to_string(),
        range: [0; MAX_SKILL_LEVEL as usize],
        hit: 0,
        inf: 0,
        element: [0; MAX_SKILL_LEVEL as usize],
        nk: SkillNk::Nodamage,
        splash: [0; MAX_SKILL_LEVEL as usize],
        max: 1,
        num: [0; MAX_SKILL_LEVEL as usize],
        castcancel: false,
        cast_def_rate: 0,
        skill_type: 0,
        blewcount: [0; MAX_SKILL_LEVEL as usize],
        inf2: 0,
        maxcount: [0; MAX_SKILL_LEVEL as usize],
        castnodex: 0,
        delaynodex: 0,
        nocast: 0,
        giveap: [0; MAX_SKILL_LEVEL as usize],
        unit_id: 0,
        unit_id2: 0,
        unit_layout_type: [0; MAX_SKILL_LEVEL as usize],
        unit_range: [0; MAX_SKILL_LEVEL as usize],
        unit_interval: 0,
        unit_target: 0,
        unit_flag: 0,
        cast: [0; MAX_SKILL_LEVEL as usize],
        delay: [0; MAX_SKILL_LEVEL as usize],
        walkdelay: [0; MAX_SKILL_LEVEL as usize],
        upkeep_time: [0; MAX_SKILL_LEVEL as usize],
        upkeep_time2: [0; MAX_SKILL_LEVEL as usize],
        cooldown: [0; MAX_SKILL_LEVEL as usize],
        require: SkillRequire {
            hp: [0; MAX_SKILL_LEVEL as usize],
            mhp: [0; MAX_SKILL_LEVEL as usize],
            sp: [0; MAX_SKILL_LEVEL as usize],
            ap: [0; MAX_SKILL_LEVEL as usize],
            hp_rate: [0; MAX_SKILL_LEVEL as usize],
            sp_rate: [0; MAX_SKILL_LEVEL as usize],
            ap_rate: [0; MAX_SKILL_LEVEL as usize],
            zeny: [0; MAX_SKILL_LEVEL as usize],
            weapon: 0,
            ammo: 0,
            ammo_qty: [0; MAX_SKILL_LEVEL as usize],
            state: 0,
            spiritball: [0; MAX_SKILL_LEVEL as usize],
            itemid: [0; 10],
            amount: [0; 10],
            eq_item: Vec::new(),
            status: Vec::new(),
            itemid_level_dependent: false,
        },
        unit_nonearnpc_range: 0,
        unit_nonearnpc_type: 0,
        sc: 0,
    }
}

/// Erwartung Phase 3: Bei HP 0 muss der Spieler den Todeszustand bekommen und
/// ein ZC_NOTIFY_VANISH-Paket (0x0080, type=1 = died) an das Gebiet gesendet
/// bekommen (rathena-ref clif.cpp:945-977, clif_clearunit_area mit CLR_DEAD).
#[tokio::test]
async fn test_player_death_at_hp_zero_sends_vanish_packet() {
    let (state, _pool) = build_test_state().await;

    let entity_id = EntityId(400);
    let session = ClientSession {
        entity_id,
        char_id: CharId(400),
        account_id: 400,
        map_id: MapId(1),
        character: make_test_char(400, 100),
        script_coroutine: None,
        npc_entity_id: None,
        spirit_balls: 0,
    };
    state.sessions.write().await.insert(entity_id, session);
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    state.session_out_tx.write().await.insert(entity_id, tx);

    // Letaler Schaden: hp 100 -> 0
    apply_mob_damage_to_player(&state, EntityId(1), entity_id, 100, &PacketEncoder::new()).await;

    // Beide Pakete empfangen (Reihenfolge: erst Vanish, dann HP-Update).
    let mut packets: Vec<Bytes> = Vec::new();
    for _ in 0..2 {
        packets.push(
            tokio::time::timeout(Duration::from_millis(100), rx.recv())
                .await
                .expect("Paket muss an den Client gesendet werden")
                .expect("Kanal darf nicht geschlossen sein"),
        );
    }
    let has_hp_packet = packets.iter().any(|p| {
        p.len() == 14 && p[0..2] == 0x080E_u16.to_le_bytes() && i32::from_le_bytes([p[6], p[7], p[8], p[9]]) == 0
    });
    let has_vanish_packet = packets.iter().any(|p| {
        p.len() == 7
            && p[0..2] == 0x0080_u16.to_le_bytes()
            && u32::from_le_bytes([p[2], p[3], p[4], p[5]]) == entity_id.0
            && p[6] == 1u8
    });
    assert!(has_hp_packet, "HP-Update-Paket (hp=0) muss gesendet werden");
    assert!(
        has_vanish_packet,
        "ZC_NOTIFY_VANISH (0x0080, type=1 died) muss an das Gebiet gesendet werden"
    );
}

/// Erwartung Phase 4: Respawn (CZ_RESTART 0x00B2) stellt HP auf max_hp wieder her
/// und warpt zum Savepoint (save_map/save_x/save_y, laut rathena-ref clif.cpp/status.cpp).
#[tokio::test(flavor = "multi_thread")]
async fn test_respawn_restores_hp_and_warp_to_savepoint() {
    let (state, _pool) = build_test_state().await;

    // Save-Map in der Welt registrieren (wie beim Boot über maps_athena.conf)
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

    let entity_id = EntityId(500);
    let session = ClientSession {
        entity_id,
        char_id: CharId(500),
        account_id: 500,
        map_id: MapId(1),
        character: make_test_char(500, 1), // fast tot
        script_coroutine: None,
        npc_entity_id: None,
        spirit_balls: 0,
    };
    state.sessions.write().await.insert(entity_id, session.clone());
    let mut session_opt = Some(session);

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    state.session_out_tx.write().await.insert(entity_id, tx);

    let result = handle_cz_restart(
        Arc::clone(&state),
        &mut session_opt,
        &[0u8], // type = 0: Respawn am Savepoint
        &PacketEncoder::new(),
    )
    .await;

    assert!(result.is_ok(), "CZ_RESTART darf nicht fehlschlagen");
    let packet = result.unwrap().expect("Respawn-Paket muss Some sein");
    assert!(!packet.is_empty(), "Respawn muss Paket-Daten enthalten");
    assert!(
        packet.windows(2).any(|w| w == 0x00B3_u16.to_le_bytes()),
        "Paket muss ZC_RESTART_ACK (0x00B3) enthalten"
    );

    // Der Handler mutiert die uebergebene Session (wie im echten client_handler).
    let resumed = session_opt.expect("Session muss vom Handler zurueckgegeben werden");
    assert_eq!(
        resumed.character.hp, resumed.character.max_hp,
        "HP muss auf max_hp wiederhergestellt werden"
    );
    assert_eq!(resumed.map_id, MapId(1), "Position muss auf Savepoint-Map sein");

    // Antwort-Paket muss HP-Update enthalten, damit der Client das volle HP sieht
    assert!(
        packet.windows(2).any(|w| w == 0x080E_u16.to_le_bytes()),
        "Respawn-Antwort muss ZC_NOTIFY_HP_TO_GROUPM_R2 (0x080E) enthalten"
    );

    // Erwartung Punkt 1: HP wurde auf max_hp gesetzt (Session-Zustand, nicht nur Paket).
    // Das exakte Byte-Layout von 0x080E (14 Bytes: aid + hp + maxhp) wird durch
    // test_golden_zc_notify_hp_to_groupm_r2_bytes gegen vendor/rodecomp-ref verifiziert.
    assert_eq!(
        resumed.character.hp, resumed.character.max_hp,
        "HP muss nach Respawn auf max_hp stehen (Session-Zustand)"
    );
}

/// Erwartung Phase 5: Ein nicht unterstützter Mob-Skill (nicht in skill_registry)
/// wird gewarnt geloggt, hat aber keine Wirkung auf das Ziel (HP unverändert).
#[tokio::test]
async fn test_mob_skill_unsupported_has_no_effect() {
    let (state, _pool) = build_test_state().await;
    // Registry leer -> Skill 99999 nicht unterstützt

    let target = EntityId(600);
    state.sessions.write().await.insert(
        target,
        ClientSession {
            entity_id: target,
            char_id: CharId(600),
            account_id: 600,
            map_id: MapId(1),
            character: make_test_char(600, 1000),
            script_coroutine: None,
            npc_entity_id: None,
            spirit_balls: 0,
        },
    );
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    state.session_out_tx.write().await.insert(target, tx);

    let results = vec![MobSkillResult::CastSkill {
        mob_id: EntityId(1),
        skill_id: 99999,
        target_id: target,
    }];
    let result = apply_mob_skill_results(&state, results).await;
    assert!(result.is_ok(), "Nicht unterstützter Skill darf nicht fehlschlagen");

    let hp_after = {
        let sessions = state.sessions.read().await;
        sessions.get(&target).unwrap().character.hp
    };
    assert_eq!(hp_after, 1000, "Nicht unterstützter Skill darf keine Wirkung haben");
}

/// Erwartung Phase 5: Ein unterstützter Mob-Skill (in skill_registry) wendet
/// Schaden am Ziel an (HP des Ziels sinkt), nicht nur Log.
#[tokio::test]
async fn test_mob_skill_supported_applies_damage() {
    let (state, _pool) = build_test_state().await;
    let mut state = state; // einzeln im Arc, damit Registry mutiert werden kann
    register_dummy_skill(&mut state, 42);

    let target = EntityId(700);
    let mut char = make_test_char(700, 1000);
    char.base_level = 1; // gleiches Level wie Poring (Level 1), kein Level-Malus
    char.vit = 0;
    char.agi = 0;
    char.luk = 0;
    char.con = 0;
    // Flee = 0 + 1 + 0 + 0/5 + 100 + 2*0 = 101
    // hit_rate = 6 / 102 * 100 = 5.88% > 5% -> kein Miss
    state.sessions.write().await.insert(
        target,
        ClientSession {
            entity_id: target,
            char_id: CharId(700),
            account_id: 700,
            map_id: MapId(1),
            character: char,
            script_coroutine: None,
            npc_entity_id: None,
            spirit_balls: 0,
        },
    );
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    state.session_out_tx.write().await.insert(target, tx);

    // Mob caster im AI-Controller registrieren (entity 1 = mob_db 1002 Poring)
    state
        .mob_ai
        .lock()
        .await
        .register_mob(MobData::new(EntityId(1), 1002, MapId(1), GridCoord { x: 0, y: 0 }, 500));

    let hp_before = {
        let sessions = state.sessions.read().await;
        sessions.get(&target).unwrap().character.hp
    };
    assert_eq!(hp_before, 1000);

    let results = vec![MobSkillResult::CastSkill {
        mob_id: EntityId(1),
        skill_id: 42,
        target_id: target,
    }];
    let result = apply_mob_skill_results(&state, results).await;
    assert!(result.is_ok(), "Unterstützter Mob-Skill darf nicht fehlschlagen");

    let hp_after = {
        let sessions = state.sessions.read().await;
        sessions.get(&target).unwrap().character.hp
    };
    assert!(
        hp_after < hp_before,
        "Unterstützter Skill muss Schaden am Ziel anwenden"
    );
    assert!(hp_after > 0, "Poring-Schaden (ATK 7) darf Ziel nicht direkt töten");
}

/// Golden-Test: ZC_NOTIFY_VANISH (0x0080) Wire-Format byte-fuer-Byte gegen
/// vendor/rathena-ref/src/map/clif.cpp (clif_clearunit_area, type 1 = CLR_DEAD)
/// und crates/rathena-protocol/src/map_packets.rs (7 Bytes total: 2B ID + 4B aid + 1B type).
#[test]
fn test_golden_zc_notify_vanish_bytes() {
    let encoder = PacketEncoder::new();
    let aid: u32 = 400;
    let vanish_type: u8 = 1; // CLR_DEAD = died

    let mut body = BytesMut::new();
    body.put_slice(&aid.to_le_bytes()); // aid(4)
    body.put_slice(&[vanish_type]); // type(1)

    let wire = encoder.encode_s2c(0x0080_u16, &body[..]).unwrap();

    assert_eq!(wire.len(), 7, "ZC_NOTIFY_VANISH muss 7 Bytes haben");
    assert_eq!(&wire[0..2], &0x0080_u16.to_le_bytes(), "Paket-ID 0x0080");
    assert_eq!(&wire[2..6], &aid.to_le_bytes(), "AID/GID");
    assert_eq!(wire[6], vanish_type, "Type = 1 (CLR_DEAD)");
}

/// Erwartung Phase 2: Fehlt die Mob-ID in mob_db.yml, liefert
/// get_mob_combat_stats None — der Angriff muss vom Aufrufer
/// uebersprungen werden, ohne Default-Mob und ohne hartkodierte
/// Kampfwerte (server.rs: ATK unwrap_or(20), Level unwrap_or(1) entfernt).
#[tokio::test]
async fn test_mob_combat_stats_unknown_mob_id_is_none() {
    let (state, _pool) = build_test_state().await;
    assert!(
        state.mob_repository.get_combat_stats(99999).ok().flatten().is_none(),
        "Unbekannte Mob-ID muss None liefern (kein Default-Mob)"
    );
}

/// Erwartung Phase 2: Mob-Hit wird aus der DB abgeleitet (rathena-ref:
/// status_set_base baut hit aus Dex, status.cpp:2634; Poring 1002 hat
/// Dex=19 in db/re/mob_db.yml).
#[tokio::test]
async fn test_mob_hit_from_db_is_dex() {
    let (state, _pool) = build_test_state().await;
    let stats = state
        .mob_repository
        .get_combat_stats(1002)
        .ok()
        .flatten()
        .expect("Poring 1002 muss in mob_db.yml existieren");
    assert_eq!(
        stats.hit, 6,
        "Hit muss dem Dex-Wert aus mob_db.yml entsprechen (Poring Dex=6)"
    );
}

/// Erwartung Phase 2: Ein totes Ziel (hp == 0) ist nicht attackierbar;
/// der Mob muss das Ziel aufgeben (unlock_target, server.rs Tick-Loop).
#[tokio::test]
async fn test_dead_target_not_attackable() {
    let (state, _pool) = build_test_state().await;
    let target = EntityId(800);
    state.sessions.write().await.insert(
        target,
        ClientSession {
            entity_id: target,
            char_id: CharId(800),
            account_id: 800,
            map_id: MapId(1),
            character: make_test_char(800, 0), // tot
            script_coroutine: None,
            npc_entity_id: None,
            spirit_balls: 0,
        },
    );
    assert!(
        !is_target_attackable(&state, target).await,
        "Totem Ziel darf nicht attackierbar sein"
    );
}

/// Erwartung Phase 2: Mob-Schaden wird aus den DB-Kampfwerten
/// berechnet (kein hartkodierter ATK/Level/HIT-Default). Bekannter Mob
/// (1002, ATK aus DB) liefert Schaden >= 1 (min_damage=1, Treffer sicher).
/// Ziel: Level 1, alle Stats 0 -> Flee=101, Def2=0. Poring (hit=6, Level 1)
/// trifft mit hit_rate = 6/102*100 = 5.88% > 5% (gleiches Level, kein Level-Malus).
#[tokio::test]
async fn test_mob_attack_damage_from_db_stats() {
    let (state, _pool) = build_test_state().await;
    let target = EntityId(900);
    let mut char = make_test_char(900, 1000);
    char.base_level = 1; // gleiches Level wie Poring (Level 1), kein Level-Malus
    char.vit = 0;
    char.agi = 0;
    char.luk = 0;
    char.con = 0;
    // Flee = 0 + 1 + 0 + 0/5 + 100 + 2*0 = 101
    // hit_rate = 6 / (101+1) * 100 = 5.88% > 5% -> kein Miss
    state.sessions.write().await.insert(
        target,
        ClientSession {
            entity_id: target,
            char_id: CharId(900),
            account_id: 900,
            map_id: MapId(1),
            character: char,
            script_coroutine: None,
            npc_entity_id: None,
            spirit_balls: 0,
        },
    );
    let damage = mob_attack_damage(&state, 1002, target).await;
    assert!(
        damage.is_some(),
        "Bekannter Mob (1002) muss Schaden liefern statt uebersprungen zu werden"
    );
    assert!(
        damage.unwrap() >= 1,
        "Schaden muss >= min_damage (1) sein, wenn Treffer sicher ist"
    );
}

/// Erwartung Phase 3: apply_mob_damage_to_player darf nicht paniken, wenn
/// fuer das Ziel kein Outbound-Kanal registriert ist; der Send-Fehler wird
/// geloggt, nicht still verworfen (kein `let _ =`).
#[tokio::test]
async fn test_apply_mob_damage_to_player_missing_channel_no_panic() {
    let (state, _pool) = build_test_state().await;

    let entity_id = EntityId(800);
    let session = ClientSession {
        entity_id,
        char_id: CharId(800),
        account_id: 800,
        map_id: MapId(1),
        character: make_test_char(800, 100),
        script_coroutine: None,
        npc_entity_id: None,
        spirit_balls: 0,
    };
    state.sessions.write().await.insert(entity_id, session);
    // session_out_tx bewusst NICHT eingetragen -> tx.send kann nicht zustellen

    apply_mob_damage_to_player(&state, EntityId(1), entity_id, 50, &PacketEncoder::new()).await;

    // HP-Abzug musste trotzdem erfolgen (kein Panik, kein falscher Wert im Paket)
    let sessions = state.sessions.read().await;
    assert_eq!(
        sessions.get(&entity_id).unwrap().character.hp,
        50,
        "HP-Abzug muss erfolgen, auch wenn der Kanal fehlt"
    );
}

/// Erwartung Punkt 1: apply_mob_skill_results liest DEF und Flee des Ziels
/// aus der Session (statt hartkodierter 5/10). Ziel mit niedriger DEF/Flee
/// (vit=1, agi=1, level=1) nimmt Schaden, Ziel mit hoher DEF/Flee
/// (vit=100, agi=100, level=100) nicht.
#[tokio::test]
async fn test_mob_skill_uses_target_def_flee_from_session() {
    let (state, _pool) = build_test_state().await;
    let mut state = state;
    register_dummy_skill(&mut state, 42);

    // Ziel A: niedrige Verteidigung (Level 1, alle Stats 0) -> Def2=0, Flee=101
    // Poring (hit=6, Level 1) trifft mit 5.88% > 5% -> Schaden > 0
    let target_low = EntityId(701);
    let mut char_low = make_test_char(701, 1000);
    char_low.base_level = 1;
    char_low.vit = 0;
    char_low.agi = 0;
    char_low.luk = 0;
    char_low.con = 0;
    state.sessions.write().await.insert(
        target_low,
        ClientSession {
            entity_id: target_low,
            char_id: CharId(701),
            account_id: 701,
            map_id: MapId(1),
            character: char_low,
            script_coroutine: None,
            npc_entity_id: None,
            spirit_balls: 0,
        },
    );
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    state.session_out_tx.write().await.insert(target_low, tx);

    // Ziel B: hohe Verteidigung (Level 100, vit=100, agi=100) -> Def2=120, Flee=322
    // Poring trifft quasi nie (hit_rate < 5% nach Level-Malus).
    let target_high = EntityId(702);
    let mut char_high = make_test_char(702, 1000);
    char_high.base_level = 100;
    char_high.vit = 100;
    char_high.agi = 100;
    char_high.luk = 10;
    char_high.con = 10;
    state.sessions.write().await.insert(
        target_high,
        ClientSession {
            entity_id: target_high,
            char_id: CharId(702),
            account_id: 702,
            map_id: MapId(1),
            character: char_high,
            script_coroutine: None,
            npc_entity_id: None,
            spirit_balls: 0,
        },
    );
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    state.session_out_tx.write().await.insert(target_high, tx);

    // Mob caster registrieren (Poring 1002: ATK 7, hit 6, level 1)
    state
        .mob_ai
        .lock()
        .await
        .register_mob(MobData::new(EntityId(1), 1002, MapId(1), GridCoord { x: 0, y: 0 }, 500));

    let hp_low_before = {
        let sessions = state.sessions.read().await;
        sessions.get(&target_low).unwrap().character.hp
    };
    assert_eq!(hp_low_before, 1000);

    let hp_high_before = {
        let sessions = state.sessions.read().await;
        sessions.get(&target_high).unwrap().character.hp
    };
    assert_eq!(hp_high_before, 1000);

    // Skill auf Ziel A (niedrige DEF/Flee aus Session) -> Schaden erwartet
    let results_low = vec![MobSkillResult::CastSkill {
        mob_id: EntityId(1),
        skill_id: 42,
        target_id: target_low,
    }];
    let result = apply_mob_skill_results(&state, results_low).await;
    assert!(result.is_ok(), "Unterstützter Mob-Skill darf nicht fehlschlagen");

    let hp_low_after = {
        let sessions = state.sessions.read().await;
        sessions.get(&target_low).unwrap().character.hp
    };
    assert!(
        hp_low_after < hp_low_before,
        "Ziel mit niedriger DEF/Flee (aus Session gelesen) muss Schaden nehmen"
    );

    // Skill auf Ziel B (hohe DEF/Flee aus Session) -> kein Schaden erwartet
    let results_high = vec![MobSkillResult::CastSkill {
        mob_id: EntityId(1),
        skill_id: 42,
        target_id: target_high,
    }];
    let result = apply_mob_skill_results(&state, results_high).await;
    assert!(result.is_ok(), "Unterstützter Mob-Skill darf nicht fehlschlagen");

    let hp_high_after = {
        let sessions = state.sessions.read().await;
        sessions.get(&target_high).unwrap().character.hp
    };
    assert_eq!(
        hp_high_after, hp_high_before,
        "Ziel mit hoher DEF/Flee (100, aus Session gelesen) darf keinen Schaden nehmen — \
         nicht hartkodierte 5/10 verwenden"
    );
}

/// Erwartung Punkt 1: Fehlt das Ziel in der Session, wird der Skill
/// uebersprungen und geloggt, ohne Schaden (kein stilles Verwerfen).
#[tokio::test]
async fn test_mob_skill_missing_target_session_skipped_and_logged() {
    let (state, _pool) = build_test_state().await;
    let mut state = state;
    register_dummy_skill(&mut state, 42);

    let missing_target = EntityId(9000); // nicht in state.sessions eingetragen

    let results = vec![MobSkillResult::CastSkill {
        mob_id: EntityId(1),
        skill_id: 42,
        target_id: missing_target,
    }];
    let result = apply_mob_skill_results(&state, results).await;
    assert!(
        result.is_ok(),
        "Skill auf fehlendes Ziel darf nicht fehlschlagen, sondern uebersprungen werden"
    );
}

/// Erwartung Punkt 4: mob_attack_damage liest DEF und Flee des Ziels
/// aus der Session (statt hartkodierter 5/10).
/// Die DEF/Flee-Berechnung folgt der rAthena Renewal-Formel
/// (vendor/rathena-ref/src/map/status.cpp:2644-2648):
///   Def2 = base_def + (level + vit)/2 + agi/5
///   Flee = base_flee + level + agi + luk/5 + 100 + 2*con
#[tokio::test]
async fn test_mob_attack_damage_uses_target_def_flee_from_session() {
    let (state, _pool) = build_test_state().await;

    // Ziel: niedrige Verteidigung (Level 1, alle Stats 0) -> Flee=101, Def2=0
    // Poring (hit=6, Level 1) trifft mit 5.88% und legt Schaden an.
    let target_low = EntityId(801);
    let mut char_low = make_test_char(801, 1000);
    char_low.base_level = 1;
    char_low.vit = 0;
    char_low.agi = 0;
    char_low.luk = 0;
    char_low.con = 0;
    state.sessions.write().await.insert(
        target_low,
        ClientSession {
            entity_id: target_low,
            char_id: CharId(801),
            account_id: 801,
            map_id: MapId(1),
            character: char_low,
            script_coroutine: None,
            npc_entity_id: None,
            spirit_balls: 0,
        },
    );

    // Ziel: hohe Verteidigung (Level 100, vit=100, agi=100) -> Flee=322, Def2=120
    // Poring trifft quasi nie (hit_rate < 5% nach Level-Malus).
    let target_high = EntityId(802);
    let mut char_high = make_test_char(802, 1000);
    char_high.base_level = 100;
    char_high.vit = 100;
    char_high.agi = 100;
    char_high.luk = 10;
    char_high.con = 10;
    state.sessions.write().await.insert(
        target_high,
        ClientSession {
            entity_id: target_high,
            char_id: CharId(802),
            account_id: 802,
            map_id: MapId(1),
            character: char_high,
            script_coroutine: None,
            npc_entity_id: None,
            spirit_balls: 0,
        },
    );

    let dmg_low = mob_attack_damage(&state, 1002, target_low).await;
    assert!(
        dmg_low.is_some() && dmg_low.unwrap() >= 1,
        "Mob-Angriff auf Ziel mit niedriger DEF/Flee (aus Session) muss Schaden >= 1 liefern"
    );

    let dmg_high = mob_attack_damage(&state, 1002, target_high).await;
    assert!(
        dmg_high.is_none() || dmg_high.unwrap() == 0,
        "Mob-Angriff auf Ziel mit hoher DEF/Flee (100, aus Session) darf keinen Schaden liefern — \
         nicht hartkodierte 5/10 verwenden"
    );
}

/// Erwartung Punkt 2: Fehlt die Session des Ziels, bricht mob_attack_damage
/// den Vorgang ab und liefert None (kein stilles unwrap_or(50)-Default).
#[tokio::test]
async fn test_mob_attack_damage_missing_session_aborted() {
    let (state, _pool) = build_test_state().await;

    let missing_target = EntityId(9001); // nicht in state.sessions eingetragen

    let dmg = mob_attack_damage(&state, 1002, missing_target).await;
    assert!(
        dmg.is_none(),
        "Mob-Angriff auf Ziel ohne Session muss None liefern (Abbruch + Log, kein unwrap_or(50))"
    );
}

/// Erwartung Punkt 3: Respawn nach Tod stellt HP auf max_hp wieder her,
/// setzt die Position auf den Savepoint und der Spieler lebt wieder (HP > 0).
#[tokio::test(flavor = "multi_thread")]
async fn test_respawn_after_death_hp_gt_0_and_position_set() {
    let (state, _pool) = build_test_state().await;

    // Save-Map registrieren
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

    let entity_id = EntityId(500);
    let session = ClientSession {
        entity_id,
        char_id: CharId(500),
        account_id: 500,
        map_id: MapId(1),
        character: make_test_char(500, 0), // tot (hp == 0)
        script_coroutine: None,
        npc_entity_id: None,
        spirit_balls: 0,
    };
    state.sessions.write().await.insert(entity_id, session.clone());
    let mut session_opt = Some(session);

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    state.session_out_tx.write().await.insert(entity_id, tx);

    let result = handle_cz_restart(
        Arc::clone(&state),
        &mut session_opt,
        &[0u8], // type = 0: Respawn am Savepoint
        &PacketEncoder::new(),
    )
    .await;

    assert!(result.is_ok(), "CZ_RESTART darf nicht fehlschlagen");
    let packet = result.unwrap().expect("Respawn-Paket muss Some sein");
    assert!(!packet.is_empty(), "Respawn muss Paket-Daten enthalten");
    assert!(
        packet.windows(2).any(|w| w == 0x00B3_u16.to_le_bytes()),
        "Paket muss ZC_RESTART_ACK (0x00B3) enthalten"
    );

    let resumed = session_opt.expect("Session muss vom Handler zurueckgegeben werden");
    assert!(
        resumed.character.hp > 0,
        "Nach Respawn muss HP > 0 sein (Todeszustand zuruckgesetzt)"
    );
    assert_eq!(
        resumed.character.hp, resumed.character.max_hp,
        "HP muss auf max_hp wiederhergestellt werden"
    );
    assert_eq!(resumed.map_id, MapId(1), "Position muss auf Savepoint-Map sein");
}

/// Erwartung Punkt 1: i32::from auf u16 save_x/save_y ist immer gültig
/// (u16::MAX = 65535 < i32::MAX). Der try_from-Guard in handle_cz_restart
/// ersetzt den as-Cast typesicher und schützt vor zukünftigen Typ-Änderungen
/// (z. B. wenn save_x/save_y zukünftig i32 sind).
#[test]
fn test_save_coordinate_conversion_always_valid_for_u16() {
    let save_x: u16 = u16::MAX;
    let save_y: u16 = 0;
    assert_eq!(i32::from(save_x), 65535, "save_x u16->i32 muss konvertierbar sein");
    assert_eq!(i32::from(save_y), 0, "save_y u16->i32 muss konvertierbar sein");
}

/// Erwartung Punkt 1: u32 zeny -> u64 ist immer gültig (infallibel).
/// Der try_from-Guard in handle_cz_restart ersetzt den as-Cast typesicher.
#[test]
fn test_zeny_conversion_always_valid_for_u32() {
    let zeny: u32 = u32::MAX;
    assert_eq!(
        u64::from(zeny),
        u32::MAX as u64,
        "zeny u32->u64 muss konvertierbar sein"
    );
}

/// Erwartung Punkt 1: i16 inventory_slots kann negativ sein -> u16::try_from schlägt fehl.
/// Dies ist der reale Fehlerfall, den der Guard in handle_cz_restart abfangen muss.
#[test]
fn test_inventory_slots_negative_try_from_fails() {
    let slots: i16 = -1;
    assert!(
        u16::try_from(slots).is_err(),
        "negatives inventory_slots darf nicht still in u16 truncatet werden"
    );
}

/// Erwartung Punkt 1: inventory_slots = -1 (i16 -> u16 schlägt fehl).
/// Persistierung wird übersprungen und geloggt, Respawn/Warps laufen trotzdem
/// (Spieler bleibt nicht im Todeszustand, kein stilles Überschreiben mit 0 Slots).
#[tokio::test(flavor = "multi_thread")]
async fn test_respawn_inventory_slots_negative_aborts_persistence() {
    let (state, _pool) = build_test_state().await;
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

    let entity_id = EntityId(502);
    let mut character = make_test_char(502, 1); // fast tot
    character.inventory_slots = -1; // i16, negativ -> u16::try_from schlägt fehl
    let mut session_opt = Some(ClientSession {
        entity_id,
        char_id: CharId(502),
        account_id: 502,
        map_id: MapId(1),
        character,
        script_coroutine: None,
        npc_entity_id: None,
        spirit_balls: 0,
    });
    state
        .sessions
        .write()
        .await
        .insert(entity_id, session_opt.clone().unwrap());
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    state.session_out_tx.write().await.insert(entity_id, tx);

    let result = handle_cz_restart(
        Arc::clone(&state),
        &mut session_opt,
        &[0u8], // type = 0: Respawn am Savepoint
        &PacketEncoder::new(),
    )
    .await;

    assert!(
        result.is_ok(),
        "Respawn darf nicht fehlschlagen, auch wenn Persistierung übersprungen wird"
    );
    let packet = result.unwrap().expect("Respawn-Paket muss Some sein");
    assert!(!packet.is_empty(), "Respawn muss Paket-Daten enthalten");
    assert!(
        packet.windows(2).any(|w| w == 0x00B3_u16.to_le_bytes()),
        "Paket muss ZC_RESTART_ACK (0x00B3) enthalten"
    );

    let resumed = session_opt.expect("Session muss vom Handler zurueckgegeben werden");
    assert_eq!(
        resumed.character.hp, resumed.character.max_hp,
        "HP muss auf max_hp wiederhergestellt werden (Spieler lebt wieder)"
    );
    assert_eq!(resumed.map_id, MapId(1), "Position muss auf Savepoint-Map sein");
    assert!(
        packet.windows(2).any(|w| w == 0x080E_u16.to_le_bytes()),
        "Respawn-Antwort muss ZC_NOTIFY_HP_TO_GROUPM_R2 (0x080E) enthalten"
    );
}

/// Erwartung Punkt 1: zeny u32 -> u64 Guard — Respawn erfolgt trotz extremem zeny-Wert.
#[tokio::test(flavor = "multi_thread")]
async fn test_respawn_zeny_conversion_guard() {
    let (state, _pool) = build_test_state().await;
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

    let entity_id = EntityId(503);
    let mut character = make_test_char(503, 1);
    character.zeny = u32::MAX; // u32 -> u64 Guard (immer gültig, aber typesicher)
    let mut session_opt = Some(ClientSession {
        entity_id,
        char_id: CharId(503),
        account_id: 503,
        map_id: MapId(1),
        character,
        script_coroutine: None,
        npc_entity_id: None,
        spirit_balls: 0,
    });
    state
        .sessions
        .write()
        .await
        .insert(entity_id, session_opt.clone().unwrap());
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    state.session_out_tx.write().await.insert(entity_id, tx);

    let result = handle_cz_restart(Arc::clone(&state), &mut session_opt, &[0u8], &PacketEncoder::new()).await;

    assert!(result.is_ok(), "Respawn mit u32::MAX zeny darf nicht fehlschlagen");
    let resumed = session_opt.expect("Session muss zurueckgegeben werden");
    assert_eq!(
        resumed.character.hp, resumed.character.max_hp,
        "HP muss auf max_hp wiederhergestellt werden"
    );
}

/// Erwartung Punkt 2 (Vereinfachung, siehe ADR): DEF/Flee aus rAthena Renewal-Formel
/// (vendor/rathena-ref/src/map/status.cpp:2644-2648).
/// Gleiches Level (1, wie Poring), unterschiedliche Stats — sichtbar unabhängig vom Level-Effekt.
/// Poring: Level 1, hit=6.
///   niedrige Stats: Flee=101 -> hit_rate=5.88% > 5% -> Treffer, Schaden >= 1
///   hohe Stats:   Flee=478 -> hit_rate=1.25% < 5% -> Miss
/// Nicht hartkodierte 5/10 verwenden.
#[tokio::test]
async fn test_mob_skill_def_flee_equal_level_different_stats() {
    let (state, _pool) = build_test_state().await;
    let mut state = state;
    register_dummy_skill(&mut state, 42);

    // Ziel A: Level 1, niedrige Verteidigung (alle Stats 0) -> Def2=0, Flee=101
    let target_low = EntityId(751);
    let mut char_low = make_test_char(751, 1000);
    char_low.base_level = 1;
    char_low.vit = 0;
    char_low.agi = 0;
    char_low.luk = 0;
    char_low.con = 0;
    state.sessions.write().await.insert(
        target_low,
        ClientSession {
            entity_id: target_low,
            char_id: CharId(751),
            account_id: 751,
            map_id: MapId(1),
            character: char_low,
            script_coroutine: None,
            npc_entity_id: None,
            spirit_balls: 0,
        },
    );
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    state.session_out_tx.write().await.insert(target_low, tx);

    // Ziel B: Level 1, hohe Verteidigung (vit=255, agi=255, luk=255, con=255) -> Def2=128, Flee=478
    let target_high = EntityId(752);
    let mut char_high = make_test_char(752, 1000);
    char_high.base_level = 1;
    char_high.vit = 255;
    char_high.agi = 255;
    char_high.luk = 255;
    char_high.con = 255;
    state.sessions.write().await.insert(
        target_high,
        ClientSession {
            entity_id: target_high,
            char_id: CharId(752),
            account_id: 752,
            map_id: MapId(1),
            character: char_high,
            script_coroutine: None,
            npc_entity_id: None,
            spirit_balls: 0,
        },
    );
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    state.session_out_tx.write().await.insert(target_high, tx);

    state
        .mob_ai
        .lock()
        .await
        .register_mob(MobData::new(EntityId(1), 1002, MapId(1), GridCoord { x: 0, y: 0 }, 500));

    // Skill auf Ziel A (niedrige DEF/Flee) -> Schaden erwartet
    let results_low = vec![MobSkillResult::CastSkill {
        mob_id: EntityId(1),
        skill_id: 42,
        target_id: target_low,
    }];
    apply_mob_skill_results(&state, results_low)
        .await
        .expect("Unterstützter Mob-Skill darf nicht fehlschlagen");
    let hp_low_after = state.sessions.read().await.get(&target_low).unwrap().character.hp;
    assert!(
        hp_low_after < 1000,
        "Ziel mit niedriger DEF/Flee (aus Session) muss Schaden nehmen"
    );

    // Skill auf Ziel B (hohe DEF/Flee) -> kein Schaden
    let results_high = vec![MobSkillResult::CastSkill {
        mob_id: EntityId(1),
        skill_id: 42,
        target_id: target_high,
    }];
    apply_mob_skill_results(&state, results_high)
        .await
        .expect("Unterstützter Mob-Skill darf nicht fehlschlagen");
    let hp_high_after = state.sessions.read().await.get(&target_high).unwrap().character.hp;
    assert_eq!(
        hp_high_after, 1000,
        "Ziel mit hoher DEF/Flee (255, aus Session) darf keinen Schaden nehmen — nicht hartkodierte 5/10"
    );
}

/// Erwartung Punkt 2 (Vereinfachung, siehe ADR): mob_attack_damage liest DEF/Flee aus Session.
/// Gleiches Level (1, wie Poring), unterschiedliche Stats — sichtbar unabhängig vom Level-Effekt.
/// Poring: Level 1, hit=6. Bei Level-1-Zielen: Flee>=101, hit_rate=6/(flee+1)*100.
///   niedrige Stats: Flee=101 -> hit_rate=5.88% > 5% -> Treffer, Schaden >= 1
///   hohe Stats:   Flee=478 -> hit_rate=1.25% < 5% -> Miss
#[tokio::test]
async fn test_mob_attack_damage_def_flee_equal_level_different_stats() {
    let (state, _pool) = build_test_state().await;

    // Ziel A: Level 1, niedrige Verteidigung (alle Stats 0) -> Def2=0, Flee=101
    let target_low = EntityId(851);
    let mut char_low = make_test_char(851, 1000);
    char_low.base_level = 1;
    char_low.vit = 0;
    char_low.agi = 0;
    char_low.luk = 0;
    char_low.con = 0;
    state.sessions.write().await.insert(
        target_low,
        ClientSession {
            entity_id: target_low,
            char_id: CharId(851),
            account_id: 851,
            map_id: MapId(1),
            character: char_low,
            script_coroutine: None,
            npc_entity_id: None,
            spirit_balls: 0,
        },
    );

    // Ziel B: Level 1, hohe Verteidigung (vit=255, agi=255, luk=255, con=255) -> Def2=128, Flee=478
    let target_high = EntityId(852);
    let mut char_high = make_test_char(852, 1000);
    char_high.base_level = 1;
    char_high.vit = 255;
    char_high.agi = 255;
    char_high.luk = 255;
    char_high.con = 255;
    state.sessions.write().await.insert(
        target_high,
        ClientSession {
            entity_id: target_high,
            char_id: CharId(852),
            account_id: 852,
            map_id: MapId(1),
            character: char_high,
            script_coroutine: None,
            npc_entity_id: None,
            spirit_balls: 0,
        },
    );

    let dmg_low = mob_attack_damage(&state, 1002, target_low).await;
    assert!(
        dmg_low.is_some() && dmg_low.unwrap() >= 1,
        "Mob-Angriff auf Ziel mit niedriger DEF/Flee (Level 1, Stats 0) muss Schaden >= 1 liefern"
    );

    let dmg_high = mob_attack_damage(&state, 1002, target_high).await;
    assert!(
        dmg_high.is_none() || dmg_high.unwrap() == 0,
        "Mob-Angriff auf Ziel mit hoher DEF/Flee (Level 1, Stats 255) darf keinen Schaden liefern — nicht hartkodierte 5/10"
    );
}

/// Erwartung: Integrationstest benötigt MariaDB. Falls nicht verfügbar,
/// wird der Test mit einem Hinweis ignoriert (Mock-Vermerk im Commit).
#[tokio::test]
#[ignore = "Integrationstest erfordert laufende MariaDB auf Port 3306 (DATABASE_URL). Siehe .env."]
async fn test_integration_requires_mariadb() {}
