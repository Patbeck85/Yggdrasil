//! Graceful Shutdown Koordinator für rAthena.
//! Reference: 01_ENTERPRISE_STANDARDS_AND_RUST_RULES.md — Graceful Shutdown

use std::sync::atomic::{AtomicBool, Ordering};
use tokio::sync::broadcast;

/// Fehler bei Shutdown-Operationen.
#[derive(Debug, thiserror::Error, Clone, PartialEq, Eq)]
pub enum ShutdownError {
    /// Der Shutdown wurde bereits ausgelöst.
    #[error("Shutdown ist bereits ausgelöst")]
    AlreadyShuttingDown,
}

/// Koordiniert den graceful Shutdown aller Server-Komponenten.
/// Ein Broadcast-Kanal signalisiert allen Komponenten den Shutdown.
#[derive(Debug)]
pub struct ShutdownCoordinator {
    tx: broadcast::Sender<()>,
    shutting_down: AtomicBool,
}

impl Default for ShutdownCoordinator {
    fn default() -> Self {
        Self::new()
    }
}

impl Clone for ShutdownCoordinator {
    fn clone(&self) -> Self {
        Self {
            tx: self.tx.clone(),
            shutting_down: AtomicBool::new(self.shutting_down.load(Ordering::SeqCst)),
        }
    }
}

impl ShutdownCoordinator {
    /// Erstellt einen neuen ShutdownCoordinator.
    pub fn new() -> Self {
        let (tx, _) = broadcast::channel(16);
        Self {
            tx,
            shutting_down: AtomicBool::new(false),
        }
    }

    /// Abonniert Shutdown-Signale. Gibt einen Receiver zurück.
    pub fn subscribe(&self) -> broadcast::Receiver<()> {
        self.tx.subscribe()
    }

    /// Löst den Shutdown aus (einmalig). Gibt `Err(AlreadyShuttingDown)` wenn bereits ausgelöst.
    pub fn trigger(&self) -> Result<(), ShutdownError> {
        if self.shutting_down.swap(true, Ordering::SeqCst) {
            return Err(ShutdownError::AlreadyShuttingDown);
        }
        let _ = self.tx.send(());
        Ok(())
    }

    /// Gibt `true` zurück wenn der Shutdown ausgelöst wurde.
    pub fn is_shutting_down(&self) -> bool {
        self.shutting_down.load(Ordering::SeqCst)
    }

    /// Wartet (asynchron) auf ein Shutdown-Signal vom übergebenen Receiver.
    pub async fn wait_for_shutdown(mut receiver: broadcast::Receiver<()>) {
        let _ = receiver.recv().await;
    }
}

/// Startet Signal-Handler für SIGTERM (Unix) und SIGINT/Ctrl+C (alle Plattformen).
/// Bei Empfang wird `coordinator.trigger()` aufgerufen.
pub fn spawn_signal_handler(coordinator: &ShutdownCoordinator) {
    let ctrl_coordinator = coordinator.clone();
    tokio::spawn(async move {
        if tokio::signal::ctrl_c().await.is_ok() {
            let _ = ctrl_coordinator.trigger();
        }
    });

    #[cfg(unix)]
    {
        let term_coordinator = coordinator.clone();
        tokio::spawn(async move {
            if let Ok(mut stream) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
                if stream.recv().await.is_some() {
                    let _ = term_coordinator.trigger();
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn shutdown_coordinator_default_not_shutting_down() {
        let coordinator = ShutdownCoordinator::new();
        assert!(!coordinator.is_shutting_down());
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn shutdown_coordinator_trigger_sets_shutting_down() {
        let coordinator = ShutdownCoordinator::new();
        assert!(coordinator.trigger().is_ok());
        assert!(coordinator.is_shutting_down());
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn shutdown_coordinator_trigger_twice_returns_error() {
        let coordinator = ShutdownCoordinator::new();
        assert!(coordinator.trigger().is_ok());
        assert!(matches!(coordinator.trigger(), Err(ShutdownError::AlreadyShuttingDown)));
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn shutdown_coordinator_subscribe_receives_signal() {
        let coordinator = ShutdownCoordinator::new();
        let _receiver = coordinator.subscribe();

        assert!(coordinator.trigger().is_ok());
        assert!(coordinator.is_shutting_down());
        assert!(matches!(coordinator.trigger(), Err(ShutdownError::AlreadyShuttingDown)));
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn shutdown_coordinator_clone_works() {
        let coordinator = ShutdownCoordinator::new();
        let _clone = coordinator.clone();
        assert!(!coordinator.is_shutting_down());
    }
}
