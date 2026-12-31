//! Capture the emitted stderr field without installing a global subscriber.

use std::sync::{Arc, Mutex};

use tracing::{
    Event,
    Metadata,
    Subscriber,
    field::{Field, Visit},
    span::{Attributes, Id, Record},
};

#[derive(Clone, Default)]
struct Capture(Arc<Mutex<Vec<String>>>);

impl Visit for Capture {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        if field.name() == "stderr" {
            self.0
                .lock()
                .expect("capture lock")
                .push(format!("{value:?}"));
        }
    }
}

impl Subscriber for Capture {
    fn enabled(&self, _: &Metadata<'_>) -> bool { true }
    fn new_span(&self, _: &Attributes<'_>) -> Id { Id::from_u64(1) }
    fn record(&self, _: &Id, _: &Record<'_>) {}
    fn record_follows_from(&self, _: &Id, _: &Id) {}
    fn event(&self, event: &Event<'_>) { event.record(&mut self.clone()); }
    fn enter(&self, _: &Id) {}
    fn exit(&self, _: &Id) {}
}

#[test]
fn drain_emits_escaped_and_bounded_stderr() -> std::io::Result<()> {
    let captured = Capture::default();
    tracing::subscriber::with_default(captured.clone(), || {
        super::diagnostics::drain("fixture", b"a\n\x1b\xff".as_slice())?;
        super::diagnostics::drain("fixture", vec![b'x'; 8192].as_slice())
    })?;
    let values = captured.0.lock().expect("capture lock");
    assert_eq!(values.len(), 2);
    assert_eq!(values.first().expect("first stderr"), "a\\n\\u{1b}�");
    assert_eq!(values.get(1).expect("bounded stderr"), &"x".repeat(1024));
    Ok(())
}
