//! Log-Retention: löscht alte Log-Einträge (picklog, zenylog, atcommandlog)
//! nach konfigurierbarer Aufbewahrungsfrist, um unbegrenztes DB-Wachstum
//! und langsame Admin-Panel-Queries zu verhindern.
//!
//! Läuft als intervallgesteuerter Task (Default alle 24h) und löscht pro
//! Tabelle in Batches (LIMIT), damit keine langen Transaktionen oder
//! tabellenweite Locks entstehen. Jeder DELETE nutzt
//! `ResilientPool::query_with_retry` (Deadlock 1213 / Lock-Wait-Timeout 1205).

use crate::error::{DbError, DbResult};
use crate::pool::ResilientPool;
use std::time::Duration;
use tokio::time::{interval, MissedTickBehavior};
use tokio_util::sync::CancellationToken;
use tracing::{error, info};

/// Standard-Aufbewahrungsfrist in Tagen (30 Tage).
pub const DEFAULT_RETENTION_DAYS: u32 = 30;
/// Max. Zeilen pro DELETE-Batch (vermeidet lange Transaktionen/Tabellen-Locks).
const DELETE_BATCH_SIZE: u64 = 1000;
/// Retention-Cleanup Intervall (24h).
const RETENTION_INTERVAL_SECS: u64 = 24 * 60 * 60;
/// Kurze Pause zwischen Batches, damit der DB-Pool nicht blockiert wird.
const BETWEEN_BATCH_SLEEP_MS: u64 = 10;

/// (Tabellenname, Datumsspalte) für die Log-Tabellen mit Retention.
const LOG_TABLES: [(&str, &str); 3] = [
    ("picklog", "time"),
    ("zenylog", "time"),
    ("atcommandlog", "atcommand_date"),
];

/// Task, der alte Log-Einträge periodisch aus der DB löscht.
pub struct LogRetentionTask {
    pool: ResilientPool,
    retention_days: u32,
}

impl LogRetentionTask {
    pub fn new(pool: ResilientPool, retention_days: u32) -> Self {
        Self { pool, retention_days }
    }

    /// Startet den Retention-Task. Läuft bis `shutdown` signalisiert.
    pub async fn run(self, shutdown: CancellationToken) {
        let mut tick = interval(std::time::Duration::from_secs(RETENTION_INTERVAL_SECS));
        tick.set_missed_tick_behavior(MissedTickBehavior::Skip);

        info!(
            "LogRetentionTask gestartet (Retention={} Tage, Intervall={}s)",
            self.retention_days, RETENTION_INTERVAL_SECS
        );

        // Erster Lauf nach kurzer Verzögerung, um den Server-Start nicht zu belasten.
        tokio::time::sleep(Duration::from_secs(60)).await;

        loop {
            tokio::select! {
                _ = tick.tick() => {
                    if let Err(e) = self.run_retention().await {
                        error!("LogRetention-Cleanup fehlgeschlagen: {e}");
                    }
                }
                _ = shutdown.cancelled() => {
                    info!("LogRetentionTask fährt herunter");
                    break;
                }
            }
        }
    }

    /// Führt den Retention-Cleanup für alle Log-Tabellen durch.
    async fn run_retention(&self) -> DbResult<()> {
        for (table, date_col) in LOG_TABLES {
            self.purge_table(table, date_col).await?;
        }
        Ok(())
    }

    /// Löscht alle Einträge älter als `retention_days` aus einer Tabelle in Batches.
    async fn purge_table(&self, table: &str, date_col: &str) -> DbResult<()> {
        let mut total_deleted: u64 = 0;
        loop {
            let deleted = self.delete_batch(table, date_col).await?;
            if deleted == 0 {
                break;
            }
            total_deleted = total_deleted.saturating_add(deleted);
            tokio::time::sleep(Duration::from_millis(BETWEEN_BATCH_SLEEP_MS)).await;
        }
        if total_deleted > 0 {
            info!(
                "LogRetention: {} Zeilen aus {} gelöscht (älter als {} Tage)",
                total_deleted, table, self.retention_days
            );
        }
        Ok(())
    }

    /// Führt einen batched DELETE mit Deadlock-Retry aus.
    async fn delete_batch(&self, table: &str, date_col: &str) -> DbResult<u64> {
        let query_str = format!(
            "DELETE FROM `{}` WHERE `{}` < NOW() - INTERVAL ? DAY LIMIT ?",
            table, date_col
        );
        let result = self
            .pool
            .query_with_retry(|| {
                let query_str = query_str.clone();
                async move {
                    sqlx::query(&query_str)
                        .bind(self.retention_days as i64)
                        .bind(DELETE_BATCH_SIZE as i64)
                        .execute(&self.pool.inner)
                        .await
                        .map_err(|e| DbError::Query(e.to_string()))
                }
            })
            .await?;
        Ok(result.rows_affected() as u64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_tables_are_non_empty() {
        assert!(!LOG_TABLES.is_empty());
        // Jede Tabelle muss eine Datumsspalte haben.
        for (table, date_col) in LOG_TABLES {
            assert!(!table.is_empty(), "Tabellenname darf nicht leer sein");
            assert!(!date_col.is_empty(), "Datumsspalte für {table} darf nicht leer sein");
        }
    }

    #[test]
    fn default_retention_days_is_positive() {
        let days: u32 = DEFAULT_RETENTION_DAYS;
        assert!(days > 0);
    }

    #[test]
    fn delete_batch_size_is_positive() {
        let size: u64 = DELETE_BATCH_SIZE;
        assert!(size > 0);
    }
}
