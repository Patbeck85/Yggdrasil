//! Observability: tracing, metrics & health checks for rAthena.
//! Reference: 01_ENTERPRISE_STANDARDS_AND_RUST_RULES.md — Observability, Security & Determinismus

pub mod prometheus;

use std::sync::atomic::{AtomicBool, Ordering};
use tracing::Level;
use tracing_subscriber::prelude::*;

static TRACING_INIT: AtomicBool = AtomicBool::new(false);

/// Fehler bei Observability-Operationen.
#[derive(Debug, thiserror::Error, Clone, PartialEq, Eq)]
pub enum ObservabilityError {
    /// Der Tracing-Subscriber wurde bereits initialisiert.
    #[error("Tracing ist bereits initialisiert")]
    AlreadyInitialized,
    /// Ungültige Tracing-Konfiguration.
    #[error("Ungültige Tracing-Konfiguration: {0}")]
    InvalidConfig(String),
}

/// Konfiguration für den globalen Tracing-Subscriber.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TracingConfig {
    /// Log-Level (Standard: INFO).
    pub level: Level,
    /// JSON-Format für maschinenlesbare Logs (Standard: true).
    pub json: bool,
}

impl Default for TracingConfig {
    fn default() -> Self {
        Self {
            level: Level::INFO,
            json: true,
        }
    }
}

/// Initialisiert den globalen tracing-Subscriber (JSON, einmalig).
/// Aufrufe nach dem ersten geben `Err(AlreadyInitialized)` zurück.
pub fn init_tracing(config: TracingConfig) -> Result<(), ObservabilityError> {
    if TRACING_INIT.swap(true, Ordering::SeqCst) {
        return Err(ObservabilityError::AlreadyInitialized);
    }

    let fmt_layer = tracing_subscriber::fmt::layer()
        .json()
        .with_ansi(false)
        .with_level(true)
        .with_target(true);

    let filter_layer = match tracing_subscriber::EnvFilter::try_new(format!("{}", config.level)) {
        Ok(filter) => filter,
        Err(_) => {
            return Err(ObservabilityError::InvalidConfig(format!("{:?}", config.level)));
        }
    };

    tracing_subscriber::registry().with(filter_layer).with(fmt_layer).init();

    Ok(())
}

/// Initialisiert den globalen Tracing-Subscriber mit JSON-Output und `CorrelationIdLayer`.
/// Die `CorrelationIdLayer` liest `correlation_id` aus Span-Attributen und speichert sie
/// in den Span-Erweiterungen für programmatischen Zugriff via [`crate::correlation::current_correlation_id`].
///
/// Aufrufe nach dem ersten geben `Err(AlreadyInitialized)` zurück.
pub fn init_tracing_with_correlation(config: TracingConfig) -> Result<(), ObservabilityError> {
    if TRACING_INIT.swap(true, Ordering::SeqCst) {
        return Err(ObservabilityError::AlreadyInitialized);
    }

    let fmt_layer = tracing_subscriber::fmt::layer()
        .json()
        .with_ansi(false)
        .with_level(true)
        .with_target(true);

    let filter_layer = match tracing_subscriber::EnvFilter::try_new(format!("{}", config.level)) {
        Ok(filter) => filter,
        Err(_) => {
            return Err(ObservabilityError::InvalidConfig(format!("{:?}", config.level)));
        }
    };

    tracing_subscriber::registry()
        .with(filter_layer)
        .with(fmt_layer)
        .with(crate::correlation::CorrelationIdLayer)
        .init();

    Ok(())
}

/// Metrics-Exporter: Sammelt und formatiert Metriken für ein Backend (z. B. Prometheus).
/// Die HTTP-Exposition (/metrics) wird in WP-6.1 (rathena-web) implementiert.
pub trait MetricsExporter: Send + Sync {
    /// Exportiert alle aktuellen Metriken als Text (Prometheus-Text-Format oder ähnlich).
    fn export(&self) -> String;
}

/// Noop-Implementierung: exportiert leeren String, bis WP-6.1 den echten Exporter liefert.
#[derive(Debug, Default)]
pub struct NoopMetricsExporter;

impl MetricsExporter for NoopMetricsExporter {
    fn export(&self) -> String {
        String::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracing_config_default_values() {
        let config = TracingConfig::default();
        assert_eq!(config.level, Level::INFO);
        assert!(config.json);
    }

    #[test]
    fn init_tracing_returns_ok() {
        let config = TracingConfig::default();
        assert!(init_tracing(config).is_ok());
    }

    #[test]
    fn noop_metrics_exporter_returns_empty_string() {
        let exporter = NoopMetricsExporter;
        assert_eq!(exporter.export(), "");
    }
}
