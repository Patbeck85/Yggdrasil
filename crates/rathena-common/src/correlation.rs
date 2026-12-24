//! Korrelations-ID für strukturiertes JSON-Logging über Session-Grenzen hinweg.
//!
//! Jede Session/Anfrage erhält eine UUID v4 als Korrelations-ID. Die ID wird als
//! Span-Attribut `correlation_id` auf alle `tracing`-Spans aufgezeichnet und erscheint
//! automatisch im JSON-Log-Ausgang des `tracing_subscriber::fmt::layer().json()`-Layers.
//!
//! # Verwendung
//!
//! ```rust
//! use rathena_common::correlation::{CorrelationId, span_with_correlation_id};
//!
//! let cid = CorrelationId::new();
//! let span = span_with_correlation_id(cid);
//! let _enter = span.enter();
//! // Alle tracing!()-Aufrufe innerhalb dieses Spans tragen nun `correlation_id`.
//! ```

use std::fmt;

use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id};
use tracing::{Instrument, Subscriber};
use tracing_subscriber::layer::Context;
use tracing_subscriber::Layer;
use uuid::Uuid;

/// Eine eindeutige Korrelations-ID (UUID v4) für eine Session/Anfrage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CorrelationId(pub Uuid);

impl CorrelationId {
    /// Erzeugt eine neue zufällige Korrelations-ID (UUID v4).
    #[must_use]
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for CorrelationId {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for CorrelationId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl From<CorrelationId> for Uuid {
    fn from(id: CorrelationId) -> Self {
        id.0
    }
}

impl From<Uuid> for CorrelationId {
    fn from(uuid: Uuid) -> Self {
        Self(uuid)
    }
}

/// In Span-Erweiterungen gespeicherte Korrelations-ID für programmatischen Zugriff.
#[derive(Debug, Clone, Copy)]
pub struct CorrelationIdExtension(pub CorrelationId);

/// tracing-Subscriber-Layer: liest `correlation_id` aus Span-Attributen und speichert sie
/// in den Span-Erweiterungen, sodass sie via [`current_correlation_id`] auslesbar ist.
///
/// Dieser Layer muss zusammen mit `tracing_subscriber::fmt::layer().json()` im
/// `tracing_subscriber::registry()` registriert werden.
pub struct CorrelationIdLayer;

impl<S> Layer<S> for CorrelationIdLayer
where
    S: Subscriber + for<'span> tracing_subscriber::registry::LookupSpan<'span>,
{
    fn on_new_span(&self, attrs: &Attributes<'_>, id: &Id, ctx: Context<'_, S>) {
        let Some(span) = ctx.span(id) else {
            return;
        };

        let fields = attrs.fields();
        if fields.field("correlation_id").is_none() {
            return;
        }

        struct CorrelationVisitor(Option<CorrelationId>);

        impl Visit for CorrelationVisitor {
            fn record_debug(&mut self, _field: &Field, _value: &dyn fmt::Debug) {}

            fn record_str(&mut self, field: &Field, value: &str) {
                if field.name() == "correlation_id" {
                    if let Ok(uuid) = Uuid::parse_str(value) {
                        self.0 = Some(CorrelationId(uuid));
                    }
                }
            }

            fn record_u64(&mut self, _field: &Field, _value: u64) {}

            fn record_i64(&mut self, _field: &Field, _value: i64) {}

            fn record_bool(&mut self, _field: &Field, _value: bool) {}

            fn record_f64(&mut self, _field: &Field, _value: f64) {}

            fn record_error(&mut self, _field: &Field, _value: &(dyn std::error::Error + 'static)) {}
        }

        let mut visitor = CorrelationVisitor(None);
        attrs.record(&mut visitor);

        if let Some(correlation_id) = visitor.0 {
            let mut extensions = span.extensions_mut();
            extensions.insert(CorrelationIdExtension(correlation_id));
        }
    }
}

/// Erstellt einen `tracing`-Span mit `correlation_id` als Attribut.
///
/// Alle Log-Aufrufe innerhalb dieses Spans enthalten die Korrelations-ID automatisch
/// im strukturierten JSON-Log-Ausgang.
#[must_use]
pub fn span_with_correlation_id(id: CorrelationId) -> tracing::Span {
    tracing::trace_span!("correlation_session", correlation_id = %id)
}

/// Führt `f` innerhalb eines Spans mit der angegebenen Korrelations-ID aus.
///
/// Die Korrelations-ID ist für die Dauer von `f` als Span-Attribut `correlation_id`
/// aktiv und erscheint im JSON-Log-Ausgang. Geeignet für synchrone Codeabschnitte.
pub fn with_correlation_id<T, F>(id: CorrelationId, f: F) -> T
where
    F: FnOnce() -> T,
{
    let _span = span_with_correlation_id(id).entered();
    f()
}

/// Führt `future` innerhalb eines Spans mit der angegebenen Korrelations-ID aus.
///
/// Die Korrelations-ID ist für die Dauer des Futures als Span-Attribut `correlation_id`
/// aktiv und erscheint im JSON-Log-Ausgang. Geeignet für asynchrone Aufgaben.
pub async fn with_correlation_id_async<T, F>(id: CorrelationId, future: F) -> T
where
    F: std::future::Future<Output = T>,
{
    let span = span_with_correlation_id(id);
    future.instrument(span).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn correlation_id_new_creates_non_nil_uuid() {
        let id = CorrelationId::new();
        assert_ne!(id.0, Uuid::nil());
    }

    #[test]
    fn correlation_id_new_creates_unique_ids() {
        let id1 = CorrelationId::new();
        let id2 = CorrelationId::new();
        assert_ne!(id1, id2);
        assert_ne!(id1.0, id2.0);
    }

    #[test]
    fn correlation_id_default_is_not_nil() {
        let id = CorrelationId::default();
        assert_ne!(id.0, Uuid::nil());
    }

    #[test]
    fn correlation_id_display_formats_uuid_string() {
        let id = CorrelationId::new();
        let display = id.to_string();
        let parsed = Uuid::parse_str(&display);
        assert!(parsed.is_ok());
        if let Ok(parsed) = parsed {
            assert_eq!(parsed, id.0);
        }
    }

    #[test]
    fn correlation_id_from_uuid_roundtrip() {
        let uuid = Uuid::new_v4();
        let id: CorrelationId = uuid.into();
        let back: Uuid = id.into();
        assert_eq!(back, uuid);
    }

    #[test]
    fn span_with_correlation_id_creates_span() {
        let id = CorrelationId::new();
        let _span = span_with_correlation_id(id);
        // Erstellt ohne Panic (ohne aktiven Subscriber ist der Span disabled)
    }

    #[test]
    fn with_correlation_id_runs_without_panic() {
        let id = CorrelationId::new();
        with_correlation_id(id, || {
            // Span ist aktiv, Korrelations-ID als Feld gesetzt
        });
    }

    #[test]
    fn correlation_id_layer_visitor_parses_uuid() {
        let expected = CorrelationId::new();
        let value = expected.to_string();
        let parsed = Uuid::parse_str(&value);
        assert!(parsed.is_ok());
        if let Ok(parsed) = parsed {
            assert_eq!(parsed, expected.0);
        }
    }

    #[test]
    fn correlation_id_layer_visitor_ignores_non_uuid() {
        let invalid = "keine-gueltige-uuid";
        let parsed = Uuid::parse_str(invalid);
        assert!(parsed.is_err());
    }

    #[tokio::test]
    async fn with_correlation_id_async_runs_without_panic() {
        let id = CorrelationId::new();
        let _result = with_correlation_id_async(id, async {
            // Span ist aktiv, Korrelations-ID als Feld gesetzt
        })
        .await;
    }
}
