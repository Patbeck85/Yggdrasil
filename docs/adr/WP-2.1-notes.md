# ADR-WP-2.1: SQLx Schema, Migrations & Resilient Pool

## Status
Accepted

## Context
Work Package 2.1 implements the database persistence layer for Yggdrasil using SQLx with MySQL. This includes:
- A resilient connection pool with automatic reconnection and deadlock retry
- Schema migration system with version tracking and checksum verification
- Three migration files: main.sql (core schema), logs.sql (logging tables), web.sql (web panel tables)

## Decision
Created `rathena-db` crate with the following modules:

### `pool` — Resilient Connection Pool
- `ResilientPool` wraps `sqlx::MySqlPool` with:
  - Automatic reconnection on connection loss
  - Deadlock detection (MySQL error 1213) and lock wait timeout (1205) retry with exponential backoff
  - Configurable pool sizing (min/max connections, timeouts)
  - Graceful shutdown coordination via `AtomicBool`
  - Health check endpoint
  - Jitter using integer arithmetic (basis points) to avoid float issues
- `PoolBuilder` fluent API for configuration
- `RetryConfig` with `jitter_bps` (basis points 0-10000) instead of `f64` for clippy compliance

### `schema` — Migration Manager
- `SchemaManager` handles migration tracking and execution:
  - Creates `schema_migrations` table on first run
  - Applies migrations in order (main.sql → logs.sql → web.sql)
  - Records version, name, timestamp, and checksum for each migration
  - Verifies checksums on startup
  - Provides migration history query
  - Supports full database reset (drops all tables, re-applies migrations)
- Migration files use `utf8mb4` charset and `InnoDB` engine
- `SCHEMA_VERSION = 3` constant tracks current version

### `error` — Error Types
- `DbError` enum with variants for pool creation, connection acquire, transaction start/commit, query, migration, schema version mismatch, pool shutdown, SQLx, config, and serialization errors
- All errors use `thiserror` and implement `std::error::Error`
- `DbResult<T>` type alias for `Result<T, DbError>`

### Migration Files
1. **main.sql** — Core rAthena schema (accounts, chars, inventory, storage, guild, party, skills, quests, pets, homunculus, mercenary, elemental, mail, auction, friends, blocklist, etc.)
2. **logs.sql** — Logging tables (chat, pick/drop, zeny, MVP, mob kills, GM commands, NPC, guild, party, mail, trade, vending, script, battle, command, item drops)
3. **web.sql** — Web panel tables (users, sessions, API keys, audit log, server config, announcements, bans, item/mob/skill DB, tool access, notifications, dashboard widgets)

## Security Considerations
- No `unsafe_code`, no `panic!`/`unwrap()`/`expect()` in production code
- All errors returned as `DbError` variants
- SQL injection prevented via parameterized queries (`sqlx::query!` macros not used for dynamic SQL, but parameters bound safely)
- Password hashing handled by `rathena-common` crypto module (Argon2id)
- Pool shutdown is graceful and prevents new acquisitions

## Compliance
- Zero `unsafe_code`
- All public items documented
- Clippy clean (`-D warnings`)
- Enterprise rules followed (wrapping arithmetic, no indexing panics, iterators over indices)
- Integer-only jitter calculation to avoid `float_arithmetic` and `cast_possible_truncation` lints
- `jitter_bps` (basis points) instead of `f64` jitter factor

## Consequences
- New dependencies: `sqlx` (with mysql, runtime-tokio-rustls, chrono), `tokio`, `rand`
- `rathena-db` provides complete database foundation for login, char, and map servers
- Migration system ready for WP-2.2 (YAML DB Loader) integration

## References
- rAthena database schema reference
- SQLx documentation for MySQL async pool
- MySQL error codes 1213 (ER_LOCK_DEADLOCK) and 1205 (ER_LOCK_WAIT_TIMEOUT)