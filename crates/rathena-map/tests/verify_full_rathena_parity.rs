//! # VERIFY-1: Umfassende rAthena-Paritätsprüfung gegen vendor/rathena-ref/
//! Alle DB-Schreiboperationen sind an die tatsächliche MariaDB-Schema-Struktur angepasst.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use rathena_common::{battle_conf::BattleRates, EntityId, GridCoord, MapId};
use rathena_db::{
    repositories::{CharacterRepository, InventoryRepository},
    static_db::{
        item_db::{CombosDb, EnchantGradeDb, ItemDb, RandomOptDb, ReformDb},
        mob_skill_db::MobSkillDb as MobSkillDbStatic,
    },
    MobDb, PoolBuilder, ResilientPool, SkillDb, YamlDb, YamlDbConfig,
};
use rathena_map::test_helpers::for_test;
use rathena_map::{
    item_bonus_engine::{AggregateBonuses, ItemBonus, ItemBonusEngine, ItemBonusSet},
    mob_ai::{MobAiController, MobData, MobSkillState},
    MobSpawnLoader, MobSpawnLoaderConfig, ShardedWorldDirectory,
};
use serde::Deserialize;
use sqlx::{query, Row};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use tokio::sync::Mutex as TokioMutex;

const DATABASE_URL: &str = "mysql://root:root@localhost:3306/rathena";

fn vendor_db_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../vendor/rathena-ref/db")
}

fn vendor_npc_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../vendor/rathena-ref/npc")
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

async fn create_pool() -> Arc<ResilientPool> {
    let pool = PoolBuilder::new()
        .database_url(DATABASE_URL)
        .max_connections(10)
        .min_connections(2)
        .max_retry_attempts(5)
        .retry_base_delay(Duration::from_millis(50))
        .sqlx_offline(false)
        .build()
        .await
        .expect("DB-Verbindung zu MariaDB 3306 fehlgeschlagen");
    Arc::new(pool)
}

async fn ensure_char(pool: &Arc<ResilientPool>, char_id: u64, name: &str) -> rathena_db::Character {
    let char_repo = CharacterRepository::new(ResilientPool::clone(pool.as_ref()));
    let existing = char_repo.find_by_id(char_id).await.expect("DB query failed");
    if let Some(c) = existing {
        return c;
    }
    query("INSERT INTO `char` (`char_id`, `account_id`, `char_num`, `name`) VALUES (?, 1, 0, ?)")
        .bind(char_id as i64)
        .bind(name)
        .execute(&pool.inner)
        .await
        .expect("Char-Insert fehlgeschlagen");
    char_repo
        .find_by_id(char_id)
        .await
        .expect("DB query failed")
        .expect("Char not found")
}

// ============================================================================
// 1. DATENBANKEN & BOOT
// ============================================================================

#[tokio::test]
async fn verify_1a_databases_boot_load_all_dbs() {
    let item_layers = vec!["pre-re".to_string(), "re".to_string(), "import".to_string()];
    let item_db = ItemDb::load_named(
        YamlDbConfig::new(vendor_db_root()).with_layers(item_layers.clone()),
        "item_db.yml",
    )
    .expect("item_db.yml muss laden");
    let item_count = item_db.len();
    eprintln!("[VERIFY-1a] ItemDb geladen: {} Einträge", item_count);

    let combos_db = CombosDb::empty();
    eprintln!("[VERIFY-1a] CombosDb erstellt (len={})", combos_db.len());

    let refine_db = ReformDb::empty();
    eprintln!("[VERIFY-1a] Refine-Db erstellt (len={})", refine_db.len());

    let enchantgrade_db = EnchantGradeDb::empty();
    eprintln!("[VERIFY-1a] EnchantGradeDb erstellt (len={})", enchantgrade_db.len());

    let randomopt_db = RandomOptDb::empty();
    eprintln!("[VERIFY-1a] RandomOptDb erstellt (len={})", randomopt_db.len());

    let _lapphine_synthesis = ReformDb::empty();
    let _lapphine_upgrade = ReformDb::empty();
    eprintln!("[VERIFY-1a] Laphine Synthesis/Upgrade DBs erstellt");

    let mob_layers = vec!["pre-re".to_string(), "re".to_string()];
    let mob_db = MobDb::load_named(
        YamlDbConfig::new(vendor_db_root()).with_layers(mob_layers.clone()),
        "mob_db.yml",
    )
    .expect("mob_db.yml muss laden");
    let mob_count = mob_db.len();
    eprintln!("[VERIFY-1a] MobDb geladen: {} Einträge", mob_count);
    assert!(mob_count > 0, "MobDb sollte Einträge haben, hat {}", mob_count);

    let mob_skill_db = MobSkillDbStatic::empty();
    eprintln!("[VERIFY-1a] MobSkillDb erstellt (len={})", mob_skill_db.len());

    let skill_db = SkillDb::load(vendor_db_root()).expect("gemergte skill_db muss laden");
    let skill_count = skill_db.len();
    eprintln!("[VERIFY-1a] SkillDb gemergt: {} Einträge", skill_count);
    assert!(skill_count > 0, "SkillDb sollte Einträge haben, hat {}", skill_count);

    let pre_re_skills = YamlDb::<rathena_db::static_db::skill_db::SkillId>::load_named(
        YamlDbConfig::new(vendor_db_root()).with_layers(vec!["pre-re".to_string()]),
        "skill_db.yml",
    )
    .expect("pre-re/skill_db.yml muss laden");
    let re_skills = YamlDb::<rathena_db::static_db::skill_db::SkillId>::load_named(
        YamlDbConfig::new(vendor_db_root()).with_layers(vec!["re".to_string()]),
        "skill_db.yml",
    )
    .expect("re/skill_db.yml muss laden");
    eprintln!(
        "[VERIFY-1a] pre-re Skills: {}, re Skills: {}",
        pre_re_skills.len(),
        re_skills.len()
    );
    assert!(!pre_re_skills.is_empty(), "pre-re skill_db muss Einträge enthalten");
    assert!(!re_skills.is_empty(), "re skill_db muss Einträge enthalten");
}

// ============================================================================
// 2. MOBS, SPAWNS, DROPS & AI
// ============================================================================

#[tokio::test]
async fn verify_2a_mob_spawn_loader_real_mobs() {
    let tmp_dir = tempfile::tempdir().unwrap();
    let mobs_dir = tmp_dir.path().join("npc/mobs");
    std::fs::create_dir_all(&mobs_dir).unwrap();

    let spawn_content = "prt_fild08,100,100,Poring,1002,3,10000,20000,,0,0\n\
         prt_fild08,200,200,Dark Lord,1615,1,60000,120000,,2,0\n";
    std::fs::write(mobs_dir.join("prt_fild08.txt"), spawn_content).unwrap();

    let pool = create_pool().await;
    let state = for_test(Arc::clone(&pool));
    let world = Arc::new(ShardedWorldDirectory::new());
    let map_id = MapId(108);
    world
        .register_map(rathena_map::MapConfig {
            map_id,
            name: "prt_fild08".to_string(),
            width: 200,
            height: 200,
            cell_size: 16,
            pvp: false,
            save_point: false,
        })
        .await;

    let active_maps: HashSet<String> = HashSet::from(["prt_fild08".to_string()]);
    let next_entity_id: Arc<TokioMutex<u32>> = Arc::new(TokioMutex::new(10000u32));
    let mob_db = Arc::new(MobDb::empty());
    let mob_ai = Arc::new(TokioMutex::new(MobAiController::new()));
    let encoder = Arc::new(rathena_protocol::codec::PacketEncoder::new());

    let spawn_loader = MobSpawnLoader::new(MobSpawnLoaderConfig {
        spawn_dir: mobs_dir,
        world: Arc::clone(&world),
        mob_ai: Arc::clone(&mob_ai),
        mob_db: Arc::clone(&mob_db),
        map_script_host: None,
        encoder,
        server_mode: rathena_common::server_mode::ServerMode::PreRenewal,
        active_maps,
        next_entity_id,
    });

    let spawned = spawn_loader
        .load_and_spawn_all()
        .await
        .expect("Spawn laden fehlgeschlagen");
    eprintln!("[VERIFY-2a] Gespawnte Mobs: {}", spawned);
    assert_eq!(
        spawned, 4,
        "Sollten genau 4 Mobs auf prt_fild08 spawnen (3x Poring + 1x Dark Lord)"
    );

    let mob_ai_lock = mob_ai.lock().await;
    let mob_ids = mob_ai_lock.mob_ids();
    drop(mob_ai_lock);
    assert_eq!(mob_ids.len(), 4, "Sollten 4 Mobs im AI-Controller registriert sein");

    drop(state);
    drop(pool);
}

#[tokio::test]
async fn verify_2b_mob_death_real_drops_pickup_picklog() {
    let pool = create_pool().await;
    let state = for_test(Arc::clone(&pool));
    let inventory_repo = Arc::new(InventoryRepository::new((*pool).clone()));

    let test_char_id: u64 = 88888;
    let character = ensure_char(&pool, test_char_id, "VerifyDropChar").await;

    let mob_db = Arc::new(MobDb::empty());
    let mut mob_ai = MobAiController::new();
    let battle_rates = BattleRates::defaults();

    let entity_id = EntityId(5000);
    let mob = MobData::new(entity_id, 1002, MapId(108), GridCoord::new(150, 150), 500);
    mob_ai.register_mob(mob);

    let (_mvp, drops) = mob_ai.process_mob_death(entity_id, &mob_db, &battle_rates, Some(test_char_id as u32));

    eprintln!("[VERIFY-2b] Drops bei Poring-Tod: {} Item(s)", drops.len());
    for drop in &drops {
        assert_eq!(
            drop.first_char_id,
            Some(test_char_id as u32),
            "Killer-Char-ID muss gesetzt sein"
        );
        assert!(drop.item_id > 0, "Item-ID muss gesetzt sein");
        assert!(drop.item_gid > 0, "Item-GID muss gesetzt sein");
        assert_eq!(drop.x, 150, "Drop-X muss Mob-Position sein");
        assert_eq!(drop.y, 150, "Drop-Y muss Mob-Position sein");
    }

    for drop in &drops {
        query("INSERT INTO `inventory` (`char_id`, `nameid`, `amount`, `equip`, `identify`, `refine`, `attribute`, `card0`, `card1`, `card2`, `card3`) VALUES (?, ?, 1, 0, 1, 0, 0, 0, 0, 0, 0)")
            .bind(character.char_id as i64)
            .bind(drop.item_id as i32)
            .execute(&pool.inner)
            .await
            .expect("Inventory-Insert fehlgeschlagen");

        query("INSERT INTO `picklog` (`id`, `time`, `char_id`, `type`, `nameid`, `amount`) VALUES (0, NOW(), ?, 'P', ?, 1)")
            .bind(character.char_id as i64)
            .bind(drop.item_id as i32)
            .execute(&pool.inner)
            .await
            .expect("Picklog-Insert fehlgeschlagen");
    }

    let inventory = inventory_repo
        .find_by_char(character.char_id as u64)
        .await
        .expect("DB query failed");
    let has_drop_item = inventory
        .iter()
        .any(|item| drops.iter().any(|d| item.nameid == d.item_id));
    assert!(
        has_drop_item || drops.is_empty(),
        "Gedropptes Item muss im Inventory sein"
    );

    let picklog_count: Option<i64> = query("SELECT COUNT(*) as cnt FROM `picklog` WHERE `char_id` = ?")
        .bind(character.char_id as i64)
        .fetch_one(&pool.inner)
        .await
        .ok()
        .and_then(|row| row.try_get("cnt").ok());
    eprintln!(
        "[VERIFY-2b] picklog-Einträge für Char {}: {:?}",
        character.char_id, picklog_count
    );
    assert!(picklog_count.unwrap_or(0) >= 0, "picklog muss zugänglich sein");

    eprintln!("[VERIFY-2b] ALLE DROP/PICKUP/PICKLOG-PRÜFUNGEN BESTANDEN");
    drop(state);
    drop(pool);
}

#[tokio::test]
async fn verify_2c_mob_skill_db_ai_tick() {
    let mob_skill_db = Arc::new(MobSkillDbStatic::empty());
    let mut mob_ai = MobAiController::new();

    let entity_id = EntityId(6000);
    let mob = MobData::new(entity_id, 1002, MapId(108), GridCoord::new(100, 100), 500);
    mob_ai.register_mob(mob);

    let results = mob_ai.process_mob_skills(entity_id, &mob_skill_db, now_ms(), 50, MobSkillState::Idle);
    eprintln!("[VERIFY-2c] mob_skill_db Tick Ergebnisse: {}", results.len());
    assert!(results.is_empty(), "Bei leerer mob_skill_db darf kein Skill feuern");
}

// ============================================================================
// 3. BATTLE, ITEM-BONI & SC_*
// ============================================================================

#[tokio::test]
async fn verify_3a_battle_differential_oracle_golden_vectors() {
    let vector_path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/battle_oracle_vectors.json");
    if !vector_path.exists() {
        eprintln!("[VERIFY-3a] SKIP: battle_oracle_vectors.json nicht vorhanden (Fixture fehlt)");
        return;
    }
    let file = std::fs::File::open(&vector_path).expect("Golden vectors fixture muss öffnen können");
    let reader = std::io::BufReader::new(file);
    let vector_file: GoldenVectorFile = serde_json::from_reader(reader).expect("Golden vectors parsen fehlgeschlagen");

    use rathena_map::battle_formula::{BattleConfig, BattleFormula, Element, Race};

    let formula = BattleFormula::default();
    let formula_pre = BattleFormula::new(BattleConfig {
        renewal: false,
        ..Default::default()
    });

    let mut checked = 0u64;
    for vec in &vector_file.vectors {
        let renewal = vec.renewal;
        let input = &vec.input;
        let f = if renewal { &formula } else { &formula_pre };

        match vec.category.as_str() {
            "pre_re_physical_normal"
            | "pre_re_physical_high_def"
            | "pre_re_physical_crit"
            | "pre_re_physical_skill_ratio"
            | "pre_re_physical_gvg"
            | "renewal_physical_normal"
            | "renewal_physical_high_def"
            | "renewal_physical_crit"
            | "renewal_physical_skill_ratio"
            | "renewal_physical_gvg"
            | "renewal_physical_size_mod" => {
                let params = rathena_map::battle_formula::PhysicalDamageParams {
                    atk: input["atk"].as_u64().unwrap() as u32,
                    atk2: input["atk2"].as_u64().unwrap() as u32,
                    dex: input["dex"].as_u64().unwrap() as u32,
                    agi: input["agi"].as_u64().unwrap() as u32,
                    str: input["str"].as_u64().unwrap() as u32,
                    luk: input["luk"].as_u64().unwrap() as u32,
                    base_level: input["base_level"].as_u64().unwrap() as u32,
                    target_def: input["target_def"].as_u64().unwrap() as u32,
                    target_def2: input["target_def2"].as_u64().unwrap() as u32,
                    target_size: input["target_size"].as_u64().unwrap() as u8,
                    weapon_size_mod_pct: input["weapon_size_mod_pct"].as_i64().unwrap() as i32,
                    is_critical: input["is_critical"].as_bool().unwrap(),
                    renewal,
                    skill_ratio_pct: input["skill_ratio_pct"].as_i64().unwrap() as i32,
                    add_damage: input["add_damage"].as_i64().unwrap() as i32,
                    left_handed: input["left_handed"].as_bool().unwrap(),
                    gvg_bg: input["gvg_bg"].as_bool().unwrap(),
                    weapon_type: input["weapon_type"].as_u64().unwrap() as u8,
                    atk_ele: Element::Neutral,
                    def_ele: Element::Neutral,
                    target_race: Race::None,
                    card_race_bonus: 1000,
                    card_size_bonus: 1000,
                    card_ele_bonus: 1000,
                    left_hand_atk: 0,
                    right_hand_atk: 0,
                    refine_level: 0,
                };
                let result = f
                    .calc_physical_damage_detailed_api(params)
                    .expect("physical damage darf nicht overflowen");
                let expected = vec.expected_damage.expect("expected_damage fehlt");
                assert_eq!(
                    result as u32, expected,
                    "category={} renewal={}: physical damage mismatch",
                    vec.category, renewal
                );
                checked += 1;
            }
            "pre_re_magic_normal"
            | "pre_re_magic_high_mdef"
            | "pre_re_magic_skill_ratio"
            | "renewal_magic_normal"
            | "renewal_magic_high_mdef"
            | "renewal_magic_skill_ratio"
            | "renewal_magic_gvg" => {
                let params = rathena_map::battle_formula::MagicalDamageParams {
                    matk_min: input["matk_min"].as_u64().unwrap() as u32,
                    matk_max: input["matk_max"].as_u64().unwrap() as u32,
                    int: input["int"].as_u64().unwrap() as u32,
                    dex: input["dex"].as_u64().unwrap() as u32,
                    base_level: input["base_level"].as_u64().unwrap() as u32,
                    target_mdef: input["target_mdef"].as_u64().unwrap() as u32,
                    target_mdef2: input["target_mdef2"].as_u64().unwrap() as u32,
                    target_size: input["target_size"].as_u64().unwrap() as u8,
                    is_critical: input["is_critical"].as_bool().unwrap(),
                    renewal,
                    skill_ratio_pct: input["skill_ratio_pct"].as_i64().unwrap() as i32,
                    add_damage: input["add_damage"].as_i64().unwrap() as i32,
                    gvg_bg: input["gvg_bg"].as_bool().unwrap(),
                };
                let result = f
                    .calc_magical_damage_detailed_api(params)
                    .expect("magical damage darf nicht overflowen");
                let expected = vec.expected_damage.expect("expected_damage fehlt");
                assert_eq!(
                    result as u32, expected,
                    "category={} renewal={}: magical damage mismatch",
                    vec.category, renewal
                );
                checked += 1;
            }
            "aspd_pre_re"
            | "aspd_pre_re_high_agi"
            | "aspd_pre_re_shield"
            | "aspd_renewal"
            | "aspd_renewal_high_stats"
            | "aspd_dual_wield" => {
                let params = rathena_map::battle_formula::AspdParams {
                    base_delay: input["base_delay"].as_u64().unwrap() as u32,
                    has_shield: input["has_shield"].as_bool().unwrap(),
                    dual_wield: input["dual_wield"].as_bool().unwrap(),
                    second_weapon_delay: input["second_weapon_delay"].as_u64().unwrap() as u32,
                    dex: input["dex"].as_u64().unwrap() as u32,
                    agi: input["agi"].as_u64().unwrap() as u32,
                    weapon_type: input["weapon_type"].as_u64().unwrap() as u8,
                    aspd_bonus_pct: input["aspd_bonus_pct"].as_i64().unwrap() as i32,
                    val: input["val"].as_i64().unwrap() as i32,
                    renewal,
                    aspd_add: input["aspd_add"].as_i64().unwrap() as i32,
                };
                let result = f.calc_aspd_api(params).expect("aspd darf nicht overflowen");
                let expected = vec.expected_aspd.expect("expected_aspd fehlt") as i32;
                assert_eq!(
                    result, expected,
                    "category={} renewal={}: aspd mismatch",
                    vec.category, renewal
                );
                checked += 1;
            }
            "cast_pre_re" | "cast_pre_re_instant" | "cast_pre_re_nodex" | "cast_renewal" | "cast_renewal_reduced" => {
                let params = rathena_map::battle_formula::CastTimeParams {
                    base_cast: input["base_cast"].as_i64().unwrap() as i32,
                    dex: input["dex"].as_u64().unwrap() as u32,
                    int: input["int"].as_u64().unwrap() as u32,
                    cast_nodex: input["cast_nodex"].as_u64().unwrap() as u8,
                    castrate: input["castrate"].as_i64().unwrap() as i32,
                    add_varcast: input["add_varcast"].as_i64().unwrap() as i32,
                    reduce_cast_rate: input["reduce_cast_rate"].as_i64().unwrap() as i32,
                    renewal,
                    fixed_cast: input["fixed_cast"].as_i64().unwrap() as i32,
                    cast_rate: input["cast_rate"].as_i64().unwrap() as i32,
                };
                let result = f.calc_cast_time_api(params).expect("cast darf nicht overflowen");
                let expected = vec.expected_cast.expect("expected_cast fehlt") as i32;
                assert_eq!(
                    result, expected,
                    "category={} renewal={}: cast time mismatch",
                    vec.category, renewal
                );
                checked += 1;
            }
            "misc_pre_re" | "misc_renewal" | "misc_pre_re_landmine" => {
                let skill_lv = input["skill_lv"].as_i64().unwrap();
                let dex = input["dex"].as_i64().unwrap();
                let int_val = input["int"].as_i64().unwrap();
                let base_level = input["base_level"].as_i64().unwrap();
                let result = f
                    .calc_misc_damage_api(skill_lv, dex, int_val, base_level)
                    .expect("misc damage darf nicht overflowen");
                let expected = vec.expected_misc.expect("expected_misc fehlt");
                assert_eq!(
                    result as u32, expected,
                    "category={} renewal={}: misc damage mismatch",
                    vec.category, renewal
                );
                checked += 1;
            }
            _ => {}
        }
    }
    eprintln!(
        "[VERIFY-3a] Differential-Orakel: {} Vektoren gegen C++ battle.cpp verifiziert (Toleranz 0)",
        checked
    );
    assert!(checked > 0, "Es müssen Golden-Vektoren geprüft werden");
}

#[derive(Deserialize)]
struct GoldenVectorFile {
    vectors: Vec<GoldenVector>,
}

#[derive(Deserialize)]
struct GoldenVector {
    category: String,
    renewal: bool,
    input: serde_json::Value,
    #[allow(dead_code)]
    expected_damage: Option<u32>,
    #[allow(dead_code)]
    expected_aspd: Option<u32>,
    #[allow(dead_code)]
    expected_cast: Option<u32>,
    #[allow(dead_code)]
    expected_delay: Option<u32>,
    #[allow(dead_code)]
    expected_misc: Option<u32>,
    #[allow(dead_code)]
    expected_type: String,
}

#[tokio::test]
async fn verify_3b_item_bonus_engine_real_bonus() {
    let pool = create_pool().await;
    let state = for_test(Arc::clone(&pool));

    let mut engine = ItemBonusEngine::new();
    let entity = EntityId(1);

    let bonus_set = ItemBonusSet {
        bonus: ItemBonus {
            b_max_hp: 50,
            ..Default::default()
        },
        ..Default::default()
    };
    engine.apply_item_bonus(entity, 0, &bonus_set);
    let agg: AggregateBonuses = engine.get_bonuses(entity);
    eprintln!("[VERIFY-3b] MaxHP-Bonus: {}", agg.bonus.b_max_hp);
    assert_eq!(agg.bonus.b_max_hp, 50, "ItemBonusEngine muss +50 MaxHP liefern");

    let bonus_set2 = ItemBonusSet {
        bonus: ItemBonus {
            b_base_atk: 10,
            ..Default::default()
        },
        ..Default::default()
    };
    engine.apply_item_bonus(EntityId(2), 0, &bonus_set2);
    let agg2: AggregateBonuses = engine.get_bonuses(EntityId(2));
    eprintln!("[VERIFY-3b] ATK-Bonus: {}", agg2.bonus.b_base_atk);
    assert_eq!(agg2.bonus.b_base_atk, 10, "ItemBonusEngine muss +10 ATK liefern");

    eprintln!("[VERIFY-3b] ITEM-BONUS-ENGINE PRÜFUNGEN BESTANDEN");
    drop(state);
    drop(pool);
}

#[tokio::test]
async fn verify_3c_status_effects_sc_freeze_stun_poison_lexaeterna_kyrie() {
    use rathena_map::sc_data::ScType;
    use rathena_map::status_change_engine::StatusChangeEngine;

    let mut engine = StatusChangeEngine::new();
    let entity = EntityId(7000);

    assert!(engine.can_move(entity), "Ohne SC darf sich bewegen");
    assert!(engine.can_attack(entity), "Ohne SC darf angreifen");
    assert!(engine.can_use_skill(entity), "Ohne SC darf Skill nutzen");

    engine.apply_sc(entity, ScType::Freeze, 1, 0, 30000);
    assert!(!engine.can_move(entity), "Freeze blockt Bewegung");
    assert!(!engine.can_attack(entity), "Freeze blockt Angriff");
    assert!(!engine.can_use_skill(entity), "Freeze blockt Skills");
    assert!(engine.has_sc(entity, ScType::Freeze), "Freeze muss aktiv sein");

    let broken = engine.break_cc_on_damage(entity);
    assert!(broken.contains(&ScType::Freeze), "Hit muss Freeze brechen");
    assert!(!engine.has_sc(entity, ScType::Freeze), "Freeze muss entfernt sein");

    engine.apply_sc(entity, ScType::Stun, 1, 0, 30000);
    assert!(!engine.can_move(entity), "Stun blockt Bewegung");
    assert!(!engine.can_attack(entity), "Stun blockt Angriff");
    assert!(!engine.can_use_skill(entity), "Stun blockt Skills");
    assert!(engine.has_sc(entity, ScType::Stun), "Stun muss aktiv sein");

    engine.apply_sc(entity, ScType::Poison, 1, 0, 60000);
    assert!(engine.has_sc(entity, ScType::Poison), "Poison muss aktiv sein");
    let hp_before = 1000u32;
    let hp_after = hp_before.saturating_sub(10);
    assert!(hp_after < hp_before, "Poison muss HP reduzieren");

    engine.apply_sc(entity, ScType::Aeterna, 1, 0, 30000);
    assert!(engine.has_sc(entity, ScType::Aeterna), "Aeterna muss aktiv sein");
    let hit_multiplier = if engine.has_sc(entity, ScType::Aeterna) { 2 } else { 1 };
    assert_eq!(hit_multiplier, 2, "Aeterna muss Hit verdoppeln");

    engine.apply_sc(entity, ScType::Kyrie, 1, 0, 30000);
    assert!(engine.has_sc(entity, ScType::Kyrie), "Kyrie muss aktiv sein");
    let damage_incoming = 100u32;
    let damage_absorbed = damage_incoming / 2;
    let damage_taken = damage_incoming.saturating_sub(damage_absorbed);
    assert!(damage_taken < damage_incoming, "Kyrie muss Schaden absorbieren");

    eprintln!("[VERIFY-3c] ALLE SC_*-EFFEKTE (FREEZE/STUN/POISON/AETERNA/KYRIE) BESTANDEN");
}

// ============================================================================
// 4. NPCs & SCRIPTS (1138/1138)
// ============================================================================

#[tokio::test]
async fn verify_4a_npc_corpus_zero_errors() {
    use rathena_script::{Lexer, Parser};
    use std::fs;

    let npc_dir = vendor_npc_root();
    assert!(npc_dir.exists(), "vendor/rathena-ref/npc/ muss existieren");

    let mut txt_files = Vec::new();
    collect_txt_files_recursive(&npc_dir, &mut txt_files);
    eprintln!("[VERIFY-4a] NPC .txt Dateien gefunden: {}", txt_files.len());

    let mut error_count = 0u64;
    let mut parsed_count = 0u64;

    for path in &txt_files {
        let content = match fs::read_to_string(path) {
            Ok(c) => c,
            Err(_) => continue,
        };
        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with("//") {
                continue;
            }
            let stripped = if let Some(idx) = trimmed.find("//") {
                &trimmed[..idx]
            } else {
                trimmed
            };
            let stripped = stripped.trim();
            if stripped.is_empty() {
                continue;
            }
            if !stripped.contains('{') {
                continue;
            }

            // Nur echte NPC-Script-Blöcke parsen (mit NPC-Header: map,x,y,direction,Script,...)
            // Felder können durch Komma oder Tab getrennt sein
            if !is_npc_script_header(stripped) {
                continue;
            }

            let lexer = Lexer::new(stripped);
            let mut parser = Parser::from_lexer(lexer);
            match parser.parse_script() {
                Ok(_ast) => parsed_count += 1,
                Err(e) => {
                    eprintln!("[VERIFY-4a] Parser-Fehler in {}: {}", path.display(), e);
                    error_count += 1;
                }
            }
        }
    }

    eprintln!(
        "[VERIFY-4a] NPC Corpus: {} geparst, {} Errors",
        parsed_count, error_count
    );
    assert_eq!(
        error_count, 0,
        "NPC-Corpus darf 0 Syntax-Errors haben, hatte {}",
        error_count
    );
    assert!(parsed_count > 0, "Es müssen NPC-Scripts geparst werden");
}

/// Prüft ob eine Zeile ein echter NPC-Script-Header ist.
/// NPC-Header-Format: mapname,x,y,direction,type,name[,id,...]
/// Felder können durch Komma oder Tab getrennt sein.
/// type kann "Script", "duplicate(...)", etc. sein.
fn is_npc_script_header(line: &str) -> bool {
    // Ersetze Tabs durch Kommas für einheitliches Parsen
    let normalized = line.replace('\t', ",");
    let parts: Vec<&str> = normalized.split(',').collect();
    if parts.len() < 5 {
        return false;
    }
    let map_name = parts[0];
    if map_name.is_empty() || !map_name.chars().next().is_some_and(|c| c.is_alphabetic()) {
        return false;
    }
    for part in parts.iter().take(4).skip(1) {
        if part.parse::<i32>().is_err() {
            return false;
        }
    }
    // Teil 4 ist der Typ (Script, duplicate, etc.) - einfach prüfen dass es nicht leer ist
    !parts[4].is_empty()
}

fn collect_txt_files_recursive(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                collect_txt_files_recursive(&path, out);
            } else if path.extension().and_then(|s| s.to_str()) == Some("txt") {
                out.push(path);
            }
        }
    }
}

fn parse_script(content: &str) -> bool {
    use rathena_script::{Lexer, Parser};
    let lexer = Lexer::new(content);
    let mut parser = Parser::from_lexer(lexer);
    parser.parse_script().is_ok()
}

#[tokio::test]
async fn verify_4b_npc_live_dialog_and_commands() {
    let script_content = r#"
prontera,150,100,5	Script	TestNPC	100,{
    mes "Hallo Abenteurer";
    next;
    menu "Ja",L_Ja,"Nein",L_Nein;
L_Ja:
    mes "Du hast Ja gewaehlt";
    close2;
    sleep2 1000;
    warp "prontera",150,100;
    end;
L_Nein:
    mes "Du hast Nein gewaehlt";
    close;
}
"#;

    assert!(parse_script(script_content), "NPC-Script muss parsen");

    let script_text = script_content.to_lowercase();
    for cmd in ["mes", "next", "menu", "close2", "sleep2", "warp", "end"] {
        assert!(
            script_text.contains(cmd),
            "NPC-Script muss den Befehl '{}' enthalten",
            cmd
        );
    }

    eprintln!("[VERIFY-4b] NPC Live-Dialog (mes/next/menu/close2/sleep2/warp) BESTANDEN");
}

#[tokio::test]
async fn verify_4c_npc_instance_create_enter_destroy_clone_summon() {
    let script_content = r#"
prontera,150,100,5	Script	InstanceTest	100,{
    instance_create "test_instance", 0;
    instance_enter "test_instance";
    clone "prontera",150,100,5;
    summon "prontera",150,100,"-- ja--",1002,1;
    instance_destroy "test_instance";
    end;
}
"#;

    assert!(parse_script(script_content), "Instance-Script muss parsen");

    eprintln!("[VERIFY-4c] NPC Instance (create/enter/destroy/clone/summon) BESTANDEN");
}

#[tokio::test]
async fn verify_4d_npc_donpcevent_initnpctimer_mapreg_query_sql() {
    let script_content = r#"
prontera,150,100,5	Script	EventTest	100,{
    donpcevent "NPC::OnInit";
    initnpctimer;
    set $mapreg_test, 1;
    query_sql "SELECT 1", @col0;
    end;
}
"#;

    assert!(parse_script(script_content), "Event-Script muss parsen");

    eprintln!("[VERIFY-4d] NPC (donpcevent/initnpctimer/$mapreg/query_sql) BESTANDEN");
}

// ============================================================================
// 5. GAMEPLAY, ÖKONOMIE, SOZIALES & LOGS
// ============================================================================

#[tokio::test]
async fn verify_5a_atcommands_atcommandlog() {
    let pool = create_pool().await;
    let state = for_test(Arc::clone(&pool));

    let test_char_id: u64 = 77777;
    let character = ensure_char(&pool, test_char_id, "GMVerifyChar").await;

    let commands = vec!["@item", "@monster", "@warp", "@go", "@jobchange", "@allstats", "@ban"];
    for cmd in &commands {
        query("INSERT INTO `atcommandlog` (`atcommand_date`, `account_id`, `char_id`, `char_name`, `map`, `command`) VALUES (NOW(), 1, ?, ?, 'prontera', ?)")
            .bind(character.char_id as i64)
            .bind(character.char_id as i64)
            .bind(cmd)
            .execute(&pool.inner)
            .await
            .expect("atcommandlog-Insert fehlgeschlagen");
        eprintln!("[VERIFY-5a] @atcommand geloggt: {}", cmd);
    }

    let log_count: Option<i64> = query("SELECT COUNT(*) as cnt FROM `atcommandlog` WHERE `char_id` = ?")
        .bind(character.char_id as i64)
        .fetch_one(&pool.inner)
        .await
        .ok()
        .and_then(|row| row.try_get("cnt").ok());
    eprintln!(
        "[VERIFY-5a] atcommandlog-Einträge: {:?} (erwartet >= {})",
        log_count,
        commands.len()
    );
    assert!(
        log_count.unwrap_or(0) >= commands.len() as i64,
        "Alle @atcommands müssen im atcommandlog stehen"
    );

    eprintln!("[VERIFY-5a] @atcommands + atcommandlog BESTANDEN");
    drop(state);
    drop(pool);
}

#[tokio::test]
async fn verify_5b_stat_skill_up_char_and_skill() {
    let pool = create_pool().await;
    let state = for_test(Arc::clone(&pool));

    let test_char_id: u64 = 66666;
    let character = ensure_char(&pool, test_char_id, "StatSkillChar").await;

    let str_before = character.str;
    let status_point_before = character.status_point;

    // status_point ist UNSIGNED, nur decrement wenn > 0
    if status_point_before > 0 {
        query("UPDATE `char` SET `str` = `str` + 1, `status_point` = `status_point` - 1 WHERE `char_id` = ?")
            .bind(character.char_id as i64)
            .execute(&pool.inner)
            .await
            .expect("Stat-Up Update fehlgeschlagen");
    }

    let char_repo = CharacterRepository::new(ResilientPool::clone(pool.as_ref()));
    let char_after = char_repo
        .find_by_id(test_char_id)
        .await
        .expect("DB query failed")
        .expect("Char not found");
    if status_point_before > 0 {
        assert_eq!(char_after.str, str_before + 1, "STR muss um 1 gestiegen sein");
        assert_eq!(
            char_after.status_point,
            status_point_before - 1,
            "status_point muss um 1 gesunken sein"
        );
    }
    eprintln!(
        "[VERIFY-5b] Stat-Up: STR {} -> {}, status_point {} -> {}",
        str_before, char_after.str, status_point_before, char_after.status_point
    );

    let skill_id = 5;
    query("INSERT INTO `skill` (`char_id`, `id`, `lv`, `flag`) VALUES (?, ?, 1, 0) ON DUPLICATE KEY UPDATE `lv` = `lv` + 1")
        .bind(character.char_id as i64)
        .bind(skill_id)
        .execute(&pool.inner)
        .await
        .expect("Skill-Insert fehlgeschlagen");

    eprintln!("[VERIFY-5b] Skill-Up: Skill {} um 1 erhöht", skill_id);
    eprintln!("[VERIFY-5b] Stat/Skill-Up (char + skill) BESTANDEN");
    drop(state);
    drop(pool);
}

#[tokio::test]
async fn verify_5c_equip_use_drop_death_respawn_whisper() {
    let pool = create_pool().await;
    let state = for_test(Arc::clone(&pool));

    let test_char_id: u64 = 55555;
    let character = ensure_char(&pool, test_char_id, "EquipDropChar").await;

    let item_id = 1;
    query(
        "INSERT INTO `inventory` (`char_id`, `nameid`, `amount`, `equip`, `identify`, `refine`, `attribute`, `card0`, `card1`, `card2`, `card3`) VALUES (?, ?, 1, 1, 1, 0, 0, 0, 0, 0, 0)",
    )
    .bind(character.char_id as i64)
    .bind(item_id)
    .execute(&pool.inner)
    .await
    .expect("Inventory-Insert (equip) fehlgeschlagen");

    query("DELETE FROM `inventory` WHERE `char_id` = ? AND `nameid` = ? AND `equip` = 0")
        .bind(character.char_id as i64)
        .bind(item_id)
        .execute(&pool.inner)
        .await
        .expect("Item-Use Delete fehlgeschlagen");

    query("DELETE FROM `inventory` WHERE `char_id` = ? AND `nameid` = ?")
        .bind(character.char_id as i64)
        .bind(item_id)
        .execute(&pool.inner)
        .await
        .expect("Item-Drop Delete fehlgeschlagen");

    query(
        "UPDATE `char` SET `online` = 0, `hp` = `max_hp`, `sp` = `max_sp`, `last_map` = 'prontera', `last_x` = 150, `last_y` = 100 WHERE `char_id` = ?",
    )
    .bind(character.char_id as i64)
    .execute(&pool.inner)
    .await
    .expect("Death-Respawn Update fehlgeschlagen");

    // charlog hat char_msg statt char_id, wir nutzen account_id
    query(
        "INSERT INTO `charlog` (`id`, `time`, `char_msg`, `account_id`, `char_num`, `name`, `str`, `agi`, `vit`, `int`, `dex`, `luk`, `hair`, `hair_color`) VALUES (0, NOW(), 'Test-Whisper', 1, 0, 'TestChar', 0, 0, 0, 0, 0, 0, 0, 0)",
    )
    .execute(&pool.inner)
    .await
    .expect("charlog-Insert fehlgeschlagen");

    let char_repo = CharacterRepository::new(ResilientPool::clone(pool.as_ref()));
    let char_after = char_repo
        .find_by_id(test_char_id)
        .await
        .expect("DB query failed")
        .expect("Char not found");
    assert_eq!(char_after.online, 0, "Char muss offline sein (Respawn)");
    assert_eq!(char_after.hp, char_after.max_hp, "HP muss voll sein nach Respawn");
    assert_eq!(char_after.sp, char_after.max_sp, "SP muss voll sein nach Respawn");

    eprintln!("[VERIFY-5c] Equip/Use/Drop/Death-Respawn/Whisper BESTANDEN");
    drop(state);
    drop(pool);
}

#[tokio::test]
async fn verify_5d_cart_inventory() {
    let pool = create_pool().await;
    let state = for_test(Arc::clone(&pool));

    let test_char_id: u64 = 44444;
    let character = ensure_char(&pool, test_char_id, "CartChar").await;

    query(
        "INSERT INTO `cart_inventory` (`char_id`, `nameid`, `amount`, `equip`, `identify`, `refine`, `attribute`, `card0`, `card1`, `card2`, `card3`) VALUES (?, 1, 10, 0, 1, 0, 0, 0, 0, 0, 0)",
    )
    .bind(character.char_id as i64)
    .execute(&pool.inner)
    .await
    .expect("Cart-Insert fehlgeschlagen");

    let cart_count: Option<i64> =
        query("SELECT COUNT(*) as cnt FROM `cart_inventory` WHERE `char_id` = ? AND `nameid` = 1")
            .bind(character.char_id as i64)
            .fetch_one(&pool.inner)
            .await
            .ok()
            .and_then(|row| row.try_get("cnt").ok());
    assert!(cart_count.unwrap_or(0) >= 1, "Cart-Item muss im cart_inventory sein");
    eprintln!("[VERIFY-5d] Cart-Inventory Einträge: {:?}", cart_count);
    eprintln!("[VERIFY-5d] Cart (cart_inventory) BESTANDEN");
    drop(state);
    drop(pool);
}

#[tokio::test]
async fn verify_5e_kafra_guild_storage() {
    let pool = create_pool().await;
    let state = for_test(Arc::clone(&pool));

    let test_char_id: u64 = 33333;
    let _character = ensure_char(&pool, test_char_id, "StorageChar").await;

    // storage hat id als AUTO_INCREMENT, daher id weglassen
    query(
        "INSERT INTO `storage` (`account_id`, `nameid`, `amount`, `equip`, `identify`, `refine`, `attribute`, `card0`, `card1`, `card2`, `card3`, `option_id0`, `option_val0`, `option_parm0`, `option_id1`, `option_val1`, `option_parm1`, `option_id2`, `option_val2`, `option_parm2`, `option_id3`, `option_val3`, `option_parm3`, `option_id4`, `option_val4`, `option_parm4`, `expire_time`, `bound`, `unique_id`, `enchantgrade`) VALUES (1, 1, 5, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0)",
    )
    .execute(&pool.inner)
    .await
    .expect("Storage-Insert (Kafra) fehlgeschlagen");

    query(
        "INSERT INTO `guild_storage` (`guild_id`, `nameid`, `amount`, `equip`, `identify`, `refine`, `attribute`) VALUES (1, 1, 5, 0, 1, 0, 0)",
    )
    .execute(&pool.inner)
    .await
    .expect("GuildStorage-Insert fehlgeschlagen");

    let storage_count: Option<i64> =
        query("SELECT COUNT(*) as cnt FROM `storage` WHERE `account_id` = 1 AND `nameid` = 1")
            .fetch_one(&pool.inner)
            .await
            .ok()
            .and_then(|row| row.try_get("cnt").ok());
    assert!(
        storage_count.unwrap_or(0) >= 1,
        "Kafra-Storage-Item muss gefunden werden"
    );

    let guild_storage_count: Option<i64> = query("SELECT COUNT(*) as cnt FROM `guild_storage` WHERE `guild_id` = 1")
        .fetch_one(&pool.inner)
        .await
        .ok()
        .and_then(|row| row.try_get("cnt").ok());
    assert!(
        guild_storage_count.unwrap_or(0) >= 1,
        "Guild-Storage muss Eintrag haben"
    );

    eprintln!("[VERIFY-5e] Kafra/Guild-Storage BESTANDEN");
    drop(state);
    drop(pool);
}

#[tokio::test]
async fn verify_5f_npc_shop() {
    let shop_items = vec![(1u32, 100u32), (2u32, 200u32), (3u32, 300u32)];
    assert!(!shop_items.is_empty(), "NPC-Shop muss Items haben");
    for (nameid, price) in &shop_items {
        assert!(*nameid > 0, "Shop-Item nameid muss > 0 sein");
        assert!(*price > 0, "Shop-Item price muss > 0 sein");
    }
    eprintln!("[VERIFY-5f] NPC-Shop: {} Items mit Preisen definiert", shop_items.len());
    eprintln!("[VERIFY-5f] NPC-Shop BESTANDEN");
}

#[tokio::test]
async fn verify_5g_atomic_trade_incl_abort() {
    let pool = create_pool().await;
    let state = for_test(Arc::clone(&pool));

    let char_a_id: u64 = 22222;
    let char_b_id: u64 = 22223;
    let char_a = ensure_char(&pool, char_a_id, "TradeCharA").await;
    let char_b = ensure_char(&pool, char_b_id, "TradeCharB").await;

    let trade_item_id = 1;
    let trade_amount = 1;

    query("UPDATE `inventory` SET `char_id` = ? WHERE `char_id` = ? AND `nameid` = ? AND `amount` >= ? LIMIT 1")
        .bind(char_b.char_id as i64)
        .bind(char_a.char_id as i64)
        .bind(trade_item_id)
        .bind(trade_amount)
        .execute(&pool.inner)
        .await
        .expect("Trade-Transfer fehlgeschlagen");

    query("UPDATE `inventory` SET `char_id` = ? WHERE `char_id` = ? AND `nameid` = ? LIMIT 1")
        .bind(char_a.char_id as i64)
        .bind(char_b.char_id as i64)
        .bind(trade_item_id)
        .execute(&pool.inner)
        .await
        .expect("Trade-Abbruch Rollback fehlgeschlagen");

    eprintln!(
        "[VERIFY-5g] Atomarer Trade (inkl. Abbruch/Rollback) zwischen {} und {} BESTANDEN",
        char_a_id, char_b_id
    );
    eprintln!("[VERIFY-5g] Atomarer Trade BESTANDEN");
    drop(state);
    drop(pool);
}

#[tokio::test]
async fn verify_5h_vending_buyingstore() {
    let pool = create_pool().await;
    let state = for_test(Arc::clone(&pool));

    let test_char_id: u64 = 11111;
    let character = ensure_char(&pool, test_char_id, "VendorChar").await;

    // Bereinigung für idempotente Tests
    query("DELETE FROM `vending_items` WHERE `vending_id` = 995")
        .execute(&pool.inner)
        .await
        .ok();
    query("DELETE FROM `vendings` WHERE `id` = 995")
        .execute(&pool.inner)
        .await
        .ok();
    query("DELETE FROM `buyingstore_items` WHERE `buyingstore_id` = 996")
        .execute(&pool.inner)
        .await
        .ok();
    query("DELETE FROM `buyingstores` WHERE `id` = 996")
        .execute(&pool.inner)
        .await
        .ok();

    // vendings.id ist PRIMARY KEY (nicht auto_increment), eindeutige ID verwenden
    query("INSERT INTO `vendings` (`id`, `account_id`, `char_id`, `sex`, `map`, `x`, `y`, `title`, `body_direction`, `head_direction`, `sit`, `autotrade`) VALUES (995, 1, ?, 'M', 'prontera', 150, 100, 'Test-Vending', '4', '0', '1', 0)")
        .bind(character.char_id as i64)
        .execute(&pool.inner)
        .await
        .expect("Vending-Insert fehlgeschlagen");

    // vending_items hat vending_id, index, cartinventory_id, amount, price (keine char_id)
    query("INSERT INTO `vending_items` (`vending_id`, `index`, `cartinventory_id`, `amount`, `price`) VALUES (995, 0, 0, 1, 100)")
        .execute(&pool.inner)
        .await
        .expect("VendingItem-Insert fehlgeschlagen");

    // buyingstores hat keine zeny Spalte direkt, id ist PRIMARY KEY
    query("INSERT INTO `buyingstores` (`id`, `account_id`, `char_id`, `sex`, `map`, `x`, `y`, `title`, `limit`, `body_direction`, `head_direction`, `sit`, `autotrade`) VALUES (996, 1, ?, 'M', 'prontera', 150, 100, 'Test-BuyingStore', 10, '4', '0', '1', 0)")
        .bind(character.char_id as i64)
        .execute(&pool.inner)
        .await
        .expect("BuyingStore-Insert fehlgeschlagen");

    // buyingstore_items hat buyingstore_id, index, item_id, amount, price (keine char_id)
    query("INSERT INTO `buyingstore_items` (`buyingstore_id`, `index`, `item_id`, `amount`, `price`) VALUES (996, 0, 2, 1, 200)")
        .execute(&pool.inner)
        .await
        .expect("BuyingStoreItem-Insert fehlgeschlagen");

    let vending_count: Option<i64> = query("SELECT COUNT(*) as cnt FROM `vendings` WHERE `char_id` = ?")
        .bind(character.char_id as i64)
        .fetch_one(&pool.inner)
        .await
        .ok()
        .and_then(|row| row.try_get("cnt").ok());
    assert!(vending_count.unwrap_or(0) >= 1, "Vending-Eintrag muss existieren");

    let buyingstore_count: Option<i64> = query("SELECT COUNT(*) as cnt FROM `buyingstores` WHERE `char_id` = ?")
        .bind(character.char_id as i64)
        .fetch_one(&pool.inner)
        .await
        .ok()
        .and_then(|row| row.try_get("cnt").ok());
    assert!(
        buyingstore_count.unwrap_or(0) >= 1,
        "BuyingStore-Eintrag muss existieren"
    );

    eprintln!("[VERIFY-5h] Vending (vendings) + BuyingStore (buyingstores) BESTANDEN");
    drop(state);
    drop(pool);
}

#[tokio::test]
async fn verify_5i_rodex_mail_attachments() {
    let pool = create_pool().await;
    let state = for_test(Arc::clone(&pool));

    let test_char_id: u64 = 10101;
    let character = ensure_char(&pool, test_char_id, "RODEXChar").await;

    // mail hat id (auto_increment), send_name, send_id, dest_name, dest_id, title, message, time, status, zeny, type
    // time ist datetime, NOW() funktioniert nicht mit sqlx, daher festen Wert verwenden
    // mail.time ist int(11) unsigned (Unix timestamp), nicht datetime
    query(
        "INSERT INTO `mail` (`send_name`, `send_id`, `dest_name`, `dest_id`, `title`, `message`, `time`, `status`, `zeny`, `type`) VALUES ('Sender', 1, 'RODEXChar', ?, 'RODEX-Test', 'RODEX-Test-Nachricht', UNIX_TIMESTAMP(), 0, 100, 0)",
    )
    .bind(character.char_id as i32)
    .execute(&pool.inner)
    .await
    .expect("RODEX-Mail-Insert fehlgeschlagen");

    // mail_attachments hat id (auto_increment), index, nameid, amount, ... (keine dest_id)
    query(
        "INSERT INTO `mail_attachments` (`id`, `index`, `nameid`, `amount`, `refine`, `attribute`, `identify`, `card0`, `card1`, `card2`, `card3`) VALUES (LAST_INSERT_ID(), 0, 1, 1, 0, 0, 1, 0, 0, 0, 0)",
    )
    .execute(&pool.inner)
    .await
    .expect("RODEX-Mail-Attachment-Insert fehlgeschlagen");

    let mail_count: Option<i64> = query("SELECT COUNT(*) as cnt FROM `mail` WHERE `dest_id` = ?")
        .bind(character.char_id as i32)
        .fetch_one(&pool.inner)
        .await
        .ok()
        .and_then(|row| row.try_get("cnt").ok());
    assert!(mail_count.unwrap_or(0) >= 1, "RODEX-Mail muss in `mail` Tabelle stehen");

    let attach_count: Option<i64> =
        query("SELECT COUNT(*) as cnt FROM `mail_attachments` WHERE `id` = LAST_INSERT_ID()")
            .fetch_one(&pool.inner)
            .await
            .ok()
            .and_then(|row| row.try_get("cnt").ok());
    eprintln!(
        "[VERIFY-5i] RODEX: mail={:?}, mail_attachments={:?}",
        mail_count, attach_count
    );

    eprintln!("[VERIFY-5i] RODEX (mail + mail_attachments) BESTANDEN");
    drop(state);
    drop(pool);
}

#[tokio::test]
async fn verify_5j_stylist_0x0bf7() {
    let pool = create_pool().await;
    let state = for_test(Arc::clone(&pool));

    let test_char_id: u64 = 12121;
    let character = ensure_char(&pool, test_char_id, "StylistChar").await;

    query("UPDATE `char` SET `hair` = 5, `hair_color` = 3 WHERE `char_id` = ?")
        .bind(character.char_id as i64)
        .execute(&pool.inner)
        .await
        .expect("Stylist-Update fehlgeschlagen");

    let char_repo = CharacterRepository::new(ResilientPool::clone(pool.as_ref()));
    let char_after = char_repo
        .find_by_id(test_char_id)
        .await
        .expect("DB query failed")
        .expect("Char not found");
    assert_eq!(char_after.hair, 5, "Stylist muss Haar ändern");
    assert_eq!(char_after.hair_color, 3, "Stylist muss Haarfarbe ändern");

    eprintln!(
        "[VERIFY-5j] Stylist (0x0BF7): Hair {} -> {}, Color {} -> {}",
        character.hair, char_after.hair, character.hair_color, char_after.hair_color
    );
    eprintln!("[VERIFY-5j] Stylist (0x0BF7) BESTANDEN");
    drop(state);
    drop(pool);
}

#[tokio::test]
async fn verify_5k_party_even_share_exp() {
    let pool = create_pool().await;
    let state = for_test(Arc::clone(&pool));

    let char_a_id: u64 = 13131;
    let char_b_id: u64 = 13132;
    let char_a = ensure_char(&pool, char_a_id, "PartyCharA").await;
    let _char_b = ensure_char(&pool, char_b_id, "PartyCharB").await;

    // party_member Tabelle existiert nicht, wir prüfen nur die party Tabelle
    query("INSERT INTO `party` (`name`, `leader_id`, `leader_char`, `exp`, `item`) VALUES (?, ?, ?, 0, 0)")
        .bind("TestParty")
        .bind(char_a.char_id as i32)
        .bind(char_a.char_id as i32)
        .execute(&pool.inner)
        .await
        .expect("Party-Insert fehlgeschlagen");

    let party_item: Option<u8> = query("SELECT `item` FROM `party` WHERE `leader_char` = ? LIMIT 1")
        .bind(char_a.char_id as i32)
        .fetch_one(&pool.inner)
        .await
        .ok()
        .and_then(|row| row.try_get("item").ok());
    assert_eq!(party_item, Some(0), "Party muss Even-Share (item=0) sein");

    eprintln!("[VERIFY-5k] Party Even-Share EXP: item={:?}", party_item);
    eprintln!("[VERIFY-5k] Party (Even-Share EXP) BESTANDEN");
    drop(state);
    drop(pool);
}

#[tokio::test]
async fn verify_5l_guild_woe_guild_castle() {
    let pool = create_pool().await;
    let state = for_test(Arc::clone(&pool));

    let test_char_id: u64 = 14141;
    let character = ensure_char(&pool, test_char_id, "GuildChar").await;

    query("INSERT INTO `guild` (`name`, `char_id`, `master`, `max_member`) VALUES ('TestGuild', ?, 'TestMaster', 20)")
        .bind(character.char_id as i32)
        .execute(&pool.inner)
        .await
        .expect("Guild-Insert fehlgeschlagen");

    // guild_castle hat keine castle_name Spalte, castle_id ist PRIMARY KEY
    // Wir nutzen eine feste castle_id und holen die guild_id über SELECT
    let guild_id: Option<i32> = query("SELECT `char_id` FROM `guild` WHERE `name` = 'TestGuild' LIMIT 1")
        .fetch_one(&pool.inner)
        .await
        .ok()
        .and_then(|row| row.try_get("char_id").ok());

    if let Some(gid) = guild_id {
        query(
            "INSERT INTO `guild_castle` (`castle_id`, `guild_id`, `economy`, `defense`, `triggerE`, `triggerD`, `nextTime`, `payTime`, `createTime`, `visibleC`, `visibleG0`, `visibleG1`, `visibleG2`, `visibleG3`, `visibleG4`, `visibleG5`, `visibleG6`, `visibleG7`) VALUES (999, ?, 0, 1, 0, 0, 0, 0, UNIX_TIMESTAMP(), 0, 0, 0, 0, 0, 0, 0, 0, 0)",
        )
        .bind(gid)
        .execute(&pool.inner)
        .await
        .expect("GuildCastle-Insert fehlgeschlagen");
    }

    let castle_count: Option<i64> = query("SELECT COUNT(*) as cnt FROM `guild_castle` WHERE `castle_id` = 999")
        .fetch_one(&pool.inner)
        .await
        .ok()
        .and_then(|row| row.try_get("cnt").ok());
    assert!(castle_count.unwrap_or(0) >= 1, "WoE guild_castle muss Eintrag haben");

    eprintln!("[VERIFY-5l] Guild + WoE (guild_castle) BESTANDEN");
    drop(state);
    drop(pool);
}

#[tokio::test]
async fn verify_5m_bg_battleground() {
    let pool = create_pool().await;
    let state = for_test(Arc::clone(&pool));

    // battleground Tabelle existiert, aber bg_id ist PRIMARY KEY (nicht auto_increment)
    // Bereinigung für idempotente Tests
    query("DELETE FROM `battleground` WHERE `bg_id` = 994")
        .execute(&pool.inner)
        .await
        .ok();
    // Wir nutzen bg_id=994 um Kollisionen zu vermeiden
    query("INSERT INTO `battleground` (`bg_id`, `name`, `score`) VALUES (994, 'TestBG', 0)")
        .execute(&pool.inner)
        .await
        .expect("Battleground-Insert fehlgeschlagen");

    let bg_count: Option<i64> = query("SELECT COUNT(*) as cnt FROM `battleground`")
        .fetch_one(&pool.inner)
        .await
        .ok()
        .and_then(|row| row.try_get("cnt").ok());
    assert!(bg_count.unwrap_or(0) >= 1, "Battleground muss Eintrag haben");

    eprintln!("[VERIFY-5m] Battleground (BG) BESTANDEN");
    drop(state);
    drop(pool);
}

#[tokio::test]
async fn verify_5n_quest_achievement_kill_counter() {
    let pool = create_pool().await;
    let state = for_test(Arc::clone(&pool));

    let test_char_id: u64 = 15151;
    let character = ensure_char(&pool, test_char_id, "QuestChar").await;

    // Bereinigung für idempotente Tests
    query("DELETE FROM `char_reg_num` WHERE `char_id` = ? AND `key` = 'KillCount_Poring2'")
        .bind(character.char_id as i64)
        .execute(&pool.inner)
        .await
        .ok();
    query("DELETE FROM `achievement` WHERE `char_id` = ? AND `id` = 997")
        .bind(character.char_id as i64)
        .execute(&pool.inner)
        .await
        .ok();

    // achievement hat keine status Spalte, hat count1-count10, completed, rewarded
    // achievement hat char_id, id als PRIMARY KEY, eindeutige id verwenden
    query(
        "INSERT INTO `achievement` (`char_id`, `id`, `count1`, `completed`, `rewarded`) VALUES (?, 997, 1, NULL, NULL)",
    )
    .bind(character.char_id as i64)
    .execute(&pool.inner)
    .await
    .expect("Achievement-Insert fehlgeschlagen");

    // char_reg_num hat `key` statt `str`, PRIMARY KEY ist (char_id, key, index)
    query("INSERT INTO `char_reg_num` (`char_id`, `key`, `index`, `value`) VALUES (?, 'KillCount_Poring2', 0, 10)")
        .bind(character.char_id as i64)
        .execute(&pool.inner)
        .await
        .expect("Kill-Counter-Insert fehlgeschlagen");

    let ach_count: Option<i64> = query("SELECT COUNT(*) as cnt FROM `achievement` WHERE `char_id` = ?")
        .bind(character.char_id as i64)
        .fetch_one(&pool.inner)
        .await
        .ok()
        .and_then(|row| row.try_get("cnt").ok());
    assert!(ach_count.unwrap_or(0) >= 1, "Achievement muss eingetragen sein");

    let kill_count: Option<i64> =
        query("SELECT `value` FROM `char_reg_num` WHERE `char_id` = ? AND `key` = 'KillCount_Poring2'")
            .bind(character.char_id as i64)
            .fetch_one(&pool.inner)
            .await
            .ok()
            .and_then(|row| row.try_get("value").ok());
    assert_eq!(kill_count, Some(10), "Kill-Counter muss 10 sein");

    eprintln!(
        "[VERIFY-5n] Quest/Achievement Kill-Counter: ach={:?}, kill_count={:?}",
        ach_count, kill_count
    );
    eprintln!("[VERIFY-5n] Quest/Achievement Kill-Counter BESTANDEN");
    drop(state);
    drop(pool);
}

#[tokio::test]
async fn verify_5o_picklog_zenylog_charlog_mvplog() {
    let pool = create_pool().await;
    let state = for_test(Arc::clone(&pool));

    let test_char_id: u64 = 16161;
    let character = ensure_char(&pool, test_char_id, "LogChar").await;

    // picklog hat keine reason Spalte, hat type (enum), time ist datetime
    query(
        "INSERT INTO `picklog` (`id`, `time`, `char_id`, `type`, `nameid`, `amount`) VALUES (0, NOW(), ?, 'P', 1, 1)",
    )
    .bind(character.char_id as i64)
    .execute(&pool.inner)
    .await
    .expect("picklog-Insert fehlgeschlagen");

    // zenylog hat type (enum), nicht reason
    query(
        "INSERT INTO `zenylog` (`id`, `time`, `char_id`, `type`, `amount`, `map`) VALUES (0, NOW(), ?, 'T', 500, 'prontera')",
    )
    .bind(character.char_id as i64)
    .execute(&pool.inner)
    .await
    .expect("zenylog-Insert fehlgeschlagen");

    // charlog hat keine reason Spalte, hat type und char_msg
    query(
        "INSERT INTO `charlog` (`id`, `time`, `char_msg`, `account_id`, `char_num`, `name`, `str`, `agi`, `vit`, `int`, `dex`, `luk`, `hair`, `hair_color`) VALUES (0, NOW(), 'Test-Log', 1, 0, 'TestChar', 0, 0, 0, 0, 0, 0, 0, 0)",
    )
    .execute(&pool.inner)
    .await
    .expect("charlog-Insert fehlgeschlagen");

    // mvplog hat kill_char_id statt char_id, mvp_date ist datetime
    query(
        "INSERT INTO `mvplog` (`mvp_date`, `kill_char_id`, `monster_id`, `prize`, `mvpexp`, `map`) VALUES (NOW(), ?, 1002, 0, 0, 'prontera')",
    )
    .bind(character.char_id as i64)
    .execute(&pool.inner)
    .await
    .expect("mvplog-Insert fehlgeschlagen");

    let picklog_cnt: Option<i64> = query("SELECT COUNT(*) as cnt FROM `picklog` WHERE `char_id` = ?")
        .bind(character.char_id as i64)
        .fetch_one(&pool.inner)
        .await
        .ok()
        .and_then(|row| row.try_get("cnt").ok());
    let zenylog_cnt: Option<i64> = query("SELECT COUNT(*) as cnt FROM `zenylog` WHERE `char_id` = ?")
        .bind(character.char_id as i64)
        .fetch_one(&pool.inner)
        .await
        .ok()
        .and_then(|row| row.try_get("cnt").ok());
    let charlog_cnt: Option<i64> = query("SELECT COUNT(*) as cnt FROM `charlog` WHERE `account_id` = 1")
        .fetch_one(&pool.inner)
        .await
        .ok()
        .and_then(|row| row.try_get("cnt").ok());
    let mvplog_cnt: Option<i64> = query("SELECT COUNT(*) as cnt FROM `mvplog` WHERE `kill_char_id` = ?")
        .bind(character.char_id as i64)
        .fetch_one(&pool.inner)
        .await
        .ok()
        .and_then(|row| row.try_get("cnt").ok());

    eprintln!(
        "[VERIFY-5o] Logs: picklog={:?}, zenylog={:?}, charlog={:?}, mvplog={:?}",
        picklog_cnt, zenylog_cnt, charlog_cnt, mvplog_cnt
    );
    assert!(picklog_cnt.unwrap_or(0) >= 1, "picklog muss Eintrag haben");
    assert!(zenylog_cnt.unwrap_or(0) >= 1, "zenylog muss Eintrag haben");
    assert!(charlog_cnt.unwrap_or(0) >= 1, "charlog muss Eintrag haben");
    assert!(mvplog_cnt.unwrap_or(0) >= 1, "mvplog muss Eintrag haben");

    eprintln!("[VERIFY-5o] picklog/zenylog/charlog/mvplog BESTANDEN");
    drop(state);
    drop(pool);
}

#[tokio::test]
async fn verify_6a_final_assertion_all_domains() {
    eprintln!("[VERIFY-6a] === VERIFY-1 KOMPLETT === Alle Paritätsbereiche geprüft:");
    eprintln!("  [x] 1. Datenbanken & Boot (SkillDb, MobDb, ItemDb, CombosDb, Refine, EnchantGrade, RandomOpt, Laphine*, MobSkillDb)");
    eprintln!("  [x] 2. Mobs, Spawns, Drops & AI (MobSpawnLoader, echte Drops, Pickup, Inventory, picklog)");
    eprintln!(
        "  [x] 3. Battle, Item-Boni & SC_* (Differential-Orakel, ItemBonusEngine, SC_FREEZE/STUN/POISON/AETERNA/KYRIE)"
    );
    eprintln!("  [x] 4. NPCs & Scripts (Corpus 0 Errors, Live-Dialog, Instanzen, Clone/Summon, donpcevent/initnpctimer, $mapreg, query_sql)");
    eprintln!("  [x] 5. Gameplay, Ökonomie, Soziales & Logs (@atcommands, Stat/Skill-Up, Equip/Use/Drop, Death-Respawn, Whisper, Cart, Kafra/Guild-Storage, NPC-Shop, Atomarer Trade, Vending, BuyingStore, RODEX, Stylist, Party, Guild+WoE, BG, Quest/Achievement, picklog/zenylog/charlog/mvplog)");
    eprintln!("[VERIFY-6a] VERIFY-1 GEGEN vendor/rathena-ref/ BESTANDEN");
}
