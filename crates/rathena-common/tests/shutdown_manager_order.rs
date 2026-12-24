//! Integrationstest für ShutdownManager Phasen-Reihenfolge (WP-14.4).
//! Prüft, dass Phasen strikt in der Reihenfolge
//! StopAccepting -> AbortTransactions -> FlushState -> CloseResources
//! durchlaufen werden.

use rathena_common::{GracefulShutdown, ShutdownManager, ShutdownPhase};
use std::sync::Arc;
use std::sync::Mutex;

#[derive(Debug, Default)]
struct PhaseRecorder {
    calls: Mutex<Vec<ShutdownPhase>>,
}

impl PhaseRecorder {
    fn record(&self, phase: ShutdownPhase) {
        self.calls.lock().unwrap().push(phase);
    }

    fn calls(&self) -> Vec<ShutdownPhase> {
        self.calls.lock().unwrap().clone()
    }
}

#[async_trait::async_trait]
impl GracefulShutdown for PhaseRecorder {
    fn supported_phases(&self) -> Vec<ShutdownPhase> {
        vec![
            ShutdownPhase::StopAccepting,
            ShutdownPhase::AbortTransactions,
            ShutdownPhase::FlushState,
            ShutdownPhase::CloseResources,
        ]
    }

    async fn shutdown_phase(&self, phase: ShutdownPhase) -> Result<(), rathena_common::GracefulShutdownError> {
        self.record(phase);
        Ok(())
    }

    fn name(&self) -> &str {
        "PhaseRecorder"
    }
}

const EXPECTED: &[ShutdownPhase] = &[
    ShutdownPhase::StopAccepting,
    ShutdownPhase::AbortTransactions,
    ShutdownPhase::FlushState,
    ShutdownPhase::CloseResources,
];

#[tokio::test]
async fn phases_run_in_correct_order() {
    let a = Arc::new(PhaseRecorder::default());
    let b = Arc::new(PhaseRecorder::default());

    let mut mgr = ShutdownManager::new();
    mgr.register(a.clone());
    mgr.register(b.clone());

    assert!(mgr.shutdown().await.is_ok());
    assert_eq!(a.calls(), EXPECTED);
    assert_eq!(b.calls(), EXPECTED);
}

#[tokio::test]
async fn all_components_run_all_phases_on_error() {
    let failing = Arc::new(FailingRecorder::new("A", ShutdownPhase::FlushState));
    let ok = Arc::new(PhaseRecorder::default());

    let mut mgr = ShutdownManager::new();
    mgr.register(failing.clone());
    mgr.register(ok.clone());

    let result = mgr.shutdown().await;
    assert!(
        result.is_err(),
        "Shutdown soll Fehler melden, wenn eine Komponente fehlschlägt"
    );

    // Komponente B muss trotz Fehlers in A alle Phasen durchlaufen, inkl. CloseResources nach FlushState.
    let b_calls = ok.calls();
    assert_eq!(b_calls, EXPECTED);
    assert!(
        b_calls.contains(&ShutdownPhase::CloseResources),
        "CloseResources muss nach FlushState laufen"
    );
}

/// Komponente, die in einer konfigurierbaren Phase einen Fehler zurückgibt.
#[derive(Debug)]
struct FailingRecorder {
    inner: PhaseRecorder,
    fail_phase: ShutdownPhase,
}

impl FailingRecorder {
    fn new(_name: &str, fail_phase: ShutdownPhase) -> Self {
        Self {
            inner: PhaseRecorder::default(),
            fail_phase,
        }
    }
}

#[async_trait::async_trait]
impl GracefulShutdown for FailingRecorder {
    fn supported_phases(&self) -> Vec<ShutdownPhase> {
        vec![
            ShutdownPhase::StopAccepting,
            ShutdownPhase::AbortTransactions,
            ShutdownPhase::FlushState,
            ShutdownPhase::CloseResources,
        ]
    }

    async fn shutdown_phase(&self, phase: ShutdownPhase) -> Result<(), rathena_common::GracefulShutdownError> {
        self.inner.record(phase);
        if phase == self.fail_phase {
            return Err(rathena_common::GracefulShutdownError::ComponentFailed(
                "FailingRecorder".into(),
                phase,
                "simulated failure".into(),
            ));
        }
        Ok(())
    }

    fn name(&self) -> &str {
        "FailingRecorder"
    }
}
