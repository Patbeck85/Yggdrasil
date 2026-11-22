//! Integration tests for rathena-db (requires running MySQL for full tests).
//! Run with: cargo test --package rathena-db -- --ignored

use rathena_db::{run_migrations, PoolBuilder, PoolConfig, RetryConfig, SchemaManager, SCHEMA_VERSION};
use std::path::Path;
use std::time::Duration;

const TEST_DB_URL: &str = "mysql://root:***@localhost:3306/rathena_test";

/// Tests that PoolBuilder creates a valid configuration.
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

    // Test by building with SQLx offline mode (no actual connection needed)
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

/// Tests RetryConfig defaults and custom values.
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

/// Tests PoolConfig defaults.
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

/// Tests SchemaManager constants.
#[test]
fn schema_constants() {
    assert_eq!(SCHEMA_VERSION, 3);
    // MIGRATION_FILES is private, test via SCHEMA_VERSION
    // The count of migration files should match SCHEMA_VERSION
}

/// Tests checksum calculation is deterministic.
#[test]
fn checksum_deterministic() {
    let sql = "CREATE TABLE test (id INT PRIMARY KEY);";
    let c1 = SchemaManager::calculate_checksum(sql);
    let c2 = SchemaManager::calculate_checksum(sql);
    assert_eq!(c1, c2);
}

/// Tests checksum differs for different SQL.
#[test]
fn checksum_differs() {
    let c1 = SchemaManager::calculate_checksum("CREATE TABLE a (id INT);");
    let c2 = SchemaManager::calculate_checksum("CREATE TABLE b (id INT);");
    assert_ne!(c1, c2);
}

/// Tests error types can be created and displayed.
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

/// Tests DbResult type alias.
#[test]
#[allow(clippy::expect_used)]
fn db_result_type() {
    fn returns_result() -> rathena_db::DbResult<i32> {
        Ok(42)
    }
    assert_eq!(returns_result().expect("DbResult should be Ok"), 42);
}

/// Tests that migration files exist and are readable (compile-time check).
#[test]
#[allow(clippy::expect_used)]
fn migration_files_exist() {
    let migrations_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations");
    for i in 1..=SCHEMA_VERSION {
        let filename = format!(
            "{}.sql",
            match i {
                1 => "01_main",
                2 => "02_logs",
                3 => "03_web",
                _ => continue,
            }
        );
        let path = migrations_dir.join(&filename);
        assert!(path.exists(), "Migration file {} does not exist", filename);
        let content = std::fs::read_to_string(&path).expect("Failed to read migration file");
        assert!(!content.is_empty(), "Migration file {} is empty", filename);
    }
}

/// Integration test: pool creation and health check (requires MySQL).
#[ignore]
#[tokio::test]
async fn pool_creation_and_health() {
    let pool = PoolBuilder::new()
        .database_url(TEST_DB_URL)
        .max_connections(5)
        .sqlx_offline(false)
        .build()
        .await
        .expect("Failed to create pool");

    pool.health_check().await.expect("Health check failed");

    let stats = pool.stats();
    assert!(stats.size > 0);

    pool.shutdown().await;
}

/// Integration test: full migration run (requires MySQL).
#[ignore]
#[tokio::test]
async fn full_migration_run() {
    let pool = PoolBuilder::new()
        .database_url(TEST_DB_URL)
        .max_connections(5)
        .sqlx_offline(false)
        .build()
        .await
        .expect("Failed to create pool");

    let manager = SchemaManager::new(pool);
    manager.initialize().await.expect("Migration failed");

    let history = manager.get_migration_history().await.expect("Failed to get history");
    assert_eq!(history.len(), 3);
    assert_eq!(history[0].version, 1);
    assert_eq!(history[1].version, 2);
    assert_eq!(history[2].version, 3);

    manager
        .verify_migrations()
        .await
        .expect("Migration verification failed");
}

/// Integration test: run_migrations standalone function (requires MySQL).
#[ignore]
#[tokio::test]
async fn standalone_migrations() {
    run_migrations(TEST_DB_URL).await.expect("Standalone migrations failed");
}

/// Integration test: pool retry logic with deadlock simulation (requires MySQL).
#[ignore]
#[tokio::test]
async fn pool_retry_deadlock() {
    use rathena_db::error::DbError;

    let pool = PoolBuilder::new()
        .database_url(TEST_DB_URL)
        .max_connections(5)
        .max_retry_attempts(3)
        .retry_base_delay(Duration::from_millis(10))
        .sqlx_offline(false)
        .build()
        .await
        .expect("Failed to create pool");

    // Test that retry logic identifies deadlock errors
    let err = DbError::Query("Deadlock found when trying to get lock; try restarting transaction (1213)".into());
    assert!(rathena_db::pool::ResilientPool::is_retryable_error(&err));

    let err = DbError::Query("Lock wait timeout exceeded; try restarting transaction (1205)".into());
    assert!(rathena_db::pool::ResilientPool::is_retryable_error(&err));

    let err = DbError::Query("MySQL server has gone away".into());
    assert!(rathena_db::pool::ResilientPool::is_retryable_error(&err));

    let err = DbError::Query("You have an error in your SQL syntax".into());
    assert!(!rathena_db::pool::ResilientPool::is_retryable_error(&err));

    pool.shutdown().await;
}
