//! Run both injectable plugin entry points against an independent record oracle.

use std::{cell::Cell, io::BufReader};

use proptest::prelude::*;
use serde_json::json;
use weaver_plugin_rope::{RopeAdapter, RopeAdapterError};
use weaver_plugin_rust_analyzer::{ByteOffset, RustAnalyzerAdapter, RustAnalyzerAdapterError};
use weaver_plugins::protocol::{FilePayload, PluginRequest, PluginResponse, codec::REQUEST_LIMIT};

/// Count actual engine calls independently of diagnostic formatting.
#[derive(Default)]
struct Engine(Cell<usize>);

impl Engine {
    /// Model a successful rename without starting a server.
    fn apply(&self, file: &FilePayload) -> String {
        self.0.set(self.0.get() + 1);
        format!("changed {}", file.content())
    }
}

impl RopeAdapter for Engine {
    fn rename(&self, file: &FilePayload, _: usize, _: &str) -> Result<String, RopeAdapterError> {
        Ok(self.apply(file))
    }
}

impl RustAnalyzerAdapter for Engine {
    fn rename(
        &self,
        file: &FilePayload,
        _: ByteOffset,
        _: &str,
    ) -> Result<String, RustAnalyzerAdapterError> {
        Ok(self.apply(file))
    }
}

/// Construct a single-file rename valid for either adapter.
fn rename_record(source: &str) -> Vec<u8> {
    json!({
        "operation": "rename-symbol",
        "files": [{"path":"src/lib.rs", "content":source}],
        "arguments": {"position":"0", "new_name":"changed", "uri":"file:///src/lib.rs"}
    })
    .to_string()
    .into_bytes()
}

/// The generated records differ only in framing and JSON validity.
fn compare(bytes: &[u8], capacity: usize) -> anyhow::Result<()> {
    let line = bytes
        .split_inclusive(|byte| *byte == b'\n')
        .next()
        .unwrap_or_default();
    let accepted =
        line.len() <= REQUEST_LIMIT && serde_json::from_slice::<PluginRequest>(line).is_ok();
    for rust in [false, true] {
        let engine = Engine::default();
        let mut reader = BufReader::with_capacity(capacity, bytes);
        let mut output = Vec::new();
        if rust {
            weaver_plugin_rust_analyzer::run_with_adapter(&mut reader, &mut output, &engine)?;
        } else {
            weaver_plugin_rope::run_with_adapter(&mut reader, &mut output, &engine)?;
        }
        let response: PluginResponse = serde_json::from_slice(&output)?;
        anyhow::ensure!(
            engine.0.get() == usize::from(accepted),
            "wrong invocation count for rust={rust}"
        );
        anyhow::ensure!(
            response.is_success() == accepted,
            "unexpected disposition for rust={rust}"
        );
        anyhow::ensure!(output.ends_with(b"\n"), "missing LF for rust={rust}");
    }
    Ok(())
}

proptest! {
    #[test]
    fn both_engines_follow_one_record(
        source in ".{1,100}",
        suffix in prop::sample::select(vec![&b""[..], b"\n", b"\r\n{}", b" trailing", b"\xff", b"\ninvalid"]),
        capacity in 1_usize..65,
    ) {
        let mut bytes = rename_record(&source);
        bytes.extend_from_slice(suffix);
        let result = compare(&bytes, capacity);
        prop_assert!(result.is_ok(), "{result:?}");
    }

}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(8))]
    #[test]
    fn escaped_unicode_rename_near_limit(extra in -1_isize..=1) {
        let overhead = rename_record("").len();
        let mut bytes = rename_record(&"\n".repeat((REQUEST_LIMIT - overhead - 2) / 2));
        bytes.resize(REQUEST_LIMIT.saturating_add_signed(extra) - 1, b' ');
        bytes.push(b'\n');
        let result = compare(&bytes, 8191);
        prop_assert!(result.is_ok(), "{result:?}");
    }
}
