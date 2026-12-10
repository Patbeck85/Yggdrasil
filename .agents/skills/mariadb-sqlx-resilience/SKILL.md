---
name: mariadb-sqlx-resilience
description: "MariaDB + sqlx resilience: 01_main.sql schema, DESCRIBE typ mapping, ResilientPool::run_with_retry, checked_* + FOR UPDATE"
version: "1.0.0"
author: Hermes Agent
license: MIT
trigger: "MariaDB integration tests, sqlx queries, ResilientPool, or schema changes require proven DB resilience"
metadata:
  hermes:
    tags: [mariadb, sqlx, database, resilience, schema, 01_main, resilient_pool]
    related_skills: [rust-enterprise-zero-cheat-gates, mariadb-windows-service]
platforms:
  - windows
always_on_rules:
  - "01_main.sql schema is UNANTASTBAR — never modify migration SQL to fit tests; fix tests to match schema"
  - "DESCRIBE table output drives Rust type mapping: int(11) unsigned → u32 (NOT i8/i16)"
  - "ResilientPool::run_with_retry for all DB operations — retry on deadlock, lock_wait_timeout, connection_lost"
  - "checked_* helpers + FOR UPDATE for concurrent write safety"
  - "mysql_native_password auth plugin — NOT auth_gssapi_client"
  - "DATABASE_URL from .env (gitignored); .env.example provides template with placeholders"
---
# MariaDB + sqlx Resilience

**Trigger:** MariaDB integration tests, sqlx queries, ResilientPool, or schema changes require proven DB resilience. Use when writing DB tests, modifying queries, or changing the schema.

## Core Principle

The database schema (`01_main.sql`) is the source of truth. Tests adapt to the schema — never the reverse. All DB access goes through `ResilientPool` with retry logic for transient failures.

## The 5 Resilience Rules

### 1. 01_main.sql is Untouchable

Never modify migration SQL to fit tests. If a test fails because of schema mismatch, fix the test SQL statements. The schema version is tracked via `SCHEMA_VERSION` constant.

### 2. DESCRIBE-Driven Type Mapping

Before writing any `sqlx::query_as` tuple, run `DESCRIBE <table>` in MariaDB and map columns precisely:

| MariaDB Column | Rust Type | Notes |
|---------------|-----------|-------|
| `int(11) unsigned` | `u32` | NOT i8/i16 |
| `bigint(20)` | `i64` | |
| `varchar(255)` | `String` | |
| `tinyint(1)` | `bool` or `i8` | check actual usage |
| `datetime` | `chrono::NaiveDateTime` | |

### 3. ResilientPool::run_with_retry

All DB operations use `ResilientPool` (wraps `MySqlPool` as `inner` field):

```rust
let pool = PoolBuilder::new()
    .database_url(&database_url)
    .max_connections(5)
    .max_retry_attempts(3)
    .retry_base_delay(Duration::from_millis(10))
    .sqlx_offline(false)
    .build()
    .await
    .expect("Failed to create test pool");

// Usage — NOT db_pool.begin(), use db_pool.inner:
let mut tx = db_pool.inner.begin().await?;
```

**Pitfall:** The wrapper doesn't implement `Deref` to the pool, so direct pool methods aren't available. Always use `.inner`.

### 4. checked_* Helpers + FOR UPDATE

For concurrent write safety, use `checked_*` variants and `FOR UPDATE` in transactions:

```rust
let mut tx = pool.inner.begin().await?;
let row = sqlx::query("SELECT ... FOR UPDATE")
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
// ... modify ...
tx.commit().await?;
```

### 5. Auth Plugin: mysql_native_password

Configure MariaDB with `mysql_native_password` — NOT `auth_gssapi_client`. The Rust sqlx MySQL driver expects native password auth.

## Test Isolation Rules

- **Every test creates its own test account** with unique userid (process ID + atomic counter + tag)
- **Use `ON DUPLICATE KEY UPDATE`** for idempotent inserts across test runs
- **Unique web_auth_token per run** (timestamp + nanoseconds) to avoid UNIQUE key conflicts
- **No `#[ignore]`** — GATE 1A forbids disabled tests anywhere under `crates/`
- **Hard fail on missing DB:** `DATABASE_URL` must be set; tests fail hard if no MariaDB on port 3306

## Password Handling (Security)

Test passwords come from `TEST_DB_PASSWORD` env var with a safe default — never hardcoded:

```rust
let test_password = std::env::var("TEST_DB_PASSWORD")
    .unwrap_or_else(|_| "test_password_456".to_string());
```

Developers copy `.env.example` → `.env` and set their own values. `.env` is gitignored.

## References

- `crates/rathena-db/tests/integration_tests.rs` — DB CRUD integration tests (10 pass)
- `crates/rathena-login/tests/integration_test.rs` — Login TCP + MariaDB flow
- `crates/rathena-char/tests/integration_test.rs` — Char TCP + MariaDB flow
- `crates/rathena-map/tests/full_stack_e2e.rs` — Full 4-server E2E chain
- `scripts/check_gates.ps1` — GATE 0 verifies MariaDB port 3306
- `.env.example` — template with placeholder values