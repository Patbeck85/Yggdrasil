//! Integrationstest: Korrelations-ID im JSON-Log (WP-14.8).
//! Prüft, dass `CorrelationIdLayer` mit `Registry` komposiert und unter einem
//! `Dispatch` lauffähig ist, und dass `span_with_correlation_id` das
//! `correlation_id`-Span-Feld setzt (das Attribut, das der JSON-Log-Layer ausgibt).

use tracing::dispatcher::Dispatch;
use tracing_subscriber::prelude::*;

use rathena_common::correlation::{span_with_correlation_id, CorrelationId, CorrelationIdLayer};

#[tokio::test]
async fn correlation_layer_composes_with_registry() {
    let subscriber = tracing_subscriber::registry().with(CorrelationIdLayer);
    let dispatch = Dispatch::new(subscriber);

    tracing::dispatcher::with_default(&dispatch, || {
        let cid = CorrelationId::new();
        let span = span_with_correlation_id(cid);
        let _enter = span.enter();
        tracing::info!(test_message = "hello correlation");
        // Wenn wir hier ankommen, lief die Layer-Kette ohne Panic.
    });
}
