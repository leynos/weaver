//! Edge-case tests for collection caps, notices, and the response-line bound.

use super::{
    super::response::MAX_RESPONSE_LINE_BYTES,
    Script,
    ScriptedReader,
    assert_ok,
    exit_line,
    renderer,
    run,
    stream_line,
};
use crate::{
    AppError,
    HostFacts,
    daemon_output::{HeldOutput, MAX_COLLECTED_BYTES, OutputMode},
    presentation::ProgressMode,
};

#[test]
fn a_first_chunk_over_the_collection_cap_streams_without_holding() {
    let chunk = "a".repeat(MAX_COLLECTED_BYTES + 1);
    let mut held = HeldOutput::default();

    let flushed = held.push(&chunk);

    assert_eq!(flushed.as_deref().map(str::len), Some(chunk.len()));
    assert!(held.take().is_none());
}

#[test]
fn malformed_definitions_payload_writes_notice_and_neutralized_text() {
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
        stderr,
        "Could not parse the definitions payload; showing its neutralized text.\n"
    );
    let document = response.document.expect("fallback document");
    assert_eq!(document.text, "not json <U+001B>[2J");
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

#[test]
fn machine_output_accepts_a_line_above_the_human_response_cap() {
    let payload = oversized_stdout_response();
    let (response, stdout, _stderr) = run(
        ScriptedReader::new([Script::Bytes(payload)]),
        OutputMode::Json,
        HostFacts::non_interactive(),
    );

    assert_eq!(assert_ok(response.status), 0);
    assert_eq!(
        stdout, "ok",
        "machine output must pass the payload unchanged"
    );
}

#[test]
fn other_human_modes_accept_a_line_above_the_definitions_cap() {
    let payload = oversized_stdout_response();
    let (response, stdout, _stderr) = run(
        ScriptedReader::new([Script::Bytes(payload)]),
        OutputMode::Human,
        HostFacts::non_interactive(),
    );

    assert_eq!(assert_ok(response.status), 0);
    assert_eq!(stdout, "ok", "other human output must remain unbounded");
}

#[test]
fn human_definitions_reject_a_line_above_the_cap() {
    let localizer = crate::localizer::try_build_localizer().expect("embedded catalogue parses");
    let renderer = renderer(&localizer, ProgressMode::None);
    let payload = oversized_stdout_response();

    let (response, stdout, _stderr) = run(
        ScriptedReader::new([Script::Bytes(payload)]),
        OutputMode::Definitions(&renderer),
        HostFacts::non_interactive(),
    );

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
