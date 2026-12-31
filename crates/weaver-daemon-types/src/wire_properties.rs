//! Check shared decoding against generated malformed values and record boundaries.
//!
//! Exercise both public envelopes and the private decoder's path limit using
//! independently assembled JSON, without relying on envelope serialization.

use std::collections::BTreeMap;

use proptest::prelude::*;

use super::{CommandRequest, DaemonMessage, decode_record};

proptest! {
    #[test]
    fn malformed_payload_values_are_redacted(
        secret in "private_[a-zA-Z]{16,80}",
        index in 0_usize..64,
        patch_is_invalid in any::<bool>(),
    ) {
        let quoted = serde_json::to_string(&secret)?;
        let (patch, arguments, expected_path) = if patch_is_invalid {
            (format!("[{quoted}]"), "[]".to_owned(), "patch".to_owned())
        } else {
            let mut values = vec!["\"ok\""; index];
            let invalid = format!("{{\"private\":{quoted}}}");
            values.push(&invalid);
            (quoted.clone(), format!("[{}]", values.join(",")), format!("arguments[{index}]"))
        };
        let record = format!(
            "{{\"command\":{{\"domain\":\"act\",\"operation\":\"edit\"}},\"patch\":{patch},\"arguments\":{arguments}}}"
        );
        let error = CommandRequest::decode(record.as_bytes()).expect_err("invalid payload type");
        let text = error.to_string();
        prop_assert!(!text.contains(&secret), "payload exposed in {:?}", text);
        prop_assert!(text.contains(&expected_path), "field missing from {:?}", text);
        prop_assert!(error.line() > 0 && error.column() > 0);
    }

    #[test]
    fn decoder_paths_are_bounded_without_exposing_values(
        key in "[a-z]{1,200}",
        secret in "private_[A-Z]{16,80}",
    ) {
        let record = format!("{{{}:{}}}", serde_json::to_string(&key)?, serde_json::to_string(&secret)?);
        let error = decode_record::<BTreeMap<String, bool>>(record.as_bytes())
            .expect_err("string is not a Boolean");
        let text = error.to_string();
        let path = text.strip_prefix("invalid daemon record at ")
            .expect("diagnostic prefix").split(" at line ").next().expect("field path");
        prop_assert!(path.chars().count() <= 80, "unbounded path {:?}", path);
        prop_assert!(!text.contains(&secret), "payload exposed in {:?}", text);
    }

    #[test]
    fn both_envelopes_reject_non_whitespace_suffixes(
        whitespace in "[ \\t\\r\\n]{0,16}",
        first in any::<u8>().prop_filter("non JSON whitespace", |byte| !b" \t\r\n".contains(byte)),
        rest in prop::collection::vec(any::<u8>(), 0..64),
    ) {
        for prefix in [
            br#"{"command":{"domain":"act","operation":"edit"}}"#.as_slice(),
            br#"{"kind":"exit","status":0}"#.as_slice(),
        ] {
            let mut record = prefix.to_vec();
            record.extend_from_slice(whitespace.as_bytes());
            // JSON whitespace is valid after a complete record.
            if prefix.starts_with(b"{\"command\"") {
                prop_assert!(CommandRequest::decode(&record).is_ok());
                record.push(first);
                record.extend_from_slice(&rest);
                prop_assert!(CommandRequest::decode(&record).is_err());
            } else {
                prop_assert!(DaemonMessage::decode(&record).is_ok());
                record.push(first);
                record.extend_from_slice(&rest);
                prop_assert!(DaemonMessage::decode(&record).is_err());
            }
        }
    }
}
