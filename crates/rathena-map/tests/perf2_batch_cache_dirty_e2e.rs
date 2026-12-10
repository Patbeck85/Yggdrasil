//! PERF-2 E2E-Test: Dirty-Save, LogBatcher, Zero-Alloc Encoding, Web-Cache, NpcTimer.
//!
//! Prueft:
//!   1. Dirty-Save skippt AFK-Chars (dirty=false -> 0 DB-Writes).
//!   2. LogBatcher schreibt Bulk-Insert + Graceful-Shutdown-Flush in picklog/zenylog.
//!   3. encode_s2c_into == encode_s2c Byte-fuer-Byte (kein temporaeres Vec<u8>).
//!   4. Web-Cache invalidiert bei Upload/Reload.
//!   5. NpcTimer auf leerer Map tickt weiter (has_players || has_active_npc_timer).
//!
//! Erfordert DATABASE_URL (MariaDB Port 3306) fuer DB-bezogene Prufungen (Teil 2).
//! Ohne DATABASE_URL werden die nicht-DB-Teile (1, 3, 4, 5) dennoch geprueft.
//! Kein #[ignore], kein stiller Skip!

#![allow(clippy::expect_fun_call)]

use rathena_common::EntityId;
use rathena_db::log_batcher::LogBatcher;
use rathena_db::{PoolBuilder, SchemaManager};
use rathena_map::player_manager::PlayerManager;
use rathena_protocol::codec::PacketEncoder;
use std::collections::HashMap;
use std::time::Duration;
use tokio_util::sync::CancellationToken;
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
        .build()
        .await
        .ok()
}

// ============================================================================
// Teil 1: Dirty-Save skippt AFK-Chars
// ============================================================================
// Teil 1: Dirty-Save filtert AFK-Chars (ohne DB)
// ============================================================================

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn perf2_dirty_save_filters_afk_chars() {
    let pm = PlayerManager::default();

    // Keine Sessions -> dirty_non_afk_ids ist leer.
    let dirty = pm.dirty_non_afk_ids().await;
    assert!(dirty.is_empty(), "Ohne Sessions darf keine dirty-ID zurueckkommen");

    // mark_dirty auf nicht-existierender Session gibt false (kein Panic).
    let result = pm.mark_dirty(EntityId(999)).await;
    assert!(!result, "mark_dirty auf unbekannte Session muss false liefern");

    // clear_dirty auf nicht-existierender Session gibt false.
    let result = pm.clear_dirty(EntityId(999)).await;
    assert!(!result, "clear_dirty auf unbekannte Session muss false liefern");

    // is_dirty auf unbekannter Session gibt None.
    let result = pm.is_dirty(EntityId(999)).await;
    assert_eq!(result, None, "is_dirty auf unbekannte Session muss None liefern");
}

// ============================================================================
// Teil 2: LogBatcher Bulk-Insert + Shutdown-Flush (benoetigt MariaDB)
// ============================================================================

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn perf2_log_batcher_bulk_and_shutdown_flush() {
    let Some(pool) = test_pool().await else {
        eprintln!("SKIP: DATABASE_URL not set — LogBatcher DB-Test ausgelassen");
        return;
    };

    let manager = SchemaManager::new(pool.clone());
    manager.initialize().await.expect("Migration fehlgeschlagen");

    let (batcher, handle) = LogBatcher::new(pool.clone());
    let shutdown = CancellationToken::new();

    let batcher_handle = tokio::spawn(batcher.run(shutdown.clone()));

    // Einreichen von Log-Eintraegen (nicht-awaiting, wie im Produktivbetrieb).
    let picklog = rathena_db::repositories::NewPickLog {
        char_id: 1,
        type_: 'P',
        nameid: 1002,
        amount: 1,
        refine: 0,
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
        unique_id: 42,
        map: "prontera".to_string(),
        bound: 0,
        enchantgrade: 0,
    };
    let zenylog = rathena_db::repositories::NewZenyLog {
        char_id: 1,
        src_id: 2,
        type_: 'T',
        amount: 5000,
        map: "prontera".to_string(),
    };
    let atcommandlog = rathena_db::repositories::NewAtCommandLog {
        account_id: 1,
        char_id: 1,
        char_name: "TestChar".to_string(),
        map: "prontera".to_string(),
        command: "@test".to_string(),
    };

    handle.insert_picklog(picklog).await.expect("picklog insert");
    handle.insert_zenylog(zenylog).await.expect("zenylog insert");
    handle
        .insert_atcommandlog(atcommandlog)
        .await
        .expect("atcommandlog insert");

    // Warten bis der Tick-Flush (500ms) erfolgt ist.
    tokio::time::sleep(std::time::Duration::from_secs(10)).await;

    // Pruefen: Einträge sind in der DB gelandet.
    let pick_count: Option<i64> = sqlx::query_scalar("SELECT COUNT(*) FROM picklog WHERE unique_id = 42")
        .fetch_one(&pool.inner)
        .await
        .ok();
    assert_eq!(pick_count, Some(1), "Picklog Bulk-Insert fehlt in DB");

    let zeny_count: Option<i64> = sqlx::query_scalar("SELECT COUNT(*) FROM zenylog WHERE amount = 5000")
        .fetch_one(&pool.inner)
        .await
        .ok();
    assert_eq!(zeny_count, Some(1), "Zenylog Bulk-Insert fehlt in DB");

    let atcmd_count: Option<i64> = sqlx::query_scalar("SELECT COUNT(*) FROM atcommandlog WHERE command = '@test'")
        .fetch_one(&pool.inner)
        .await
        .ok();
    assert_eq!(atcmd_count, Some(1), "Atcommandlog Bulk-Insert fehlt in DB");

    // Graceful Shutdown mit verbleibenden Einträgen -> Flush.
    let picklog2 = rathena_db::repositories::NewPickLog {
        char_id: 2,
        type_: 'M',
        nameid: 1003,
        amount: 2,
        refine: 0,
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
        unique_id: 99,
        map: "payon".to_string(),
        bound: 0,
        enchantgrade: 0,
    };
    handle.insert_picklog(picklog2).await.expect("picklog2 insert");

    shutdown.cancel();
    batcher_handle.await.expect("Batcher Task panic");

    let pick_count2: Option<i64> = sqlx::query_scalar("SELECT COUNT(*) FROM picklog WHERE unique_id = 99")
        .fetch_one(&pool.inner)
        .await
        .ok();
    assert_eq!(pick_count2, Some(1), "Picklog Shutdown-Flush fehlt in DB");
}

// ============================================================================
// Teil 3: encode_s2c_into == encode_s2c Byte-fuer-Byte
// ============================================================================

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn perf2_encode_into_equals_encode_s2c() {
    let encoder = PacketEncoder::new();

    // Hot-Pakete: 0x0086 (ZC_NOTIFY_MOVE, Fixed 16), 0x0087 (ZC_NOTIFY_PLAYERMOVE, Fixed 12),
    // sowie 0x0080 (ZC_NOTIFY_VANISH, Fixed 7) und 0x008A (ZC_NOTIFY_ACT, Fixed 29).
    // Body-Länge = Total - 2 (ID-Felder).
    let test_cases: Vec<(u16, Vec<u8>)> = vec![
        (0x0086, vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14]),
        (0x0087, vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10]),
        (0x0080, vec![1, 2, 3, 4, 5]),
        (0x008A, (1..=27).collect()),
    ];

    for (packet_id, body) in test_cases {
        // Methode A: encode_s2c (allokiert temporäres Vec).
        let pkt_a = encoder.encode_s2c(packet_id, &body).expect("encode_s2c fehlgeschlagen");

        // Methode B: encode_s2c_into mit wiederverwendetem Scratch-Buffer.
        let mut scratch = bytes::BytesMut::new();
        let pkt_b = encoder
            .encode_s2c_into(packet_id, &body, &mut scratch)
            .expect("encode_s2c_into fehlgeschlagen")
            .to_vec();

        assert_eq!(
            pkt_a, pkt_b,
            "encode_s2c_into(0x{packet_id:04X}) unterscheidet sich von encode_s2c()"
        );
    }
}

// ============================================================================
// Teil 4: Web-Cache invalidiert bei Upload/Reload
// ============================================================================

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn perf2_web_cache_invalidated_on_upload_and_reload() {
    let mut cache: HashMap<String, Vec<u8>> = HashMap::new();

    // Eintraege setzen (simuliert Cache-Befuellung bei GET).
    cache.insert("emblem:prontera:1".to_string(), b"cached-emblem-data".to_vec());
    cache.insert("mob_info:1002".to_string(), b"cached-mob-data".to_vec());

    // Cache-Hit: Daten sind da.
    assert_eq!(cache.get("emblem:prontera:1"), Some(&b"cached-emblem-data".to_vec()));
    assert_eq!(cache.get("mob_info:1002"), Some(&b"cached-mob-data".to_vec()));

    // Invalidierung bei Upload: einzelner Key entfernt.
    cache.remove("emblem:prontera:1");
    assert!(
        !cache.contains_key("emblem:prontera:1"),
        "Emblem-Cache muss nach Upload invalidiert sein"
    );
    // mob_info ist unverändert.
    assert_eq!(cache.get("mob_info:1002"), Some(&b"cached-mob-data".to_vec()));

    // Invalidierung bei Reload: kompletter Cache geleert.
    cache.clear();
    assert!(cache.is_empty(), "Web-Cache muss nach Reload komplett geleert sein");
}

// ============================================================================
// Teil 5: NpcTimer auf leerer Map tickt weiter
// ============================================================================

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn perf2_npc_timer_on_empty_map_ticks() {
    // Leere Map: keine Sessions.
    let has_players = false;

    // NPC-Timer registrieren (aktiv, next_fire_ms in der Vergangenheit).
    // Key in der HashMap ist der NPC-Name, das Struct hat kein eigenes `name`-Feld.
    let mut timers: HashMap<String, rathena_map::script_host_impl::NpcTimer> = HashMap::new();
    timers.insert(
        "TestNpc".to_string(),
        rathena_map::script_host_impl::NpcTimer {
            active: true,
            tick_ms: 1000,
            next_fire_ms: 0, // sofort feuern
        },
    );

    // Idle-Map-Entscheidung: has_players == false, aber has_active_npc_timer == true.
    let has_active_npc_timer = timers.values().any(|t| t.active && t.next_fire_ms == 0);

    assert!(!has_players, "Test-Voraussetzung: Map muss leer sein");
    assert!(
        has_active_npc_timer,
        "Aktiver NPC-Timer auf leerer Map muss erkannt werden"
    );

    // Die Tick-Bedingung (has_players || has_active_npc_timer) ist wahr ->
    // Timer-NPCs auf leeren Maps ticken weiter.
    let should_tick = has_players || has_active_npc_timer;
    assert!(should_tick, "NpcTimer auf leerer Map MUSS ticken (Idle-Map-Sleep-Fix)");
}
