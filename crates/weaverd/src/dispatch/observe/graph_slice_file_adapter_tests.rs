//! Unit tests for the filesystem-backed graph-slice source adapter.
//!
//! The adapter is the handler's only filesystem boundary, so these tests drive
//! it directly — without the orchestration or a backend — and pin how URI,
//! workspace-boundary, and read failures are classified and reported.

use std::path::{Path, PathBuf};

use tempfile::TempDir;
use url::Url;

use super::{
    adapter::{SourceAdapter, SourceError},
    file_adapter::FileSourceAdapter,
    tests::support::open_workspace,
};
use crate::tests::support::fs as test_fs;

/// Builds the `file://` URI that addresses `path`.
fn file_uri(path: &Path) -> Result<String, String> {
    Url::from_file_path(path)
        .map(|url| url.to_string())
        .map_err(|()| format!("fixture path should form a file URI: {}", path.display()))
}

/// Creates an empty temporary directory for one fixture.
fn temp_dir() -> Result<TempDir, String> {
    TempDir::new().map_err(|error| format!("create temp dir: {error}"))
}

/// Opens `dir` as the workspace boundary a test adapter dispatches against.
fn workspace_for(dir: &TempDir) -> Result<crate::dispatch::workspace::WorkspaceBoundary, String> {
    open_workspace(dir.path())
}

#[test]
fn file_uri_resolves_to_its_source_text() {
    let dir = temp_dir().expect("create temp dir");
    let workspace = workspace_for(&dir).expect("open workspace");
    let adapter = FileSourceAdapter::new(&workspace);
    let path = dir.path().join("slice.rs");
    test_fs::write(&path, "fn alpha() {}\n").expect("write fixture");

    let resolved = adapter
        .resolve_source(&file_uri(&path).expect("fixture file URI"))
        .expect("resolve source");

    assert_eq!(resolved.path, path, "resolved path keeps the URI spelling");
    assert_eq!(resolved.content, "fn alpha() {}\n", "resolved content");
}

#[test]
fn non_file_scheme_is_refused_before_any_filesystem_access() {
    let dir = temp_dir().expect("create temp dir");
    let workspace = workspace_for(&dir).expect("open workspace");
    let adapter = FileSourceAdapter::new(&workspace);

    assert_eq!(
        adapter.resolve_source("https://example.com/main.rs"),
        Err(SourceError::UnsupportedScheme(String::from("https"))),
        "non-file schemes must not reach the filesystem"
    );
}

#[test]
fn malformed_uri_is_reported_as_invalid() {
    let dir = temp_dir().expect("create temp dir");
    let workspace = workspace_for(&dir).expect("open workspace");
    let adapter = FileSourceAdapter::new(&workspace);

    match adapter.resolve_source("file://%zz") {
        Err(SourceError::InvalidUri(reason)) => {
            assert!(!reason.is_empty(), "parse failure should keep its reason");
        }
        other => panic!("expected InvalidUri, got {other:?}"),
    }
}

#[test]
fn missing_file_is_reported_as_a_read_failure() {
    let dir = temp_dir().expect("create temp dir");
    let workspace = workspace_for(&dir).expect("open workspace");
    let adapter = FileSourceAdapter::new(&workspace);
    let path = dir.path().join("missing.rs");

    match adapter.resolve_source(&file_uri(&path).expect("fixture file URI")) {
        Err(SourceError::ReadFailure { filename, reason }) => {
            assert_eq!(filename, "missing.rs", "failed filename");
            assert!(!reason.is_empty(), "read failure should keep the OS reason");
        }
        other => panic!("expected ReadFailure, got {other:?}"),
    }
}

#[test]
fn file_uri_with_a_remote_host_is_not_a_local_path() {
    let dir = temp_dir().expect("create temp dir");
    let workspace = workspace_for(&dir).expect("open workspace");
    let adapter = FileSourceAdapter::new(&workspace);

    // On Unix a `file://` URI with a host names a remote share rather than a
    // local path, so it must be refused before any read is attempted.
    assert_eq!(
        adapter.resolve_source("file://example.com/share/main.rs"),
        Err(SourceError::InvalidPath),
        "host-bearing file URIs must not become local paths"
    );
}

#[test]
fn directory_path_is_reported_as_a_read_failure() {
    let dir = temp_dir().expect("create temp dir");
    let workspace = workspace_for(&dir).expect("open workspace");
    let adapter = FileSourceAdapter::new(&workspace);
    let nested = dir.path().join("not_a_file.rs");
    test_fs::create_dir_all(&nested).expect("create fixture dir");

    match adapter.resolve_source(&file_uri(&nested).expect("fixture file URI")) {
        Err(SourceError::ReadFailure { filename, .. }) => {
            assert_eq!(filename, "not_a_file.rs", "failed filename");
        }
        other => panic!("expected ReadFailure, got {other:?}"),
    }
}

#[test]
fn outside_file_is_rejected_by_the_workspace_boundary() {
    let dir = temp_dir().expect("create temp dir");
    let workspace = workspace_for(&dir).expect("open workspace");
    let adapter = FileSourceAdapter::new(&workspace);
    let outside_dir = temp_dir().expect("create outside dir");
    let outside_path: PathBuf = outside_dir.path().join("secret.rs");
    test_fs::write(&outside_path, "fn secret() {}\n").expect("write outside fixture");

    match adapter.resolve_source(&file_uri(&outside_path).expect("fixture file URI")) {
        Err(SourceError::OutsideWorkspace { filename }) => {
            assert_eq!(filename, "secret.rs", "rejection names only the file");
        }
        other => panic!("expected OutsideWorkspace, got {other:?}"),
    }
}
