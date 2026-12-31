//! Exercise the daemon's checked writer through the real CLI response reader.

use std::io::{self, Read};

use proptest::prelude::*;
use weaver_daemon_types::{DaemonMessage, JSONL_RESPONSE_MAX_LINE_BYTES, ResponseRecords};

use super::{
    AppError,
    IoStreams,
    OutputContext,
    OutputSettings,
    ResolvedOutputFormat,
    read_daemon_messages,
    test_read_daemon_messages,
};

/// Simulate a transport that can split any UTF-8 character or escape sequence.
struct Fragmented<'a> {
    /// Remaining wire bytes.
    bytes: &'a [u8],
    /// Longest read the transport will return.
    width: usize,
}

impl Read for Fragmented<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = buf.len().min(self.width);
        self.bytes.read(buf.split_at_mut(n).0)
    }
}

/// Encode an ordered mixture, allowing empty records between complete messages.
fn encode_sequence(items: &[(bool, String, bool)], exit: Option<i32>) -> io::Result<Vec<u8>> {
    let mut wire = Vec::new();
    for (stderr, data, blank) in items {
        if *blank {
            wire.push(b'\n');
        }
        let message = if *stderr {
            DaemonMessage::stderr(data.as_str())
        } else {
            DaemonMessage::stdout(data.as_str())
        };
        ResponseRecords::new(&mut wire).send(&message)?;
    }
    if let Some(status) = exit {
        ResponseRecords::new(&mut wire).send(&DaemonMessage::exit(status))?;
    }
    Ok(wire)
}

proptest! {
    #[test]
    fn response_survives_fragmented_reads(
        items in prop::collection::vec((any::<bool>(), ".{0,32}", any::<bool>()), 0..16),
        exit in proptest::option::of(any::<i32>()),
        width in 1usize..128,
        omit_lf in any::<bool>(),
    ) {
        let mut wire = encode_sequence(&items, exit)?;
        if omit_lf {
            let _last = wire.pop();
        }
        let mut source = Fragmented { bytes: &wire, width };
        let mut stdin = io::empty();
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let mut streams = IoStreams::new(&mut stdin, &mut stdout, &mut stderr, false);
        let context = OutputContext::new("observe", "graph-slice", Vec::new());
        let settings = OutputSettings {format: ResolvedOutputFormat::Json, context: &context};
        let result = read_daemon_messages(&mut source, &mut streams, settings);
        match exit {
            Some(code) => prop_assert_eq!(result?, code),
            None => prop_assert!(matches!(result, Err(AppError::MissingExit))),
        }
        let expected = |is_error| items.iter()
            .filter(|(error, _, _)| *error == is_error)
            .flat_map(|(_, data, _)| data.bytes()).collect::<Vec<_>>();
        prop_assert_eq!(stdout, expected(false));
        prop_assert_eq!(stderr, expected(true));
    }
}

#[rstest::rstest]
#[case("x")]
#[case("\n")]
#[case("\"")]
fn over_limit_preserves_exact_fit_and_refuses_later_success(#[case] unit: &str) {
    let overhead = serde_json::to_vec(&DaemonMessage::stdout(""))
        .expect("encode envelope")
        .len()
        + 1;
    let budget = JSONL_RESPONSE_MAX_LINE_BYTES - overhead;
    let encoded_unit = serde_json::to_string(unit).expect("encode unit").len() - 2;
    let payload = format!(
        "{}{}",
        unit.repeat(budget / encoded_unit),
        "x".repeat(budget % encoded_unit)
    );
    let mut routed = ResponseRecords::buffered();
    routed
        .send(&DaemonMessage::stdout(&payload))
        .expect("exact fit");
    routed
        .send(&DaemonMessage::stdout(format!("{payload}x")))
        .expect("refuse oversized value");
    let mut wire = Vec::new();
    let mut socket = ResponseRecords::new(&mut wire);
    socket.append(&routed).expect("publish routed records");
    socket
        .send(&DaemonMessage::exit(0))
        .expect("suppress later success");
    assert!(
        wire.len() > JSONL_RESPONSE_MAX_LINE_BYTES,
        "aggregate must exceed one record"
    );
    let (result, stdout, stderr) = test_read_daemon_messages(wire);
    assert_eq!(result.expect("failure status"), 1, "refusal is terminal");
    assert_eq!(
        stdout.len(),
        payload.len(),
        "no prefix of the second record"
    );
    assert!(stdout == payload.as_bytes(), "first record remains intact");
    assert_eq!(
        stderr, b"Daemon response record exceeds the byte limit.\n",
        "bounded diagnostic"
    );
}

#[test]
fn oversized_legacy_line_fails_before_empty_line_handling() {
    let (result, stdout, stderr) =
        test_read_daemon_messages(vec![b' '; JSONL_RESPONSE_MAX_LINE_BYTES + 1]);
    assert!(
        matches!(result, Err(AppError::ReadResponse(error)) if error.kind() == io::ErrorKind::InvalidData),
        "reject oversized whitespace"
    );
    assert!(
        stdout.is_empty() && stderr.is_empty(),
        "never forward a rejected record"
    );
}
