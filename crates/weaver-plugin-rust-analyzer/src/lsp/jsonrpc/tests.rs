//! Deadline coverage for the rust-analyzer JSON-RPC reader.

use std::{sync::mpsc, time::Duration};

use super::read_response_for_id_with_deadline;
use crate::RustAnalyzerAdapterError;

/// An inbound frame that never completes times out instead of blocking the
/// adapter's request loop indefinitely.
#[test]
fn incomplete_message_times_out() {
    let (_sender, reader) = mpsc::channel();
    let mut writer = Vec::new();

    let result = read_response_for_id_with_deadline(&reader, &mut writer, 17, Duration::ZERO);

    assert!(matches!(
        result,
        Err(RustAnalyzerAdapterError::ResponseTimeout { .. })
    ));
}

proptest::proptest! {
    #[test]
    fn plugin_round_trips_utf8(payload in proptest::prelude::any::<String>(), capacity in 1usize..48) {
        let mut wire = Vec::new();
        super::write_lsp_message(&mut wire, &payload)?;
        let mut reader = std::io::BufReader::with_capacity(capacity, wire.as_slice());
        proptest::prop_assert_eq!(super::read_lsp_message(&mut reader)?, payload);
    }
}

#[test]
fn invalid_utf8_is_plugin_output_failure() {
    let mut wire = &b"Content-Length: 1\r\n\r\n\xff"[..];
    assert!(
        matches!(
            super::read_lsp_message(&mut wire),
            Err(RustAnalyzerAdapterError::InvalidOutput { .. })
        ),
        "plugin expects UTF-8"
    );
}
