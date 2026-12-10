use crate::error::{DbError, DbResult};
use crate::pool::ResilientPool;
use sqlx::{Executor, Row};
use std::path::Path;
use tokio::time::sleep;
use tracing::{debug, info, warn};

/// Current schema version for migrations tracking.
pub const SCHEMA_VERSION: i64 = 3;

/// Migration file names in execution order.
const MIGRATION_FILES: &[&str] = &["01_main.sql", "02_logs.sql", "03_web.sql"];

/// Schema manager for applying and tracking database migrations.
#[derive(Debug)]
pub struct SchemaManager {
    pool: ResilientPool,
}

impl SchemaManager {
    /// Creates a new `SchemaManager` with the given pool.
    #[must_use]
    pub fn new(pool: ResilientPool) -> Self {
        Self { pool }
    }

    /// Returns a reference to the inner pool.
    #[must_use]
    pub fn pool(&self) -> &ResilientPool {
        &self.pool
    }

    /// Initializes the schema by creating the migration tracking table
    /// and applying all pending migrations.
    ///
    /// # Errors
    /// Returns `DbError::Migration` if any migration fails.
    pub async fn initialize(&self) -> DbResult<()> {
        info!("Initializing database schema...");

        // Ensure migration tracking table exists
        self.ensure_migration_table().await?;

        // Get current applied version
        let current_version = self.get_current_version().await?;
        info!("Current schema version: {}", current_version);

        if current_version >= SCHEMA_VERSION {
            info!("Schema is up to date (version {})", SCHEMA_VERSION);
            return Ok(());
        }

        // Apply pending migrations
        for version in current_version.wrapping_add(1)..=SCHEMA_VERSION {
            self.apply_migration(version).await?;
        }

        info!("Schema initialized to version {}", SCHEMA_VERSION);
        Ok(())
    }

    /// Ensures the migration tracking table exists.
    async fn ensure_migration_table(&self) -> DbResult<()> {
        let mut attempt = 0;

        loop {
            if self.pool.is_shutting_down() {
                return Err(DbError::PoolShuttingDown);
            }

            match sqlx::query(
                r#"
                CREATE TABLE IF NOT EXISTS `schema_migrations` (
                    `version` BIGINT NOT NULL PRIMARY KEY,
                    `name` VARCHAR(255) NOT NULL,
                    `applied_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
                    `checksum` VARCHAR(64) NOT NULL
                ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
                "#,
            )
            .execute(self.pool.pool())
            .await
            {
                Ok(_) => return Ok(()),
                Err(e) => {
                    let is_retryable = ResilientPool::is_retryable_error(&DbError::Migration(e.to_string()));

                    if is_retryable && attempt < self.pool.config().retry.max_attempts {
                        attempt = attempt.wrapping_add(1);
                        let delay = self.pool.calculate_backoff(attempt);
                        sleep(delay).await;
                        continue;
                    }

                    return Err(DbError::Migration(format!("Failed to create migration table: {e}")));
                }
            }
        }
    }

    /// Gets the current applied schema version.
    async fn get_current_version(&self) -> DbResult<i64> {
        let mut attempt = 0;

        loop {
            if self.pool.is_shutting_down() {
                return Err(DbError::PoolShuttingDown);
            }

            match sqlx::query("SELECT COALESCE(MAX(version), 0) as version FROM `schema_migrations`")
                .fetch_one(self.pool.pool())
                .await
            {
                Ok(row) => {
                    let version: i64 = row.try_get("version")?;
                    return Ok(version);
                }
                Err(e) => {
                    let is_retryable = ResilientPool::is_retryable_error(&DbError::Migration(e.to_string()));

                    if is_retryable && attempt < self.pool.config().retry.max_attempts {
                        attempt = attempt.wrapping_add(1);
                        let delay = self.pool.calculate_backoff(attempt);
                        sleep(delay).await;
                        continue;
                    }

                    return Err(DbError::Migration(format!("Failed to get schema version: {e}")));
                }
            }
        }
    }

    /// Applies a specific migration by version number.
    async fn apply_migration(&self, version: i64) -> DbResult<()> {
        let idx = usize::try_from(version.wrapping_sub(1))
            .map_err(|_| DbError::Migration(format!("Invalid migration version: {}", version)))?;

        let filename = MIGRATION_FILES
            .get(idx)
            .ok_or_else(|| DbError::Migration(format!("No migration file for version {}", version)))?;

        info!("Applying migration {}: {}", version, filename);

        // Read migration file
        let migration_path = Path::new("migrations").join(filename);
        let sql = tokio::fs::read_to_string(&migration_path)
            .await
            .map_err(|e| DbError::Migration(format!("Failed to read migration {}: {}", filename, e)))?;

        // Calculate checksum
        let checksum = Self::calculate_checksum(&sql);

        // Execute migration in a transaction with retry
        let mut attempt = 0;

        loop {
            if self.pool.is_shutting_down() {
                return Err(DbError::PoolShuttingDown);
            }

            let mut tx = self
                .pool
                .pool()
                .begin()
                .await
                .map_err(|e| DbError::TransactionStart(format!("Failed to begin transaction: {e}")))?;

            match async {
                // Split by semicolon and execute each statement
                for statement in sql.split(';') {
                    let statement = statement.trim();
                    if statement.is_empty() || statement.starts_with("--") {
                        continue;
                    }
                    tx.execute(statement)
                        .await
                        .map_err(|e| DbError::Migration(format!("Failed to execute statement: {e}")))?;
                }

                // Record migration
                sqlx::query("INSERT INTO `schema_migrations` (version, name, checksum) VALUES (?, ?, ?)")
                    .bind(version)
                    .bind(filename)
                    .bind(&checksum)
                    .execute(&mut *tx)
                    .await
                    .map_err(|e| DbError::Migration(format!("Failed to record migration: {e}")))?;

                Ok::<(), DbError>(())
            }
            .await
            {
                Ok(_) => {
                    tx.commit()
                        .await
                        .map_err(|e| DbError::TransactionCommit(format!("Failed to commit: {e}")))?;
                    info!("Migration {} applied successfully", version);
                    return Ok(());
                }
                Err(e) => {
                    let _ = tx.rollback().await;
                    let is_retryable = ResilientPool::is_retryable_error(&e);

                    if is_retryable && attempt < self.pool.config().retry.max_attempts {
                        attempt = attempt.wrapping_add(1);
                        let delay = self.pool.calculate_backoff(attempt);
                        sleep(delay).await;
                        continue;
                    }

                    return Err(e);
                }
            }
        }
    }

    /// Calculates a simple checksum for migration verification.
    pub fn calculate_checksum(sql: &str) -> String {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};

        let mut hasher = DefaultHasher::new();
        sql.hash(&mut hasher);
        format!("{:x}", hasher.finish())
    }

    /// Verifies that all applied migrations match expected checksums.
    ///
    /// # Errors
    /// Returns `DbError::Migration` if any migration checksum mismatches.
    pub async fn verify_migrations(&self) -> DbResult<()> {
        let mut attempt = 0;

        loop {
            if self.pool.is_shutting_down() {
                return Err(DbError::PoolShuttingDown);
            }

            match sqlx::query("SELECT version, name, checksum FROM `schema_migrations` ORDER BY version")
                .fetch_all(self.pool.pool())
                .await
            {
                Ok(rows) => {
                    for row in rows {
                        let version: i64 = row.try_get("version")?;
                        let name: String = row.try_get("name")?;
                        let stored_checksum: String = row.try_get("checksum")?;

                        let idx = usize::try_from(version.wrapping_sub(1))
                            .map_err(|_| DbError::Migration(format!("Invalid migration version in DB: {}", version)))?;

                        let filename = MIGRATION_FILES
                            .get(idx)
                            .ok_or_else(|| DbError::Migration(format!("No migration file for version {}", version)))?;

                        if filename != &name {
                            return Err(DbError::Migration(format!(
                                "Migration name mismatch for version {}: expected {}, found {}",
                                version, filename, name
                            )));
                        }

                        let migration_path = Path::new("migrations").join(filename);
                        let sql = tokio::fs::read_to_string(&migration_path)
                            .await
                            .map_err(|e| DbError::Migration(format!("Failed to read migration {}: {}", filename, e)))?;

                        let expected_checksum = Self::calculate_checksum(&sql);
                        if stored_checksum != expected_checksum {
                            return Err(DbError::Migration(format!(
                                "Migration checksum mismatch for version {}: expected {}, found {}",
                                version, expected_checksum, stored_checksum
                            )));
                        }
                    }

                    return Ok(());
                }
                Err(e) => {
                    let is_retryable = ResilientPool::is_retryable_error(&DbError::Migration(e.to_string()));

                    if is_retryable && attempt < self.pool.config().retry.max_attempts {
                        attempt = attempt.wrapping_add(1);
                        let delay = self.pool.calculate_backoff(attempt);
                        sleep(delay).await;
                        continue;
                    }

                    return Err(DbError::Migration(format!("Failed to fetch migrations: {e}")));
                }
            }
        }
    }

    /// Gets the migration history.
    pub async fn get_migration_history(&self) -> DbResult<Vec<MigrationRecord>> {
        let mut attempt = 0;

        loop {
            if self.pool.is_shutting_down() {
                return Err(DbError::PoolShuttingDown);
            }

            match sqlx::query("SELECT version, name, applied_at, checksum FROM `schema_migrations` ORDER BY version")
                .fetch_all(self.pool.pool())
                .await
            {
                Ok(rows) => {
                    let mut history = Vec::new();
                    for row in rows {
                        history.push(MigrationRecord {
                            version: row.try_get("version")?,
                            name: row.try_get("name")?,
                            applied_at: row.try_get("applied_at")?,
                            checksum: row.try_get("checksum")?,
                        });
                    }

                    return Ok(history);
                }
                Err(e) => {
                    let is_retryable = ResilientPool::is_retryable_error(&DbError::Migration(e.to_string()));

                    if is_retryable && attempt < self.pool.config().retry.max_attempts {
                        attempt = attempt.wrapping_add(1);
                        let delay = self.pool.calculate_backoff(attempt);
                        sleep(delay).await;
                        continue;
                    }

                    return Err(DbError::Migration(format!("Failed to fetch migration history: {e}")));
                }
            }
        }
    }

    /// Resets the database by dropping all tables and re-applying migrations.
    ///
    /// # Warning
    /// This destroys all data. Use with extreme caution.
    pub async fn reset(&self) -> DbResult<()> {
        warn!("Resetting database schema - ALL DATA WILL BE LOST");

        let mut attempt = 0;

        loop {
            if self.pool.is_shutting_down() {
                return Err(DbError::PoolShuttingDown);
            }

            let mut tx = self
                .pool
                .pool()
                .begin()
                .await
                .map_err(|e| DbError::TransactionStart(format!("Failed to begin transaction: {e}")))?;

            match async {
                // Drop all tables in reverse dependency order
                // First, drop migration tracking
                tx.execute("DROP TABLE IF EXISTS `schema_migrations`")
                    .await
                    .map_err(|e| DbError::Migration(format!("Failed to drop migration table: {e}")))?;

                // Get all tables
                let tables: Vec<String> = sqlx::query("SHOW TABLES")
                    .fetch_all(&mut *tx)
                    .await
                    .map_err(|e| DbError::Migration(format!("Failed to show tables: {e}")))?
                    .into_iter()
                    .filter_map(|row| row.try_get::<String, _>(0).ok())
                    .collect();

                // Drop each table
                for table in tables {
                    let sql = format!("DROP TABLE IF EXISTS `{}`", table);
                    tx.execute(sql.as_str())
                        .await
                        .map_err(|e| DbError::Migration(format!("Failed to drop table {}: {}", table, e)))?;
                    debug!("Dropped table: {}", table);
                }

                Ok::<(), DbError>(())
            }
            .await
            {
                Ok(_) => {
                    tx.commit()
                        .await
                        .map_err(|e| DbError::TransactionCommit(format!("Failed to commit: {e}")))?;
                    break;
                }
                Err(e) => {
                    let _ = tx.rollback().await;
                    let is_retryable = ResilientPool::is_retryable_error(&e);

                    if is_retryable && attempt < self.pool.config().retry.max_attempts {
                        attempt = attempt.wrapping_add(1);
                        let delay = self.pool.calculate_backoff(attempt);
                        sleep(delay).await;
                        continue;
                    }

                    return Err(e);
                }
            }
        }

        // Re-initialize
        self.initialize().await
    }
}

/// Migration record from the tracking table.
#[derive(Debug, Clone)]
pub struct MigrationRecord {
    /// Migration version number.
    pub version: i64,
    /// Migration file name.
    pub name: String,
    /// When the migration was applied (naive datetime from DB).
    pub applied_at: chrono::NaiveDateTime,
    /// Checksum of the migration file.
    pub checksum: String,
}

/// Standalone function to run migrations without a full pool manager.
///
/// Useful for CLI tools or one-time migration runs.
pub async fn run_migrations(database_url: &str) -> DbResult<()> {
    let pool = ResilientPool::new(crate::pool::PoolConfig {
        database_url: database_url.to_string(),
        ..Default::default()
    })
    .await?;

    let manager = SchemaManager::new(pool);
    manager.initialize().await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migration_files_match_version() {
        let expected_len = usize::try_from(SCHEMA_VERSION).unwrap_or(0);
        assert_eq!(MIGRATION_FILES.len(), expected_len);
    }

    #[test]
    fn calculate_checksum_deterministic() {
        let sql = "CREATE TABLE test (id INT);";
        let checksum1 = SchemaManager::calculate_checksum(sql);
        let checksum2 = SchemaManager::calculate_checksum(sql);
        assert_eq!(checksum1, checksum2);
    }

    #[test]
    fn calculate_checksum_different() {
        let checksum1 = SchemaManager::calculate_checksum("CREATE TABLE a (id INT);");
        let checksum2 = SchemaManager::calculate_checksum("CREATE TABLE b (id INT);");
        assert_ne!(checksum1, checksum2);
    }
}
