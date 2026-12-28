//! Unit tests for reading daemon JSON Lines responses.
//!
//! Exercises missing exit messages, the empty-line warning, and malformed JSON
//! through the response-reading entry point.

use std::io::Cursor;

use super::decode_utf8;
use crate::{
    AppError,
    EMPTY_LINE_LIMIT,
    HostFacts,
    IoStreams,
    OutputContext,
    OutputMode,
    OutputSettings,
    read_daemon_messages,
};

fn test_read_daemon_messages(input: Vec<u8>) -> (Result<i32, AppError>, Vec<u8>, Vec<u8>) {
    let mut cursor = Cursor::new(input);
    let mut stdin = Cursor::new(Vec::new());
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let mut io = IoStreams::new(
        &mut stdin,
        &mut stdout,
        &mut stderr,
        HostFacts::non_interactive(),
    );
    let context = OutputContext::new("observe", "get-definition", Vec::new());
    let response = read_daemon_messages(
        &mut cursor,
        &mut io,
        OutputSettings {
            mode: OutputMode::Json,
            context: &context,
        },
        usize::MAX,
    );
    (response.status, stdout, stderr)
}

#[test]
fn read_daemon_messages_errors_without_exit() {
    let input = b"{\"kind\":\"stream\",\"stream\":\"stdout\",\"data\":\"hi\"}\n".to_vec();
    let (error, stdout, _stderr) = test_read_daemon_messages(input);
    let missing_exit = error.expect_err("expected missing-exit error");
    assert!(matches!(missing_exit, AppError::MissingExit));
    let stdout_text = decode_utf8(stdout, "stdout").expect("decode stdout");
    assert_eq!(stdout_text, "hi");
}

#[test]
fn read_daemon_messages_warns_after_empty_lines() {
    let mut payload = Vec::new();
    for _ in 0..EMPTY_LINE_LIMIT {
        payload.extend_from_slice(b"\n");
    }
    let (error, _stdout, stderr) = test_read_daemon_messages(payload);
    let missing_exit = error.expect_err("expected missing-exit error");
    assert!(matches!(missing_exit, AppError::MissingExit));
    let warning = decode_utf8(stderr, "stderr").expect("decode stderr");
    assert!(warning.contains("Warning: received"));
}

#[test]
fn read_daemon_messages_fails_on_malformed_json() {
    let (error, _stdout, _stderr) = test_read_daemon_messages(Vec::from("this is not json\n"));
    let parse_error = error.expect_err("expected parse-message error");
    assert!(matches!(parse_error, AppError::ParseMessage(_)));
}
