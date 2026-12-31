//! Verify publication and redacted events when staged domain output is refused.
//!
//! Exercise the handler's production publication boundary with a real response
//! writer, including suppression of the route's nominal success status.

use std::sync::{Arc, Mutex};

use weaver_daemon_types::{CommandDescriptor, JSONL_RESPONSE_MAX_LINE_BYTES};

use super::*;
use crate::dispatch::trace_capture::capture_events;

#[test]
fn refused_response_is_terminal_and_observable() {
    let directory = tempfile::tempdir().expect("workspace");
    let handler = handler(&directory);
    let request = CommandRequest {
        command: CommandDescriptor {
            domain: "observe".into(),
            operation: "get-card".into(),
        },
        arguments: Vec::new(),
        patch: Some("private-request".into()),
    };
    let secret = "private-response".repeat(JSONL_RESPONSE_MAX_LINE_BYTES / 8);
    let message = weaver_daemon_types::DaemonMessage::stdout(secret);
    let encoded_size = serde_json::to_vec(&message)
        .expect("expected response")
        .len()
        + 1;
    let mut staged = ResponseWriter::buffered();
    staged.write_message(&message).expect("stage refusal");
    assert_eq!(staged.refused_size(), Some(encoded_size));
    let mut bytes = Vec::new();
    let events = capture_events(|| {
        let context = DispatchConnectionHandler::request_context(&request, 42);
        let mut writer = ResponseWriter::new(&mut bytes);
        assert!(handler.write_buffered_response(&context, &mut writer, &staged));
        handler.write_exit_status(&context, 0, &mut writer);
    });
    let text = String::from_utf8(bytes).expect("UTF-8 response");
    let records: Vec<serde_json::Value> = text
        .lines()
        .map(|line| serde_json::from_str(line).expect("record"))
        .collect();
    assert_eq!(records.len(), 2);
    assert_eq!(
        records
            .first()
            .and_then(|v| v.get("data"))
            .and_then(|v| v.as_str()),
        Some("Daemon response record exceeds the byte limit.\n")
    );
    assert_eq!(
        records
            .last()
            .and_then(|v| v.get("status"))
            .and_then(|v| v.as_i64()),
        Some(1)
    );
    let trace = format!("{events:?}");
    assert!(trace.contains("response_too_large"));
    assert!(trace.contains("get-card") && trace.contains("observe"));
    assert!(trace.contains(&JSONL_RESPONSE_MAX_LINE_BYTES.to_string()));
    assert!(trace.contains(&encoded_size.to_string()));
    assert!(trace.contains("request_size") && trace.contains("42"));
    assert!(!trace.contains("private-response") && !trace.contains("private-request"));
}

/// Build the same provider and router composition as a live connection.
#[cfg(test)]
fn handler(directory: &tempfile::TempDir) -> DispatchConnectionHandler {
    let config = weaver_config::Config::default();
    let paths = RuntimePaths::from_config_readonly(&config).expect("runtime paths");
    DispatchConnectionHandler::new(
        BackendManager::new(Arc::new(Mutex::new(crate::backends::FusionBackends::new(
            config,
            crate::semantic_provider::SemanticBackendProvider::new(
                weaver_config::CapabilityMatrix::default(),
                weaver_cards::DEFAULT_CACHE_CAPACITY,
            ),
        )))),
        directory.path().to_path_buf(),
        "test-endpoint",
        paths,
    )
    .expect("handler")
}

#[test]
fn routed_large_card_refuses_before_success_exit() {
    let directory = tempfile::tempdir().expect("workspace");
    let path = directory.path().join("large.py");
    let source = format!(
        "def example():\n    \"\"\"{}\"\"\"\n    pass\n",
        "x".repeat(JSONL_RESPONSE_MAX_LINE_BYTES)
    );
    crate::tests::support::fs::write(&path, source).expect("source fixture");
    let request = CommandRequest {
        command: CommandDescriptor {
            domain: "observe".into(),
            operation: "get-card".into(),
        },
        arguments: vec![
            "--uri".into(),
            url::Url::from_file_path(&path).expect("URI").to_string(),
            "--position".into(),
            "1:1".into(),
            "--detail".into(),
            "structure".into(),
        ],
        patch: None,
    };
    let handler = handler(&directory);
    let mut bytes = Vec::new();
    handler.route_request(&request, 128, &mut ResponseWriter::new(&mut bytes));
    let text = String::from_utf8(bytes).expect("UTF-8 response");
    assert!(text.contains("Daemon response record exceeds the byte limit."));
    assert!(text.ends_with("{\"kind\":\"exit\",\"status\":1}\n"));
    assert_eq!(text.lines().count(), 2);
}
