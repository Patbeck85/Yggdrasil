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
