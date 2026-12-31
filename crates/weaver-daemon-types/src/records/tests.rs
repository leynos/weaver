//! Check terminal response publication and refusal transport failures.
//!
//! Verify that the shared writer suppresses all output after a terminal record
//! and preserves transport errors while sending a size refusal.

use std::io::{self, Write};

use super::*;

#[test]
fn terminal_output_ignores_send_and_append() {
    let mut staged = ResponseRecords::buffered();
    staged.send(&DaemonMessage::stdout("later")).expect("stage");
    let mut bytes = Vec::new();
    let mut output = ResponseRecords::new(&mut bytes);
    output.send(&DaemonMessage::exit(7)).expect("exit");
    output
        .send(&DaemonMessage::stdout("ignored"))
        .expect("ignore send");
    output.append(&staged).expect("ignore append");
    assert_eq!(bytes, b"{\"kind\":\"exit\",\"status\":7}\n");
}

/// Refuse writes to verify error propagation from the bounded diagnostic.
struct BrokenSink;
impl Write for BrokenSink {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::Error::new(io::ErrorKind::BrokenPipe, "closed peer"))
    }
    fn flush(&mut self) -> io::Result<()> { Ok(()) }
}

#[test]
fn refusal_propagates_transport_failure_and_stays_terminal() {
    let mut output = ResponseRecords::new(BrokenSink);
    let payload = DaemonMessage::stdout("x".repeat(JSONL_RESPONSE_MAX_LINE_BYTES));
    let error = output.send(&payload).expect_err("closed peer");
    assert_eq!(error.kind(), io::ErrorKind::BrokenPipe);
    assert!(
        output
            .refused_size()
            .is_some_and(|size| size > JSONL_RESPONSE_MAX_LINE_BYTES)
    );
    output
        .send(&DaemonMessage::exit(0))
        .expect("terminal failure suppresses success");
}
