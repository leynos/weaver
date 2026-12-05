//! Invalid-argument coverage for the `observe graph-slice` dispatch handler.

use std::path::{Path, PathBuf};

use rstest::rstest;
use tempfile::TempDir;
use url::Url;

#[cfg(unix)]
use super::support::symlink_inside;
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
fn ensure_paths_redacted(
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
fn invalid_arguments_message(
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

/// Writes a source file in a fresh directory and returns the guard and path.
fn outside_source(name: &str) -> Result<(TempDir, PathBuf), String> {
    let outside = TempDir::new().map_err(|error| format!("create outside dir: {error}"))?;
    let path = outside.path().join(name);
    crate::tests::support::fs::write(&path, "fn secret() {}\n")
        .map_err(|error| format!("write outside file: {error}"))?;
    Ok((outside, path))
}

/// Converts `path` to a `file://` URI string.
fn file_uri(path: &Path) -> Result<String, String> {
    Url::from_file_path(path)
        .map(|url| url.to_string())
        .map_err(|()| String::from("file uri"))
}

/// Dispatches a request for `uri` and returns the invalid-arguments message.
fn boundary_rejection(
    backends: &mut FusionBackends<SemanticBackendProvider>,
    workspace_root: &Path,
    uri: &str,
) -> Result<String, String> {
    let workspace = open_workspace(workspace_root)?;
    let request = make_request(&["--uri", uri, "--position", "1:4"])?;
    let mut buffer = Vec::new();
    let mut writer = ResponseWriter::new(&mut buffer);
    invalid_arguments_message(handle(&request, &mut writer, backends, &workspace))
}

/// Fails unless `message` reports a boundary violation naming `filename`.
fn ensure_boundary_rejection(message: &str, filename: &str) -> Result<(), String> {
    if !message.contains("path resolves outside workspace boundary") {
        return Err(format!(
            "error must report the boundary violation, got: {message}"
        ));
    }
    if !message.contains(filename) {
        return Err(format!(
            "error must name the offending file, got: {message}"
        ));
    }
    Ok(())
}

/// Builds the request target for one boundary-escape scenario.
///
/// Returns the URI to request, any workspace-local alias whose absolute
/// spelling must stay out of the error, and the filename the message should
/// name.
type BoundaryTarget = (String, Option<PathBuf>, &'static str);

/// The fixtures shared by a boundary-escape scenario.
struct BoundaryEscape<'a> {
    backends: &'a mut FusionBackends<SemanticBackendProvider>,
    temp_dir: &'a TempDir,
    outside: &'a TempDir,
    outside_file: &'a Path,
}

/// Exercises one boundary-escape scenario and checks the client-facing error.
///
/// `build_target` receives the workspace and the outside file, so a scenario
/// can either target the outside file directly or plant an alias inside the
/// workspace. The shared assertions keep the two scenarios from drifting.
fn assert_boundary_escape(
    scenario: BoundaryEscape<'_>,
    build_target: impl FnOnce(&TempDir, &Path) -> Result<BoundaryTarget, String>,
) -> Result<(), String> {
    let BoundaryEscape {
        backends,
        temp_dir,
        outside,
        outside_file,
    } = scenario;
    let (uri, alias_path, filename) = build_target(temp_dir, outside_file)?;
    let message = boundary_rejection(backends, temp_dir.path(), &uri)?;

    ensure_boundary_rejection(&message, filename)?;
    if message.contains(outside.path().to_string_lossy().as_ref()) {
        return Err(format!(
            "error must not expose the outside path, got: {message}"
        ));
    }
    if alias_path
        .as_ref()
        .is_some_and(|alias| message.contains(alias.to_string_lossy().as_ref()))
    {
        return Err(format!(
            "error must not expose the absolute alias path, got: {message}"
        ));
    }
    ensure_paths_redacted(&message, temp_dir, "boundary escape")
}

#[rstest]
fn direct_outside_path_returns_invalid_arguments(
    backends_fixture: Result<(FusionBackends<SemanticBackendProvider>, TempDir), String>,
) -> Result<(), String> {
    let (mut backends, temp_dir) = backends_fixture?;
    let (outside, outside_file) = outside_source("secret.rs")?;
    assert_boundary_escape(
        BoundaryEscape {
            backends: &mut backends,
            temp_dir: &temp_dir,
            outside: &outside,
            outside_file: &outside_file,
        },
        |_temp_dir, file| Ok((file_uri(file)?, None, "secret.rs")),
    )
}

/// A symlink planted inside the workspace must not expose a target outside it.
///
/// The boundary check runs after canonicalisation, so the rejection is based on
/// where the link really points. The error must name only the link's final
/// component; echoing the absolute path would leak the daemon's directory
/// layout to the client.
#[cfg(unix)]
#[rstest]
fn symlink_escaping_workspace_returns_invalid_arguments(
    backends_fixture: Result<(FusionBackends<SemanticBackendProvider>, TempDir), String>,
) -> Result<(), String> {
    let (mut backends, temp_dir) = backends_fixture?;
    let (outside, outside_file) = outside_source("secret.rs")?;
    assert_boundary_escape(
        BoundaryEscape {
            backends: &mut backends,
            temp_dir: &temp_dir,
            outside: &outside,
            outside_file: &outside_file,
        },
        |workspace, file| {
            symlink_inside(workspace.path(), file, "escape.rs")?;
            let link_path = workspace.path().join("escape.rs");
            Ok((file_uri(&link_path)?, Some(link_path), "escape.rs"))
        },
    )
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
    let workspace = open_workspace(temp_dir.path())?;
    let link_path = temp_dir.path().join("link.rs");
    let uri = Url::from_file_path(&link_path)
        .map_err(|()| "file uri".to_owned())?
        .to_string();
    let request = make_request(&["--uri", &uri, "--position", "1:4"])?;
    let mut buffer = Vec::new();
    let mut writer = ResponseWriter::new(&mut buffer);

    match handle(&request, &mut writer, &mut backends, &workspace) {
        Ok(result) if result.status == 0 => Ok(()),
        Ok(result) => Err(format!(
            "inside-workspace symlink should succeed, got status {}",
            result.status
        )),
        Err(error) => Err(format!("inside-workspace symlink should succeed: {error}")),
    }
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
