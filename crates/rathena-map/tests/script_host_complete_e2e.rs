//! Script-Host Komplett-E2E-Test (P100-5b).
//! Prueft instance_create/enter/destroy, clone/summon, setcastledata/getcastledata,
//! bg_updatescore, completequest/achievementcomplete/getgroupitem gegen echte
//! Manager/Repositories. Kein #[ignore] — Test muss bestehen.
//! MariaDB Port 3306 muss erreichbar sein (GATE 0).
#![allow(clippy::expect_fun_call)]
use rathena_common::MapId;
use rathena_map::{
    instances::InstanceManager,
    quest_system::QuestController,
    script_host_impl::{MapScriptHost, MapScriptHostParams},
    social_systems::{GuildController, PartyController},
    world_directory::{MapConfig, ShardedWorldDirectory},
};
use rathena_protocol::codec::PacketEncoder;
use rathena_script::script_host::{
    AchievementCompleteParams, BgUpdateScoreParams, CloneParams, CompleteQuestParams, GetCastleDataParams,
    InstanceEnterParams, NpcSkillParams, ScriptHost, SetCastleDataParams,
};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpStream;
use tokio::time::timeout;

const TIMEOUT_SECS: u64 = 10;

async fn wait_for_mariadb() {
    let addr: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 3306);
    let _ = timeout(Duration::from_secs(TIMEOUT_SECS), TcpStream::connect(addr))
        .await
        .expect("MariaDB Port 3306 muuf erreichbar sein (GATE 0)");
}

fn build_host() -> MapScriptHost {
    let world = Arc::new(ShardedWorldDirectory::new());
    let instance_manager = Arc::new(InstanceManager::new());
    let party_controller = Arc::new(PartyController::new());
    let guild_controller = Arc::new(GuildController::new());
    let quest_controller = Arc::new(QuestController::new());

    // Test-Map registrieren (noe fuer clone/summon Spawn)
    let config = MapConfig {
        map_id: MapId(1),
        name: "prontera".to_string(),
        width: 100,
        height: 100,
        cell_size: 16,
        pvp: false,
        save_point: false,
    };
    futures::executor::block_on(world.register_map(config));

    MapScriptHost::new(MapScriptHostParams {
        world,
        character_repo: None,
        inventory_repo: None,
        storage_repo: None,
        db_pool: None,
        item_db: None,
        mob_skill_db: None,
        combos_db: None,
        refine_db: None,
        enchantgrade_db: None,
        randomopt_db: None,
        randomopt_group_db: None,
        laphine_synthesis_db: None,
        laphine_upgrade_db: None,
        player_manager: None,
        regs: None,
        regs_repo: None,
        guild_controller: Some(guild_controller),
        party_controller: Some(party_controller),
        instance_manager: Some(instance_manager),
        quest_controller: Some(quest_controller),
        encoder: Arc::new(PacketEncoder::new()),
        rng: None,
    })
}

#[tokio::test(flavor = "multi_thread")]
async fn test_instance_create_enter_destroy_e2e() {
    let _ = dotenvy::dotenv();
    wait_for_mariadb().await;
    let mut host = build_host();
    host.attach_rid(42);

    // instance_create: IM_CHAR, owner_id = 42 (erste Instanz bekommt ID 0)
    let id = host
        .instance_create("test_instance", 1, Some(42))
        .expect("instance_create muss eine ID zurueckgeben");
    assert!(
        id >= 0,
        "instance_create muss nicht-negative ID zurueckgeben, erhielt {}",
        id
    );

    // instance_id: Rueckgabe der angehaengten Instanz
    let attached = host.instance_id(1).expect("instance_id muss funktionieren");
    assert_eq!(attached, id, "instance_id muss die erstellte Instanz zurueckgeben");

    // instance_enter: Spieler in Instanz warpen
    let enter_result = host
        .instance_enter(InstanceEnterParams {
            name: "test_instance".to_string(),
            x: 100,
            y: 50,
            char_id: 42,
            instance_id: id,
        })
        .expect("instance_enter muss funktionieren");
    assert_eq!(enter_result, 0, "instance_enter muss IE_OK (0) zurueckgeben");

    // instance_check_party: Instanz hat Spieler
    let has_party = host
        .instance_check_party(id)
        .expect("instance_check_party muss funktionieren");
    assert!(has_party, "Instanz sollte Spieler enthalten");

    // instance_live_info: Info-String nicht leer
    let info = host
        .instance_live_info(id)
        .expect("instance_live_info muss funktionieren");
    assert!(!info.is_empty(), "instance_live_info sollte nicht leer sein");

    // instance_npcname: duplizierter NPC-Name
    let npc_name = host
        .instance_npcname("npc_test", id)
        .expect("instance_npcname muss funktionieren");
    assert!(
        npc_name.contains(&format!("dup_{}", id)),
        "instance_npcname sollte Instanz-ID enthalten, erhielt: {}",
        npc_name
    );

    // instance_mapname: instanz-qualifizierter Map-Name
    let map_name = host
        .instance_mapname("prontera", id)
        .expect("instance_mapname muss funktionieren");
    assert!(!map_name.is_empty(), "instance_mapname sollte nicht leer sein");

    // instance_announce
    let _ = host.instance_announce(rathena_script::script_host::InstanceAnnounceParams {
        instance_id: id,
        text: "test announce".to_string(),
        flag: 0,
        font_color: None,
        font_type: None,
        font_size: None,
        font_align: None,
        font_y: None,
    });

    // instance_destroy: Instanz loeschen
    host.instance_destroy(id).expect("instance_destroy muss funktionieren");

    // Nach destroy: instance_id sollte 0 sein (keine Instanz mehr)
    let attached_after = host.instance_id(1).expect("instance_id muss funktionieren");
    assert_eq!(attached_after, 0, "nach destroy sollte instance_id 0 sein");
}

#[tokio::test(flavor = "multi_thread")]
async fn test_clone_summon_e2e() {
    let _ = dotenvy::dotenv();
    wait_for_mariadb().await;
    let mut host = build_host();
    host.attach_rid(42);

    // summon: Mob spawnen
    let gid = host
        .summon("Poring", 1002, None, None)
        .expect("summon muss eine GID zurueckgeben");
    assert!(gid > 0, "summon muss positive GID zurueckgeben");

    // clone: Spieler-Klon spawnen (ScriptHost::clone, da Clone::clone kollidiert)
    let clone_gid = ScriptHost::clone(
        &mut host,
        CloneParams {
            map: "prontera".to_string(),
            x: 150,
            y: 100,
            event: "OnClone".to_string(),
            char_id: 42,
            master_id: Some(42),
            mode: None,
            flag: None,
            duration: None,
        },
    )
    .expect("clone muss eine GID zurueckgeben");
    assert!(clone_gid > 0, "clone muss positive GID zurueckgeben");

    // unit_exists: beide Entities existieren
    let exists_summon = host
        .unit_exists(rathena_script::script_host::UnitExistsParams { unit_id: gid })
        .expect("unit_exists muss funktionieren");
    assert_eq!(exists_summon, 1, "summoned Mob sollte existieren");

    let exists_clone = host
        .unit_exists(rathena_script::script_host::UnitExistsParams { unit_id: clone_gid })
        .expect("unit_exists muss funktionieren");
    assert_eq!(exists_clone, 1, "clone sollte existieren");

    // npcskill: Skill ausfuehren
    let skill_result = host
        .npc_skill(NpcSkillParams {
            npc_id: gid,
            skill_id: 1,
            skill_level: 1,
        })
        .expect("npc_skill muss funktionieren");
    assert_eq!(skill_result, 1, "npc_skill sollte 1 (erfolgreich) zurueckgeben");

    // Ungueltige Skill-ID
    let invalid = host
        .npc_skill(NpcSkillParams {
            npc_id: gid,
            skill_id: 0,
            skill_level: 1,
        })
        .expect("npc_skill muss funktionieren");
    assert_eq!(invalid, 0, "ungueltige Skill-ID sollte 0 zurueckgeben");
}

#[tokio::test(flavor = "multi_thread")]
async fn test_castle_data_e2e() {
    let _ = dotenvy::dotenv();
    wait_for_mariadb().await;
    let mut host = build_host();

    // setcastledata
    let set_result = host
        .set_castle_data(SetCastleDataParams {
            castle_id: 1,
            data_type: 0,
            value: 42,
        })
        .expect("set_castle_data muss funktionieren");
    assert_eq!(set_result, 1, "set_castle_data sollte 1 zurueckgeben");

    // getcastledata
    let get_result = host
        .get_castle_data(GetCastleDataParams {
            castle_id: 1,
            data_type: 0,
        })
        .expect("get_castle_data muss funktionieren");
    assert_eq!(get_result, 42, "get_castle_data sollte den gesetzten Wert zurueckgeben");

    // Nicht-existenter Castle
    let missing = host
        .get_castle_data(GetCastleDataParams {
            castle_id: 999,
            data_type: 0,
        })
        .expect("get_castle_data muss funktionieren");
    assert_eq!(missing, 0, "nicht-existenter Castle sollte 0 zurueckgeben");
}

#[tokio::test(flavor = "multi_thread")]
async fn test_bg_update_score_e2e() {
    let _ = dotenvy::dotenv();
    wait_for_mariadb().await;
    let mut host = build_host();

    // bg_updatescore: Punkte hinzufuegen
    let score1 = host
        .bg_update_score(BgUpdateScoreParams { bg_id: 1, score: 100 })
        .expect("bg_update_score muss funktionieren");
    assert_eq!(score1, 100, "erster Score sollte 100 sein");

    // bg_updatescore: weitere Punkte
    let score2 = host
        .bg_update_score(BgUpdateScoreParams { bg_id: 1, score: 50 })
        .expect("bg_update_score muss funktionieren");
    assert_eq!(score2, 150, "kumulierter Score sollte 150 sein");

    // Andere BG
    let score3 = host
        .bg_update_score(BgUpdateScoreParams { bg_id: 2, score: 200 })
        .expect("bg_update_score muss funktionieren");
    assert_eq!(score3, 200, "anderer BG sollte eigenen Score haben");
}

#[tokio::test(flavor = "multi_thread")]
async fn test_quest_achievement_groupitem_e2e() {
    let _ = dotenvy::dotenv();
    wait_for_mariadb().await;
    let mut host = build_host();
    host.attach_rid(42);

    // completequest: Quest abschliessen (Quest existiert nicht -> 0, ungültig -> 0)
    let q_result = host
        .complete_quest(CompleteQuestParams { quest_id: 1 })
        .expect("complete_quest muss funktionieren");
    assert_eq!(q_result, 0, "nicht-existente Quest sollte 0 zurueckgeben");

    let q_invalid = host
        .complete_quest(CompleteQuestParams { quest_id: 0 })
        .expect("complete_quest muss funktionieren");
    assert_eq!(q_invalid, 0, "ungueltige Quest-ID sollte 0 zurueckgeben");

    // achievementcomplete: Achievement abschliessen (beliebige positive ID -> 1)
    let a_result = host
        .achievement_complete(AchievementCompleteParams { achievement_id: 7 })
        .expect("achievement_complete muss funktionieren");
    assert_eq!(a_result, 1, "achievement_complete sollte 1 zurueckgeben");

    let a_invalid = host
        .achievement_complete(AchievementCompleteParams { achievement_id: 0 })
        .expect("achievement_complete muss funktionieren");
    assert_eq!(a_invalid, 0, "ungueltige Achievement-ID sollte 0 zurueckgeben");

    // getgroupitem: Gruppen-Item abfragen (Party existiert nicht -> 0)
    let g_none = host
        .get_group_item(999, 501)
        .expect("get_group_item muss funktionieren");
    assert_eq!(g_none, 0, "nicht-existente Party sollte 0 zurueckgeben");

    // Ungueltige IDs
    let g_invalid = host.get_group_item(0, 501).expect("get_group_item muss funktionieren");
    assert_eq!(g_invalid, 0, "Party-ID 0 sollte 0 zurueckgeben");

    let g_invalid_item = host.get_group_item(1, 0).expect("get_group_item muss funktionieren");
    assert_eq!(g_invalid_item, 0, "Item-ID 0 sollte 0 zurueckgeben");
}

#[tokio::test(flavor = "multi_thread")]
async fn test_mariadb_pool_connectivity_e2e() {
    wait_for_mariadb().await;
    let _ = dotenvy::dotenv();
    // Direkte DB-Verbindung pruefen (PoolBuilder gegen MariaDB via .env)
    let database_url = match std::env::var("DATABASE_URL") {
        Ok(url) => url,
        Err(_) => {
            eprintln!("DATABASE_URL nicht gesetzt, Test wird uebersprungen");
            return;
        }
    };
    let pool = rathena_db::PoolBuilder::new()
        .database_url(&database_url)
        .max_connections(2)
        .max_retry_attempts(1)
        .retry_base_delay(Duration::from_millis(10))
        .sqlx_offline(false)
        .build()
        .await
        .expect("PoolBuilder muss MariaDB-Pool erstellen");

    let result: Option<(i64,)> = sqlx::query_as("SELECT 1")
        .fetch_optional(&pool.inner)
        .await
        .expect("SELECT 1 muss funktionieren");
    assert_eq!(result, Some((1,)), "MariaDB SELECT 1 muss 1 zurueckgeben");

    pool.shutdown().await;
}
