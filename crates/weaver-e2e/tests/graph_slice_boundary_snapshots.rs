//! End-to-end boundary and redaction snapshots for `observe graph-slice`.
//!
//! These cases exercise the full CLI-to-daemon path for the workspace
//! boundary: an outside target, a symlink escape, and a valid in-workspace
//! alias. The snapshots pin the error framing and confirm absolute paths stay
//! out of client-facing output.

#[path = "support/fixture_io.rs"]
mod fixture_io;
#[path = "test_support/graph_slice.rs"]
mod graph_slice_support;
mod test_support;
#[path = "support/weaver_binary.rs"]
mod weaver_binary;

use graph_slice_support::{
    GraphSliceRequest,
    assert_graph_slice_envelope,
    assert_populated_slice,
    assert_refusal,
    assert_truncated_to_single_card,
    is_success,
    run_graph_slice,
};
use rstest::rstest;
use tempfile::TempDir;
use test_support::{TestDaemon, Transcript, assert_named_snapshot, fixture_uri, path_uri};
use weaver_e2e::graph_slice_fixtures::RUST_CASES;

use crate::fixture_io::write_fixture_path;

/// Serialises a transcript to pretty-printed JSON for snapshot comparison.
///
/// # Errors
/// Returns a description if the transcript cannot be serialised.
fn render_snapshot<T: serde::Serialize>(transcript: &T) -> Result<String, String> {
    serde_json::to_string_pretty(transcript)
        .map_err(|error| format!("serialize transcript: {error}"))
}

/// One graph-slice request a boundary snapshot runs through the daemon.
struct DaemonRequest<'a> {
    uri: &'a str,
    line: u32,
    column: u32,
    max_cards: Option<u32>,
}

/// Starts a daemon serving `workspace` and runs one graph-slice request.
///
/// # Errors
/// Returns a description if the daemon cannot start, the CLI cannot run, or
/// either side reports a harness failure.
fn run_one(workspace: &TempDir, request: &DaemonRequest<'_>) -> Result<Transcript, String> {
    let daemon = TestDaemon::start_without_servers_in(1, Some(workspace.path()))?;
    let transcript = run_graph_slice(
        &daemon,
        GraphSliceRequest {
            uri: request.uri,
            line: request.line,
            column: request.column,
            entry_detail: "structure",
            node_detail: "minimal",
            max_cards: request.max_cards,
        },
    )?;
    daemon.join()?;
    Ok(transcript)
}

/// Fails unless `stderr` reports a redacted boundary violation.
fn ensure_boundary_error(
    transcript: &Transcript,
    filename: &str,
    forbidden: &[&std::path::Path],
) -> Result<(), String> {
    if transcript.status != 1 {
        return Err(format!(
            "expected an invalid-arguments exit status, got {}: {transcript:?}",
            transcript.status
        ));
    }
    let stderr = &transcript.stderr;
    if !stderr.contains("path resolves outside workspace boundary") {
        return Err(format!(
            "error must report the boundary violation, got: {stderr}"
        ));
    }
    if !stderr.contains(filename) {
        return Err(format!("error must name the file, got: {stderr}"));
    }
    for path in forbidden {
        let absolute = path.to_string_lossy();
        if stderr.contains(absolute.as_ref()) {
            return Err(format!(
                "error must not expose the absolute path, got: {stderr}"
            ));
        }
    }
    Ok(())
}

#[rstest]
fn outside_workspace_uri_is_rejected_with_a_redacted_error() -> Result<(), String> {
    let workspace = TempDir::new().map_err(|error| format!("workspace dir: {error}"))?;
    let outside = TempDir::new().map_err(|error| format!("outside dir: {error}"))?;
    let outside_file = write_fixture_path(&outside, "secret.rs", "fn secret() {}\n")
        .map_err(|error| format!("write outside fixture: {error}"))?;
    let uri = path_uri(&outside_file)?;

    let transcript = run_one(
        &workspace,
        &DaemonRequest {
            uri: &uri,
            line: 1,
            column: 4,
            max_cards: None,
        },
    )?;

    ensure_boundary_error(
        &transcript,
        "secret.rs",
        &[outside.path(), workspace.path()],
    )?;
    assert_named_snapshot(
        "graph_slice_boundary_outside_workspace",
        &render_snapshot(&transcript)?,
    );
    Ok(())
}

/// A symlink inside the workspace that points outside must be rejected.
#[cfg(unix)]
#[rstest]
fn symlink_escape_is_rejected_with_a_redacted_error() -> Result<(), String> {
    let workspace = TempDir::new().map_err(|error| format!("workspace dir: {error}"))?;
    let outside = TempDir::new().map_err(|error| format!("outside dir: {error}"))?;
    let outside_file = write_fixture_path(&outside, "secret.rs", "fn secret() {}\n")
        .map_err(|error| format!("write outside fixture: {error}"))?;
    let workspace_dir =
        cap_std::fs::Dir::open_ambient_dir(workspace.path(), cap_std::ambient_authority())
            .map_err(|error| format!("open workspace: {error}"))?;
    workspace_dir
        .symlink_contents(&outside_file, "escape.rs")
        .map_err(|error| format!("create escape symlink: {error}"))?;
    let link_path = workspace.path().join("escape.rs");
    let uri = path_uri(&link_path)?;

    let transcript = run_one(
        &workspace,
        &DaemonRequest {
            uri: &uri,
            line: 1,
            column: 4,
            max_cards: None,
        },
    )?;

    ensure_boundary_error(
        &transcript,
        "escape.rs",
        &[outside.path(), workspace.path(), link_path.as_path()],
    )?;
    assert_named_snapshot(
        "graph_slice_boundary_symlink_escape",
        &render_snapshot(&transcript)?,
    );
    Ok(())
}

/// A relative symlink to another file inside the workspace remains valid.
#[cfg(unix)]
#[rstest]
fn symlink_inside_workspace_succeeds() -> Result<(), String> {
    let workspace = TempDir::new().map_err(|error| format!("workspace dir: {error}"))?;
    write_fixture_path(&workspace, "target.rs", "fn main() {}\n")
        .map_err(|error| format!("write target fixture: {error}"))?;
    let workspace_dir =
        cap_std::fs::Dir::open_ambient_dir(workspace.path(), cap_std::ambient_authority())
            .map_err(|error| format!("open workspace: {error}"))?;
    workspace_dir
        .symlink("target.rs", "alias.rs")
        .map_err(|error| format!("create alias symlink: {error}"))?;
    let uri = path_uri(&workspace.path().join("alias.rs"))?;

    let transcript = run_one(
        &workspace,
        &DaemonRequest {
            uri: &uri,
            line: 1,
            column: 4,
            max_cards: None,
        },
    )?;
    let payload = assert_graph_slice_envelope(&transcript, "graph_slice_boundary_inside_symlink")?;
    assert_populated_slice(&payload, "graph_slice_boundary_inside_symlink");
    if !is_success(&payload) {
        return Err(format!("in-workspace alias should succeed, got: {payload}"));
    }
    let name = payload
        .pointer("/cards/0/symbol/ref/name")
        .and_then(serde_json::Value::as_str);
    if name != Some("main") {
        return Err(format!(
            "expected the main card through the alias, got: {payload}"
        ));
    }
    assert_named_snapshot(
        "graph_slice_boundary_inside_symlink",
        &render_snapshot(&transcript)?,
    );
    Ok(())
}

/// A workspace-local file with an unsupported language remains a structured
/// refusal through the daemon.
#[rstest]
fn unsupported_language_is_a_refusal() -> Result<(), String> {
    let workspace = TempDir::new().map_err(|error| format!("workspace dir: {error}"))?;
    let path = write_fixture_path(&workspace, "notes.txt", "plain text\n")
        .map_err(|error| format!("write notes fixture: {error}"))?;
    let uri = path_uri(&path)?;

    let transcript = run_one(
        &workspace,
        &DaemonRequest {
            uri: &uri,
            line: 1,
            column: 1,
            max_cards: None,
        },
    )?;
    let payload =
        assert_graph_slice_envelope(&transcript, "graph_slice_boundary_unsupported_language")?;
    assert_refusal(
        &payload,
        "unsupported_language",
        "graph_slice_boundary_unsupported_language",
    );
    assert_named_snapshot(
        "graph_slice_boundary_unsupported_language",
        &render_snapshot(&transcript)?,
    );
    Ok(())
}

/// `--max-cards 1` still truncates correctly through the daemon.
///
/// The fixture must resolve to a symbol in a file with more than one
/// candidate; a refusal would say nothing about truncation.
#[rstest]
fn truncation_through_the_daemon_is_honoured() -> Result<(), String> {
    let workspace = TempDir::new().map_err(|error| format!("workspace dir: {error}"))?;
    let case = RUST_CASES[5];
    let uri = fixture_uri(&workspace, case)?;

    let transcript = run_one(
        &workspace,
        &DaemonRequest {
            uri: &uri,
            line: case.line,
            column: case.column,
            max_cards: Some(1),
        },
    )?;
    let payload = assert_graph_slice_envelope(&transcript, "graph_slice_boundary_truncation")?;
    if !is_success(&payload) {
        return Err(format!(
            "truncation fixture must resolve a symbol, got: {payload}"
        ));
    }
    assert_truncated_to_single_card(&payload, "graph_slice_boundary_truncation");
    assert_named_snapshot(
        "graph_slice_boundary_truncation",
        &render_snapshot(&transcript)?,
    );
    Ok(())
}
