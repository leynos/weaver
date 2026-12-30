//! Edge-case tests for collection caps, notices, and the response-line bound.

use super::{
    MAX_RESPONSE_LINE_BYTES,
    Script,
    ScriptedReader,
    TestResponse,
    assert_ok,
    exit_line,
    line_limit,
    renderer,
    run,
    stream_line,
};
use crate::{
    AppError,
    EMPTY_LINE_LIMIT,
    HostFacts,
    OutputContext,
    daemon_output::{
        HeldOutput,
        MAX_COLLECTED_BYTES,
        OutputMode,
        Pushed,
        RenderedDefinitions,
        render_definitions,
    },
    output::messages::Message,
    presentation::ProgressMode,
};

/// Returns a response line carrying `data` on `stream`.
fn stream_line_on(stream: &str, data: &str) -> Vec<u8> {
    let line = serde_json::json!({
        "kind": "stream",
        "stream": stream,
        "data": data,
    });
    format!("{line}\n").into_bytes()
}

#[test]
fn chunks_within_the_collection_cap_accumulate_until_taken() {
    let mut held = HeldOutput::default();

    assert!(matches!(held.push("abc"), Pushed::Held));
    assert!(matches!(held.push("def"), Pushed::Held));
    assert_eq!(held.take().as_deref(), Some("abcdef"));
    assert!(held.take().is_none(), "take returns the held text once");
}

/// Validates the result expected when a chunk crosses the collection cap.
fn crossing_error(result: Pushed<'_>, held_len: usize, chunk: &str) -> Option<String> {
    match result {
        Pushed::Stream {
            held: Some(held),
            chunk: actual,
        } => {
            if held.len() != held_len {
                return Some(format!(
                    "held text length {} does not match {held_len}",
                    held.len()
                ));
            }
            if !held.bytes().all(|byte| byte == b'a') {
                return Some("held text was altered".to_owned());
            }
            if actual != chunk {
                return Some(format!(
                    "overflow chunk {actual:?} does not match {chunk:?}"
                ));
            }
            None
        }
        Pushed::Held => Some("a chunk crossing the cap must not be held".to_owned()),
        Pushed::Stream { held: None, .. } => Some("held text was dropped".to_owned()),
    }
}

#[test]
fn crossing_the_cap_flushes_the_held_text_with_the_overflow_chunk() {
    let mut held = HeldOutput::default();
    let first = "a".repeat(MAX_COLLECTED_BYTES - 1);
    assert!(matches!(held.push(&first), Pushed::Held));
    let result = held.push("bc");

    if let Some(reason) = crossing_error(result, first.len(), "bc") {
        panic!("{reason}");
    }
    assert!(held.take().is_none(), "overflowed text must not be taken");
}

#[test]
fn the_crossing_checker_rejects_dropped_flushes_and_missing_cumulative_checks() {
    assert!(
        crossing_error(
            Pushed::Stream {
                held: None,
                chunk: "bc",
            },
            3,
            "bc"
        )
        .is_some(),
        "dropping the held text must be rejected"
    );
    assert!(
        crossing_error(Pushed::Held, 3, "bc").is_some(),
        "ignoring the cumulative cap must be rejected"
    );
}

#[test]
fn chunks_after_overflow_stream_unchanged_and_are_not_held() {
    let chunk = "a".repeat(MAX_COLLECTED_BYTES + 1);
    let mut held = HeldOutput::default();

    match held.push(&chunk) {
        Pushed::Stream {
            held: None,
            chunk: streamed,
        } => {
            assert_eq!(streamed.len(), chunk.len());
        }
        _ => panic!("a first chunk over the cap must stream unchanged"),
    }
    match held.push("tail") {
        Pushed::Stream {
            held: None,
            chunk: streamed,
        } => assert_eq!(streamed, "tail"),
        _ => panic!("later chunks must stream unchanged"),
    }
    assert!(held.take().is_none());
}

#[test]
fn malformed_definitions_payload_defers_notice_and_returns_neutralized_text() {
    let localizer = crate::localizer::try_build_localizer().expect("embedded catalogue parses");
    let renderer = renderer(&localizer, ProgressMode::None);
    let mut payload = stream_line("not json \u{1b}[2J");
    payload.extend_from_slice(&exit_line(0));

    let (response, stdout, stderr) = run(
        ScriptedReader::new([Script::Bytes(payload)]),
        OutputMode::Definitions(&renderer),
        HostFacts::non_interactive(),
    );

    assert_eq!(assert_ok(response.status), 0);
    assert_eq!(stdout, "", "definitions text is returned in the document");
    assert_eq!(
        stderr, "",
        "reading defers the notice to the delivery boundary"
    );
    let document = response.document.expect("fallback document");
    assert_eq!(document.text, "not json <U+001B>[2J");
    assert_eq!(document.payload_notice, Some(Message::PayloadMalformed));
}

/// A standard-error writer that fails the test on any write attempt.
struct FailOnWrite;

impl std::io::Write for FailOnWrite {
    fn write(&mut self, _buffer: &[u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other(
            "collected_document must not write to standard error",
        ))
    }

    fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
}

#[test]
fn reading_and_rendering_a_malformed_payload_writes_nothing_to_stderr() {
    let localizer = crate::localizer::try_build_localizer().expect("embedded catalogue parses");
    let renderer = renderer(&localizer, ProgressMode::None);
    let mut payload = stream_line("not json \u{1b}[2J");
    payload.extend_from_slice(&exit_line(0));
    let mut reader = ScriptedReader::new([Script::Bytes(payload)]);
    let mut stdin = std::io::empty();
    let mut stdout = Vec::new();
    let mut stderr = FailOnWrite;
    let mut streams = crate::IoStreams::new(
        &mut stdin,
        &mut stdout,
        &mut stderr,
        HostFacts::non_interactive(),
    );
    let context = OutputContext::new("observe", "definitions-get", Vec::new());
    let settings = crate::daemon_output::OutputSettings {
        mode: OutputMode::Definitions(&renderer),
        context: &context,
    };
    let response = crate::daemon_output::forward_response_into_streams(
        &mut reader,
        &mut streams,
        settings,
        crate::daemon_output::ForwardControls {
            line_limit: line_limit(OutputMode::Definitions(&renderer)),
            progress: None::<crate::presentation::ProgressWriter<crate::presentation::SystemClock>>,
        },
    );
    assert_eq!(assert_ok(response.status), 0);
    let document =
        crate::daemon_output::collected_document(settings, response.payload, response.rows)
            .expect("fallback document");
    assert_eq!(document.payload_notice, Some(Message::PayloadMalformed));
}

/// Builds a successful response whose stdout line exceeds the 64 MiB cap.
///
/// Trailing whitespace pads the JSON line without enlarging the payload, so a
/// test can cross the reader cap without neutralizing megabytes of text.
fn oversized_stdout_response() -> Vec<u8> {
    let mut line = serde_json::json!({
        "kind": "stream",
        "stream": "stdout",
        "data": "ok",
    })
    .to_string();
    line.push_str(&" ".repeat(MAX_RESPONSE_LINE_BYTES));
    let mut payload = line.into_bytes();
    payload.push(b'\n');
    payload.extend_from_slice(&exit_line(0));
    payload
}

/// Runs the oversized response in `mode` and returns its streams.
fn run_oversized(mode: OutputMode<'_>) -> (TestResponse, String, String) {
    let payload = oversized_stdout_response();
    run(
        ScriptedReader::new([Script::Bytes(payload)]),
        mode,
        HostFacts::non_interactive(),
    )
}

#[test]
fn machine_output_accepts_a_line_above_the_human_response_cap() {
    let (response, stdout, _stderr) = run_oversized(OutputMode::Json);

    assert_eq!(assert_ok(response.status), 0);
    assert_eq!(
        stdout, "ok",
        "machine output must pass the payload unchanged"
    );
}

#[test]
fn other_human_modes_accept_a_line_above_the_definitions_cap() {
    let (response, stdout, _stderr) = run_oversized(OutputMode::Human);

    assert_eq!(assert_ok(response.status), 0);
    assert_eq!(stdout, "ok", "other human output must remain unbounded");
}

#[test]
fn human_definitions_reject_a_line_above_the_cap() {
    let localizer = crate::localizer::try_build_localizer().expect("embedded catalogue parses");
    let renderer = renderer(&localizer, ProgressMode::None);

    let (response, stdout, _stderr) = run_oversized(OutputMode::Definitions(&renderer));

    assert!(
        matches!(response.status, Err(AppError::ReadResponse(_))),
        "human definitions must reject a line above the cap"
    );
    assert_eq!(
        stdout, "",
        "definitions text must not stream before delivery"
    );
    assert!(response.document.is_none());
}

#[test]
fn stderr_chunks_preserve_columns_zero_runs_and_crlf_state() {
    let marks = "\u{0301}".repeat(4);
    let chunks = ["a", "\tb", marks.as_str(), "\u{0301}", "\r", "\nb\r"];
    let mut payload = Vec::new();
    for chunk in chunks {
        payload.extend_from_slice(&stream_line_on("stderr", chunk));
    }
    payload.extend_from_slice(&exit_line(0));

    let (response, stdout, stderr) = run(
        ScriptedReader::new([Script::Bytes(payload)]),
        OutputMode::Human,
        HostFacts::non_interactive(),
    );

    assert_eq!(assert_ok(response.status), 0);
    assert_eq!(stdout, "");
    let expected = format!("a   b{marks}<U+0301>\nb<U+000D>");
    assert_eq!(stderr, expected);
}

#[test]
fn pending_stderr_carriage_return_flushes_before_empty_line_warning() {
    let mut payload = stream_line_on("stderr", "diag\r");
    payload.extend(std::iter::repeat_n(b'\n', EMPTY_LINE_LIMIT));

    let (response, stdout, stderr) = run(
        ScriptedReader::new([Script::Bytes(payload)]),
        OutputMode::Human,
        HostFacts::non_interactive(),
    );

    assert!(
        matches!(response.status, Err(AppError::MissingExit)),
        "the empty-line limit ends the response stream"
    );
    assert_eq!(stdout, "", "no stdout was produced");
    assert_eq!(
        stderr,
        format!(
            concat!(
                "diag<U+000D>Warning: received {} consecutive empty lines ",
                "from daemon; aborting.\n"
            ),
            EMPTY_LINE_LIMIT
        ),
        "the pending escape must precede the warning"
    );
}

#[test]
fn human_stdout_fallback_chunks_preserve_neutralization_state() {
    let mut payload = Vec::new();
    for chunk in ["a", "\tb", "\r", "\nc"] {
        payload.extend_from_slice(&stream_line(chunk));
    }
    payload.extend_from_slice(&exit_line(0));

    let (response, stdout, stderr) = run(
        ScriptedReader::new([Script::Bytes(payload)]),
        OutputMode::Human,
        HostFacts::non_interactive(),
    );

    assert_eq!(assert_ok(response.status), 0);
    assert_eq!(stdout, "a   b\nc");
    assert_eq!(stderr, "");
}

#[test]
fn definitions_overflow_streams_held_text_and_preserves_chunk_state() {
    let localizer = crate::localizer::try_build_localizer().expect("embedded catalogue parses");
    let renderer = renderer(&localizer, ProgressMode::None);
    let held_len = MAX_COLLECTED_BYTES - 1;
    let held = "a".repeat(held_len);
    let marks = "\u{0301}".repeat(4);
    let mut payload = Vec::new();
    payload.extend_from_slice(&stream_line(&held));
    payload.extend_from_slice(&stream_line(&format!("\t{marks}")));
    payload.extend_from_slice(&stream_line("\u{0301}b\r"));
    payload.extend_from_slice(&stream_line("\nc"));
    payload.extend_from_slice(&exit_line(0));

    let (response, stdout, stderr) = run(
        ScriptedReader::new([Script::Bytes(payload)]),
        OutputMode::Definitions(&renderer),
        HostFacts::non_interactive(),
    );

    assert_eq!(assert_ok(response.status), 0);
    assert_eq!(stderr, "");
    assert!(
        response.document.is_none(),
        "overflowed output must stream instead of producing a document"
    );
    let suffix = format!(" {marks}<U+0301>b\nc");
    assert_eq!(stdout.len(), held_len + suffix.len());
    assert!(stdout.bytes().take(held_len).all(|byte| byte == b'a'));
    assert!(stdout.ends_with(&suffix));
}

#[test]
fn malformed_definitions_render_returns_a_fallback_without_side_effects() {
    let localizer = crate::localizer::try_build_localizer().expect("embedded catalogue parses");
    let renderer = renderer(&localizer, ProgressMode::None);
    let context = OutputContext::new("observe", "definitions-get", Vec::new());

    match render_definitions(&context, &renderer, "not json \u{1b}[2J") {
        RenderedDefinitions::Fallback(text) => assert_eq!(text, "not json <U+001B>[2J"),
        RenderedDefinitions::Structured(_) => panic!("malformed payload must fall back"),
    }
}
