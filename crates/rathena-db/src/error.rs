use thiserror::Error;

/// Database layer error types.
#[derive(Debug, Error)]
pub enum DbError {
    /// Failed to create the connection pool.
    #[error("Pool creation failed: {0}")]
    PoolCreation(String),

    /// Failed to acquire a connection from the pool.
    #[error("Connection acquire failed: {0}")]
    ConnectionAcquire(String),

    /// Failed to start a transaction.
    #[error("Transaction start failed: {0}")]
    TransactionStart(String),

    /// Failed to commit a transaction.
    #[error("Transaction commit failed: {0}")]
    TransactionCommit(String),

    /// Query execution failed.
    #[error("Query failed: {0}")]
    Query(String),

    /// Migration execution failed.
    #[error("Migration failed: {0}")]
    Migration(String),

    /// Schema version mismatch.
    #[error("Schema version mismatch: expected {expected}, found {found}")]
    SchemaVersionMismatch { expected: i64, found: i64 },

    /// The pool is shutting down.
    #[error("Pool is shutting down")]
    PoolShuttingDown,

    /// Circuit breaker is open — database is temporarily unavailable.
    #[error("Circuit breaker open: {0}")]
    CircuitBreakerOpen(String),

    /// SQLx error wrapper.
    #[error("SQLx error: {0}")]
    Sqlx(#[from] sqlx::Error),

    /// Configuration error.
    #[error("Configuration error: {0}")]
    Config(String),

    /// Serialization/deserialization error.
    #[error("Serialization error: {0}")]
    Serialization(String),
}

/// Result type alias for database operations.
pub type DbResult<T> = Result<T, DbError>;
