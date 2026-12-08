//! Workspace-boundary escape coverage for `observe graph-slice`.
//!
//! Each scenario targets a file outside the workspace and asserts that the
//! client-facing error reports a boundary violation without exposing the
//! absolute path that was attempted.

use std::path::{Path, PathBuf};

#[cfg(unix)]
use cap_std::fs::Dir;
use rstest::rstest;
use tempfile::TempDir;
#[cfg(unix)]
use url::Url;

#[cfg(unix)]
use super::support::symlink_inside;
use super::{
    FusionBackends,
    SemanticBackendProvider,
    argument_tests::{ensure_paths_redacted, file_uri, invalid_arguments_message},
    support::{backends_fixture, make_request, open_workspace},
};
#[cfg(unix)]
use crate::dispatch::observe::graph_slice::{
    adapter::SourceError,
    file_adapter::FileSourceAdapter,
};
use crate::dispatch::{observe::graph_slice::handle, response::ResponseWriter};

/// Writes a source file in a fresh directory and returns the guard and path.
fn outside_source(name: &str) -> Result<(TempDir, PathBuf), String> {
    let outside = TempDir::new().map_err(|error| format!("create outside dir: {error}"))?;
    let path = outside.path().join(name);
    crate::tests::support::fs::write(&path, "fn secret() {}\n")
        .map_err(|error| format!("write outside file: {error}"))?;
    Ok((outside, path))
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

/// Replacing an intermediate workspace directory with an outside symlink
/// between resolution and the read must not return the outside content.
#[cfg(unix)]
#[test]
fn directory_swap_between_resolution_and_read_is_rejected() -> Result<(), String> {
    let base = TempDir::new().map_err(|error| format!("temp dir: {error}"))?;
    let workspace_root = base.path().join("ws");
    let inside_dir = workspace_root.join("sub");
    crate::tests::support::fs::create_dir_all(&workspace_root)
        .map_err(|error| format!("create workspace: {error}"))?;
    crate::tests::support::fs::create_dir_all(&inside_dir)
        .map_err(|error| format!("create workspace subdir: {error}"))?;
    crate::tests::support::fs::write(inside_dir.join("slice.rs"), "fn inside() {}\n")
        .map_err(|error| format!("write inside source: {error}"))?;
    let outside = TempDir::new().map_err(|error| format!("outside dir: {error}"))?;
    let outside_file = outside.path().join("slice.rs");
    crate::tests::support::fs::write(&outside_file, "fn outside() {}\n")
        .map_err(|error| format!("write outside source: {error}"))?;

    let workspace = open_workspace(&workspace_root)?;
    let adapter = FileSourceAdapter::new(&workspace);
    let uri = Url::parse(&file_uri(&inside_dir.join("slice.rs"))?)
        .map_err(|error| format!("parse uri: {error}"))?;
    let resolved = adapter
        .resolve(&uri)
        .map_err(|error| format!("resolve source: {error}"))?;

    // Keep the workspace root unchanged so the binding check still passes;
    // replace only the intermediate directory the read traverses.
    let ws_dir = Dir::open_ambient_dir(&workspace_root, cap_std::ambient_authority())
        .map_err(|error| format!("open workspace: {error}"))?;
    ws_dir
        .rename("sub", &ws_dir, "sub-original")
        .map_err(|error| format!("rename sub: {error}"))?;
    ws_dir
        .symlink_contents(outside.path(), "sub")
        .map_err(|error| format!("link sub: {error}"))?;

    match adapter.read(&resolved) {
        Err(error @ SourceError::ReadFailure { .. }) => {
            let message = error.to_string();
            if !message.contains("unable to read source file") || !message.contains("slice.rs") {
                return Err(format!(
                    "error must name the unreadable file, got: {message}"
                ));
            }
            if message.contains("fn outside") {
                return Err(format!(
                    "error must not carry outside content, got: {message}"
                ));
            }
            Ok(())
        }
        Ok(text) => Err(format!(
            "a directory swapped for an outside symlink must not be read, got {text:?}"
        )),
        Err(other) => Err(format!("expected a read failure, got: {other}")),
    }
}
