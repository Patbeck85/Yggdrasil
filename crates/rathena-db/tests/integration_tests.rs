//! Integration tests for rathena-db (requires running MariaDB on port 3306).
//! Run with: DATABASE_URL=mysql://user:pass@localhost:3306/db cargo test --package rathena-db --test integration_tests

use rathena_db::{
    AccountRepository, CharConfig, CharacterRepository, GuildEmblem, GuildRepository, HotkeyRepository,
    InventoryRepository, MailRepository, MerchantConfig, NewAccRegNum, NewAccRegStr, NewAccount, NewCharRegNum,
    NewCharRegStr, NewCharacter, NewGlobalAccRegNum, NewGuild, NewGuildStorageItem, NewHotkey, NewMail,
    NewMailAttachment, NewMapReg, NewParty, NewStatusChange, NewStorageItem, PartyRepository, PoolBuilder, PoolConfig,
    RegsRepository, RetryConfig, ScDataRepository, SchemaManager, StorageRepository, UserConfig, WebRepository,
    SCHEMA_VERSION,
};
use std::time::Duration;
use uuid::Uuid;

fn test_db_url() -> Option<String> {
    std::env::var("DATABASE_URL").ok()
}

async fn test_pool() -> Option<rathena_db::ResilientPool> {
    let url = test_db_url()?;
    PoolBuilder::new()
        .database_url(&url)
        .max_connections(5)
        .max_retry_attempts(3)
        .retry_base_delay(Duration::from_millis(10))
        .sqlx_offline(false)
        .build()
        .await
        .ok()
}

async fn setup_test_db(pool: &rathena_db::ResilientPool) {
    let manager = SchemaManager::new(pool.clone());
    manager.initialize().await.expect("Migration failed");
}

fn unique_name(prefix: &str) -> String {
    format!(
        "{}_{}",
        prefix,
        Uuid::new_v4().to_string().chars().take(8).collect::<String>()
    )
}

static NEXT_ID: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(9_000_000);

fn unique_id() -> u32 {
    NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

fn mk_test_account() -> NewAccount {
    NewAccount {
        userid: unique_name("testuser"),
        user_pass: "testpass123".to_string(),
        sex: "M".to_string(),
        email: format!("{}@example.com", unique_name("test")),
        group_id: 0,
        state: 0,
        unban_time: 0,
        expiration_time: 0,
        logincount: 0,
        lastlogin: None,
        last_ip: "127.0.0.1".to_string(),
        vip_time: 0,
        old_group: 0,
    }
}

fn mk_test_character(account_id: u32) -> NewCharacter {
    NewCharacter {
        account_id,
        char_num: 0,
        name: unique_name("testchar"),
        class: 1,
        base_level: 1,
        job_level: 1,
        base_exp: 0,
        job_exp: 0,
        zeny: 1000,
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
        max_hp: 500,
        hp: 500,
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
        inventory_slots: 100,
        body_direction: 0,
        disable_call: 0,
        disable_partyinvite: 0,
        disable_showcostumes: 0,
    }
}

// ============================================================================
// Unit tests (no DB required)
// ============================================================================

#[test]
fn pool_builder_config() {
    let builder = PoolBuilder::new()
        .database_url("mysql://test:***@localhost/test")
        .max_connections(20)
        .min_connections(5)
        .acquire_timeout(Duration::from_secs(10))
        .idle_timeout(Duration::from_secs(300))
        .max_lifetime(Duration::from_secs(900))
        .max_retry_attempts(3)
        .retry_base_delay(Duration::from_millis(100))
        .sqlx_offline(true);

    let config = builder.config();
    assert_eq!(config.database_url, "mysql://test:***@localhost/test");
    assert_eq!(config.max_connections, 20);
    assert_eq!(config.min_connections, 5);
    assert_eq!(config.acquire_timeout, Duration::from_secs(10));
    assert_eq!(config.idle_timeout, Duration::from_secs(300));
    assert_eq!(config.max_lifetime, Duration::from_secs(900));
    assert_eq!(config.retry.max_attempts, 3);
    assert_eq!(config.retry.base_delay, Duration::from_millis(100));
    assert!(config.sqlx_offline);
}

#[test]
fn retry_config() {
    let default = RetryConfig::default();
    assert_eq!(default.max_attempts, 5);
    assert_eq!(default.base_delay, Duration::from_millis(50));
    assert_eq!(default.max_delay, Duration::from_secs(2));
    assert_eq!(default.jitter_bps, 1000);

    let custom = RetryConfig {
        max_attempts: 10,
        base_delay: Duration::from_millis(100),
        max_delay: Duration::from_secs(5),
        jitter_bps: 2000,
    };
    assert_eq!(custom.max_attempts, 10);
    assert_eq!(custom.base_delay, Duration::from_millis(100));
    assert_eq!(custom.max_delay, Duration::from_secs(5));
    assert_eq!(custom.jitter_bps, 2000);
}

#[test]
fn pool_config_defaults() {
    let config = PoolConfig::default();
    assert_eq!(config.max_connections, 10);
    assert_eq!(config.min_connections, 2);
    assert_eq!(config.acquire_timeout, Duration::from_secs(30));
    assert_eq!(config.idle_timeout, Duration::from_secs(600));
    assert_eq!(config.max_lifetime, Duration::from_secs(1800));
    assert!(!config.sqlx_offline);
}

#[test]
fn schema_constants() {
    assert_eq!(SCHEMA_VERSION, 3);
}

#[test]
fn checksum_deterministic() {
    let sql = "CREATE TABLE test (id INT PRIMARY KEY);";
    let c1 = SchemaManager::calculate_checksum(sql);
    let c2 = SchemaManager::calculate_checksum(sql);
    assert_eq!(c1, c2);
}

#[test]
fn checksum_differs() {
    let c1 = SchemaManager::calculate_checksum("CREATE TABLE a (id INT);");
    let c2 = SchemaManager::calculate_checksum("CREATE TABLE b (id INT);");
    assert_ne!(c1, c2);
}

#[test]
fn error_display() {
    let err = rathena_db::DbError::PoolCreation("test".into());
    assert!(err.to_string().contains("Pool creation failed"));

    let err = rathena_db::DbError::ConnectionAcquire("test".into());
    assert!(err.to_string().contains("Connection acquire failed"));

    let err = rathena_db::DbError::TransactionStart("test".into());
    assert!(err.to_string().contains("Transaction start failed"));

    let err = rathena_db::DbError::TransactionCommit("test".into());
    assert!(err.to_string().contains("Transaction commit failed"));

    let err = rathena_db::DbError::Query("test".into());
    assert!(err.to_string().contains("Query failed"));

    let err = rathena_db::DbError::Migration("test".into());
    assert!(err.to_string().contains("Migration failed"));

    let err = rathena_db::DbError::SchemaVersionMismatch { expected: 3, found: 2 };
    assert!(err.to_string().contains("Schema version mismatch"));
    assert!(err.to_string().contains("expected 3"));
    assert!(err.to_string().contains("found 2"));

    let err = rathena_db::DbError::PoolShuttingDown;
    assert!(err.to_string().contains("Pool is shutting down"));

    let err = rathena_db::DbError::Config("test".into());
    assert!(err.to_string().contains("Configuration error"));

    let err = rathena_db::DbError::Serialization("test".into());
    assert!(err.to_string().contains("Serialization error"));
}

#[test]
fn db_result_type() {
    fn returns_result() -> rathena_db::DbResult<i32> {
        Ok(42)
    }
    assert_eq!(returns_result().expect("DbResult should be Ok"), 42);
}

#[test]
fn migration_files_exist() {
    let migrations_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations");
    for i in 1..=SCHEMA_VERSION {
        let filename = match i {
            1 => "01_main.sql",
            2 => "02_logs.sql",
            3 => "03_web.sql",
            _ => continue,
        };
        let path = migrations_dir.join(filename);
        assert!(path.exists(), "Migration file {} does not exist", filename);
        let content = std::fs::read_to_string(&path).expect("Failed to read migration file");
        assert!(!content.is_empty(), "Migration file {} is empty", filename);
    }
}

// ============================================================================
// Integration tests (require MariaDB on port 3306)
// ============================================================================

#[tokio::test]
async fn login_crud() {
    let Some(pool) = test_pool().await else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    setup_test_db(&pool).await;
    let repo = AccountRepository::new(pool.clone());
    let acct = mk_test_account();
    let id = repo.insert(&acct).await.expect("insert failed");
    let id_u32 = id as u32;
    assert!(id > 0);

    let found = repo.find_by_id(id).await.expect("find_by_id failed");
    assert!(found.is_some());
    assert_eq!(found.unwrap().userid, acct.userid);

    let by_userid = repo.find_by_userid(&acct.userid).await.expect("find_by_userid failed");
    assert!(by_userid.is_some());
    assert_eq!(by_userid.unwrap().account_id, id_u32);

    let updated = repo
        .update_password(id, "newhash456")
        .await
        .expect("update_password failed");
    assert!(updated);

    let count = repo.count().await.expect("count failed");
    assert!(count > 0);

    let deleted = repo.delete(id).await.expect("delete failed");
    assert!(deleted);

    let not_found = repo.find_by_id(id).await.expect("find_by_id after delete failed");
    assert!(not_found.is_none());

    pool.shutdown().await;
}

#[tokio::test]
async fn char_crud() {
    let Some(pool) = test_pool().await else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    setup_test_db(&pool).await;
    let account_repo = AccountRepository::new(pool.clone());
    let char_repo = CharacterRepository::new(pool.clone());

    let acct = mk_test_account();
    let account_id = account_repo.insert(&acct).await.expect("insert account failed");
    let account_id_u32 = account_id as u32;

    let character = mk_test_character(account_id_u32);
    let char_id = char_repo.insert(&character).await.expect("insert char failed");
    let char_id_u32 = char_id as u32;
    assert!(char_id > 0);

    let found = char_repo.find_by_id(char_id).await.expect("find_by_id failed");
    assert!(found.is_some());
    assert_eq!(found.unwrap().name, character.name);

    let by_account = char_repo
        .find_by_account(account_id_u32)
        .await
        .expect("find_by_account failed");
    assert!(!by_account.is_empty());
    assert_eq!(by_account[0].char_id, char_id_u32);

    let by_name = char_repo
        .find_by_name(&character.name)
        .await
        .expect("find_by_name failed");
    assert!(by_name.is_some());

    let updated = char_repo
        .update_position(char_id, "payon", 200, 150, 1)
        .await
        .expect("update_position failed");
    assert!(updated);

    let count = char_repo.count().await.expect("count failed");
    assert!(count > 0);

    let deleted = char_repo.delete(char_id).await.expect("delete char failed");
    assert!(deleted);

    let deleted_acct = account_repo.delete(account_id).await.expect("delete account failed");
    assert!(deleted_acct);

    pool.shutdown().await;
}

#[tokio::test]
async fn inventory_crud() {
    let Some(pool) = test_pool().await else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    setup_test_db(&pool).await;
    let account_repo = AccountRepository::new(pool.clone());
    let char_repo = CharacterRepository::new(pool.clone());
    let inv_repo = InventoryRepository::new(pool.clone());

    let acct = mk_test_account();
    let account_id = account_repo.insert(&acct).await.expect("insert account failed");
    let character = mk_test_character(account_id);
    let char_id = char_repo.insert(&character).await.expect("insert char failed");

    let item = rathena_db::NewInventoryItem {
        char_id,
        nameid: 1001,
        amount: 10,
        equip: 0,
        identify: 1,
        refine: 0,
        attribute: 0,
        card0: 0,
        card1: 0,
        card2: 0,
        card3: 0,
        option_id0: 0,
        option_val0: 0,
        option_parm0: 0,
        option_id1: 0,
        option_val1: 0,
        option_parm1: 0,
        option_id2: 0,
        option_val2: 0,
        option_parm2: 0,
        option_id3: 0,
        option_val3: 0,
        option_parm3: 0,
        option_id4: 0,
        option_val4: 0,
        option_parm4: 0,
        expire_time: 0,
        bound: 0,
        unique_id: unique_id() as u64,
        favorite: 0,
        equip_switch: 0,
        enchantgrade: 0,
    };
    let item_id = inv_repo.insert(&item).await.expect("insert item failed");
    assert!(item_id > 0);

    let found = inv_repo.find_by_id(item_id).await.expect("find_by_id failed");
    assert!(found.is_some());
    assert_eq!(found.unwrap().nameid, 1001);

    let by_char = inv_repo.find_by_char(char_id).await.expect("find_by_char failed");
    assert!(!by_char.is_empty());

    let updated = inv_repo.update_amount(item_id, 20).await.expect("update_amount failed");
    assert!(updated);

    let count = inv_repo.count_by_char(char_id).await.expect("count_by_char failed");
    assert_eq!(count, 1);

    let deleted = inv_repo.delete(item_id).await.expect("delete item failed");
    assert!(deleted);

    let deleted_char = char_repo.delete(char_id).await.expect("delete char failed");
    assert!(deleted_char);
    let deleted_acct = account_repo.delete(account_id).await.expect("delete account failed");
    assert!(deleted_acct);

    pool.shutdown().await;
}

#[tokio::test]
async fn storage_crud() {
    let Some(pool) = test_pool().await else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    setup_test_db(&pool).await;
    let account_repo = AccountRepository::new(pool.clone());
    let repo = StorageRepository::new(pool.clone());

    let acct = mk_test_account();
    let account_id = account_repo.insert(&acct).await.expect("insert account failed");

    let item = NewStorageItem {
        account_id,
        nameid: 2001,
        amount: 5,
        equip: 0,
        identify: 1,
        refine: 0,
        attribute: 0,
        card0: 0,
        card1: 0,
        card2: 0,
        card3: 0,
        option_id0: 0,
        option_val0: 0,
        option_parm0: 0,
        option_id1: 0,
        option_val1: 0,
        option_parm1: 0,
        option_id2: 0,
        option_val2: 0,
        option_parm2: 0,
        option_id3: 0,
        option_val3: 0,
        option_parm3: 0,
        option_id4: 0,
        option_val4: 0,
        option_parm4: 0,
        expire_time: 0,
        bound: 0,
        unique_id: unique_id() as u64,
        enchantgrade: 0,
    };
    let item_id = repo.insert(&item).await.expect("insert failed");
    assert!(item_id > 0);

    let found = repo.find_by_id(item_id).await.expect("find_by_id failed");
    assert!(found.is_some());
    assert_eq!(found.unwrap().nameid, 2001);

    let by_account = repo.find_by_account(account_id).await.expect("find_by_account failed");
    assert!(!by_account.is_empty());

    let updated = repo.update_amount(item_id, 10).await.expect("update_amount failed");
    assert!(updated);

    let count = repo
        .count_by_account(account_id)
        .await
        .expect("count_by_account failed");
    assert_eq!(count, 1);

    let deleted = repo.delete(item_id).await.expect("delete failed");
    assert!(deleted);

    let deleted_acct = account_repo.delete(account_id).await.expect("delete account failed");
    assert!(deleted_acct);

    pool.shutdown().await;
}

#[tokio::test]
async fn guild_storage_crud() {
    let Some(pool) = test_pool().await else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    setup_test_db(&pool).await;
    let guild_repo = GuildRepository::new(pool.clone());
    let repo = StorageRepository::new(pool.clone());

    let guild = NewGuild {
        name: unique_name("testguild"),
        char_id: 1,
        master: format!("master_{}", unique_id()),
        guild_lv: 1,
        connect_member: 1,
        max_member: 20,
        average_lv: 1,
        exp: 0,
        next_exp: 100,
        skill_point: 0,
        mes1: "".to_string(),
        mes2: "".to_string(),
        emblem_id: 0,
        emblem_len: 0,
        emblem_data: None,
        last_master_change: None,
    };
    let guild_id = guild_repo.insert(&guild).await.expect("insert guild failed");
    assert!(guild_id > 0);

    let item = NewGuildStorageItem {
        guild_id,
        nameid: 3001,
        amount: 3,
        equip: 0,
        identify: 1,
        refine: 0,
        attribute: 0,
        card0: 0,
        card1: 0,
        card2: 0,
        card3: 0,
        option_id0: 0,
        option_val0: 0,
        option_parm0: 0,
        option_id1: 0,
        option_val1: 0,
        option_parm1: 0,
        option_id2: 0,
        option_val2: 0,
        option_parm2: 0,
        option_id3: 0,
        option_val3: 0,
        option_parm3: 0,
        option_id4: 0,
        option_val4: 0,
        option_parm4: 0,
        expire_time: 0,
        bound: 0,
        unique_id: unique_id() as u64,
        enchantgrade: 0,
    };
    let item_id = repo.insert_guild(&item).await.expect("insert guild storage failed");
    assert!(item_id > 0);

    let by_guild = repo.find_by_guild(guild_id).await.expect("find_by_guild failed");
    assert!(!by_guild.is_empty());

    let count = repo.count_by_guild(guild_id).await.expect("count_by_guild failed");
    assert_eq!(count, 1);

    let deleted_guild = guild_repo.delete(guild_id).await.expect("delete guild failed");
    assert!(deleted_guild);

    pool.shutdown().await;
}

#[tokio::test]
async fn guild_crud() {
    let Some(pool) = test_pool().await else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    setup_test_db(&pool).await;
    let repo = GuildRepository::new(pool.clone());

    let guild = NewGuild {
        name: unique_name("testguild"),
        char_id: 1,
        master: format!("master_{}", unique_id()),
        guild_lv: 1,
        connect_member: 1,
        max_member: 20,
        average_lv: 1,
        exp: 0,
        next_exp: 100,
        skill_point: 0,
        mes1: "Hello".to_string(),
        mes2: "".to_string(),
        emblem_id: 0,
        emblem_len: 0,
        emblem_data: None,
        last_master_change: None,
    };
    let guild_id = repo.insert(&guild).await.expect("insert failed");
    assert!(guild_id > 0);

    let found = repo.find_by_id(guild_id).await.expect("find_by_id failed");
    assert!(found.is_some());
    assert_eq!(found.unwrap().name, guild.name);

    let by_name = repo.find_by_name(&guild.name).await.expect("find_by_name failed");
    assert!(by_name.is_some());

    let updated = repo
        .update_level_exp(guild_id, 2, 500, 2000, 1)
        .await
        .expect("update_level_exp failed");
    assert!(updated);

    let list = repo.list(10, 0).await.expect("list failed");
    assert!(!list.is_empty());

    let deleted = repo.delete(guild_id).await.expect("delete failed");
    assert!(deleted);

    pool.shutdown().await;
}

#[tokio::test]
async fn party_crud() {
    let Some(pool) = test_pool().await else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    setup_test_db(&pool).await;
    let repo = PartyRepository::new(pool.clone());

    let party = NewParty {
        name: unique_name("testparty"),
        leader_id: unique_id(),
        leader_char: unique_id(),
        exp: 1,
        item: 0,
    };
    let party_id = repo.insert(&party).await.expect("insert failed");
    assert!(party_id > 0);

    let found = repo.find_by_id(party_id).await.expect("find_by_id failed");
    assert!(found.is_some());
    assert_eq!(found.unwrap().name, party.name);

    let by_name = repo.find_by_name(&party.name).await.expect("find_by_name failed");
    assert!(by_name.is_some());

    let updated = repo
        .update_exp_item(party_id, 2, 1)
        .await
        .expect("update_exp_item failed");
    assert!(updated);

    let deleted = repo.delete(party_id).await.expect("delete failed");
    assert!(deleted);

    pool.shutdown().await;
}

#[tokio::test]
async fn mail_crud() {
    let Some(pool) = test_pool().await else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    setup_test_db(&pool).await;
    let repo = MailRepository::new(pool.clone());

    let mail = NewMail {
        send_name: unique_name("sender"),
        dest_name: unique_name("receiver"),
        title: unique_name("testmail"),
        message: "Test message body".to_string(),
        send_id: unique_id(),
        dest_id: unique_id(),
        time: 1000,
        status: 0,
        zeny: 0,
        r#type: 0,
    };
    let mail_id = repo.insert(&mail).await.expect("insert failed");
    assert!(mail_id > 0);

    let found = repo.find_by_id(mail_id).await.expect("find_by_id failed");
    assert!(found.is_some());
    assert_eq!(found.unwrap().title, mail.title);

    let attachment = NewMailAttachment {
        id: mail_id,
        attachment_index: 0,
        nameid: 4001,
        amount: 1,
        refine: 0,
        attribute: 0,
        identify: 1,
        card0: 0,
        card1: 0,
        card2: 0,
        card3: 0,
        option_id0: 0,
        option_val0: 0,
        option_parm0: 0,
        option_id1: 0,
        option_val1: 0,
        option_parm1: 0,
        option_id2: 0,
        option_val2: 0,
        option_parm2: 0,
        option_id3: 0,
        option_val3: 0,
        option_parm3: 0,
        option_id4: 0,
        option_val4: 0,
        option_parm4: 0,
        unique_id: unique_id() as u64,
        bound: 0,
        enchantgrade: 0,
    };
    let att_id = repo
        .insert_attachment(&attachment)
        .await
        .expect("insert attachment failed");
    assert!(att_id > 0);

    let attachments = repo
        .find_attachments_by_mail(mail_id)
        .await
        .expect("find_attachments failed");
    assert_eq!(attachments.len(), 1);
    assert_eq!(attachments[0].nameid, 4001);

    let by_dest = repo
        .find_by_dest(&mail.dest_name, 10, 0)
        .await
        .expect("find_by_dest failed");
    assert!(!by_dest.is_empty());

    let marked = repo.mark_read(mail_id).await.expect("mark_read failed");
    assert!(marked);

    let deleted = repo.delete(mail_id).await.expect("delete failed");
    assert!(deleted);

    pool.shutdown().await;
}

#[tokio::test]
async fn regs_crud() {
    let Some(pool) = test_pool().await else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    setup_test_db(&pool).await;
    let repo = RegsRepository::new(pool.clone());
    let account_id = unique_id();
    let char_id = unique_id() as u64;

    // acc_reg_num
    let result = repo
        .set_acc_reg_num(&NewAccRegNum {
            account_id,
            key: b"test_key".to_vec(),
            index: 0,
            value: 42,
        })
        .await
        .expect("set_acc_reg_num failed");
    assert!(result);

    let val = repo
        .get_acc_reg_num(account_id, "test_key", 0)
        .await
        .expect("get_acc_reg_num failed");
    assert_eq!(val, Some(42));

    let all = repo
        .get_all_acc_reg_num_by_account(account_id)
        .await
        .expect("get_all failed");
    assert_eq!(all.len(), 1);

    let deleted = repo
        .delete_acc_reg_num(account_id, "test_key", 0)
        .await
        .expect("delete_acc_reg_num failed");
    assert!(deleted);

    // acc_reg_str
    let result = repo
        .set_acc_reg_str(&NewAccRegStr {
            account_id,
            key: "test_str_key".to_string(),
            index: 0,
            value: "test_value".to_string(),
        })
        .await
        .expect("set_acc_reg_str failed");
    assert!(result);

    let val = repo
        .get_acc_reg_str(account_id, "test_str_key", 0)
        .await
        .expect("get_acc_reg_str failed");
    assert_eq!(val, Some("test_value".to_string()));

    let deleted = repo
        .delete_acc_reg_str(account_id, "test_str_key", 0)
        .await
        .expect("delete_acc_reg_str failed");
    assert!(deleted);

    // char_reg_num
    let result = repo
        .set_char_reg_num(&NewCharRegNum {
            char_id,
            key: "char_key".to_string(),
            index: 0,
            value: 99,
        })
        .await
        .expect("set_char_reg_num failed");
    assert!(result);

    let val = repo
        .get_char_reg_num(char_id, "char_key", 0)
        .await
        .expect("get_char_reg_num failed");
    assert_eq!(val, Some(99));

    // char_reg_str
    let result = repo
        .set_char_reg_str(&NewCharRegStr {
            char_id,
            key: "char_str_key".to_string(),
            index: 0,
            value: "char_value".to_string(),
        })
        .await
        .expect("set_char_reg_str failed");
    assert!(result);

    let val = repo
        .get_char_reg_str(char_id, "char_str_key", 0)
        .await
        .expect("get_char_reg_str failed");
    assert_eq!(val, Some("char_value".to_string()));

    // global_acc_reg_num
    let result = repo
        .set_global_acc_reg_num(&NewGlobalAccRegNum {
            account_id,
            key: "global_key".to_string(),
            index: 0,
            value: 77,
        })
        .await
        .expect("set_global_acc_reg_num failed");
    assert!(result);

    let val = repo
        .get_global_acc_reg_num(account_id, "global_key", 0)
        .await
        .expect("get_global_acc_reg_num failed");
    assert_eq!(val, Some(77));

    // mapreg
    let result = repo
        .set_map_var(&NewMapReg {
            varname: b"test_map_var".to_vec(),
            index: 0,
            value: "map_value".to_string(),
        })
        .await
        .expect("set_map_var failed");
    assert!(result);

    let val = repo.get_map_var("test_map_var", 0).await.expect("get_map_var failed");
    assert_eq!(val, Some("map_value".to_string()));

    let all_map = repo.get_all_map_vars().await.expect("get_all_map_vars failed");
    assert!(!all_map.is_empty());

    pool.shutdown().await;
}

#[tokio::test]
async fn sc_data_crud() {
    let Some(pool) = test_pool().await else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    setup_test_db(&pool).await;
    let account_repo = AccountRepository::new(pool.clone());
    let char_repo = CharacterRepository::new(pool.clone());
    let repo = ScDataRepository::new(pool.clone());

    let acct = mk_test_account();
    let account_id = account_repo.insert(&acct).await.expect("insert account failed");
    let character = mk_test_character(account_id);
    let char_id = char_repo.insert(&character).await.expect("insert char failed") as u32;

    let sc = NewStatusChange {
        account_id,
        char_id,
        r#type: 10,
        tick: 5000,
        val1: 100,
        val2: 200,
        val3: 300,
        val4: 400,
    };
    repo.insert(&sc).await.expect("insert sc failed");

    let found = repo
        .find_by_char_and_type(char_id, 10)
        .await
        .expect("find_by_char_and_type failed");
    assert!(found.is_some());
    assert_eq!(found.unwrap().val1, 100);

    let by_char = repo.find_by_char(char_id).await.expect("find_by_char failed");
    assert_eq!(by_char.len(), 1);

    let updated = repo
        .update(&NewStatusChange {
            account_id,
            char_id,
            r#type: 10,
            tick: 10000,
            val1: 150,
            val2: 250,
            val3: 350,
            val4: 450,
        })
        .await
        .expect("update failed");
    assert!(updated);

    let count = repo.count_by_char(char_id).await.expect("count_by_char failed");
    assert_eq!(count, 1);

    // Test upsert
    let sc2 = NewStatusChange {
        account_id,
        char_id,
        r#type: 10,
        tick: 20000,
        val1: 999,
        val2: 999,
        val3: 999,
        val4: 999,
    };
    repo.upsert(&sc2).await.expect("upsert failed");
    let found2 = repo
        .find_by_char_and_type(char_id, 10)
        .await
        .expect("find_by_char_and_type 2 failed");
    assert!(found2.is_some());
    assert_eq!(found2.unwrap().val1, 999);

    let deleted = repo.delete(char_id, 10).await.expect("delete failed");
    assert!(deleted);

    let deleted_char = char_repo.delete(char_id as u64).await.expect("delete char failed");
    assert!(deleted_char);
    let deleted_acct = account_repo.delete(account_id).await.expect("delete account failed");
    assert!(deleted_acct);

    pool.shutdown().await;
}

#[tokio::test]
async fn hotkey_crud() {
    let Some(pool) = test_pool().await else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    setup_test_db(&pool).await;
    let account_repo = AccountRepository::new(pool.clone());
    let char_repo = CharacterRepository::new(pool.clone());
    let repo = HotkeyRepository::new(pool.clone());

    let acct = mk_test_account();
    let account_id = account_repo.insert(&acct).await.expect("insert account failed");
    let character = mk_test_character(account_id);
    let char_id = char_repo.insert(&character).await.expect("insert char failed");

    let hotkey = NewHotkey {
        char_id,
        hotkey: 0,
        itemskill_id: 1,
        type_: 0,
        skill_lvl: 0,
    };
    let result = repo.upsert(&hotkey).await.expect("upsert failed");
    assert!(result);

    let found = repo.find(char_id, 0).await.expect("find failed");
    assert!(found.is_some());
    assert_eq!(found.unwrap().itemskill_id, 1);

    let all = repo.find_all(char_id).await.expect("find_all failed");
    assert_eq!(all.len(), 1);

    let updated = repo.update_skill(char_id, 0, 5, 1).await.expect("update_skill failed");
    assert!(updated);

    let found2 = repo.find(char_id, 0).await.expect("find 2 failed");
    assert_eq!(found2.unwrap().itemskill_id, 5);

    let deleted = repo.delete(char_id, 0).await.expect("delete failed");
    assert!(deleted);

    let deleted_char = char_repo.delete(char_id).await.expect("delete char failed");
    assert!(deleted_char);
    let deleted_acct = account_repo.delete(account_id).await.expect("delete account failed");
    assert!(deleted_acct);

    pool.shutdown().await;
}

#[tokio::test]
async fn web_configs_crud() {
    let Some(pool) = test_pool().await else {
        eprintln!("SKIP: DATABASE_URL not set");
        return;
    };
    setup_test_db(&pool).await;
    let repo = WebRepository::new(pool.clone());
    let world_name = unique_name("testworld");

    // Guild emblems
    let emblem = GuildEmblem {
        world_name: world_name.clone(),
        guild_id: 1,
        file_type: "image/bmp".to_string(),
        file_data: Some(vec![0x42, 0x4D, 0x36, 0x00]),
        version: 1,
    };
    let result = repo
        .upsert_guild_emblem(&emblem)
        .await
        .expect("upsert_guild_emblem failed");
    assert!(result);

    let found_emblem = repo
        .get_guild_emblem(&world_name, 1)
        .await
        .expect("get_guild_emblem failed");
    assert!(found_emblem.is_some());
    assert_eq!(found_emblem.unwrap().guild_id, 1);

    // User configs
    let user_config = UserConfig {
        world_name: world_name.clone(),
        account_id: 1,
        data: r#"{"theme":"dark"}"#.to_string(),
    };
    let result = repo
        .upsert_user_config(&user_config)
        .await
        .expect("upsert_user_config failed");
    assert!(result);

    let found_user = repo
        .get_user_config(&world_name, 1)
        .await
        .expect("get_user_config failed");
    assert!(found_user.is_some());
    assert_eq!(found_user.unwrap().data, r#"{"theme":"dark"}"#);

    // Char configs
    let char_config = CharConfig {
        world_name: world_name.clone(),
        account_id: 1,
        char_id: 1,
        data: r#"{"hotkeys":[1,2,3]}"#.to_string(),
    };
    let result = repo
        .upsert_char_config(&char_config)
        .await
        .expect("upsert_char_config failed");
    assert!(result);

    let found_char = repo
        .get_char_config(&world_name, 1, 1)
        .await
        .expect("get_char_config failed");
    assert!(found_char.is_some());
    assert_eq!(found_char.unwrap().data, r#"{"hotkeys":[1,2,3]}"#);

    // Merchant configs
    let merchant_config = MerchantConfig {
        world_name: world_name.clone(),
        account_id: 1,
        char_id: 1,
        store_type: 1,
        data: r#"{"items":[1001,1002]}"#.to_string(),
    };
    let result = repo
        .upsert_merchant_config(&merchant_config)
        .await
        .expect("upsert_merchant_config failed");
    assert!(result);

    let found_merchant = repo
        .get_merchant_config(&world_name, 1, 1, 1)
        .await
        .expect("get_merchant_config failed");
    assert!(found_merchant.is_some());
    assert_eq!(found_merchant.unwrap().data, r#"{"items":[1001,1002]}"#);

    pool.shutdown().await;
}

#[tokio::test]
async fn retry_deadlock_detection() {
    use rathena_db::error::DbError;

    let err = DbError::Query("Deadlock found when trying to get lock; try restarting transaction (1213)".into());
    assert!(rathena_db::pool::ResilientPool::is_retryable_error(&err));

    let err = DbError::Query("Lock wait timeout exceeded; try restarting transaction (1205)".into());
    assert!(rathena_db::pool::ResilientPool::is_retryable_error(&err));

    let err = DbError::Query("MySQL server has gone away".into());
    assert!(rathena_db::pool::ResilientPool::is_retryable_error(&err));

    let err = DbError::Query("You have an error in your SQL syntax".into());
    assert!(!rathena_db::pool::ResilientPool::is_retryable_error(&err));
}
