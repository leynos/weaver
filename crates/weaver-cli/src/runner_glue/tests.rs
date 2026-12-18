//! Tests for daemon request construction helpers.

use std::io::Cursor;

use proptest::prelude::*;

use super::{MAX_PATCH_BYTES, build_request};
use crate::{AppError, CommandInvocation, CommandRequest, cli::HumanRenderArgs};

enum ExpectedPatchRequest {
    Ok,
    MissingPatchInput,
    Oversized,
}

fn observe_status_invocation() -> CommandInvocation {
    CommandInvocation {
        domain: "observe".to_owned(),
        operation: "status".to_owned(),
        arguments: Vec::new(),
        render: HumanRenderArgs::default(),
    }
}

fn observe_status_invocation_with_argument(argument: String) -> CommandInvocation {
    CommandInvocation {
        arguments: vec![argument],
        ..observe_status_invocation()
    }
}

fn apply_patch_invocation() -> CommandInvocation {
    CommandInvocation {
        domain: "act".to_owned(),
        operation: "apply-patch".to_owned(),
        arguments: Vec::new(),
        render: HumanRenderArgs::default(),
    }
}

/// Returns the number of payload bytes needed to reach a serialised JSON Lines
/// line length of exactly `len` bytes, using `template` to measure the fixed
/// envelope overhead.
///
/// Panics if `len` does not exceed the envelope length, which would make the
/// requested line length impossible to achieve.
fn payload_size_for_jsonl_len(len: usize, template: &CommandRequest) -> usize {
    let envelope_len = request_jsonl_len(template);
    assert!(
        len > envelope_len,
        "requested JSONL line length {len} must exceed envelope length {envelope_len}"
    );
    len - envelope_len
}

fn patch_with_jsonl_len(len: usize) -> Vec<u8> {
    let n = payload_size_for_jsonl_len(
        len,
        &CommandRequest::with_patch(apply_patch_invocation(), String::new()),
    );
    vec![b'a'; n]
}

fn argument_with_jsonl_len(len: usize) -> String {
    let n = payload_size_for_jsonl_len(
        len,
        &CommandRequest::from(observe_status_invocation_with_argument(String::new())),
    );
    "a".repeat(n)
}

fn request_jsonl_len(request: &CommandRequest) -> usize {
    match serde_json::to_vec(request) {
        Ok(bytes) => bytes.len() + 1,
        Err(error) => panic!("request must serialise: {error}"),
    }
}

/// Returns [`MAX_PATCH_BYTES`] as a `usize` for buffer sizing.
fn max_patch_bytes_usize() -> usize {
    usize::try_from(MAX_PATCH_BYTES).expect("patch size limit must fit in usize")
}

#[test]
fn non_patch_invocation_does_not_read_stdin() {
    let mut stdin = Cursor::new(b"should not be read".to_vec());
    let result = build_request(observe_status_invocation(), &mut stdin);
    assert!(result.is_ok());
    assert_eq!(
        stdin.position(),
        0,
        "non-patch requests must not read stdin"
    );
}

#[test]
fn non_patch_invocation_rejects_oversized_jsonl_request() {
    let invocation = observe_status_invocation_with_argument(argument_with_jsonl_len(
        max_patch_bytes_usize() + 1,
    ));
    let mut stdin = Cursor::new(b"should not be read".to_vec());
    let result = build_request(invocation, &mut stdin);

    assert!(matches!(result, Err(AppError::RequestTooLarge { .. })));
}

#[rstest::rstest]
#[case::reads_patch_from_stdin(
    b"--- a/foo\n+++ b/foo\n@@ -1 +1 @@\n-old\n+new\n".to_vec(),
    ExpectedPatchRequest::Ok
)]
#[case::returns_error_for_empty_stdin(
    b"   \n".to_vec(),
    ExpectedPatchRequest::MissingPatchInput
)]
#[case::accepts_request_at_jsonl_size_limit(
    patch_with_jsonl_len(max_patch_bytes_usize()),
    ExpectedPatchRequest::Ok
)]
#[case::returns_error_for_oversized_jsonl_request(
    patch_with_jsonl_len(max_patch_bytes_usize() + 1),
    ExpectedPatchRequest::Oversized
)]
fn apply_patch_stdin_cases(#[case] input: Vec<u8>, #[case] expected: ExpectedPatchRequest) {
    let expected_patch = String::from_utf8(input.clone()).expect("patch input is UTF-8");
    let mut stdin = Cursor::new(input);
    let result = build_request(apply_patch_invocation(), &mut stdin);

    match expected {
        ExpectedPatchRequest::Ok => {
            let request = result.expect("patch input should build a request");
            assert_eq!(request.patch.as_deref(), Some(expected_patch.as_str()));
            assert!(request_jsonl_len(&request) <= max_patch_bytes_usize());
        }
        ExpectedPatchRequest::MissingPatchInput => {
            assert!(matches!(result, Err(AppError::MissingPatchInput)));
        }
        ExpectedPatchRequest::Oversized => {
            assert!(matches!(result, Err(AppError::RequestTooLarge { .. })));
        }
    }
}

proptest! {
    #[test]
    fn patch_at_or_below_limit_returns_only_expected_outcomes(
        size in 1usize..=max_patch_bytes_usize()
    ) {
        let mut stdin = Cursor::new(vec![b'x'; size]);
        let result = build_request(apply_patch_invocation(), &mut stdin);

        prop_assert!(
            result.is_ok() || matches!(result, Err(AppError::RequestTooLarge { .. })),
            "build_request must return Ok or RequestTooLarge, not another error variant"
        );
    }

    #[test]
    fn jsonl_limit_is_consistently_enforced_for_non_patch(
        len in (weaver_daemon_types::JSONL_REQUEST_MAX_LINE_BYTES + 1)
            ..=(weaver_daemon_types::JSONL_REQUEST_MAX_LINE_BYTES + 4096)
    ) {
        let invocation = observe_status_invocation_with_argument(
            argument_with_jsonl_len(len),
        );
        let mut stdin = Cursor::new(Vec::new());
        let result = build_request(invocation, &mut stdin);

        prop_assert!(
            matches!(result, Err(AppError::RequestTooLarge { .. })),
            "requests over the JSONL limit must always be rejected"
        );
    }
}
