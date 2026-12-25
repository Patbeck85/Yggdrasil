//! Integrationstest für PrometheusExporter-Export (WP-14.5).
//! Prüft das Prometheus-Text-Format für Counter, Gauge und Histogram.

use rathena_common::observability::MetricsExporter;
use rathena_common::{
    counter_inc, counter_inc_by, gauge_add, gauge_set, histogram_observe, measure_duration, PrometheusExporter,
};

#[test]
fn metrics_export_contains_counter_gauge_histogram() {
    counter_inc("test_requests_total", "total requests");
    counter_inc_by("test_requests_total", "total requests", 3);
    gauge_set("test_active_connections", "active connections", 7);
    gauge_add("test_active_connections", "active connections", 1);
    histogram_observe("test_duration_seconds", "duration in seconds", 0.05);
    histogram_observe("test_duration_seconds", "duration in seconds", 0.15);

    let exporter = PrometheusExporter::new();
    let output = exporter.export();

    assert!(output.contains("# HELP test_requests_total total requests"));
    assert!(output.contains("# TYPE test_requests_total counter"));
    assert!(output.contains("test_requests_total 4"));

    assert!(output.contains("# HELP test_active_connections active connections"));
    assert!(output.contains("# TYPE test_active_connections gauge"));
    assert!(output.contains("test_active_connections 8"));

    assert!(output.contains("# HELP test_duration_seconds duration in seconds"));
    assert!(output.contains("# TYPE test_duration_seconds histogram"));
    assert!(output.contains("test_duration_seconds_count 2"));
    assert!(output.contains("test_duration_seconds_sum 0.2"));
}

#[test]
fn measure_duration_records_histogram() {
    let _result = measure_duration("test_op_seconds", "operation duration", || 42);
    let exporter = PrometheusExporter::new();
    let output = exporter.export();

    assert!(output.contains("# TYPE test_op_seconds histogram"));
    assert!(output.contains("test_op_seconds_count 1"));
}

#[test]
fn metrics_export_contains_perf3_metrics() {
    // SaveWorker metrics
    gauge_set("save_worker_queue_depth", "save worker dirty queue depth", 5);
    histogram_observe(
        "save_worker_batch_duration_seconds",
        "save worker batch duration in seconds",
        0.015,
    );
    gauge_set(
        "save_worker_oldest_dirty_age_seconds",
        "oldest dirty session age in seconds",
        120,
    );

    // ResilientPool metrics
    counter_inc_by(
        "resilient_pool_deadlock_retries_total",
        "database deadlock/lock-wait retries total",
        3,
    );
    gauge_set(
        "resilient_pool_circuit_breaker_state",
        "circuit breaker state (0=closed, 1=open, 2=half-open)",
        0,
    );

    let exporter = PrometheusExporter::new();
    let output = exporter.export();

    assert!(output.contains("# HELP save_worker_queue_depth save worker dirty queue depth"));
    assert!(output.contains("# TYPE save_worker_queue_depth gauge"));
    assert!(output.contains("save_worker_queue_depth 5"));

    assert!(output.contains("# HELP save_worker_batch_duration_seconds save worker batch duration in seconds"));
    assert!(output.contains("# TYPE save_worker_batch_duration_seconds histogram"));
    assert!(output.contains("save_worker_batch_duration_seconds_count 1"));

    assert!(output.contains("# HELP save_worker_oldest_dirty_age_seconds oldest dirty session age in seconds"));
    assert!(output.contains("# TYPE save_worker_oldest_dirty_age_seconds gauge"));
    assert!(output.contains("save_worker_oldest_dirty_age_seconds 120"));

    assert!(output.contains("# HELP resilient_pool_deadlock_retries_total database deadlock/lock-wait retries total"));
    assert!(output.contains("# TYPE resilient_pool_deadlock_retries_total counter"));
    assert!(output.contains("resilient_pool_deadlock_retries_total 3"));

    assert!(output
        .contains("# HELP resilient_pool_circuit_breaker_state circuit breaker state (0=closed, 1=open, 2=half-open)"));
    assert!(output.contains("# TYPE resilient_pool_circuit_breaker_state gauge"));
    assert!(output.contains("resilient_pool_circuit_breaker_state 0"));
}
