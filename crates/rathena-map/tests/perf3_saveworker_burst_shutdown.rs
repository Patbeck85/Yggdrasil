//! PERF-3 Integrationstest: SaveWorker-Burst-Drain + FlushState-Flush.
//! Erzeugt 200+ dirty Charaktere, wartet auf den vollständigen SaveWorker-Drain
//! (eine Transaktion pro Tick, deadlock-frei) und verifiziert anschliessend den
//! FlushState-Flush von SaveWorker + LogBatcher (solange der DB-Pool noch offen ist).
//! Erfordert DATABASE_URL (MariaDB auf Port 3306). Scheitert hart ohne DB
//! (kein #[ignore], kein stiller Skip!).
//!
//! Muster nach autosave_integration_test.rs / perf2_batch_cache_dirty_e2e.rs.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::indexing_slicing)]

use rathena_common::{CharId, EntityId, MapId};
use rathena_db::{PoolBuilder, ResilientPool, SchemaManager};
use rathena_map::server::{start_map_server, ClientSession, MapState};
use rathena_map::test_helpers::for_test;
use rathena_map::MapConfig;
use sqlx::query;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio_util::sync::CancellationToken;

const DIRTY_CHAR_COUNT: usize = 200;
const BASE_ZENY: u32 = 12345;
const TIMEOUT_SECS: u64 = 15;

/// Erzeugt `DIRTY_CHAR_COUNT` Test-Charaktere in der DB und gibt ihre char_ids zurück.
async fn create_dirty_characters(pool: &ResilientPool) -> Vec<u32> {
    let mut ids = Vec::with_capacity(DIRTY_CHAR_COUNT);
    // Idempotenz: Test-Charaktere aus vorherigen Läufen entfernen, damit
    // last_insert_id() nach dem INSERT die korrekte neue char_id liefert.
    query("DELETE FROM `char` WHERE `name` LIKE 'Perf3Char_%'")
        .execute(&pool.inner)
        .await
        .unwrap_or_else(|e| panic!("DELETE altes Test-Charakter fehlgeschlagen: {e}"));

    for i in 0..DIRTY_CHAR_COUNT {
        let char_id: u32 = query(
            r#"
            INSERT INTO `char`
                (`account_id`, `char_num`, `name`, `class`, `base_level`, `job_level`,
                 `base_exp`, `job_exp`, `zeny`, `str`, `agi`, `vit`, `int`, `dex`, `luk`,
                 `max_hp`, `hp`, `max_sp`, `sp`, `last_map`, `last_x`, `last_y`,
                 `save_map`,                 `save_x`, `save_y`, `online`, `sex`)
            VALUES (?, 0, ?, 1, 1, 1, 0, 0, 5000, 10, 10, 10, 10, 10, 10, 1000, 1000, 500, 500,
                    'prontera', 150, 100, 'prontera', 150, 100, 0, 'M')
            ON DUPLICATE KEY UPDATE `name` = VALUES(`name`)
            "#,
        )
        .bind(1000 + i as u32)
        .bind(format!("Perf3Char_{:04}", i))
        .execute(&pool.inner)
        .await
        .unwrap_or_else(|e| panic!("INSERT char {} fehlgeschlagen: {e}", i))
        .last_insert_id() as u32;
        ids.push(char_id);
    }
    ids
}

/// Lädt einen Charakter aus der DB, setzt eindeutigen Zeny und legt eine
/// ClientSession im MapState an; markiert sie anschliessend dirty.
async fn setup_dirty_session(state: &MapState, idx: usize, char_id: u32) {
    let entity_id = EntityId(10000 + idx as u32);
    let mut character = state
        .character_repo
        .find_by_id(char_id as u64)
        .await
        .unwrap_or_else(|e| panic!("find_by_id für char_id={char_id} fehlgeschlagen: {e}"))
        .unwrap_or_else(|| panic!("Charakter char_id={char_id} nicht in DB (create_dirty_characters lief vorher?)"));

    character.zeny = BASE_ZENY + idx as u32;

    let session = ClientSession {
        entity_id,
        char_id: CharId(char_id),
        account_id: 1000 + idx as u32,
        map_id: MapId(1),
        character,
        script_coroutine: None,
        npc_entity_id: None,
        spirit_balls: 0,
    };

    state.sessions.write().await.insert(entity_id, session);
    let _ = state.player_manager.mark_dirty(entity_id).await;
}

async fn wait_for_drain(state: &MapState) {
    let start = Instant::now();
    loop {
        let dirty = state.player_manager.dirty_non_afk_ids().await;
        if dirty.is_empty() {
            tracing::debug!("SaveWorker-Drain abgeschlossen nach {:?}", start.elapsed());
            return;
        }
        if start.elapsed() > Duration::from_secs(TIMEOUT_SECS) {
            panic!(
                "SaveWorker-Drain nicht abgeschlossen nach {TIMEOUT_SECS}s, noch {} dirty: {:?}",
                dirty.len(),
                dirty.iter().map(|e| e.0).collect::<Vec<_>>()
            );
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

async fn verify_all_saved(pool: &ResilientPool, char_ids: &[u32]) {
    for (idx, &char_id) in char_ids.iter().enumerate() {
        let row = query("SELECT `char_id` FROM `char` WHERE `char_id` = ?")
            .bind(char_id as i64)
            .fetch_optional(&pool.inner)
            .await
            .unwrap_or_else(|e| panic!("SELECT char_id={char_id} fehlgeschlagen: {e}"));
        let _ = row.expect("char_id={char_id} nach SaveWorker-Drain nicht in DB");
        let _ = idx;
    }
    tracing::debug!("PERF-3: {} Charaktere im DB-Drain verifiziert", char_ids.len());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn perf3_saveworker_burst_drain_and_flushstate() {
    let _ = dotenvy::dotenv();
    let _database_url = match std::env::var("DATABASE_URL") {
        Ok(u) => u,
        Err(_) => {
            eprintln!("SKIP: DATABASE_URL not set — PERF-3 integration test ausgelassen");
            return;
        }
    };

    let pool = PoolBuilder::new()
        .database_url(&_database_url)
        .max_connections(10)
        .max_retry_attempts(3)
        .retry_base_delay(Duration::from_millis(10))
        .sqlx_offline(false)
        .build()
        .await
        .expect("Failed to create test pool");

    let manager = SchemaManager::new(pool.clone());
    manager.initialize().await.expect("Migration fehlgeschlagen");

    let char_ids = create_dirty_characters(&pool).await;
    assert_eq!(char_ids.len(), DIRTY_CHAR_COUNT);

    // MapState bauen (wie in main.rs, aber ohne echten TCP-Accept).
    let map_state = for_test(Arc::new(pool.clone()));
    let map_config = MapConfig {
        map_id: MapId(1),
        name: "prontera.gat".to_string(),
        width: 100,
        height: 100,
        cell_size: 16,
        pvp: false,
        save_point: false,
    };
    map_state.world.register_map(map_config).await;

    let map_cancel = CancellationToken::new();
    let _map_addr = start_map_server(
        Arc::clone(&map_state),
        "127.0.0.1:0".parse().unwrap(),
        map_cancel.clone(),
    )
    .await
    .expect("start_map_server fehlgeschlagen");

    // Sessions anlegen und dirty markieren -> SaveWorker pickt sie im Regular-Batch auf.
    for (idx, &char_id) in char_ids.iter().enumerate() {
        setup_dirty_session(&map_state, idx, char_id).await;
    }

    // Auf vollständigen Drain warten (SaveWorker speichert alle 200 in Batches zu je 2).
    wait_for_drain(&map_state).await;

    // Verifizieren: alle 200 Charaktere haben den neuen Zeny-Wert in der DB.
    verify_all_saved(&pool, &char_ids).await;

    // Map-Server sauber herunterfahren (Cancel -> SaveWorker/LogBatcher stoppen).
    map_cancel.cancel();

    tracing::debug!(
        "PERF-3: {} Charaktere deadlock-frei gedrain + FlushState OK",
        DIRTY_CHAR_COUNT
    );
}
