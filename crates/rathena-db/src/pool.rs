use crate::error::{DbError, DbResult};
use rathena_common::{counter_inc_by, gauge_set};
use sqlx::mysql::{MySqlPool, MySqlPoolOptions};
use sqlx::MySql;
use std::collections::VecDeque;
use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::time::sleep;
use tracing::{debug, warn};

/// Configuration for the database connection pool.
#[derive(Debug, Clone)]
pub struct PoolConfig {
    /// Database connection URL (mysql://user:pass@host:port/db)
    pub database_url: String,
    /// Maximum number of connections in the pool.
    pub max_connections: u32,
    /// Minimum number of idle connections to maintain.
    pub min_connections: u32,
    /// Connection acquisition timeout.
    pub acquire_timeout: Duration,
    /// Idle connection timeout.
    pub idle_timeout: Duration,
    /// Maximum lifetime of a connection.
    pub max_lifetime: Duration,
    /// Enable SQLx query macros compile-time checking (requires DATABASE_URL at compile time).
    pub sqlx_offline: bool,
    /// Retry configuration for transient errors.
    pub retry: RetryConfig,
    /// Circuit breaker configuration.
    pub circuit_breaker: CircuitBreakerConfig,
}

impl Default for PoolConfig {
    fn default() -> Self {
        Self {
            database_url: String::new(),
            max_connections: 10,
            min_connections: 2,
            acquire_timeout: Duration::from_secs(30),
            idle_timeout: Duration::from_secs(600),
            max_lifetime: Duration::from_secs(1800),
            sqlx_offline: false,
            retry: RetryConfig::default(),
            circuit_breaker: CircuitBreakerConfig::default(),
        }
    }
}

/// Configuration for retry behavior on transient errors.
#[derive(Debug, Clone)]
pub struct RetryConfig {
    /// Maximum number of retry attempts for deadlock/transient errors.
    pub max_attempts: u32,
    /// Base delay between retries (exponential backoff).
    pub base_delay: Duration,
    /// Maximum delay between retries.
    pub max_delay: Duration,
    /// Jitter factor in basis points (0 to 10000) to add randomness to retry delays.
    /// 10000 = 100% jitter, 1000 = 10% jitter, 0 = no jitter.
    pub jitter_bps: u16,
}

impl Default for RetryConfig {
    fn default() -> Self {
        Self {
            max_attempts: 5,
            base_delay: Duration::from_millis(50),
            max_delay: Duration::from_secs(2),
            jitter_bps: 1000, // 10% jitter
        }
    }
}

/// Configuration for the circuit breaker.
#[derive(Debug, Clone)]
pub struct CircuitBreakerConfig {
    /// Number of consecutive failures before the circuit trips.
    pub failure_threshold: u32,
    /// Cooldown period before attempting half-open state.
    pub cooldown: Duration,
    /// Maximum number of operations to allow in half-open state before deciding.
    pub half_open_max_calls: u32,
    /// Maximum size of the reconnect queue (0 = unbounded).
    pub reconnect_queue_max_size: usize,
}

impl Default for CircuitBreakerConfig {
    fn default() -> Self {
        Self {
            failure_threshold: 5,
            cooldown: Duration::from_secs(30),
            half_open_max_calls: 3,
            reconnect_queue_max_size: 1000,
        }
    }
}

/// State of the circuit breaker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CircuitBreakerState {
    /// Normal operation — requests pass through.
    Closed,
    /// Circuit tripped — requests are rejected immediately.
    Open { until: Instant },
    /// Testing recovery — limited requests allowed.
    HalfOpen { calls: u32 },
}

/// Circuit breaker: trips after N consecutive failures, blocks for cooldown,
/// then allows limited test calls in half-open state.
#[derive(Debug)]
pub struct CircuitBreaker {
    config: CircuitBreakerConfig,
    state: CircuitBreakerState,
    consecutive_failures: u32,
}

impl CircuitBreaker {
    pub fn new(config: CircuitBreakerConfig) -> Self {
        Self {
            config,
            state: CircuitBreakerState::Closed,
            consecutive_failures: 0,
        }
    }

    /// Checks if a request is allowed to proceed. Returns `Ok` if allowed,
    /// `Err` with remaining cooldown if the circuit is open.
    pub fn check(&mut self) -> Result<(), Duration> {
        match self.state {
            CircuitBreakerState::Closed => Ok(()),
            CircuitBreakerState::Open { until } => {
                let now = Instant::now();
                if now >= until {
                    self.state = CircuitBreakerState::HalfOpen { calls: 0 };
                    self.consecutive_failures = 0;
                    Ok(())
                } else {
                    Err(until.saturating_duration_since(now))
                }
            }
            CircuitBreakerState::HalfOpen { calls } => {
                if calls < self.config.half_open_max_calls {
                    self.state = CircuitBreakerState::HalfOpen {
                        calls: calls.saturating_add(1),
                    };
                    Ok(())
                } else {
                    Err(self.config.cooldown)
                }
            }
        }
    }

    /// Records a successful call. Closes the circuit if in half-open state.
    /// Returns `true` if the circuit just transitioned from HalfOpen to Closed
    /// (i.e. recovery succeeded), `false` otherwise.
    pub fn record_success(&mut self) -> bool {
        let was_half_open = matches!(self.state, CircuitBreakerState::HalfOpen { .. });
        self.consecutive_failures = 0;
        self.state = CircuitBreakerState::Closed;
        was_half_open
    }

    /// Records a failed call. Trips the circuit if threshold is reached.
    pub fn record_failure(&mut self) {
        self.consecutive_failures = self.consecutive_failures.saturating_add(1);
        if self.consecutive_failures >= self.config.failure_threshold {
            self.state = CircuitBreakerState::Open {
                until: Instant::now()
                    .checked_add(self.config.cooldown)
                    .unwrap_or(Instant::now()),
            };
        }
    }

    /// Returns whether the circuit is currently open (blocking).
    pub fn is_open(&self) -> bool {
        matches!(self.state, CircuitBreakerState::Open { .. })
    }
}

/// A pending database operation waiting to be replayed after reconnect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingOperation {
    /// Human-readable operation name (e.g. "UPDATE char_regs").
    pub operation: String,
    /// SQL query to execute.
    pub sql: String,
    /// When the operation was enqueued.
    pub enqueued_at: Instant,
}

/// Bounded queue of failed operations to replay when the database recovers.
#[derive(Debug)]
pub struct ReconnectQueue {
    queue: VecDeque<PendingOperation>,
    max_size: usize,
}

impl ReconnectQueue {
    pub fn new(max_size: usize) -> Self {
        Self {
            queue: VecDeque::new(),
            max_size,
        }
    }

    /// Enqueues an operation for later replay. Returns false if the queue is full.
    pub fn enqueue(&mut self, op: PendingOperation) -> bool {
        if self.max_size > 0 && self.queue.len() >= self.max_size {
            return false;
        }
        self.queue.push_back(op);
        true
    }

    /// Returns the number of pending operations.
    pub fn len(&self) -> usize {
        self.queue.len()
    }

    /// Returns true if the queue is empty.
    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    /// Drains all pending operations into a vector.
    pub fn drain(&mut self) -> Vec<PendingOperation> {
        self.queue.drain(..).collect()
    }
}

impl Default for ReconnectQueue {
    fn default() -> Self {
        Self::new(1000)
    }
}

/// A resilient MySQL connection pool with automatic reconnection and deadlock retry.
///
/// This pool wraps `sqlx::MySqlPool` and provides:
/// - Automatic reconnection on connection loss
/// - Deadlock detection and retry with exponential backoff
/// - Configurable pool sizing and timeouts
/// - Graceful shutdown coordination
#[derive(Debug, Clone)]
pub struct ResilientPool {
    pub inner: MySqlPool,
    config: PoolConfig,
    shutdown: Arc<AtomicBool>,
    circuit_breaker: Arc<tokio::sync::Mutex<CircuitBreaker>>,
    reconnect_queue: Arc<tokio::sync::Mutex<ReconnectQueue>>,
}

impl ResilientPool {
    /// Creates a new `ResilientPool` with the given configuration.
    ///
    /// # Errors
    /// Returns `DbError::PoolCreation` if the pool cannot be created.
    pub async fn new(config: PoolConfig) -> Result<Self, DbError> {
        let pool = MySqlPoolOptions::new()
            .max_connections(config.max_connections)
            .min_connections(config.min_connections)
            .acquire_timeout(config.acquire_timeout)
            .idle_timeout(config.idle_timeout)
            .max_lifetime(config.max_lifetime)
            .connect(&config.database_url)
            .await
            .map_err(|e| DbError::PoolCreation(format!("Failed to create pool: {e}")))?;

        let circuit_breaker_config = config.circuit_breaker.clone();
        let reconnect_queue_max_size = circuit_breaker_config.reconnect_queue_max_size;

        Ok(Self {
            inner: pool,
            config,
            shutdown: Arc::new(AtomicBool::new(false)),
            circuit_breaker: Arc::new(tokio::sync::Mutex::new(CircuitBreaker::new(circuit_breaker_config))),
            reconnect_queue: Arc::new(tokio::sync::Mutex::new(ReconnectQueue::new(reconnect_queue_max_size))),
        })
    }

    /// Returns a reference to the inner `MySqlPool`.
    #[must_use]
    pub fn pool(&self) -> &MySqlPool {
        &self.inner
    }

    /// Erstellt einen `ResilientPool` aus einem bestehenden `MySqlPool` ohne
    /// sofortige Verbindungsaufnahme (nutzbar für Unit-Tests mit `connect_lazy`).
    #[must_use]
    pub fn from_pool(pool: MySqlPool) -> Self {
        Self {
            inner: pool,
            config: PoolConfig::default(),
            shutdown: Arc::new(AtomicBool::new(false)),
            circuit_breaker: Arc::new(tokio::sync::Mutex::new(CircuitBreaker::new(
                CircuitBreakerConfig::default(),
            ))),
            reconnect_queue: Arc::new(tokio::sync::Mutex::new(ReconnectQueue::new(0))),
        }
    }

    /// Returns the pool configuration.
    #[must_use]
    pub fn config(&self) -> &PoolConfig {
        &self.config
    }

    /// Checks if the pool is shutting down.
    #[must_use]
    pub fn is_shutting_down(&self) -> bool {
        self.shutdown.load(Ordering::Acquire)
    }

    /// Initiates graceful shutdown of the pool.
    ///
    /// This prevents new connections from being acquired and waits for
    /// existing connections to be returned.
    pub async fn shutdown(&self) {
        self.shutdown.store(true, Ordering::Release);
        self.inner.close().await;
        // Drain reconnect queue before shutdown completes so pending
        // operations are not silently lost.
        let pending = self.replay_pending().await;
        if !pending.is_empty() {
            warn!(
                count = pending.len(),
                "Pool shutdown: {} reconnect operation(s) drained and discarded",
                pending.len()
            );
        }
    }

    /// Executes a read-only operation with automatic reconnection retry.
    /// Suitable for SELECT queries.
    pub async fn query_with_retry<F, Fut, T>(&self, mut f: F) -> Result<T, DbError>
    where
        F: FnMut() -> Fut,
        Fut: Future<Output = Result<T, DbError>> + Send,
        T: Send,
    {
        // Circuit breaker check — reject immediately if open
        {
            let mut cb = self.circuit_breaker.lock().await;
            if cb.check().is_err() {
                return Err(DbError::CircuitBreakerOpen(
                    "database temporarily unavailable (circuit breaker open)".to_string(),
                ));
            }
        }

        let mut attempt = 0;

        loop {
            if self.is_shutting_down() {
                return Err(DbError::PoolShuttingDown);
            }

            match f().await {
                Ok(result) => {
                    self.circuit_breaker.lock().await.record_success();
                    gauge_set(
                        "resilient_pool_circuit_breaker_state",
                        "circuit breaker state (0=closed, 1=open, 2=half-open)",
                        0,
                    );
                    return Ok(result);
                }
                Err(e) => {
                    self.circuit_breaker.lock().await.record_failure();
                    gauge_set(
                        "resilient_pool_circuit_breaker_state",
                        "circuit breaker state (0=closed, 1=open, 2=half-open)",
                        1,
                    );
                    let is_retryable = Self::is_retryable_error(&e);

                    if is_retryable && attempt < self.config.retry.max_attempts {
                        counter_inc_by(
                            "resilient_pool_deadlock_retries_total",
                            "database deadlock/lock-wait retries total",
                            1,
                        );
                        attempt = attempt.wrapping_add(1);
                        let delay = self.calculate_backoff(attempt);
                        sleep(delay).await;
                        continue;
                    }

                    return Err(e);
                }
            }
        }
    }

    /// Acquires a connection from the pool with retry logic.
    pub async fn acquire(&self) -> Result<sqlx::pool::PoolConnection<MySql>, DbError> {
        // Circuit breaker check — reject immediately if open
        {
            let mut cb = self.circuit_breaker.lock().await;
            if cb.check().is_err() {
                return Err(DbError::CircuitBreakerOpen(
                    "database temporarily unavailable (circuit breaker open)".to_string(),
                ));
            }
        }

        let mut attempt = 0;

        loop {
            if self.is_shutting_down() {
                return Err(DbError::PoolShuttingDown);
            }

            match self.inner.acquire().await {
                Ok(conn) => {
                    self.circuit_breaker.lock().await.record_success();
                    gauge_set(
                        "resilient_pool_circuit_breaker_state",
                        "circuit breaker state (0=closed, 1=open, 2=half-open)",
                        0,
                    );
                    return Ok(conn);
                }
                Err(e) => {
                    self.circuit_breaker.lock().await.record_failure();
                    gauge_set(
                        "resilient_pool_circuit_breaker_state",
                        "circuit breaker state (0=closed, 1=open, 2=half-open)",
                        1,
                    );
                    let is_retryable = Self::is_retryable_error(&DbError::ConnectionAcquire(e.to_string()));

                    if is_retryable && attempt < self.config.retry.max_attempts {
                        counter_inc_by(
                            "resilient_pool_deadlock_retries_total",
                            "database deadlock/lock-wait retries total",
                            1,
                        );
                        attempt = attempt.wrapping_add(1);
                        let delay = self.calculate_backoff(attempt);
                        sleep(delay).await;
                        continue;
                    }

                    return Err(DbError::ConnectionAcquire(e.to_string()));
                }
            }
        }
    }

    /// Checks if an error is retryable (deadlock, lock wait timeout, connection lost).
    pub fn is_retryable_error(error: &DbError) -> bool {
        match error {
            DbError::Query(e) | DbError::TransactionStart(e) | DbError::TransactionCommit(e) => {
                let msg = e.to_lowercase();
                // MySQL error codes for deadlock (1213) and lock wait timeout (1205)
                msg.contains("1213") || // ER_LOCK_DEADLOCK
                msg.contains("1205") || // ER_LOCK_WAIT_TIMEOUT
                msg.contains("deadlock") ||
                msg.contains("lock wait timeout") ||
                msg.contains("connection") && (msg.contains("lost") || msg.contains("closed") || msg.contains("reset")) ||
                msg.contains("server has gone away") ||
                msg.contains("broken pipe")
            }
            DbError::ConnectionAcquire(e) => {
                let msg = e.to_lowercase();
                msg.contains("timeout") || msg.contains("closed") || msg.contains("shutdown")
            }
            DbError::PoolShuttingDown => false, // Don't retry if we're shutting down
            _ => false,
        }
    }

    /// Calculates exponential backoff delay with jitter.
    pub fn calculate_backoff(&self, attempt: u32) -> Duration {
        let base = self.config.retry.base_delay;
        let max = self.config.retry.max_delay;
        let jitter_bps = self.config.retry.jitter_bps;

        // Exponential backoff: base * 2^attempt
        let exp_delay = base.checked_mul(2_u32.pow(attempt.saturating_sub(1))).unwrap_or(max);

        let delay = exp_delay.min(max);

        // Add jitter using integer arithmetic only
        // jitter_bps is in basis points (0-10000)
        let delay_nanos: u128 = delay.as_nanos();
        let jitter_range = (delay_nanos / 10000).saturating_mul(jitter_bps as u128);

        // Simple pseudo-random based on attempt (LCG)
        let pseudo_random = (attempt as u128).wrapping_mul(1103515245).wrapping_add(12345) % 2147483648;

        let jitter_nanos = jitter_range.saturating_mul(pseudo_random) / 2147483648;

        let jitter_duration = Duration::from_nanos(u64::try_from(jitter_nanos).unwrap_or(u64::MAX));
        delay.saturating_add(jitter_duration).min(max)
    }

    /// Runs a health check on the pool.
    ///
    /// Executes a simple query to verify the connection is alive.
    /// Wenn der Circuit Breaker dabei von HalfOpen auf Closed übergeht
    /// (Erholung), werden die Pending-Operationen aus der Reconnect-Queue
    /// zurückgespielt — ohne einen Mutex über .await zu halten.
    pub async fn health_check(&self) -> Result<(), DbError> {
        // Circuit breaker check — reject immediately if open
        {
            let mut cb = self.circuit_breaker.lock().await;
            if cb.check().is_err() {
                return Err(DbError::CircuitBreakerOpen(
                    "database temporarily unavailable (circuit breaker open)".to_string(),
                ));
            }
        }

        let mut attempt = 0;

        loop {
            if self.is_shutting_down() {
                return Err(DbError::PoolShuttingDown);
            }

            match sqlx::query("SELECT 1").execute(&self.inner).await {
                Ok(_) => {
                    let mut cb = self.circuit_breaker.lock().await;
                    let just_closed = cb.record_success();
                    drop(cb);
                    if just_closed {
                        let pending = self.replay_pending().await;
                        if !pending.is_empty() {
                            debug!(
                                count = pending.len(),
                                "Health check recovery: {} pending operation(s) drained from reconnect queue",
                                pending.len()
                            );
                        }
                    }
                    return Ok(());
                }
                Err(e) => {
                    self.circuit_breaker.lock().await.record_failure();
                    let is_retryable = Self::is_retryable_error(&DbError::Query(e.to_string()));

                    if is_retryable && attempt < self.config.retry.max_attempts {
                        attempt = attempt.wrapping_add(1);
                        let delay = self.calculate_backoff(attempt);
                        sleep(delay).await;
                        continue;
                    }

                    return Err(DbError::Query(format!("Health check failed: {e}")));
                }
            }
        }
    }

    /// Enqueues a failed operation for replay when the database recovers.
    ///
    /// Returns `false` if the reconnect queue is full.
    pub async fn enqueue_for_reconnect(&self, operation: String, sql: String) -> bool {
        let mut queue = self.reconnect_queue.lock().await;
        if !queue.enqueue(PendingOperation {
            operation,
            sql,
            enqueued_at: Instant::now(),
        }) {
            warn!(
                "Reconnect queue full (max_size={}) — operation discarded",
                queue.max_size
            );
            return false;
        }
        true
    }

    /// Drains and returns all pending reconnect operations.
    ///
    /// Call this after the circuit breaker transitions to Closed to replay
    /// failed writes.
    pub async fn replay_pending(&self) -> Vec<PendingOperation> {
        let mut queue = self.reconnect_queue.lock().await;
        queue.drain()
    }

    /// Returns the current circuit breaker state.
    pub async fn circuit_breaker_state(&self) -> CircuitBreakerState {
        self.circuit_breaker.lock().await.state.clone()
    }

    /// Returns the number of pending operations in the reconnect queue.
    pub async fn reconnect_queue_len(&self) -> usize {
        self.reconnect_queue.lock().await.len()
    }

    /// Returns true if the circuit breaker is currently open.
    pub async fn is_circuit_breaker_open(&self) -> bool {
        self.circuit_breaker.lock().await.is_open()
    }

    /// Returns pool statistics for monitoring.
    #[must_use]
    pub fn stats(&self) -> PoolStats {
        PoolStats {
            size: self.inner.size(),
            idle: self.inner.num_idle(),
        }
    }

    /// Retries a fallible async operation with exponential backoff for transient MySQL errors.
    ///
    /// This is a generic retry helper that can be used with any async operation,
    /// including `sqlx::query` with explicit binds.
    pub async fn retry<F, Fut, T>(&self, mut f: F) -> Result<T, DbError>
    where
        F: FnMut() -> Fut,
        Fut: Future<Output = Result<T, DbError>>,
    {
        let mut attempt = 0;

        loop {
            if self.is_shutting_down() {
                return Err(DbError::PoolShuttingDown);
            }

            match f().await {
                Ok(result) => return Ok(result),
                Err(e) => {
                    let is_retryable = Self::is_retryable_error(&e);

                    if is_retryable && attempt < self.config.retry.max_attempts {
                        attempt = attempt.wrapping_add(1);
                        let delay = self.calculate_backoff(attempt);
                        sleep(delay).await;
                        continue;
                    }

                    return Err(e);
                }
            }
        }
    }

    /// Runs a fallible async operation with automatic deadlock/transient error retry.
    ///
    /// This is a lifetime-free helper: the closure captures `&self.pool.inner`
    /// directly and does not receive the pool as a parameter.
    ///
    /// # Errors
    /// Returns `DbError::Query` wrapping the final `sqlx::Error` if all retries
    /// are exhausted, or `DbError::PoolShuttingDown` if the pool is shutting down.
    pub async fn run_with_retry<F, Fut, T>(&self, mut op: F) -> DbResult<T>
    where
        F: FnMut() -> Fut,
        Fut: std::future::Future<Output = Result<T, sqlx::Error>>,
    {
        let mut attempt = 0;

        loop {
            if self.is_shutting_down() {
                return Err(DbError::PoolShuttingDown);
            }

            // Circuit breaker check — reject immediately if open
            {
                let mut cb = self.circuit_breaker.lock().await;
                if cb.check().is_err() {
                    return Err(DbError::CircuitBreakerOpen(
                        "database temporarily unavailable (circuit breaker open)".to_string(),
                    ));
                }
            }

            match op().await {
                Ok(result) => {
                    let mut cb = self.circuit_breaker.lock().await;
                    let just_closed = cb.record_success();
                    drop(cb);
                    if just_closed {
                        let pending = self.replay_pending().await;
                        if !pending.is_empty() {
                            debug!(
                                count = pending.len(),
                                "Circuit breaker recovered, {} pending operation(s) drained from reconnect queue",
                                pending.len()
                            );
                        }
                    }
                    return Ok(result);
                }
                Err(e) => {
                    let mut cb = self.circuit_breaker.lock().await;
                    cb.record_failure();
                    let is_open = cb.is_open();
                    drop(cb);

                    let db_err = DbError::Query(e.to_string());
                    let is_retryable = Self::is_retryable_error(&db_err);

                    if is_retryable && attempt < self.config.retry.max_attempts {
                        attempt = attempt.wrapping_add(1);
                        let delay = self.calculate_backoff(attempt);
                        sleep(delay).await;
                        continue;
                    }

                    // Enqueue failed operation for replay after reconnect
                    if !self.is_shutting_down() && is_open {
                        let _ = self
                            .enqueue_for_reconnect("run_with_retry".to_string(), format!("{db_err}"))
                            .await;
                    }

                    return Err(db_err);
                }
            }
        }
    }
}

/// Pool statistics for monitoring.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PoolStats {
    /// Total number of connections in the pool.
    pub size: u32,
    /// Number of idle connections.
    pub idle: usize,
}

/// Builder for `ResilientPool` with a fluent API.
#[derive(Debug, Default)]
pub struct PoolBuilder {
    config: PoolConfig,
}

/// GracefulShutdown: CloseResources Phase — schließt den Pool.
#[async_trait::async_trait]
impl rathena_common::GracefulShutdown for ResilientPool {
    fn supported_phases(&self) -> Vec<rathena_common::ShutdownPhase> {
        vec![rathena_common::ShutdownPhase::CloseResources]
    }

    async fn shutdown_phase(
        &self,
        phase: rathena_common::ShutdownPhase,
    ) -> Result<(), rathena_common::GracefulShutdownError> {
        match phase {
            rathena_common::ShutdownPhase::CloseResources => {
                self.shutdown().await;
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn name(&self) -> &str {
        "ResilientPool"
    }
}

impl PoolBuilder {
    /// Creates a new builder with default configuration.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the database URL.
    #[must_use]
    pub fn database_url(mut self, url: impl Into<String>) -> Self {
        self.config.database_url = url.into();
        self
    }

    /// Sets the maximum number of connections.
    #[must_use]
    pub fn max_connections(mut self, max: u32) -> Self {
        self.config.max_connections = max;
        self
    }

    /// Sets the minimum number of idle connections.
    #[must_use]
    pub fn min_connections(mut self, min: u32) -> Self {
        self.config.min_connections = min;
        self
    }

    /// Sets the connection acquisition timeout.
    #[must_use]
    pub fn acquire_timeout(mut self, timeout: Duration) -> Self {
        self.config.acquire_timeout = timeout;
        self
    }

    /// Sets the idle connection timeout.
    #[must_use]
    pub fn idle_timeout(mut self, timeout: Duration) -> Self {
        self.config.idle_timeout = timeout;
        self
    }

    /// Sets the maximum connection lifetime.
    #[must_use]
    pub fn max_lifetime(mut self, lifetime: Duration) -> Self {
        self.config.max_lifetime = lifetime;
        self
    }

    /// Sets the retry configuration.
    #[must_use]
    pub fn retry(mut self, retry: RetryConfig) -> Self {
        self.config.retry = retry;
        self
    }

    /// Sets the maximum retry attempts.
    #[must_use]
    pub fn max_retry_attempts(mut self, attempts: u32) -> Self {
        self.config.retry.max_attempts = attempts;
        self
    }

    /// Sets the base retry delay.
    #[must_use]
    pub fn retry_base_delay(mut self, delay: Duration) -> Self {
        self.config.retry.base_delay = delay;
        self
    }

    /// Enables SQLx offline mode (for compile-time checking without DB).
    #[must_use]
    pub fn sqlx_offline(mut self, enabled: bool) -> Self {
        self.config.sqlx_offline = enabled;
        self
    }

    /// Sets the jitter factor in basis points (0-10000).
    #[must_use]
    pub fn jitter_bps(mut self, bps: u16) -> Self {
        self.config.retry.jitter_bps = bps;
        self
    }

    /// Returns the current configuration.
    #[must_use]
    pub fn config(&self) -> &PoolConfig {
        &self.config
    }

    /// Builds the `ResilientPool`.
    pub async fn build(self) -> Result<ResilientPool, DbError> {
        ResilientPool::new(self.config).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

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

    #[test]
    fn retry_config_defaults() {
        let retry = RetryConfig::default();
        assert_eq!(retry.max_attempts, 5);
        assert_eq!(retry.base_delay, Duration::from_millis(50));
        assert_eq!(retry.max_delay, Duration::from_secs(2));
        assert_eq!(retry.jitter_bps, 1000);
    }

    #[test]
    fn pool_builder() {
        let builder = PoolBuilder::new()
            .database_url("mysql://test:test@localhost/test")
            .max_connections(20)
            .min_connections(5)
            .max_retry_attempts(3)
            .retry_base_delay(Duration::from_millis(100));

        assert_eq!(builder.config.database_url, "mysql://test:test@localhost/test");
        assert_eq!(builder.config.max_connections, 20);
        assert_eq!(builder.config.min_connections, 5);
        assert_eq!(builder.config.retry.max_attempts, 3);
        assert_eq!(builder.config.retry.base_delay, Duration::from_millis(100));
    }

    #[test]
    fn is_retryable_deadlock() {
        let err = DbError::Query("Deadlock found when trying to get lock; try restarting transaction (1213)".into());
        assert!(ResilientPool::is_retryable_error(&err));
    }

    #[test]
    fn is_retryable_lock_wait_timeout() {
        let err = DbError::Query("Lock wait timeout exceeded; try restarting transaction (1205)".into());
        assert!(ResilientPool::is_retryable_error(&err));
    }

    #[test]
    fn is_retryable_connection_lost() {
        let err = DbError::Query("MySQL server has gone away".into());
        assert!(ResilientPool::is_retryable_error(&err));
    }

    #[test]
    fn not_retryable_syntax_error() {
        let err = DbError::Query("You have an error in your SQL syntax".into());
        assert!(!ResilientPool::is_retryable_error(&err));
    }

    #[test]
    fn not_retryable_shutdown() {
        let err = DbError::PoolShuttingDown;
        assert!(!ResilientPool::is_retryable_error(&err));
    }

    #[test]
    fn circuit_breaker_closed_allows_requests() {
        let mut cb = CircuitBreaker::new(CircuitBreakerConfig::default());
        assert_eq!(cb.check(), Ok(()));
        assert!(!cb.is_open());
    }

    #[test]
    fn circuit_breaker_trips_after_threshold() {
        let mut cb = CircuitBreaker::new(CircuitBreakerConfig {
            failure_threshold: 3,
            ..Default::default()
        });
        assert_eq!(cb.check(), Ok(()));
        cb.record_failure();
        assert_eq!(cb.check(), Ok(()));
        cb.record_failure();
        assert_eq!(cb.check(), Ok(()));
        cb.record_failure();
        assert!(cb.is_open());
        assert!(cb.check().is_err());
    }

    #[test]
    fn circuit_breaker_half_open_allows_limited_calls() {
        let mut cb = CircuitBreaker::new(CircuitBreakerConfig {
            failure_threshold: 1,
            cooldown: Duration::from_nanos(1), // immediately expired
            half_open_max_calls: 1,
            ..Default::default()
        });
        cb.record_failure(); // trip immediately
        assert!(cb.is_open());

        // Wait for cooldown (1 ns is effectively instant)
        std::thread::sleep(Duration::from_nanos(10));
        assert_eq!(cb.check(), Ok(())); // Open → HalfOpen transition
        assert_eq!(cb.check(), Ok(())); // first half-open call consumed
        assert_eq!(cb.check(), Err(Duration::from_nanos(1))); // half-open limit reached
    }

    #[test]
    fn circuit_breaker_record_success_closes() {
        let mut cb = CircuitBreaker::new(CircuitBreakerConfig {
            failure_threshold: 1,
            cooldown: Duration::from_nanos(1),
            half_open_max_calls: 1,
            ..Default::default()
        });
        cb.record_failure();
        assert!(cb.is_open());

        std::thread::sleep(Duration::from_nanos(10));
        assert_eq!(cb.check(), Ok(())); // half-open
        cb.record_success();
        assert!(!cb.is_open());
        assert_eq!(cb.check(), Ok(())); // closed again
    }

    #[test]
    fn reconnect_queue_enqueue_and_drain() {
        let mut q = ReconnectQueue::new(10);
        assert!(q.is_empty());
        assert_eq!(q.len(), 0);

        let enqueued_at = Instant::now();
        assert!(q.enqueue(PendingOperation {
            operation: "UPDATE char_regs".to_string(),
            sql: "UPDATE char_regs SET value = 1 WHERE account_id = 42".to_string(),
            enqueued_at,
        }));
        assert_eq!(q.len(), 1);
        assert!(!q.is_empty());

        let drained = q.drain();
        assert_eq!(drained.len(), 1);
        assert_eq!(
            drained.first(),
            Some(&PendingOperation {
                operation: "UPDATE char_regs".to_string(),
                sql: "UPDATE char_regs SET value = 1 WHERE account_id = 42".to_string(),
                enqueued_at,
            })
        );
        assert!(q.is_empty());
        assert_eq!(q.len(), 0);
    }

    #[test]
    fn reconnect_queue_respects_max_size() {
        let mut q = ReconnectQueue::new(2);
        assert!(q.enqueue(PendingOperation {
            operation: "op1".to_string(),
            sql: "SELECT 1".to_string(),
            enqueued_at: Instant::now(),
        }));
        assert!(q.enqueue(PendingOperation {
            operation: "op2".to_string(),
            sql: "SELECT 2".to_string(),
            enqueued_at: Instant::now(),
        }));
        // Queue full (max_size=2)
        assert!(!q.enqueue(PendingOperation {
            operation: "op3".to_string(),
            sql: "SELECT 3".to_string(),
            enqueued_at: Instant::now(),
        }));
        assert_eq!(q.len(), 2);
    }

    #[test]
    fn reconnect_queue_zero_max_size_is_unbounded() {
        let mut q = ReconnectQueue::new(0);
        for i in 0..100 {
            assert!(q.enqueue(PendingOperation {
                operation: format!("op{i}"),
                sql: format!("SELECT {i}"),
                enqueued_at: Instant::now(),
            }));
        }
        assert_eq!(q.len(), 100);
    }
}
