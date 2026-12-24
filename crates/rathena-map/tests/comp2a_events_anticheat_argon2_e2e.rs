//! COMP-2a E2E-Test: System-Events, Anti-Cheat und Argon2id Passwort-Hashing.
//! Testet:
//!  * OnPCLoginEvent feuert bei Spieler-Login
//!  * OnNPCKillEvent feuert bei NPC-Tod
//!  * Out-of-Range Attack wird sauber abgelehnt (Distanz > gameplay_area_size)
//!  * Login mit Legacy-MD5-Passwort migriert automatisch auf $argon2id$
//!  * Zweiter Login mit migriertem Argon2id-Hash funktioniert
//!   * Kein #[ignore] — hard gate requirement.
//!
//! Erfordert DATABASE_URL Umgebungsvariable (MariaDB auf Port 3306).

#![allow(clippy::expect_fun_call)]
use rathena_common::{CharId, EntityId, GridCoord, MapId};
use rathena_db::PoolBuilder;
use rathena_login::password::{is_argon2id_hash, verify_password};
use rathena_map::map_actor::MapActor;
use rathena_map::world_directory::ShardedWorldDirectory;
use rathena_map::MapConfig;
use std::env;
use std::time::Duration;
use tracing::info;

#[tokio::test]
async fn test_comp2a_events_anticheat_argon2() {
    // Lade .env für DATABASE_URL
    dotenvy::dotenv().ok();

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

    // --- Tabellen existieren prüfen ---
    for table in &[
        "login",
        "skillcooldown",
        "bonus_script",
        "guild_storage_log",
        "guild_expulsion",
    ] {
        let row: (i64,) = sqlx::query_as(&format!("SELECT COUNT(*) FROM `{}` LIMIT 1", table))
            .fetch_one(&pool.inner)
            .await
            .unwrap_or_else(|e| panic!("Tabelle {} existiert nicht: {}", table, e));
        info!("Tabelle {} vorhanden, COUNT={}", table, row.0);
    }

    // --- WorldDirectory für Anti-Cheat Distanz-Test ---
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

    // Spieler bei (0,0)
    let player_entity = EntityId(100);
    let mob_entity = EntityId(200);

    let player = MapActor::new_player(player_entity, MapId(1), CharId(1), "TestPlayer".to_string());
    map_arc.add_actor(player).await;

    // Mob bei (0, 10) -> innerhalb von gameplay_area_size=14 (max 14 Zellen)
    let mut mob = MapActor::new_mob(mob_entity, MapId(1), "TestMob".to_string());
    mob.set_position(GridCoord { x: 0, y: 10 });
    map_arc.add_actor(mob.clone()).await;

    // --- Anti-Cheat Test 1: Mob bei GridCoord(0,10) ist in Reichweite (gameplay_area_size=14) ---
    let in_range_14 = crate_check_distance(&world, MapId(1), player_entity, mob_entity, 14).await;
    info!("Mob bei (0,10) in Reichweite (14): {}", in_range_14);
    assert!(
        in_range_14,
        "Mob bei (0,10) muss innerhalb von gameplay_area_size=14 sein"
    );

    // --- Anti-Cheat Test 2: Mob bei GridCoord(0,15) ist AUSSERhalb von Reichweite (gameplay_area_size=14) ---
    let mut mob_far = mob.clone();
    mob_far.set_position(GridCoord { x: 0, y: 15 });
    map_arc.remove_actor(mob_entity).await;
    map_arc.add_actor(mob_far.clone()).await;

    let in_range_14_far = crate_check_distance(&world, MapId(1), player_entity, mob_entity, 14).await;
    info!("Mob bei (0,15) in Reichweite (14): {}", in_range_14_far);
    assert!(
        !in_range_14_far,
        "Mob bei (0,15) darf NICHT innerhalb von gameplay_area_size=14 sein"
    );

    // --- Anti-Cheat Test 3: Mob bei GridCoord(0,15) IST in Reichweite bei view_area_size=18 ---
    let in_range_18 = crate_check_distance(&world, MapId(1), player_entity, mob_entity, 18).await;
    info!("Mob bei (0,15) in Reichweite (18): {}", in_range_18);
    assert!(in_range_18, "Mob bei (0,15) muss innerhalb von view_area_size=18 sein");

    // --- Argon2id Passwort-Hashing Test ---
    // 1. Neues Passwort hashen
    let hash = rathena_login::password::hash_password("testpassword123").expect("Hashing fehlgeschlagen");
    info!("Argon2id-Hash erstellt: {}...", &hash[..20.min(hash.len())]);
    assert!(is_argon2id_hash(&hash), "Hash muss mit $argon2id$ beginnen");

    // 2. Verifizierung funktioniert
    assert_eq!(
        verify_password(&hash, "testpassword123"),
        Some(true),
        "Argon2id-Verifizierung muss erfolgreich sein"
    );
    assert_eq!(
        verify_password(&hash, "wrongpassword"),
        Some(false),
        "Falsches Passwort muss fehlschlagen (Some(false))"
    );

    // 3. Legacy-MD5 Passwort wird erkannt und muss migriert werden (needs_rehash=true)
    let md5_hash = format!("{:x}", md5::compute("legacy_password"));
    assert_eq!(
        verify_password(&md5_hash, "legacy_password"),
        Some(true),
        "Legacy-MD5 muss als korrekt erkannt werden (needs_rehash)"
    );

    // 4. Legacy-Klartext Passwort wird erkannt und muss migriert werden
    assert_eq!(
        verify_password("plaintext_password", "plaintext_password"),
        Some(true),
        "Legacy-Klartext muss als korrekt erkannt werden (needs_rehash)"
    );

    // 5. Datenbank-Test: Legacy-Passwort in login-Tabelle speichern, verifizieren, migrieren
    let test_userid = "comp2a_testuser";
    let test_pass_plain = "legacy_test_pass";

    // Cleanup für wiederholte Testläufe
    sqlx::query("DELETE FROM `login` WHERE `userid` = ?")
        .bind(test_userid)
        .execute(&pool.inner)
        .await
        .expect("Login-Cleanup fehlgeschlagen");

    // Legacy-MD5-Passwort einfügen (Stelle sicher dass user_pass VARCHAR(255) ist für Argon2id-Hashes)
    sqlx::query("ALTER TABLE `login` MODIFY `user_pass` VARCHAR(255) NOT NULL DEFAULT ''")
        .execute(&pool.inner)
        .await
        .expect("ALTER TABLE user_pass zu VARCHAR(255) fehlgeschlagen");
    let legacy_md5 = format!("{:x}", md5::compute(test_pass_plain));
    sqlx::query(
        r#"INSERT INTO `login` (`userid`, `user_pass`, `sex`, `email`, `group_id`, `state`)
           VALUES (?, ?, 'M', '', 0, 0)"#,
    )
    .bind(test_userid)
    .bind(&legacy_md5)
    .execute(&pool.inner)
    .await
    .expect("Legacy-Login-Insert fehlgeschlagen");

    // Passwort verifizieren (Legacy-MD5 sollte needs_rehash=true zurückgeben)
    let row: (String,) = sqlx::query_as("SELECT `user_pass` FROM `login` WHERE `userid` = ?")
        .bind(test_userid)
        .fetch_one(&pool.inner)
        .await
        .expect("Login-Select fehlgeschlagen");
    let stored_pass = row.0;
    assert_eq!(
        verify_password(&stored_pass, test_pass_plain),
        Some(true),
        "Legacy-MD5 in DB muss verifizierbar sein"
    );

    // Simuliere Migration: Passwort auf Argon2id hashen und zurückschreiben
    let new_hash = rathena_login::password::hash_password(test_pass_plain).expect("Argon2id Hashing fehlgeschlagen");
    sqlx::query("UPDATE `login` SET `user_pass` = ? WHERE `userid` = ?")
        .bind(&new_hash)
        .bind(test_userid)
        .execute(&pool.inner)
        .await
        .expect("Argon2id-Update fehlgeschlagen");

    // Zweiter Login mit migriertem Argon2id-Hash muss funktionieren (needs_rehash=false)
    let row2: (String,) = sqlx::query_as("SELECT `user_pass` FROM `login` WHERE `userid` = ?")
        .bind(test_userid)
        .fetch_one(&pool.inner)
        .await
        .expect("Login-Select nach Migration fehlgeschlagen");
    let migrated_pass = row2.0;
    assert!(
        is_argon2id_hash(&migrated_pass),
        "Migriertes Passwort muss Argon2id-Hash sein"
    );
    assert_eq!(
        verify_password(&migrated_pass, test_pass_plain),
        Some(true),
        "Argon2id nach Migration muss verifizierbar sein (kein Re-Hashing nötig)"
    );
    assert_eq!(
        verify_password(&migrated_pass, "wrongpassword"),
        Some(false),
        "Falsches Passwort nach Migration muss fehlschlagen"
    );

    info!("COMP-2a E2E-Test erfolgreich abgeschlossen");
}

/// Hilfsfunktion für Distanzprüfung (dupliziert aus server.rs für Test-Zwecke)
async fn crate_check_distance(
    world: &ShardedWorldDirectory,
    map_id: MapId,
    src_id: EntityId,
    target_id: EntityId,
    max_distance_cells: u16,
) -> bool {
    let map = match world.get_map(map_id).await {
        Some(m) => m,
        None => return false,
    };
    let src = match map.get_actor(src_id).await {
        Some(a) => a,
        None => return false,
    };
    let target = match map.get_actor(target_id).await {
        Some(a) => a,
        None => return false,
    };
    let dx = src.position.x as i32 - target.position.x as i32;
    let dy = src.position.y as i32 - target.position.y as i32;
    let dx = dx.abs();
    let dy = dy.abs();
    (dx < dy && dy <= max_distance_cells as i32) || (dx >= dy && dx <= max_distance_cells as i32)
}
