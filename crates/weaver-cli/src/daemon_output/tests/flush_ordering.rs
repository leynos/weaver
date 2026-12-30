//! Forwarding-level tests for flush ordering through injected writers.
//!
//! The forwarder flushes standard output before standard error through the
//! writer handles it is given.

use std::{
    cell::RefCell,
    io::{self, Write},
    rc::Rc,
};

use super::{Script, ScriptedReader, exit_line, stream_line};
use crate::{
    HostFacts,
    IoStreams,
    OutputContext,
    daemon_output::{ForwardControls, OutputMode, OutputSettings, forward_response_into_streams},
};

/// Order in which the injected writers were flushed.
type FlushOrder = Rc<RefCell<Vec<&'static str>>>;

/// A writer that records its stream name when flushed.
struct RecordingWriter {
    /// Shared flush order log.
    log: FlushOrder,
    /// Stream name recorded on flush.
    name: &'static str,
}

impl Write for RecordingWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> { Ok(buf.len()) }

    fn flush(&mut self) -> io::Result<()> {
        self.log.borrow_mut().push(self.name);
        Ok(())
    }
}

/// Returns a writer that records its flushes in `log` under `name`.
fn recording_writer(log: &FlushOrder, name: &'static str) -> RecordingWriter {
    RecordingWriter {
        log: Rc::clone(log),
        name,
    }
}

#[test]
fn forwarding_flushes_stdout_before_stderr_through_injected_writers() {
    let log: FlushOrder = Rc::new(RefCell::new(Vec::new()));
    let mut stdout = recording_writer(&log, "stdout");
    let mut stderr = recording_writer(&log, "stderr");
    let mut stdin = io::empty();
    let mut streams = IoStreams::new(
        &mut stdin,
        &mut stdout,
        &mut stderr,
        HostFacts::non_interactive(),
    );
    let context = OutputContext::new("observe", "definitions-get", Vec::new());
    let settings = OutputSettings {
        mode: OutputMode::Json,
        context: &context,
    };
    let mut payload = stream_line("out");
    payload.extend_from_slice(&stream_line("err"));
    payload.extend_from_slice(&exit_line(0));
    let response = forward_response_into_streams(
        &mut ScriptedReader::new([Script::Bytes(payload)]),
        &mut streams,
        settings,
        ForwardControls {
            line_limit: usize::MAX,
            progress: None::<crate::presentation::ProgressWriter<crate::presentation::SystemClock>>,
        },
    );
    match response.status {
        Ok(status) => assert_eq!(status, 0),
        Err(error) => panic!("expected success, got {error:?}"),
    }
    assert_eq!(
        log.borrow().as_slice(),
        ["stdout", "stderr"],
        "both streams flush, standard output first"
    );
}
