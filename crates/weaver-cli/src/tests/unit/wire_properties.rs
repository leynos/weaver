//! Exercise CLI command encoding and output routing against legacy wire records.
//!
//! Independently assembled envelopes check that the adapters preserve the protocol
//! owned by `weaver-daemon-types`, including signed exit codes and stream targets.

use proptest::prelude::*;

use super::{CommandInvocation, CommandRequest, RequestExt, test_read_daemon_messages};

/// Quote scalar data independently of the envelope derives.
fn quote(value: &str) -> serde_json::Result<String> { serde_json::to_string(value) }

proptest! {
    #[test]
    fn cli_requests_match_legacy_frames(
        domain in any::<String>(),
        operation in any::<String>(),
        arguments in prop::collection::vec(any::<String>(), 0..8),
        patch in prop::option::of(any::<String>()),
    ) {
        let patch_field = match &patch {
            Some(data) => format!(",\"patch\":{}", quote(data)?),
            None => String::new(),
        };
        let expected = format!(
            "{{\"command\":{{\"domain\":{},\"operation\":{}}},\"arguments\":{}{patch_field}}}\n",
            quote(&domain)?, quote(&operation)?, serde_json::to_string(&arguments)?
        );
        let invocation = CommandInvocation { domain, operation, arguments };
        let request = match patch {
            Some(data) => CommandRequest::with_patch(invocation, data),
            None => CommandRequest::from(invocation),
        };
        let mut bytes = Vec::new();
        request.write_jsonl(&mut bytes)?;
        prop_assert_eq!(&bytes, expected.as_bytes());
        let decoded = CommandRequest::decode(&bytes)?;
        prop_assert_eq!(decoded.command.domain, request.command.domain);
        prop_assert_eq!(decoded.command.operation, request.command.operation);
        prop_assert_eq!(decoded.arguments, request.arguments);
        prop_assert_eq!(decoded.patch, request.patch);
    }

    #[test]
    fn legacy_streams_reach_the_correct_destination(
        chunks in prop::collection::vec((any::<bool>(), any::<String>()), 0..8),
        status in any::<i32>(),
    ) {
        let mut input = String::new();
        let mut output = String::new();
        let mut errors = String::new();
        for (is_error, data) in chunks {
            let (stream, target) = if is_error {
                ("stderr", &mut errors)
            } else {
                ("stdout", &mut output)
            };
            target.push_str(&data);
            let record = format!(
                "{{\"kind\":\"stream\",\"stream\":\"{stream}\",\"data\":{}}}\n",
                quote(&data)?
            );
            input.push_str(&record);
        }
        let exit = format!("{{\"kind\":\"exit\",\"status\":{status}}}\n");
        input.push_str(&exit);
        let (result, stdout, stderr) = test_read_daemon_messages(input.into_bytes());
        prop_assert_eq!(result?, status);
        prop_assert_eq!(stdout, output.as_bytes());
        prop_assert_eq!(stderr, errors.as_bytes());
    }
}
