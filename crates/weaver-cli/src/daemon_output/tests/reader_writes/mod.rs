//! Reader-level tests proving the daemon response reader has no output handles.
//!
//! [`ResponseReader`] emits events only; it never touches standard output or
//! standard error.

use super::{Script, ScriptedReader, exit_line, stream_line};
use crate::daemon_output::response::{ResponseEvent, ResponseReader};

#[test]
fn reader_emits_events_without_any_output_handle() {
    let mut payload = stream_line("hello");
    payload.extend_from_slice(&exit_line(3));
    let mut reader = ResponseReader::new(ScriptedReader::new([Script::Bytes(payload)]), usize::MAX);
    reader
        .wait_for_first_byte(|| Ok(()))
        .expect("first byte wait succeeds");
    match reader.next_event() {
        Ok(ResponseEvent::Stream { data, .. }) => assert_eq!(data, "hello"),
        Ok(other) => panic!("expected a stream event, got {other:?}"),
        Err(error) => panic!("expected a stream event, got {error:?}"),
    }
    match reader.next_event() {
        Ok(ResponseEvent::Exit { status }) => assert_eq!(status, 3),
        Ok(other) => panic!("expected an exit event, got {other:?}"),
        Err(error) => panic!("expected an exit event, got {error:?}"),
    }
    assert!(
        matches!(reader.next_event(), Ok(ResponseEvent::End)),
        "the reader reports the end of the stream"
    );
}
