//! rAthena database layer: SQLx, YAML-DB loader, mapcache, repositories.
//! Zero unsafe_code, strict clippy.

#![forbid(unsafe_code)]
#![deny(
    clippy::all,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::float_arithmetic,
    rust_2018_idioms
)]

/// Database connection pool with auto-reconnect and deadlock retry.
pub mod pool;

/// Schema migration manager.
pub mod schema;

/// Error types for the database layer.
pub mod error;

/// YAML database loader with layer precedence.
pub mod yaml_loader;

/// Static game database types (Item, Mob, Skill, Job, Pet, etc.).
pub mod static_db;

/// Mapcache loader: map_index.txt & map_cache.dat.
pub mod mapcache;

/// SQLx repositories for persistent game data.
pub mod repositories;

/// Asynchroner Multi-Row LogBatcher für picklog, zenylog, atcommandlog.
pub mod log_batcher;
/// Log-Retention: löscht alte Log-Einträge nach konfigurierbarer Frist.
pub mod log_retention;

pub use error::{DbError, DbResult};
pub use log_batcher::{LogBatcher, LogBatcherHandle};
pub use mapcache::{GatType, MainHeader, MapCache, MapCell, MapGrid, MapInfo};
pub use pool::{CircuitBreakerConfig, PoolBuilder, PoolConfig, PoolStats, ResilientPool, RetryConfig};
pub use repositories::{
    AccRegNum, AccRegStr, Account, AccountRepository, CharConfig, CharRegNum, CharRegStr, Character,
    CharacterRepository, GlobalAccRegNum, GlobalAccRegStr, Guild, GuildEmblem, GuildMember, GuildRepository,
    GuildSkill, GuildStorageItem, Hotkey, HotkeyRepository, InventoryItem, InventoryRepository, Mail, MailRepository,
    MapReg, MerchantConfig, NewAccRegNum, NewAccRegStr, NewAccount, NewCharRegNum, NewCharRegStr, NewCharacter,
    NewGlobalAccRegNum, NewGlobalAccRegStr, NewGuild, NewGuildStorageItem, NewHotkey, NewInventoryItem, NewMail,
    NewMailAttachment, NewMapReg, NewParty, NewStatusChange, NewStorageItem, Party, PartyRepository, RegsRepository,
    ScDataRepository, StatusChange, StorageItem, StorageRepository, UserConfig, WebRepository,
};
pub use schema::{run_migrations, MigrationRecord, SchemaManager, SCHEMA_VERSION};
pub use static_db::{
    AchievementDb, BarterDb, CastleDb, CombosDb, ElementalDb, EnchantGradeDb, HomunculusDb, InstanceDb, ItemDb, JobDb,
    MercenaryDb, MobDb, MobSkillDb, PetDb, QuestDb, RandomOptDb, ReformDb, RuneTabletDb, SkillDb, StatusDb, StylistDb,
    ZoneDb,
};
pub use yaml_loader::{load_yaml_db, YamlDb, YamlDbConfig, YamlEntry, YamlHeader};

/// Initializes the database connection pool and runs migrations.
///
/// This is the main entry point for setting up the database layer.
/// It creates a `ResilientPool` with the given configuration and applies
/// all pending migrations automatically.
///
/// # Errors
/// Returns `DbError` if pool creation or migration fails.
pub async fn init_pool(config: PoolConfig) -> DbResult<ResilientPool> {
    let pool = ResilientPool::new(config).await?;
    let manager = SchemaManager::new(pool);
    manager.initialize().await?;
    Ok(manager.pool().clone())
}

/// Initializes the database with default configuration from environment.
///
/// Reads `DATABASE_URL` from environment, or uses the provided default.
/// Runs all migrations automatically.
///
/// # Errors
/// Returns `DbError` if pool creation or migration fails.
pub async fn init_pool_from_env(default_url: &str) -> DbResult<ResilientPool> {
    let database_url = std::env::var("DATABASE_URL").unwrap_or_else(|_| default_url.to_string());
    let config = PoolConfig {
        database_url,
        ..Default::default()
    };
    init_pool(config).await
}

/// Convenience function to create a pool builder with sensible defaults.
#[must_use]
pub fn pool_builder() -> PoolBuilder {
    PoolBuilder::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rathena_common::TARGET_PACKETVER;

    #[test]
    fn target_packetver_is_20260219() {
        assert_eq!(TARGET_PACKETVER, 20260219);
    }

    #[test]
    fn schema_version_matches_migrations() {
        assert_eq!(SCHEMA_VERSION, 3);
    }
}
