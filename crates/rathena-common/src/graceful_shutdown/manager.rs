//! Graceful Shutdown Trait und geordneter Shutdown-Sequence.
//! Referenz: 01_ENTERPRISE_STANDARDS_AND_RUST_RULES.md — Graceful Shutdown
//! Reihenfolge: 1. Neue Verbindungen ablehnen, 2. Offene Trades abbrechen,
//! 3. Spieler + sc_data + Regs atomar flushen, 4. Pool schließen.

use thiserror::Error;
use tracing::error;

/// Phasen des graceful Shutdowns in der korrekten Ausführungsreihenfolge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShutdownPhase {
    /// Neue Verbindungen ablehnen, bestehende laufen weiter.
    StopAccepting = 0,
    /// Offene Transaktionen/Trades abbrechen.
    AbortTransactions = 1,
    /// Spieler-Daten, sc_data und Regs atomar flushen.
    FlushState = 2,
    /// DB-Pool und Verbindungen schließen.
    CloseResources = 3,
}

/// Fehler beim Graceful Shutdown.
#[derive(Debug, Error)]
pub enum GracefulShutdownError {
    #[error("Komponente {0} hat in Phase {1:?} versagt: {2}")]
    ComponentFailed(String, ShutdownPhase, String),
    #[error("Timeout nach {0}s beim Warten auf Komponente {1}")]
    Timeout(u64, String),
}

/// Trait für alle Komponenten, die am graceful Shutdown teilnehmen.
/// Implementierungen dürfen nicht blockieren und dürfen keine Panics werfen.
#[async_trait::async_trait]
pub trait GracefulShutdown: Send + Sync + std::fmt::Debug {
    /// Gibt die Phasen zurück, die diese Komponente unterstützt.
    /// Standard: alle Phasen.
    fn supported_phases(&self) -> Vec<ShutdownPhase> {
        vec![
            ShutdownPhase::StopAccepting,
            ShutdownPhase::AbortTransactions,
            ShutdownPhase::FlushState,
            ShutdownPhase::CloseResources,
        ]
    }

    /// Führt eine einzelne Shutdown-Phase aus.
    /// Muss idempotent sein (mehrfacher Aufruf mit derselben Phase ist sicher).
    async fn shutdown_phase(&self, phase: ShutdownPhase) -> Result<(), GracefulShutdownError>;

    /// Gibt einen menschenlesbaren Namen für Logging zurück.
    fn name(&self) -> &str;
}

/// Verwaltet eine geordnete Liste von GracefulShutdown-Komponenten und führt
/// den Shutdown in der korrekten Phasen-Reihenfolge aus.
#[derive(Debug, Default)]
pub struct ShutdownManager {
    components: Vec<std::sync::Arc<dyn GracefulShutdown>>,
}

impl ShutdownManager {
    /// Erstellt einen neuen leeren Manager.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registriert eine Komponente für den Shutdown.
    pub fn register(&mut self, component: std::sync::Arc<dyn GracefulShutdown>) {
        self.components.push(component);
    }

    /// Führt den graceful Shutdown aller registrierten Komponenten phase-weise aus.
    /// Bei einem Fehler in einer Phase werden die verbleibenden Komponenten
    /// für diese Phase übersprungen, aber die nächste Phase wird dennoch versucht.
    pub async fn shutdown(&self) -> Result<(), Vec<GracefulShutdownError>> {
        let mut errors = Vec::new();

        for phase in [
            ShutdownPhase::StopAccepting,
            ShutdownPhase::AbortTransactions,
            ShutdownPhase::FlushState,
            ShutdownPhase::CloseResources,
        ] {
            for component in &self.components {
                if !component.supported_phases().contains(&phase) {
                    continue;
                }
                if let Err(e) = component.shutdown_phase(phase).await {
                    error!(
                        component = component.name(),
                        phase = ?phase,
                        error = %e,
                        "Shutdown phase failed"
                    );
                    errors.push(e);
                }
            }
        }

        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    /// Gibt die Anzahl der registrierten Komponenten zurück.
    pub fn component_count(&self) -> usize {
        self.components.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    /// Hilfsfunktion: Mutex locken ohne unwrap()/expect()/panic!.
    /// Bei einem poisoned Mutex werden die Daten trotzdem zurückgegeben.
    fn lock_mutex<T>(m: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
        m.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Test-Komponente die Aufrufe protokolliert.
    #[derive(Debug)]
    struct MockComponent {
        name: String,
        called_phases: std::sync::Mutex<Vec<ShutdownPhase>>,
        fail_phase: std::sync::Mutex<Option<ShutdownPhase>>,
    }

    impl MockComponent {
        fn new(name: &str) -> Self {
            Self {
                name: name.to_string(),
                called_phases: std::sync::Mutex::new(Vec::new()),
                fail_phase: std::sync::Mutex::new(None),
            }
        }

        fn set_fail_phase(&self, phase: ShutdownPhase) {
            *lock_mutex(&self.fail_phase) = Some(phase);
        }

        fn called_phases(&self) -> Vec<ShutdownPhase> {
            lock_mutex(&self.called_phases).clone()
        }
    }

    #[async_trait::async_trait]
    impl GracefulShutdown for MockComponent {
        fn supported_phases(&self) -> Vec<ShutdownPhase> {
            vec![
                ShutdownPhase::StopAccepting,
                ShutdownPhase::FlushState,
                ShutdownPhase::CloseResources,
            ]
        }

        async fn shutdown_phase(&self, phase: ShutdownPhase) -> Result<(), GracefulShutdownError> {
            lock_mutex(&self.called_phases).push(phase);

            if *lock_mutex(&self.fail_phase) == Some(phase) {
                return Err(GracefulShutdownError::ComponentFailed(
                    self.name.clone(),
                    phase,
                    "simulated failure".to_string(),
                ));
            }
            Ok(())
        }

        fn name(&self) -> &str {
            &self.name
        }
    }

    #[tokio::test]
    async fn test_shutdown_manager_executes_all_phases() {
        let comp_a = Arc::new(MockComponent::new("A"));
        let comp_b = Arc::new(MockComponent::new("B"));

        let mut manager = ShutdownManager::new();
        manager.register(comp_a.clone());
        manager.register(comp_b.clone());

        let result = manager.shutdown().await;
        assert!(result.is_ok());

        // Beide Komponenten sollten alle unterstützten Phasen durchlaufen haben
        let expected = [
            ShutdownPhase::StopAccepting,
            ShutdownPhase::FlushState,
            ShutdownPhase::CloseResources,
        ];
        assert_eq!(comp_a.called_phases(), expected);
        assert_eq!(comp_b.called_phases(), expected);
    }

    #[tokio::test]
    async fn test_shutdown_manager_continues_after_error() {
        let comp_a = Arc::new(MockComponent::new("A"));
        comp_a.set_fail_phase(ShutdownPhase::FlushState);

        let comp_b = Arc::new(MockComponent::new("B"));

        let mut manager = ShutdownManager::new();
        manager.register(comp_a.clone());
        manager.register(comp_b.clone());

        let result = manager.shutdown().await;
        assert!(result.is_err());
        let errors = match result {
            Err(e) => e,
            Ok(_) => Vec::new(), // result.is_err() wurde oben geprüft
        };
        assert_eq!(errors.len(), 1);

        // Comp B sollte trotzdem CloseResources ausführen (Phase nach FlushState)
        let phases_b = comp_b.called_phases();
        assert!(phases_b.contains(&ShutdownPhase::CloseResources));
    }

    #[tokio::test]
    async fn test_shutdown_manager_unsupported_phase_skipped() {
        // MockComponent unterstützt nur StopAccepting, FlushState, CloseResources
        // (nicht AbortTransactions)
        let comp_a = Arc::new(MockComponent::new("A"));

        let mut manager = ShutdownManager::new();
        manager.register(comp_a.clone());

        let result = manager.shutdown().await;
        assert!(result.is_ok());

        // Comp A sollte nicht AbortTransactions aufgerufen haben (nicht unterstützt)
        let phases = comp_a.called_phases();
        assert!(!phases.contains(&ShutdownPhase::AbortTransactions));
        assert!(phases.contains(&ShutdownPhase::StopAccepting));
        assert!(phases.contains(&ShutdownPhase::FlushState));
        assert!(phases.contains(&ShutdownPhase::CloseResources));
    }

    #[tokio::test]
    async fn test_component_idempotent() {
        let comp = Arc::new(MockComponent::new("A"));

        let mut manager = ShutdownManager::new();
        manager.register(comp.clone());

        // Zwei Shutdowns hintereinander (idempotent)
        let r1 = manager.shutdown().await;
        let r2 = manager.shutdown().await;
        assert!(r1.is_ok());
        assert!(r2.is_ok());

        // Jede Phase sollte zweimal aufgerufen worden sein
        let phases = comp.called_phases();
        let stop_count = phases.iter().filter(|p| **p == ShutdownPhase::StopAccepting).count();
        assert_eq!(stop_count, 2);
    }

    #[tokio::test]
    async fn test_component_count() {
        let mut manager = ShutdownManager::new();
        assert_eq!(manager.component_count(), 0);

        manager.register(Arc::new(MockComponent::new("A")));
        assert_eq!(manager.component_count(), 1);

        manager.register(Arc::new(MockComponent::new("B")));
        assert_eq!(manager.component_count(), 2);
    }

    #[test]
    fn test_shutdown_phase_order() {
        let phases = [
            ShutdownPhase::StopAccepting,
            ShutdownPhase::AbortTransactions,
            ShutdownPhase::FlushState,
            ShutdownPhase::CloseResources,
        ];
        assert!(phases.windows(2).all(|w| {
            let first = w.first().copied().unwrap_or(ShutdownPhase::StopAccepting);
            let second = w.last().copied().unwrap_or(ShutdownPhase::CloseResources);
            (first as u8) < (second as u8)
        }));
    }
}
