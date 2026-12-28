//! Save-Worker — gestaffelter, prioritisierter Charakter-Save.
//!
//! Ersetzt den 60s-"Alle-Spieler-Burst" (`auto_save_all`) durch einen mpsc-gesteuerten
//! Worker, der pro Tick (100 ms) maximal `REGULAR_BATCH_PER_TICK` schmutzige,
//! nicht-AFK-Spieler in die DB schreibt (= max. 20 DB-Writes/Sekunde).
//!
//! Kritische Events (Level-Up, Trade, Rare-Drop, Refine, Disconnect) gehen über
//! den Prioritäts-Kanal (`SaveSender::request_priority_save`) und werden sofort gespeichert.

use crate::server::{save_character_full, MapError, MapState};
use rathena_common::{
    gauge_set, histogram_observe, CharId, EntityId, GracefulShutdown, GracefulShutdownError, ShutdownPhase,
};
use std::ops::DerefMut;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;
use tokio::time::MissedTickBehavior;
use tokio_util::sync::CancellationToken;
use tracing::{debug, error, info};

/// Maximale Anzahl regulärer Dirty-Saves pro Tick (100 ms) = max. 20 DB-Writes/Sekunde.
const REGULAR_BATCH_PER_TICK: usize = 2;
/// Tick-Intervall des Save-Workers.
const SAVE_TICK_MS: u64 = 100;
/// Max. Wiederholungen einer Batch-Transaktion bei Deadlock / Lock-Wait-Timeout.
const MAX_BATCH_RETRY_ATTEMPTS: u32 = 3;
/// Obergrenze der Batch-Größe pro Tick, damit der DB-Pool auch bei starkem
/// Backlog nicht überlastet wird (bei 100-ms-Tick = max. 100 Writes/s).
const MAX_BATCH_PER_TICK: usize = 10;

/// Eine sofort auszuführende Prioritäts-Save-Anfrage (kritisches Event).
pub struct PrioritySave {
    pub entity_id: EntityId,
    pub char_id: CharId,
    pub reply: tokio::sync::oneshot::Sender<Result<(), MapError>>,
}

/// Handle zum Enqueuen von Prioritäts-Saves (Clone, Send, Sync).
#[derive(Debug, Clone)]
pub struct SaveSender {
    priority_tx: mpsc::UnboundedSender<PrioritySave>,
    flush_tx: mpsc::UnboundedSender<tokio::sync::oneshot::Sender<Result<(), MapError>>>,
}

impl SaveSender {
    pub fn new(
        priority_tx: mpsc::UnboundedSender<PrioritySave>,
        flush_tx: mpsc::UnboundedSender<tokio::sync::oneshot::Sender<Result<(), MapError>>>,
    ) -> Self {
        Self { priority_tx, flush_tx }
    }

    /// Fordert einen sofortigen Charakter-Save an und wartet auf Abschluss.
    pub async fn request_priority_save(&self, entity_id: EntityId, char_id: CharId) -> Result<(), MapError> {
        let (reply_tx, reply_rx) = tokio::sync::oneshot::channel();
        let cmd = PrioritySave {
            entity_id,
            char_id,
            reply: reply_tx,
        };
        self.priority_tx
            .send(cmd)
            .map_err(|_| MapError::Db("Save-Worker-Kanal geschlossen".into()))?;
        reply_rx
            .await
            .map_err(|_| MapError::Db("Save-Worker-Antwort-Kanal geschlossen".into()))?
    }

    /// Flusht alle Spieler-Sessions in die DB (Graceful-Shutdown Phase FlushState).
    /// Leitet den Flush an den Save-Worker weiter und wartet auf dessen Abschluss.
    pub async fn flush_all(&self) -> Result<(), MapError> {
        let (reply_tx, reply_rx) = tokio::sync::oneshot::channel();
        self.flush_tx
            .send(reply_tx)
            .map_err(|_| MapError::Db("Save-Worker-Flush-Kanal geschlossen".into()))?;
        reply_rx
            .await
            .map_err(|_| MapError::Db("Save-Worker-Flush-Antwort-Kanal geschlossen".into()))?
    }
}

/// Save-Worker-Task. Wird einmal pro Map-Server gestartet.
pub struct SaveWorker {
    state: Arc<MapState>,
    shutdown: CancellationToken,
    priority_rx: mpsc::UnboundedReceiver<PrioritySave>,
    flush_rx: mpsc::UnboundedReceiver<tokio::sync::oneshot::Sender<Result<(), MapError>>>,
}

impl SaveWorker {
    pub fn new(state: Arc<MapState>, shutdown: CancellationToken) -> (Self, SaveSender) {
        let (priority_tx, priority_rx) = mpsc::unbounded_channel();
        let (flush_tx, flush_rx) = mpsc::unbounded_channel();
        (
            Self {
                state,
                shutdown,
                priority_rx,
                flush_rx,
            },
            SaveSender { priority_tx, flush_tx },
        )
    }

    pub async fn run(mut self) {
        let mut tick = tokio::time::interval(Duration::from_millis(SAVE_TICK_MS));
        tick.set_missed_tick_behavior(MissedTickBehavior::Skip);
        info!(
            "Save-Worker gestartet (Tick={} ms, Batch={}/Tick = max. {} Writes/s)",
            SAVE_TICK_MS,
            REGULAR_BATCH_PER_TICK,
            REGULAR_BATCH_PER_TICK * 1000 / SAVE_TICK_MS as usize
        );

        loop {
            tokio::select! {
                Some(req) = self.priority_rx.recv() => {
                    let _ = self.save_one(req.entity_id, req.char_id).await;
                    let _ = req.reply.send(Ok(()));
                }
                Some(reply_tx) = self.flush_rx.recv() => {
                    let _ = reply_tx.send(self.flush_all_state().await);
                }
                _ = tick.tick() => {
                    if let Err(e) = self.save_regular_batch().await {
                        error!("Save-Worker Batch-Fehler: {e}");
                    }
                }
                _ = self.shutdown.cancelled() => {
                    info!("Save-Worker fährt herunter, flushe alle Zustände...");
                    if let Err(e) = self.flush_all_state().await {
                        error!("Save-Worker Flush beim Shutdown fehlgeschlagen: {e}");
                    }
                    break;
                }
            }
        }
    }

    /// Speichert einen einzelnen Charakter vollständig (Prioritäts- oder Einzel-Save).
    async fn save_one(&self, entity_id: EntityId, char_id: CharId) -> Result<(), MapError> {
        let session = {
            let sessions = self.state.sessions.read().await;
            sessions.get(&entity_id).cloned()
        };
        let Some(s) = session else {
            debug!(
                "Prioritäts-Save: Session {} nicht mehr vorhanden, übersprungen",
                entity_id.0
            );
            return Ok(());
        };
        save_character_full(Arc::clone(&self.state), s.char_id, &s.character).await?;
        self.state.player_manager.clear_dirty(entity_id).await;
        debug!("Prioritäts-Save abgeschlossen für char_id={}", char_id.0);
        Ok(())
    }

    /// Schreibt bis zu `REGULAR_BATCH_PER_TICK` schmutzige, nicht-AFK-Spieler in EINER
    /// MariaDB-Transaktion in die DB. Die Charaktere werden nach `char_id` sortiert
    /// gespeichert, um eine deterministische Lock-Reihenfolge und Deadlock-Vermeidung
    /// bei Batch-Transactions zu gewährleisten. Bei Deadlock (1213) / Lock-Wait-Timeout
    /// (1205) wird die gesamte Transaktion bis zu `MAX_BATCH_RETRY_ATTEMPTS` mal wiederholt.
    async fn save_regular_batch(&self) -> Result<(), MapError> {
        let dirty_ids = self.state.player_manager.dirty_non_afk_ids().await;
        let queue_depth = dirty_ids.len();
        gauge_set(
            "save_worker_queue_depth",
            "save worker dirty queue depth",
            queue_depth as i64,
        );
        if queue_depth == 0 {
            return Ok(());
        }

        // Konfigurierte Basis-Batch-Größe aus conf/ (Hot-Reload fähig via ConfigHandle).
        let config_batch = self
            .state
            .config_handle
            .get_int("save_worker_batch_per_tick")
            .map(|v| v.clamp(1, MAX_BATCH_PER_TICK as i64) as usize)
            .unwrap_or(REGULAR_BATCH_PER_TICK);

        let batch_size = Self::adaptive_batch_size(queue_depth, config_batch);
        let ids: Vec<EntityId> = dirty_ids.into_iter().take(batch_size).collect();

        // Sessions einmalig kopieren (Leselock vor dem .await droppen).
        let sessions: Vec<_> = {
            let sessions = self.state.sessions.read().await;
            ids.iter()
                .filter_map(|eid| sessions.get(eid).map(|s| (*eid, s.clone())))
                .collect()
        };
        if sessions.is_empty() {
            return Ok(());
        }

        // Deterministische Lock-Reihenfolge: sortiert nach char_id.
        let mut sessions = sessions;
        sessions.sort_by_key(|(_, s)| s.char_id);

        let batch_start = std::time::Instant::now();
        let mut attempt: u32 = 0;
        loop {
            let mut tx = self
                .state
                .db_pool
                .inner
                .begin()
                .await
                .map_err(|e| MapError::Db(e.to_string()))?;

            let mut all_ok = true;
            for (_, s) in &sessions {
                if let Err(e) = self
                    .state
                    .character_repo
                    .update_full_in_tx(tx.deref_mut(), s.char_id.0 as u64, &s.character)
                    .await
                {
                    error!("Regulärer Batch-Save für char_id={} fehlgeschlagen: {e}", s.char_id.0);
                    all_ok = false;
                    break;
                }
            }

            if all_ok {
                match tx.commit().await {
                    Ok(_) => {
                        // Batch-Dauer und älteste Dirty-Age als Metriken aufzeichnen.
                        let batch_duration = batch_start.elapsed().as_secs_f64();
                        histogram_observe(
                            "save_worker_batch_duration_seconds",
                            "save worker batch duration in seconds",
                            batch_duration,
                        );
                        let oldest_age_secs = self.state.player_manager.oldest_dirty_age_seconds().await;
                        gauge_set(
                            "save_worker_oldest_dirty_age_seconds",
                            "oldest dirty session age in seconds",
                            oldest_age_secs as i64,
                        );

                        // Dirty-Flags erst nach erfolgreichem Commit löschen.
                        for (entity_id, _) in &sessions {
                            let _ = self.state.player_manager.clear_dirty(*entity_id).await;
                        }
                        gauge_set("save_worker_queue_depth", "save worker dirty queue depth", 0);
                        debug!("Regulärer Batch-Save abgeschlossen: {} Charaktere", sessions.len());
                        return Ok(());
                    }
                    Err(e) => {
                        if Self::is_deadlock_error(&e) && attempt < MAX_BATCH_RETRY_ATTEMPTS {
                            attempt = attempt.saturating_add(1);
                            tokio::time::sleep(Self::batch_backoff(attempt)).await;
                            continue;
                        }
                        return Err(MapError::Db(e.to_string()));
                    }
                }
            } else {
                return Err(MapError::Db(
                    "Batch-Save: Charakter-Update fehlgeschlagen (kein Retry)".into(),
                ));
            }
        }
    }

    /// Prüft, ob ein sqlx-Fehler einen wiederholbaren Deadlock bzw. Lock-Wait-Timeout
    /// (MariaDB 1213 / 1205) darstellt.
    fn is_deadlock_error(e: &sqlx::Error) -> bool {
        let msg = e.to_string().to_lowercase();
        msg.contains("1213") || msg.contains("1205") || msg.contains("deadlock") || msg.contains("lock wait timeout")
    }

    /// Exponentialer Backoff für Batch-Transaktions-Wiederholungen (10 ms * 2^(n-1), capped 2 s).
    fn batch_backoff(attempt: u32) -> std::time::Duration {
        let ms = 10u64.saturating_mul(2u64.saturating_pow(attempt.saturating_sub(1)));
        std::time::Duration::from_millis(ms.min(2000))
    }

    /// Berechnet die tatsächliche Batch-Größe für den regulären Save-Tick anhand der
    /// Dirty-Queue-Tiefe und der konfigurierten Basis-Größe. Bei starkem Backlog
    /// (> 20x Basis) wird bis `MAX_BATCH_PER_TICK` hochgeskaliert, damit der Backlog
    /// bei Lastspitzen nicht unbegrenzt wächst. Im Leerlauf bleibt es bei der Basis.
    fn adaptive_batch_size(queue_depth: usize, config_batch: usize) -> usize {
        if queue_depth == 0 {
            return 0;
        }
        if queue_depth > config_batch.saturating_mul(20) {
            return MAX_BATCH_PER_TICK.min(queue_depth);
        }
        config_batch.min(queue_depth)
    }

    /// Schreibt ALLE Spieler-Sessions in die DB (nicht nur schmutzige) —
    /// Graceful-Shutdown Phase FlushState, solange der DB-Pool noch offen ist.
    async fn flush_all_state(&self) -> Result<(), MapError> {
        let ids = self.state.player_manager.get_all_entity_ids().await;
        for entity_id in ids {
            let session = {
                let sessions = self.state.sessions.read().await;
                sessions.get(&entity_id).cloned()
            };
            if let Some(s) = session {
                let _ = save_character_full(Arc::clone(&self.state), s.char_id, &s.character).await;
                let _ = self.state.player_manager.clear_dirty(entity_id).await;
            }
        }
        Ok(())
    }
}

#[async_trait::async_trait]
impl GracefulShutdown for SaveSender {
    fn supported_phases(&self) -> Vec<ShutdownPhase> {
        vec![ShutdownPhase::FlushState]
    }

    async fn shutdown_phase(&self, phase: ShutdownPhase) -> Result<(), GracefulShutdownError> {
        match phase {
            ShutdownPhase::FlushState => self.flush_all().await.map_err(|e| {
                GracefulShutdownError::ComponentFailed("SaveWorker".into(), ShutdownPhase::FlushState, e.to_string())
            }),
            _ => Ok(()),
        }
    }

    fn name(&self) -> &str {
        "SaveWorker"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adaptive_batch_size_idle_queue_returns_zero() {
        assert_eq!(SaveWorker::adaptive_batch_size(0, 2), 0);
    }

    #[test]
    fn adaptive_batch_size_normal_queue_uses_config_batch() {
        // queue_depth <= config * 20 → config.min(queue_depth)
        assert_eq!(SaveWorker::adaptive_batch_size(5, 2), 2);
        assert_eq!(SaveWorker::adaptive_batch_size(2, 2), 2);
        assert_eq!(SaveWorker::adaptive_batch_size(1, 2), 1);
        assert_eq!(SaveWorker::adaptive_batch_size(40, 2), 2);
    }

    #[test]
    fn adaptive_batch_size_high_backlog_scales_to_max() {
        // queue_depth > config * 20 → MAX_BATCH_PER_TICK
        assert_eq!(SaveWorker::adaptive_batch_size(50, 2), MAX_BATCH_PER_TICK); // 50 > 40
        assert_eq!(SaveWorker::adaptive_batch_size(101, 5), MAX_BATCH_PER_TICK);
        // 101 > 100
    }

    #[test]
    fn adaptive_batch_size_never_exceeds_queue_depth() {
        assert_eq!(SaveWorker::adaptive_batch_size(3, 10), 3);
        assert_eq!(SaveWorker::adaptive_batch_size(3, 100), 3);
        assert_eq!(SaveWorker::adaptive_batch_size(1, MAX_BATCH_PER_TICK), 1);
    }
}
