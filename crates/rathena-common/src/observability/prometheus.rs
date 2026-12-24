//! Prometheus-Metriken-Exporter für rAthena.
//! Reference: 01_ENTERPRISE_STANDARDS_AND_RUST_RULES.md — Observability
//! Implementiert Counter, Gauge und Histogram mit Prometheus-Text-Format-Export.

use std::collections::HashMap;
use std::ops::{Add, Mul};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

static REGISTRY: OnceLock<Arc<Mutex<MetricsRegistry>>> = OnceLock::new();

/// Gibt den globalen MetricsRegistry zurück (einmalig erstellt).
fn registry() -> Arc<Mutex<MetricsRegistry>> {
    REGISTRY
        .get_or_init(|| Arc::new(Mutex::new(MetricsRegistry::new())))
        .clone()
}

/// Ein Zähler (Counter): monoton steigender Wert, z. B. Paket-Fehler pro Opcode.
#[derive(Debug, Clone, Default)]
struct Counter {
    value: u64,
    help: String,
}

/// Ein Gauge: kann steigen und fallen, z. B. aktive Sessions.
#[derive(Debug, Clone, Default)]
struct Gauge {
    value: i64,
    help: String,
}

/// Ein Histogram: misst Verteilungen, z. B. DB-Query-Latenz.
#[derive(Debug, Clone, Default)]
struct Histogram {
    buckets: Vec<(f64, u64)>, // (upper_bound, count)
    sum: f64,
    count: u64,
    help: String,
}

/// Interne Registrierung aller Metriken.
#[derive(Debug, Default)]
struct MetricsRegistry {
    counters: HashMap<String, Counter>,
    gauges: HashMap<String, Gauge>,
    histograms: HashMap<String, Histogram>,
}

impl MetricsRegistry {
    fn new() -> Self {
        Self::default()
    }

    /// Erhöht einen Counter um `delta`.
    fn counter_inc(&mut self, name: &str, help: &str, delta: u64) {
        let c = self.counters.entry(name.to_string()).or_insert_with(|| Counter {
            value: 0,
            help: help.to_string(),
        });
        c.value = c.value.saturating_add(delta);
    }

    /// Setzt einen Gauge auf einen absoluten Wert.
    fn gauge_set(&mut self, name: &str, help: &str, value: i64) {
        let g = self.gauges.entry(name.to_string()).or_insert_with(|| Gauge {
            value: 0,
            help: help.to_string(),
        });
        g.value = value;
    }

    /// Erhöht einen Gauge um `delta` (kann negativ sein).
    fn gauge_add(&mut self, name: &str, help: &str, delta: i64) {
        let g = self.gauges.entry(name.to_string()).or_insert_with(|| Gauge {
            value: 0,
            help: help.to_string(),
        });
        g.value = g.value.saturating_add(delta);
    }

    /// Fügt einen Beobachtungswert zu einem Histogram hinzu.
    fn histogram_observe(&mut self, name: &str, help: &str, value: f64) {
        let h = self.histograms.entry(name.to_string()).or_insert_with(|| Histogram {
            buckets: Vec::new(),
            sum: 0.0,
            count: 0,
            help: help.to_string(),
        });
        h.sum = h.sum.add(value);
        h.count = h.count.saturating_add(1);
        // Einfache Bucket-Zuordnung: erstes passendes Bucket oder neues anlegen
        let mut found = false;
        for (bound, count) in h.buckets.iter_mut() {
            if value
                .partial_cmp(bound)
                .is_some_and(|ord| ord != std::cmp::Ordering::Greater)
            {
                *count = count.saturating_add(1);
                found = true;
                break;
            }
        }
        if !found {
            h.buckets.push((value, 1));
            h.buckets
                .sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        }
    }
}

// ============================================================================
// Public API
// ============================================================================

/// Erhöht einen Counter um 1.
pub fn counter_inc(name: &str, help: &str) {
    lock_registry(|r| r.counter_inc(name, help, 1));
}

/// Erhöht einen Counter um `delta`.
pub fn counter_inc_by(name: &str, help: &str, delta: u64) {
    lock_registry(|r| r.counter_inc(name, help, delta));
}

/// Setzt einen Gauge auf einen absoluten Wert.
pub fn gauge_set(name: &str, help: &str, value: i64) {
    lock_registry(|r| r.gauge_set(name, help, value));
}

/// Erhöht einen Gauge um `delta`.
pub fn gauge_add(name: &str, help: &str, delta: i64) {
    lock_registry(|r| r.gauge_add(name, help, delta));
}

/// Fügt einen Beobachtungswert zu einem Histogram hinzu.
pub fn histogram_observe(name: &str, help: &str, value: f64) {
    lock_registry(|r| r.histogram_observe(name, help, value));
}

/// Misst die Ausführungsdauer eines Closures und übergibt sie an ein Histogram.
pub fn measure_duration<F, R>(name: &str, help: &str, f: F) -> R
where
    F: FnOnce() -> R,
{
    let start = Instant::now();
    let result = f();
    let elapsed_ms = start.elapsed().as_secs_f64().mul(1000.0);
    histogram_observe(name, help, elapsed_ms);
    result
}

fn lock_registry<F, R>(f: F) -> R
where
    F: FnOnce(&mut MetricsRegistry) -> R,
{
    let registry_arc = registry();
    let mut registry = registry_arc.lock().unwrap_or_else(|e| e.into_inner());
    f(&mut registry)
}

// ============================================================================
// Prometheus Exporter
// ============================================================================

/// Exportiert alle registrierten Metriken im Prometheus-Text-Format.
#[derive(Debug, Default)]
pub struct PrometheusExporter;

impl PrometheusExporter {
    /// Erstellt einen neuen Exporter.
    pub fn new() -> Self {
        Self
    }
}

impl super::MetricsExporter for PrometheusExporter {
    fn export(&self) -> String {
        let registry_arc = registry();
        let registry = registry_arc.lock().unwrap_or_else(|e| e.into_inner());
        export_prometheus_text(&registry)
    }
}

/// Formatiert die Registry im Prometheus-Text-Format.
fn export_prometheus_text(registry: &MetricsRegistry) -> String {
    let mut out = String::new();

    // Counters
    for (name, c) in &registry.counters {
        out.push_str(&format!("# HELP {} {}\n", name, c.help));
        out.push_str(&format!("# TYPE {} counter\n", name));
        out.push_str(&format!("{} {}\n", name, c.value));
    }

    // Gauges
    for (name, g) in &registry.gauges {
        out.push_str(&format!("# HELP {} {}\n", name, g.help));
        out.push_str(&format!("# TYPE {} gauge\n", name));
        out.push_str(&format!("{} {}\n", name, g.value));
    }

    // Histograms
    for (name, h) in &registry.histograms {
        out.push_str(&format!("# HELP {} {}\n", name, h.help));
        out.push_str(&format!("# TYPE {} histogram\n", name));
        for (bound, count) in &h.buckets {
            out.push_str(&format!("{}_bucket{{le=\"{}\"}} {}\n", name, bound, count));
        }
        out.push_str(&format!("{}_bucket{{le=\"+Inf\"}} {}\n", name, h.count));
        out.push_str(&format!("{}_sum {}\n", name, h.sum));
        out.push_str(&format!("{}_count {}\n", name, h.count));
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::observability::MetricsExporter;

    #[test]
    fn test_counter_inc() {
        counter_inc("test_counter_total", "test counter help");
        counter_inc_by("test_counter_total", "test counter help", 5);
        let exporter = PrometheusExporter::new();
        let output = exporter.export();
        assert!(output.contains("test_counter_total 6"));
        assert!(output.contains("# HELP test_counter_total test counter help"));
        assert!(output.contains("# TYPE test_counter_total counter"));
    }

    #[test]
    fn test_gauge_set_and_add() {
        gauge_set("test_gauge", "test gauge help", 42);
        gauge_add("test_gauge", "test gauge help", 5);
        let exporter = PrometheusExporter::new();
        let output = exporter.export();
        assert!(output.contains("test_gauge 47"));
        assert!(output.contains("# TYPE test_gauge gauge"));
    }

    #[test]
    fn test_histogram_observe() {
        histogram_observe("test_histogram_seconds", "test histogram help", 0.5);
        histogram_observe("test_histogram_seconds", "test histogram help", 1.5);
        let exporter = PrometheusExporter::new();
        let output = exporter.export();
        assert!(output.contains("# TYPE test_histogram_seconds histogram"));
        assert!(output.contains("test_histogram_seconds_count 2"));
        assert!(output.contains("test_histogram_seconds_sum 2"));
    }

    #[test]
    fn test_measure_duration() {
        let result = measure_duration("test_duration_seconds", "test duration help", || 42);
        assert_eq!(result, 42);
        let exporter = PrometheusExporter::new();
        let output = exporter.export();
        assert!(output.contains("test_duration_seconds_count 1"));
    }

    #[test]
    fn test_prometheus_output_format() {
        counter_inc("login_success_total", "successful logins");
        gauge_set("active_sessions", "currently active sessions", 123);
        histogram_observe("db_query_latency_seconds", "db query latency", 0.015);

        let exporter = PrometheusExporter::new();
        let output = exporter.export();

        assert!(output.contains("# HELP login_success_total successful logins"));
        assert!(output.contains("# TYPE login_success_total counter"));
        assert!(output.contains("login_success_total 1"));

        assert!(output.contains("# HELP active_sessions currently active sessions"));
        assert!(output.contains("# TYPE active_sessions gauge"));
        assert!(output.contains("active_sessions 123"));

        assert!(output.contains("# HELP db_query_latency_seconds db query latency"));
        assert!(output.contains("# TYPE db_query_latency_seconds histogram"));
        assert!(output.contains("db_query_latency_seconds_count 1"));
    }
}
