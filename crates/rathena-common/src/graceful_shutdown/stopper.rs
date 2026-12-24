//! Graceful-Shutdown-Bauteile für Server-Accept-Loops.
//!
//! `AcceptLoopStopper` ruft eine Abbruch-Funktion in der Phase `StopAccepting` auf
//! (z. B. `CancellationToken::cancel()` für TCP-Accept-Loops), sodass keine neuen
//! Verbindungen mehr angenommen werden — *bevor* Transaktionen abgebrochen und
//! State geflushed wird (WP-14.4).

use std::fmt;

use crate::graceful_shutdown::manager::{GracefulShutdown, ShutdownPhase};

/// Bauteil, das eine beliebige Abbruch-Funktion in der Phase `StopAccepting` ausführt.
/// Wird verwendet, um TCP-Accept-Loops beim graceful Shutdown anzuhalten.
pub struct AcceptLoopStopper {
    name: String,
    stop: Box<dyn Fn() + Send + Sync>,
}

impl AcceptLoopStopper {
    /// Erstellt einen neuen Stopper. `stop` wird in Phase `StopAccepting` aufgerufen.
    pub fn new<F>(name: impl Into<String>, stop: F) -> Self
    where
        F: Fn() + Send + Sync + 'static,
    {
        Self {
            name: name.into(),
            stop: Box::new(stop),
        }
    }
}

impl fmt::Debug for AcceptLoopStopper {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AcceptLoopStopper")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

#[async_trait::async_trait]
impl GracefulShutdown for AcceptLoopStopper {
    fn supported_phases(&self) -> Vec<ShutdownPhase> {
        vec![ShutdownPhase::StopAccepting]
    }

    async fn shutdown_phase(
        &self,
        phase: ShutdownPhase,
    ) -> Result<(), crate::graceful_shutdown::manager::GracefulShutdownError> {
        match phase {
            ShutdownPhase::StopAccepting => {
                (self.stop)();
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn name(&self) -> &str {
        &self.name
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    #[tokio::test]
    async fn accept_loop_stopper_calls_stop_in_stop_accepting() {
        let stopped = Arc::new(AtomicBool::new(false));
        let stopper = AcceptLoopStopper::new("test", {
            let stopped = Arc::clone(&stopped);
            move || {
                stopped.store(true, Ordering::SeqCst);
            }
        });

        assert_eq!(stopper.name(), "test");
        assert!(stopper.supported_phases().contains(&ShutdownPhase::StopAccepting));
        assert!(!stopper.supported_phases().contains(&ShutdownPhase::CloseResources));

        let result = stopper.shutdown_phase(ShutdownPhase::StopAccepting).await;
        assert!(result.is_ok());
        assert!(stopped.load(Ordering::SeqCst));
    }

    #[tokio::test]
    async fn accept_loop_stopper_other_phases_noop() {
        let stopper = AcceptLoopStopper::new("test", || {});
        for phase in [
            ShutdownPhase::AbortTransactions,
            ShutdownPhase::FlushState,
            ShutdownPhase::CloseResources,
        ] {
            assert!(stopper.shutdown_phase(phase).await.is_ok());
        }
    }
}
