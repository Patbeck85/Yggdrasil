//! LogBatcher — asynchroner Multi-Row Log-Buffer für picklog, zenylog und atcommandlog.
//!
//! Sammelt Log-Einträge über mpsc-Kanäle und schreibt sie alle 500 ms (oder ab 100 Einträgen)
//! als ein parametrisiertes Multi-Row-INSERT (`sqlx::QueryBuilder::push_values`) in die
//! Datenbank. Beim Graceful Shutdown wird restlos geflusht.
//!
//! Zero unsafe_code, keine `format!`-SQL-Strings, alle Queries parametrisiert.

use crate::error::{DbError, DbResult};
use crate::pool::ResilientPool;
use crate::repositories::{NewAtCommandLog, NewPickLog, NewZenyLog};
use chrono::Utc;
use rathena_common::{GracefulShutdown, GracefulShutdownError, ShutdownPhase};
use sqlx::MySql;
use sqlx::QueryBuilder;
use tokio::sync::mpsc;
use tokio::time::{interval, Duration, MissedTickBehavior};
use tokio_util::sync::CancellationToken;
use tracing::{debug, error, info};

/// Maximale Buffer-Größe pro Log-Typ vor automatischem Flush.
const LOG_BATCHER_MAX_BATCH: usize = 100;
/// Flush-Intervall im Millisekunden.
const LOG_BATCHER_FLUSH_MS: u64 = 500;

/// Handle zum Einreichen von Log-Einträgen (Clone, Send, Sync).
#[derive(Debug, Clone)]
pub struct LogBatcherHandle {
    picklog_tx: mpsc::UnboundedSender<NewPickLog>,
    zenylog_tx: mpsc::UnboundedSender<NewZenyLog>,
    atcommandlog_tx: mpsc::UnboundedSender<NewAtCommandLog>,
    flush_tx: mpsc::UnboundedSender<tokio::sync::oneshot::Sender<DbResult<()>>>,
}

impl LogBatcherHandle {
    /// Reichen Sie einen Picklog-Eintrag ein (asynchron, nicht blockierend).
    pub async fn insert_picklog(&self, log: NewPickLog) -> DbResult<()> {
        self.picklog_tx
            .send(log)
            .map_err(|_| DbError::Query("LogBatcher picklog channel closed".into()))
    }

    /// Reichen Sie einen Zenylog-Eintrag ein.
    pub async fn insert_zenylog(&self, log: NewZenyLog) -> DbResult<()> {
        self.zenylog_tx
            .send(log)
            .map_err(|_| DbError::Query("LogBatcher zenylog channel closed".into()))
    }

    /// Reichen Sie einen Atcommandlog-Eintrag ein.
    pub async fn insert_atcommandlog(&self, log: NewAtCommandLog) -> DbResult<()> {
        self.atcommandlog_tx
            .send(log)
            .map_err(|_| DbError::Query("LogBatcher atcommandlog channel closed".into()))
    }

    /// Flusht alle verbleibenden Log-Einträge in die DB und wartet auf Abschluss.
    /// Wird in der Graceful-Shutdown Phase `FlushState` aufgerufen, solange der
    /// DB-Pool noch offen ist.
    pub async fn flush_all(&self) -> DbResult<()> {
        let (reply_tx, reply_rx) = tokio::sync::oneshot::channel();
        self.flush_tx
            .send(reply_tx)
            .map_err(|_| DbError::Query("LogBatcher flush channel closed".into()))?;
        reply_rx
            .await
            .map_err(|_| DbError::Query("LogBatcher flush reply channel closed".into()))?
    }
}

/// LogBatcher-Worker. Wird einmal pro Map-Server gestartet.
pub struct LogBatcher {
    pool: ResilientPool,
    picklog_rx: mpsc::UnboundedReceiver<NewPickLog>,
    zenylog_rx: mpsc::UnboundedReceiver<NewZenyLog>,
    atcommandlog_rx: mpsc::UnboundedReceiver<NewAtCommandLog>,
    flush_rx: mpsc::UnboundedReceiver<tokio::sync::oneshot::Sender<DbResult<()>>>,
}

impl LogBatcher {
    pub fn new(pool: ResilientPool) -> (Self, LogBatcherHandle) {
        let (picklog_tx, picklog_rx) = mpsc::unbounded_channel();
        let (zenylog_tx, zenylog_rx) = mpsc::unbounded_channel();
        let (atcommandlog_tx, atcommandlog_rx) = mpsc::unbounded_channel();
        let (flush_tx, flush_rx) = mpsc::unbounded_channel();

        (
            Self {
                pool,
                picklog_rx,
                zenylog_rx,
                atcommandlog_rx,
                flush_rx,
            },
            LogBatcherHandle {
                picklog_tx,
                zenylog_tx,
                atcommandlog_tx,
                flush_tx,
            },
        )
    }

    pub async fn run(mut self, shutdown: CancellationToken) {
        let mut tick = interval(Duration::from_millis(LOG_BATCHER_FLUSH_MS));
        tick.set_missed_tick_behavior(MissedTickBehavior::Skip);

        info!(
            "LogBatcher gestartet (Flush={} ms, MaxBatch={})",
            LOG_BATCHER_FLUSH_MS, LOG_BATCHER_MAX_BATCH
        );

        loop {
            tokio::select! {
                _ = tick.tick() => {
                    if let Err(e) = self.flush_all().await {
                        error!("LogBatcher Tick-Flush fehlgeschlagen: {e}");
                    }
                }
                Some(log) = self.picklog_rx.recv() => {
                    let mut batch = Vec::with_capacity(LOG_BATCHER_MAX_BATCH);
                    batch.push(log);
                    while batch.len() < LOG_BATCHER_MAX_BATCH {
                        match self.picklog_rx.try_recv() {
                            Ok(l) => batch.push(l),
                            Err(_) => break,
                        }
                    }
                    if !batch.is_empty() {
                        if let Err(e) = self.flush_picklog_batch(batch).await {
                            error!("LogBatcher Picklog-Flush fehlgeschlagen: {e}");
                        }
                    }
                }
                Some(log) = self.zenylog_rx.recv() => {
                    let mut batch = Vec::with_capacity(LOG_BATCHER_MAX_BATCH);
                    batch.push(log);
                    while batch.len() < LOG_BATCHER_MAX_BATCH {
                        match self.zenylog_rx.try_recv() {
                            Ok(l) => batch.push(l),
                            Err(_) => break,
                        }
                    }
                    if !batch.is_empty() {
                        if let Err(e) = self.flush_zenylog_batch(batch).await {
                            error!("LogBatcher Zenylog-Flush fehlgeschlagen: {e}");
                        }
                    }
                }
                Some(log) = self.atcommandlog_rx.recv() => {
                    let mut batch = Vec::with_capacity(LOG_BATCHER_MAX_BATCH);
                    batch.push(log);
                    while batch.len() < LOG_BATCHER_MAX_BATCH {
                        match self.atcommandlog_rx.try_recv() {
                            Ok(l) => batch.push(l),
                            Err(_) => break,
                        }
                    }
                    if !batch.is_empty() {
                        if let Err(e) = self.flush_atcommandlog_batch(batch).await {
                            error!("LogBatcher Atcommandlog-Flush fehlgeschlagen: {e}");
                        }
                    }
                }
                Some(reply_tx) = self.flush_rx.recv() => {
                    let _ = reply_tx.send(self.flush_all().await);
                }
                _ = shutdown.cancelled() => {
                    info!("LogBatcher fährt herunter — finaler Flush");
                    let _ = self.flush_all().await;
                    break;
                }
            }
        }
    }

    /// Flusht alle verbleibenden Nachrichten aus allen drei Kanälen (Graceful Shutdown).
    async fn flush_all(&mut self) -> DbResult<()> {
        let mut picklog_batch = Vec::new();
        while let Ok(log) = self.picklog_rx.try_recv() {
            picklog_batch.push(log);
        }
        if !picklog_batch.is_empty() {
            self.flush_picklog_batch(picklog_batch).await?;
        }

        let mut zenylog_batch = Vec::new();
        while let Ok(log) = self.zenylog_rx.try_recv() {
            zenylog_batch.push(log);
        }
        if !zenylog_batch.is_empty() {
            self.flush_zenylog_batch(zenylog_batch).await?;
        }

        let mut atcommandlog_batch = Vec::new();
        while let Ok(log) = self.atcommandlog_rx.try_recv() {
            atcommandlog_batch.push(log);
        }
        if !atcommandlog_batch.is_empty() {
            self.flush_atcommandlog_batch(atcommandlog_batch).await?;
        }

        Ok(())
    }

    async fn flush_picklog_batch(&self, logs: Vec<NewPickLog>) -> DbResult<()> {
        if logs.is_empty() {
            return Ok(());
        }
        let now = Utc::now().naive_utc();

        let mut query_builder: QueryBuilder<'_, MySql> = QueryBuilder::new(
            "INSERT INTO `picklog` (`time`, `char_id`, `type`, `nameid`, `amount`, `refine`, \\
             `card0`, `card1`, `card2`, `card3`, `option_id0`, `option_val0`, `option_parm0`, \\
             `option_id1`, `option_val1`, `option_parm1`, `option_id2`, `option_val2`, \\
             `option_parm2`, `option_id3`, `option_val3`, `option_parm3`, `option_id4`, \\
             `option_val4`, `option_parm4`, `unique_id`, `map`, `bound`, `enchantgrade`) VALUES ",
        );

        query_builder.push_values(logs.as_slice(), |mut b, log| {
            let type_str = log.type_.to_string();
            b.push_bind(now)
                .push_bind(log.char_id.cast_signed())
                .push_bind(type_str)
                .push_bind(log.nameid.cast_signed())
                .push_bind(log.amount)
                .push_bind(i64::from(log.refine))
                .push_bind(log.card0.cast_signed())
                .push_bind(log.card1.cast_signed())
                .push_bind(log.card2.cast_signed())
                .push_bind(log.card3.cast_signed())
                .push_bind(log.option_id0)
                .push_bind(log.option_val0)
                .push_bind(log.option_parm0)
                .push_bind(log.option_id1)
                .push_bind(log.option_val1)
                .push_bind(log.option_parm1)
                .push_bind(log.option_id2)
                .push_bind(log.option_val2)
                .push_bind(log.option_parm2)
                .push_bind(log.option_id3)
                .push_bind(log.option_val3)
                .push_bind(log.option_parm3)
                .push_bind(log.option_id4)
                .push_bind(log.option_val4)
                .push_bind(log.option_parm4)
                .push_bind(log.unique_id.cast_signed())
                .push_bind(&log.map)
                .push_bind(i64::from(log.bound))
                .push_bind(i64::from(log.enchantgrade));
        });

        let query = query_builder.build();
        query
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        debug!("Picklog-Batch geschrieben: {} Einträge", logs.len());
        Ok(())
    }

    async fn flush_zenylog_batch(&self, logs: Vec<NewZenyLog>) -> DbResult<()> {
        if logs.is_empty() {
            return Ok(());
        }
        let now = Utc::now().naive_utc();

        let mut query_builder: QueryBuilder<'_, MySql> =
            QueryBuilder::new("INSERT INTO `zenylog` (`time`, `char_id`, `src_id`, `type`, `amount`, `map`) VALUES ");

        query_builder.push_values(logs.as_slice(), |mut b, log| {
            let type_str = log.type_.to_string();
            b.push_bind(now)
                .push_bind(log.char_id.cast_signed())
                .push_bind(log.src_id.cast_signed())
                .push_bind(type_str)
                .push_bind(log.amount)
                .push_bind(&log.map);
        });

        let query = query_builder.build();
        query
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        debug!("Zenylog-Batch geschrieben: {} Einträge", logs.len());
        Ok(())
    }

    async fn flush_atcommandlog_batch(&self, logs: Vec<NewAtCommandLog>) -> DbResult<()> {
        if logs.is_empty() {
            return Ok(());
        }
        let now = Utc::now().naive_utc();

        let mut query_builder: QueryBuilder<'_, MySql> =
            QueryBuilder::new("INSERT INTO `atcommandlog` (`atcommand_date`, `account_id`, `char_id`, `char_name`, `map`, `command`) VALUES ");

        query_builder.push_values(logs.as_slice(), |mut b, log| {
            b.push_bind(now)
                .push_bind(log.account_id.cast_signed())
                .push_bind(log.char_id.cast_signed())
                .push_bind(&log.char_name)
                .push_bind(&log.map)
                .push_bind(&log.command);
        });

        let query = query_builder.build();
        query
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        debug!("Atcommandlog-Batch geschrieben: {} Einträge", logs.len());
        Ok(())
    }
}

#[async_trait::async_trait]
impl GracefulShutdown for LogBatcherHandle {
    fn supported_phases(&self) -> Vec<ShutdownPhase> {
        vec![ShutdownPhase::FlushState]
    }

    async fn shutdown_phase(&self, phase: ShutdownPhase) -> Result<(), GracefulShutdownError> {
        match phase {
            ShutdownPhase::FlushState => self.flush_all().await.map_err(|e| {
                GracefulShutdownError::ComponentFailed("LogBatcher".into(), ShutdownPhase::FlushState, e.to_string())
            }),
            _ => Ok(()),
        }
    }

    fn name(&self) -> &str {
        "LogBatcher"
    }
}
