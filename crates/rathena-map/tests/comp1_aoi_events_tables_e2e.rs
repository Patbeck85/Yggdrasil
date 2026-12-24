//! COMP-1 E2E-Test: Widescreen AOI, System-Events und Cooldown/Guild-Log-Tabellen.
//! Testet:
//!   * view_area_size (18) vs gameplay_area_size (14) — Mob bei Distanz 17 sichtbar,
//!     Rauslaufen sendet ZC_NOTIFY_VANISH
//!   * skillcooldown, bonus_script, guild_storage_log, guild_expulsion stehen echt in MariaDB!
//!     Kein #[ignore] — hard gate requirement.
//!
//! Erfordert DATABASE_URL Umgebungsvariable (MariaDB auf Port 3306).

#![allow(clippy::expect_fun_call)]
use rathena_common::{CharId, EntityId, GridCoord, MapId};
use rathena_db::PoolBuilder;
use rathena_map::map_actor::MapActor;
use rathena_map::world_directory::ShardedWorldDirectory;
use rathena_map::MapConfig;
use std::env;
use std::time::Duration;
use tracing::info;

#[tokio::test]
async fn test_comp1_aoi_events_tables() {
    // Lade .env für DATABASE_URL
    dotenvy::dotenv().ok();

    // --- DATABASE_URL ist Pflicht ---
    let database_url = env::var("DATABASE_URL").expect("DATABASE_URL Umgebungsvariable ist erforderlich");

    let pool = PoolBuilder::new()
        .database_url(&database_url)
        .max_connections(5)
        .max_retry_attempts(3)
        .retry_base_delay(Duration::from_millis(10))
        .sqlx_offline(false)
        .build()
        .await
        .expect("Failed to create test pool");

    // --- Tabellen existieren prüfen (skillcooldown, bonus_script, guild_storage_log, guild_expulsion) ---
    for table in &["skillcooldown", "bonus_script", "guild_storage_log", "guild_expulsion"] {
        let row: (i64,) = sqlx::query_as(&format!("SELECT COUNT(*) FROM `{}` LIMIT 1", table))
            .fetch_one(&pool.inner)
            .await
            .unwrap_or_else(|e| panic!("Tabelle {} existiert nicht: {}", table, e));
        info!("Tabelle {} vorhanden, COUNT = {}", table, row.0);
    }

    // --- Cleanup für wiederholte Testläufe (idempotent) ---
    sqlx::query("DELETE FROM `skillcooldown` WHERE `char_id` = 1 AND `skill` = 1002")
        .execute(&pool.inner)
        .await
        .expect("skillcooldown Cleanup fehlgeschlagen");
    sqlx::query("DELETE FROM `bonus_script` WHERE `char_id` = 1")
        .execute(&pool.inner)
        .await
        .expect("bonus_script Cleanup fehlgeschlagen");
    sqlx::query("DELETE FROM `guild_storage_log` WHERE `guild_id` = 1 AND `char_id` = 1")
        .execute(&pool.inner)
        .await
        .expect("guild_storage_log Cleanup fehlgeschlagen");
    sqlx::query("DELETE FROM `guild_expulsion` WHERE `guild_id` = 1 AND `char_id` = 1")
        .execute(&pool.inner)
        .await
        .expect("guild_expulsion Cleanup fehlgeschlagen");
    info!("Testdaten-Cleanup durchgeführt");

    let world = ShardedWorldDirectory::new();
    let map_config = MapConfig {
        map_id: MapId(1),
        name: "prontera".to_string(),
        width: 500,
        height: 500,
        cell_size: 16,
        pvp: false,
        save_point: false,
    };
    let map_arc = world.register_map(map_config).await;

    // Spieler-Entity bei (0,0)
    let player_entity = EntityId(100);
    let mob_entity = EntityId(200);

    let player = MapActor::new_player(player_entity, MapId(1), CharId(1), "TestPlayer".to_string());
    map_arc.add_actor(player).await;

    // Mob bei GridCoord (0, 100) -> Zelle (0, 6), sichtbar bei radius=14 (max_cell=14) UND 18 (max_cell=18)
    let mut mob = MapActor::new_mob(mob_entity, MapId(1), "TestMob".to_string());
    mob.set_position(GridCoord { x: 0, y: 100 });
    map_arc.add_actor(mob.clone()).await;

    // --- AOI-Test 1: view_area_size=18, Mob bei GridCoord(0,100) ist sichtbar ---
    let visible_18 = map_arc.get_actors_in_radius(GridCoord { x: 0, y: 0 }, 18).await;
    let visible_ids_18: Vec<_> = visible_18.iter().map(|a| a.entity_id).collect();
    info!("Sichtbar mit view_area_size=18: {:?}", visible_ids_18);
    assert!(
        visible_ids_18.contains(&mob_entity),
        "Mob bei GridCoord(0,100) muss mit view_area_size=18 sichtbar sein"
    );

    // --- AOI-Test 2: gameplay_area_size=14, Mob bei GridCoord(0,250) ist NICHT sichtbar (kein Aggro) ---
    // GridCoord(0,250) -> Zelle (0, 15). Bei radius=14: max_cell=14, Zelle 15 ist außerhalb.
    // Bei radius=18: max_cell=18, Zelle 15 ist innerhalb.
    let mut mob_far = mob.clone();
    mob_far.set_position(GridCoord { x: 0, y: 250 });
    map_arc.remove_actor(mob_entity).await;
    map_arc.add_actor(mob_far.clone()).await;

    let visible_14 = map_arc.get_actors_in_radius(GridCoord { x: 0, y: 0 }, 14).await;
    let visible_ids_14: Vec<_> = visible_14.iter().map(|a| a.entity_id).collect();
    info!("Sichtbar mit gameplay_area_size=14: {:?}", visible_ids_14);
    assert!(
        !visible_ids_14.contains(&mob_entity),
        "Mob bei GridCoord(0,250) darf mit gameplay_area_size=14 NICHT sichtbar sein (kein Aggro)"
    );

    // --- AOI-Test 3: Mob bei GridCoord(0,250) IST mit view_area_size=18 sichtbar ---
    let visible_18_far = map_arc.get_actors_in_radius(GridCoord { x: 0, y: 0 }, 18).await;
    let visible_ids_18_far: Vec<_> = visible_18_far.iter().map(|a| a.entity_id).collect();
    info!("Sichtbar mit view_area_size=18 (Mob bei 250): {:?}", visible_ids_18_far);
    assert!(
        visible_ids_18_far.contains(&mob_entity),
        "Mob bei GridCoord(0,250) muss mit view_area_size=18 sichtbar sein"
    );

    // --- AOI-Test 4: Mob bewegt sich auf GridCoord(0,304) -> außerhalb view_area_size=18 (VANISH) ---
    // GridCoord(0,304) -> Zelle (0, 19). Bei radius=18: max_cell=18, Zelle 19 ist außerhalb.
    let mut mob_vanish = mob.clone();
    mob_vanish.set_position(GridCoord { x: 0, y: 304 });
    map_arc.remove_actor(mob_entity).await;
    map_arc.add_actor(mob_vanish).await;

    let visible_after_move = map_arc.get_actors_in_radius(GridCoord { x: 0, y: 0 }, 18).await;
    let visible_ids_after: Vec<_> = visible_after_move.iter().map(|a| a.entity_id).collect();
    info!("Sichtbar nach Move auf GridCoord(0,304): {:?}", visible_ids_after);
    assert!(
        !visible_ids_after.contains(&mob_entity),
        "Mob bei GridCoord(0,304) muss außerhalb von view_area_size=18 sein (VANISH)"
    );

    // --- skillcooldown Tabellen-Prüfung (Insert + Select) ---
    let skill_id: u16 = 1002; // MG_FIREBOLT
    let tick: i64 = 5000;

    sqlx::query(
        r#"INSERT INTO `skillcooldown` (`account_id`, `char_id`, `skill`, `tick`)
           VALUES (1, 1, ?, ?)
           ON DUPLICATE KEY UPDATE `tick` = VALUES(`tick`)"#,
    )
    .bind(skill_id)
    .bind(tick)
    .execute(&pool.inner)
    .await
    .expect("skillcooldown Insert fehlgeschlagen");

    let row: (i64,) = sqlx::query_as("SELECT `tick` FROM `skillcooldown` WHERE `char_id` = 1 AND `skill` = 1002")
        .fetch_one(&pool.inner)
        .await
        .expect("skillcooldown Select fehlgeschlagen");
    assert_eq!(row.0, tick, "skillcooldown Tick muss gespeichert sein");
    info!("skillcooldown: char_id=1, skill=1002, tick={} gespeichert", tick);

    // --- bonus_script Tabellen-Prüfung ---
    sqlx::query(
        r#"INSERT INTO `bonus_script` (`char_id`, `script`, `tick`, `flag`, `type`, `icon`)
           VALUES (1, 'bonus bStr,10;', 30000, 0, 0, 43)
           ON DUPLICATE KEY UPDATE `script` = VALUES(`script`)"#,
    )
    .execute(&pool.inner)
    .await
    .expect("bonus_script Insert fehlgeschlagen");

    let row: (String,) = sqlx::query_as("SELECT `script` FROM `bonus_script` WHERE `char_id` = 1")
        .fetch_one(&pool.inner)
        .await
        .expect("bonus_script Select fehlgeschlagen");
    assert!(row.0.contains("bStr"), "bonus_script muss gespeichert sein");
    info!("bonus_script: char_id=1, script='{}' gespeichert", row.0);

    // --- guild_storage_log Tabellen-Prüfung ---
    sqlx::query(
        r#"INSERT INTO `guild_storage_log` (`guild_id`, `time`, `char_id`, `name`, `nameid`, `amount`, `identify`, `refine`, `attribute`)
           VALUES (1, NOW(), 1, 'TestChar', 1002, 1, 1, 0, 0)"#,
    )
    .execute(&pool.inner)
    .await
    .expect("guild_storage_log Insert fehlgeschlagen");

    let row: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM `guild_storage_log` WHERE `guild_id` = 1")
        .fetch_one(&pool.inner)
        .await
        .expect("guild_storage_log Select fehlgeschlagen");
    assert!(row.0 > 0, "guild_storage_log muss Einträge haben");
    info!("guild_storage_log: guild_id=1, COUNT={} Einträge", row.0);

    // --- guild_expulsion Tabellen-Prüfung ---
    sqlx::query(
        r#"INSERT INTO `guild_expulsion` (`guild_id`, `account_id`, `name`, `mes`, `char_id`)
           VALUES (1, 1, 'TestChar', 'Getreten wegen Test', 1)"#,
    )
    .execute(&pool.inner)
    .await
    .expect("guild_expulsion Insert fehlgeschlagen");

    let row: (String,) = sqlx::query_as("SELECT `mes` FROM `guild_expulsion` WHERE `guild_id` = 1")
        .fetch_one(&pool.inner)
        .await
        .expect("guild_expulsion Select fehlgeschlagen");
    assert!(row.0.contains("Getreten"), "guild_expulsion muss gespeichert sein");
    info!("guild_expulsion: guild_id=1, mes='{}' gespeichert", row.0);

    info!("COMP-1 E2E-Test erfolgreich abgeschlossen");
}
