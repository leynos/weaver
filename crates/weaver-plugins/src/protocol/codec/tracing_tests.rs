//! Capture refusal events without installing a process-global subscriber.
//!
//! The local collector checks byte accounting and rejects payload disclosure.

use std::{
    fmt,
    sync::{Arc, Mutex},
};

use tracing::{
    Event,
    Metadata,
    Subscriber,
    field::{Field, Visit},
    span::{Attributes, Id, Record},
};

use super::{PluginRequest, REQUEST_LIMIT, RESPONSE_LIMIT, encode_request, read_response};

/// Recorded structured fields for one tracing event.
type EventFields = Vec<(String, String)>;

/// A local subscriber retaining only matching events.
#[derive(Clone, Default)]
struct Capture(Arc<Mutex<Vec<EventFields>>>);

impl Visit for Fields {
    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        self.0.push((field.name().into(), format!("{value:?}")));
    }
}

/// Collect event values using their tracing representation.
#[derive(Default)]
struct Fields(EventFields);

impl Subscriber for Capture {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.target() == "weaver_plugins::process"
    }
    fn new_span(&self, _: &Attributes<'_>) -> Id { Id::from_u64(1) }
    fn record(&self, _: &Id, _: &Record<'_>) {}
    fn record_follows_from(&self, _: &Id, _: &Id) {}
    fn event(&self, event: &Event<'_>) {
        let mut fields = Fields::default();
        event.record(&mut fields);
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(fields.0);
    }
    fn enter(&self, _: &Id) {}
    fn exit(&self, _: &Id) {}
}

#[test]
fn refusals_report_bounds_without_payload() {
    let capture = Capture::default();
    tracing::subscriber::with_default(capture.clone(), || {
        let request = PluginRequest::new(
            "rename",
            vec![crate::protocol::FilePayload::new(
                "input.py".into(),
                "private_payload".repeat(REQUEST_LIMIT / 8),
            )],
        );
        assert!(encode_request("test", &request).is_err());
        let response = vec![b'x'; RESPONSE_LIMIT + 1];
        assert!(read_response("test", &mut response.as_slice()).is_err());
    });
    let events = capture.0.lock().expect("collector lock");
    assert_eq!(events.len(), 2, "one event for each refusal");
    for (event, direction, limit) in events.iter().zip(["request", "response"]).map(|(e, d)| {
        (
            e,
            d,
            if d == "request" {
                REQUEST_LIMIT
            } else {
                RESPONSE_LIMIT
            },
        )
    }) {
        assert!(
            event
                .iter()
                .any(|(key, value)| key == "direction" && value == &format!("{direction:?}"))
        );
        assert!(
            event
                .iter()
                .any(|(key, value)| key == "limit_bytes" && value == &limit.to_string())
        );
        assert!(event.iter().any(|(key, _)| key == "record_bytes"));
        assert!(!format!("{event:?}").contains("private_payload"));
    }
}
