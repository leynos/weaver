//! Invalid-argument coverage for the `observe graph-slice` dispatch handler.

use std::path::Path;

use rstest::rstest;
#[cfg(unix)]
use serde_json::Value;
use tempfile::TempDir;
use url::Url;

#[cfg(unix)]
use super::support::{dispatch_payload, symlink_inside};
use super::{
    FusionBackends,
    SemanticBackendProvider,
    support::{backends_fixture, make_request, open_workspace},
};
use crate::dispatch::{
    errors::DispatchError,
    observe::graph_slice::handle,
    response::ResponseWriter,
};

/// Asserts a dispatch attempt failed with an `InvalidArguments` error whose
/// message mentions every expected fragment.
macro_rules! assert_invalid_arguments {
    ($result:expr, $($expected:expr),+ $(,)?) => {{
        match $result {
            Ok(_) => panic!("expected invalid arguments error, dispatch succeeded"),
            Err(DispatchError::InvalidArguments { message }) => {
                $(
                    assert!(
                        message.contains($expected),
                        "expected invalid-arguments message to contain {:?}, got: {message}",
                        $expected
                    );
                )+
            }
            Err(other) => panic!("expected invalid arguments error, got: {other:?}"),
        }
    }};
}

/// Returns the absolute spellings of `temp_dir` that must not reach a client.
fn forbidden_paths(temp_dir: &TempDir) -> Result<(String, String), String> {
    let raw = temp_dir.path().to_string_lossy().into_owned();
    let canonical = temp_dir
        .path()
        .canonicalize()
        .map_err(|error| format!("canonical workspace: {error}"))?
        .to_string_lossy()
        .into_owned();
    Ok((raw, canonical))
}

/// Fails when `message` contains either absolute spelling of `temp_dir`.
pub(super) fn ensure_paths_redacted(
    message: &str,
    temp_dir: &TempDir,
    description: &str,
) -> Result<(), String> {
    let (raw, canonical) = forbidden_paths(temp_dir)?;
    if message.contains(&raw) || message.contains(&canonical) {
        return Err(format!(
            "{description} must not expose the absolute workspace path, got: {message}"
        ));
    }
    Ok(())
}

#[rstest]
#[case(&["--position", "10:5"], "missing required argument: --uri")]
#[case(
    &["--uri", "file:///src/main.rs", "--position", "bad"],
    "invalid argument value for --position"
)]
#[case(
    &["--uri", "https://example.com/main.rs", "--position", "1:1"],
    "expected a file URI"
)]
#[case(
    &["--uri", "file:///src/main.rs", "--position", "1:1", "--max-cards", "0"],
    "--max-cards must be >= 1"
)]
#[case(&["--uri", "file://%zz", "--position", "1:1"], "invalid URI")]
fn invalid_arguments_return_dispatch_error(
    backends_fixture: Result<(FusionBackends<SemanticBackendProvider>, TempDir), String>,
    #[case] arguments: &[&str],
    #[case] expected_substring: &str,
) -> Result<(), String> {
    let (mut backends, temp_dir) = backends_fixture?;
    let workspace = open_workspace(temp_dir.path())?;
    let request = make_request(arguments)?;
    let mut buffer = Vec::new();
    let mut writer = ResponseWriter::new(&mut buffer);

    let result = handle(&request, &mut writer, &mut backends, &workspace);

    assert_invalid_arguments!(result, expected_substring);
    Ok(())
}

#[rstest]
fn missing_source_file_returns_invalid_arguments(
    backends_fixture: Result<(FusionBackends<SemanticBackendProvider>, TempDir), String>,
) -> Result<(), String> {
    let (mut backends, temp_dir) = backends_fixture?;
    let workspace = open_workspace(temp_dir.path())?;
    let path = temp_dir.path().join("missing.rs");
    let uri = file_uri(&path)?;
    let request = make_request(&["--uri", &uri, "--position", "1:1"])?;
    let mut buffer = Vec::new();
    let mut writer = ResponseWriter::new(&mut buffer);

    let message =
        invalid_arguments_message(handle(&request, &mut writer, &mut backends, &workspace))?;

    if !message.contains("unable to read source file") || !message.contains("missing.rs") {
        return Err(format!("error must name the missing file, got: {message}"));
    }
    ensure_paths_redacted(&message, &temp_dir, "canonicalisation failure")
}

/// Extracts the message from an invalid-arguments result, rejecting any other
/// outcome.
pub(super) fn invalid_arguments_message(
    result: Result<crate::dispatch::router::DispatchResult, DispatchError>,
) -> Result<String, String> {
    match result {
        Err(DispatchError::InvalidArguments { message }) => Ok(message),
        Ok(_) => Err(String::from(
            "expected an invalid-arguments error, dispatch succeeded",
        )),
        Err(other) => Err(format!(
            "expected an invalid-arguments error, got: {other:?}"
        )),
    }
}

/// Converts `path` to a `file://` URI string.
pub(super) fn file_uri(path: &Path) -> Result<String, String> {
    Url::from_file_path(path)
        .map(|url| url.to_string())
        .map_err(|()| String::from("file uri"))
}

/// Replacing the workspace root after acquisition must reject the request.
///
/// Once the root pathname no longer names the retained directory, mapping a
/// client URI through that pathname would describe a different namespace from
/// the one actually read, so dispatch fails instead.
#[rstest]
fn replaced_workspace_root_is_rejected(
    backends_fixture: Result<(FusionBackends<SemanticBackendProvider>, TempDir), String>,
) -> Result<(), String> {
    let (mut backends, temp_dir) = backends_fixture?;
    let workspace_root = temp_dir.path().join("ws");
    crate::tests::support::fs::create_dir_all(&workspace_root)
        .map_err(|error| format!("create workspace: {error}"))?;
    crate::tests::support::fs::write(workspace_root.join("slice.rs"), "fn main() {}\n")
        .map_err(|error| format!("write source: {error}"))?;
    let workspace = open_workspace(&workspace_root)?;

    let base = cap_std::fs::Dir::open_ambient_dir(temp_dir.path(), cap_std::ambient_authority())
        .map_err(|error| format!("open base: {error}"))?;
    base.rename("ws", &base, "ws-original")
        .map_err(|error| format!("rename workspace: {error}"))?;
    base.create_dir("ws")
        .map_err(|error| format!("recreate workspace: {error}"))?;
    crate::tests::support::fs::write(workspace_root.join("slice.rs"), "fn other() {}\n")
        .map_err(|error| format!("write replacement: {error}"))?;

    let uri = Url::from_file_path(workspace_root.join("slice.rs"))
        .map_err(|()| "file uri".to_owned())?
        .to_string();
    let request = make_request(&["--uri", &uri, "--position", "1:4"])?;
    let mut buffer = Vec::new();
    let mut writer = ResponseWriter::new(&mut buffer);

    match handle(&request, &mut writer, &mut backends, &workspace) {
        Err(DispatchError::Internal { message })
            if message.contains("no longer names the retained directory") =>
        {
            Ok(())
        }
        Ok(_) => Err(String::from(
            "a replaced workspace root must be rejected, dispatch succeeded",
        )),
        Err(other) => Err(format!(
            "a replaced workspace root must be rejected, got: {other}"
        )),
    }
}

/// Replacing the root with a regular file must also reject dispatch.
#[rstest]
fn non_directory_root_replacement_is_rejected(
    backends_fixture: Result<(FusionBackends<SemanticBackendProvider>, TempDir), String>,
) -> Result<(), String> {
    let (mut backends, temp_dir) = backends_fixture?;
    let workspace_root = temp_dir.path().join("ws");
    crate::tests::support::fs::create_dir_all(&workspace_root)
        .map_err(|error| format!("create workspace: {error}"))?;
    crate::tests::support::fs::write(workspace_root.join("slice.rs"), "fn main() {}\n")
        .map_err(|error| format!("write source: {error}"))?;
    let workspace = open_workspace(&workspace_root)?;

    let base = cap_std::fs::Dir::open_ambient_dir(temp_dir.path(), cap_std::ambient_authority())
        .map_err(|error| format!("open base: {error}"))?;
    base.rename("ws", &base, "ws-original")
        .map_err(|error| format!("rename workspace: {error}"))?;
    base.write("ws", b"not a directory")
        .map_err(|error| format!("write replacement: {error}"))?;

    let uri = Url::from_file_path(workspace_root.join("slice.rs"))
        .map_err(|()| "file uri".to_owned())?
        .to_string();
    let request = make_request(&["--uri", &uri, "--position", "1:4"])?;
    let mut buffer = Vec::new();
    let mut writer = ResponseWriter::new(&mut buffer);

    match handle(&request, &mut writer, &mut backends, &workspace) {
        Err(DispatchError::Internal { message })
            if message.contains("no longer names the retained directory") =>
        {
            Ok(())
        }
        Ok(_) => Err(String::from(
            "a non-directory workspace root must be rejected, dispatch succeeded",
        )),
        Err(other) => Err(format!(
            "a non-directory workspace root must be rejected, got: {other}"
        )),
    }
}

/// Replacing the root between resolution and reading must reject the read.
///
/// This is the interval a request-level race would exploit: the path has
/// already been validated, then the namespace changes before the capability
/// read. The read-time binding check must reject it.
#[rstest]
fn root_replaced_between_resolution_and_read_is_rejected(
    backends_fixture: Result<(FusionBackends<SemanticBackendProvider>, TempDir), String>,
) -> Result<(), String> {
    use crate::dispatch::observe::graph_slice::source::{read_slice_source, resolve_file_path};

    let (_backends, temp_dir) = backends_fixture?;
    let workspace_root = temp_dir.path().join("ws");
    crate::tests::support::fs::create_dir_all(&workspace_root)
        .map_err(|error| format!("create workspace: {error}"))?;
    crate::tests::support::fs::write(workspace_root.join("slice.rs"), "fn main() {}\n")
        .map_err(|error| format!("write source: {error}"))?;
    let workspace = open_workspace(&workspace_root)?;
    let uri = Url::parse(&file_uri(&workspace_root.join("slice.rs"))?)
        .map_err(|error| format!("parse uri: {error}"))?;
    let resolved =
        resolve_file_path(&uri, &workspace).map_err(|error| format!("resolve source: {error}"))?;

    let base = cap_std::fs::Dir::open_ambient_dir(temp_dir.path(), cap_std::ambient_authority())
        .map_err(|error| format!("open base: {error}"))?;
    base.rename("ws", &base, "ws-original")
        .map_err(|error| format!("rename workspace: {error}"))?;
    base.create_dir("ws")
        .map_err(|error| format!("recreate workspace: {error}"))?;
    crate::tests::support::fs::write(workspace_root.join("slice.rs"), "fn other() {}\n")
        .map_err(|error| format!("write replacement: {error}"))?;

    match read_slice_source(&resolved, &workspace) {
        Err(DispatchError::Internal { message })
            if message.contains("no longer names the retained directory") =>
        {
            Ok(())
        }
        Ok(_) => Err(String::from(
            "a root replaced between resolution and read must be rejected",
        )),
        Err(other) => Err(format!("expected a stale-binding rejection, got: {other}")),
    }
}

/// A symlink to another file inside the workspace remains a valid source.
#[cfg(unix)]
#[rstest]
fn symlink_inside_workspace_reads_the_target(
    backends_fixture: Result<(FusionBackends<SemanticBackendProvider>, TempDir), String>,
) -> Result<(), String> {
    let (mut backends, temp_dir) = backends_fixture?;
    let target = temp_dir.path().join("target.rs");
    crate::tests::support::fs::write(&target, "fn main() {}\n")
        .map_err(|error| format!("write target: {error}"))?;
    symlink_inside(temp_dir.path(), &target, "link.rs")?;
    let link_path = temp_dir.path().join("link.rs");
    let uri = Url::from_file_path(&link_path)
        .map_err(|()| "file uri".to_owned())?
        .to_string();
    let request = make_request(&["--uri", &uri, "--position", "1:4"])?;

    let (status, payload) = dispatch_payload(&request, &mut backends, temp_dir.path())?;
    if status != 0 {
        return Err(format!(
            "inside-workspace symlink should succeed, got status {status}"
        ));
    }
    let name = super::first_at(&payload, &["cards"])
        .and_then(|card| super::json_at(card, &["symbol", "ref", "name"]))
        .and_then(Value::as_str);
    if name != Some("main") {
        return Err(format!(
            "expected the main card through the alias, got: {payload}"
        ));
    }
    Ok(())
}

/// Read failures after validation name only the file, not its absolute path.
#[rstest]
fn read_failure_redacts_the_absolute_path(
    backends_fixture: Result<(FusionBackends<SemanticBackendProvider>, TempDir), String>,
) -> Result<(), String> {
    let (mut backends, temp_dir) = backends_fixture?;
    let directory = temp_dir.path().join("folder");
    crate::tests::support::fs::create_dir_all(&directory)
        .map_err(|error| format!("create folder: {error}"))?;
    let workspace = open_workspace(temp_dir.path())?;
    let uri = Url::from_file_path(&directory)
        .map_err(|()| "file uri".to_owned())?
        .to_string();
    let request = make_request(&["--uri", &uri, "--position", "1:1"])?;
    let mut buffer = Vec::new();
    let mut writer = ResponseWriter::new(&mut buffer);

    let message =
        invalid_arguments_message(handle(&request, &mut writer, &mut backends, &workspace))?;

    if !message.contains("unable to read source file") || !message.contains("folder") {
        return Err(format!(
            "error must name the unreadable path, got: {message}"
        ));
    }
    ensure_paths_redacted(&message, &temp_dir, "read failure")
}
