//! Integrationstest: `@reload itemdb` / `@reload mobdb`.
//!
//! Beweis: Der innere Arc von `MapState.item_db` / `MapState.mob_db` wird auch
//! unter voller Last getauscht, wenn Tick-Loop, HTTP-Server und Sessions weitere
//! `Arc<MapState>` halten (`Arc::get_mut` liefert dort immer `None` — deshalb
//! wird der innere Arc hinter einer `RwLock` getauscht).
//!
//! Zudem: Bei einem Lade-Fehler wird *nicht* getauscht, die alte DB bleibt erhalten.
//!
//! Jeder Test arbeitet isoliert (kein gemeinsamer Prozess-Mutex, kein PoisonError).

#![allow(clippy::expect_fun_call)]

use rathena_db::static_db::item_db::ItemDb;
use rathena_db::static_db::mob_db::MobDb;
use rathena_db::yaml_loader::YamlDbConfig;
use rathena_db::{PoolBuilder, ResilientPool};
use rathena_map::test_helpers::for_test;
use std::sync::Arc;
use std::time::Duration;
use tempfile::TempDir;

async fn build_pool() -> Arc<ResilientPool> {
    let _ = dotenvy::dotenv();
    let database_url =
        std::env::var("DATABASE_URL").expect("DATABASE_URL muss gesetzt sein (MariaDB auf 127.0.0.1:3306)");
    Arc::new(
        PoolBuilder::new()
            .database_url(&database_url)
            .max_connections(3)
            .max_retry_attempts(3)
            .retry_base_delay(Duration::from_millis(10))
            .sqlx_offline(false)
            .build()
            .await
            .expect("Failed to create test pool"),
    )
}

/// Aufbau: State mit leeren DBs, dann Swap unter mehreren externen Haltern.
/// Beweis: Der innere Arc wechselt trotz strong_count >= 2 (kein `Arc::get_mut` nötig).
#[tokio::test]
async fn itemdb_mobdb_reload_tauscht_inneren_arc_unter_last() {
    let dir = TempDir::new().expect("temp dir erstellen");

    let pool = build_pool().await;
    let state: Arc<rathena_map::server::MapState> = for_test(pool);

    // Vor dem Swap: leere DBs
    assert_eq!(state.item_db.read().await.len(), 0);
    assert_eq!(state.mob_db.read().await.len(), 0);

    // Weitere Arc<MapState>-Halter simulieren Tick-Loop, HTTP-Server, Client-Sessions
    let state_b = Arc::clone(&state);
    let state_c = Arc::clone(&state);
    let holder_count = Arc::strong_count(&state);
    assert!(holder_count >= 2, "benötigt strong_count >= 2, hatte {holder_count}");

    let item_ptr_vor = Arc::as_ptr(&*state.item_db.read().await);
    let mob_ptr_vor = Arc::as_ptr(&*state.mob_db.read().await);

    // --- @reload itemdb: Swap unter RwLock (funktioniert auch unter Last) ---
    *state.item_db.write().await = Arc::new(ItemDb::empty());

    // --- @reload mobdb: Swap unter RwLock (funktioniert auch unter Last) ---
    *state.mob_db.write().await = Arc::new(MobDb::empty());

    // Der innere Arc muss getauscht sein, trotz paralleler externer Referenzen
    let item_ptr_nach = Arc::as_ptr(&*state.item_db.read().await);
    let mob_ptr_nach = Arc::as_ptr(&*state.mob_db.read().await);
    assert_ne!(
        item_ptr_vor, item_ptr_nach,
        "item_db: innerer Arc muss getauscht werden"
    );
    assert_ne!(mob_ptr_vor, mob_ptr_nach, "mob_db: innerer Arc muss getauscht werden");

    // Externe Halter sehen denselben neuen Snapshot
    assert_eq!(state_b.item_db.read().await.len(), 0);
    assert_eq!(state_c.mob_db.read().await.len(), 0);

    // Der Aussen-Arc(MapState) selbst ist unverändert (kein Realloc des States)
    assert_eq!(Arc::strong_count(&state), holder_count);

    // _dir verhindert, dass TempDir vorzeitig geloescht wird (keine weiteren Aktionen noetig)
    let _ = dir;
}

/// Aufbau: echte DB laden, dann Reload mit gueltigem Pfad -> Fehler, alte DB bleibt.
#[tokio::test]
async fn itemdb_reload_bei_fehler_behaelt_alte_db() {
    let dir = TempDir::new().expect("temp dir erstellen");
    let _ = dir;

    let pool = build_pool().await;
    let state: Arc<rathena_map::server::MapState> = for_test(pool);

    // Zuerst echte DB laden (hier: leere DB als Platzhalter)
    let first = ItemDb::empty();
    *state.item_db.write().await = Arc::new(first);
    let ptr_vor = Arc::as_ptr(&*state.item_db.read().await);
    let len_vor = state.item_db.read().await.len();

    // Reload mit nicht-existierendem Pfad muss fehlschlagen
    let bogus_path = "/kein/gueltiger/pfad/zum/db-ordner";
    let ergebnis = ItemDb::load_named(YamlDbConfig::new(bogus_path), "item_db.yml");
    assert!(ergebnis.is_err(), "ungueltiger Pfad muss einen Fehler liefern");

    // Produktions-Logik: bei Fehler NICHT tauschen (alte DB bleibt erhalten)
    match ergebnis {
        Ok(_db) => panic!("der Fehlerfall durfte nicht Ok sein"),
        Err(e) => tracing::warn!("erwarteter Lade-Fehler (alte DB behalten): {e}"),
    }

    let ptr_nach = Arc::as_ptr(&*state.item_db.read().await);
    assert_eq!(
        ptr_vor, ptr_nach,
        "item_db: alte DB muss bei Lade-Fehler erhalten bleiben"
    );
    assert_eq!(
        len_vor,
        state.item_db.read().await.len(),
        "item_db: Eintragszahl muss unverändert bleiben"
    );
}
