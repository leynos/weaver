//! Fixture files, environment helpers, and daemon-line builders for CLI tests.
//!
//! Shared setup that is not part of [`TestWorld`](super::TestWorld) lives here so
//! the world type stays focused on driving the CLI and capturing its output.

use std::{
    cell::RefCell,
    io,
    path::{Component, PathBuf},
};

use anyhow::{Context, Result};
use cap_std::fs::Dir;
use rstest::fixture;
use weaver_test_macros::allow_fixture_expansion_lints;

use super::TestWorld;

pub(crate) fn open_parent_dir(path: &std::path::Path) -> io::Result<(Dir, PathBuf)> {
    let parent = path.parent().unwrap_or_else(|| std::path::Path::new("."));
    let file_name = path.file_name().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("path has no file name: {}", path.display()),
        )
    })?;
    let dir = Dir::open_ambient_dir(parent, cap_std::ambient_authority())?;
    Ok((dir, PathBuf::from(file_name)))
}

pub(crate) fn ensure_relative_dirs(
    root: &std::path::Path,
    relative: &std::path::Path,
) -> io::Result<()> {
    let mut dir = Dir::open_ambient_dir(root, cap_std::ambient_authority())?;
    for component in relative.components() {
        match component {
            Component::CurDir => {}
            Component::Normal(name) => {
                match dir.create_dir(name) {
                    Ok(()) => {}
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                    Err(error) => return Err(error),
                }
                dir = dir.open_dir(name)?;
            }
            other => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("unexpected relative path component: {other:?}"),
                ));
            }
        }
    }
    Ok(())
}

pub(crate) fn write_test_file(path: &std::path::Path, content: &[u8]) -> io::Result<()> {
    let (dir, file_name) = open_parent_dir(path)?;
    dir.write(file_name, content)
}

pub(crate) fn read_test_file_to_string(path: &std::path::Path) -> io::Result<String> {
    let (dir, file_name) = open_parent_dir(path)?;
    dir.read_to_string(file_name)
}

pub(crate) fn read_fixture(name: &str) -> Result<String> {
    let normalized = name.trim().trim_matches('"');
    let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.push("tests");
    path.push("golden");
    path.push(normalized);
    read_test_file_to_string(&path).with_context(|| format!("read fixture at {}", path.display()))
}

pub(crate) fn decode_utf8(buffer: Vec<u8>, label: &str) -> Result<String> {
    String::from_utf8(buffer).with_context(|| format!("{label} utf8"))
}

pub(crate) fn default_daemon_lines() -> Vec<String> {
    vec![
        "{\"kind\":\"stream\",\"stream\":\"stdout\",\"data\":\"daemon says hello\"}".to_owned(),
        "{\"kind\":\"stream\",\"stream\":\"stderr\",\"data\":\"daemon complains\"}".to_owned(),
        r#"{"kind":"exit","status":17}"#.to_owned(),
    ]
}

/// Builds a stdout stream entry plus exit record for a custom payload.
///
/// This mirrors the structure of `default_daemon_lines` so sibling test helpers
/// can emit deterministic stdout-only sequences with a trailing exit event.
pub(crate) fn daemon_lines_for_stdout(payload: &str) -> anyhow::Result<Vec<String>> {
    let stream = serde_json::json!({
        "kind": "stream",
        "stream": "stdout",
        "data": payload,
    });
    Ok(vec![
        serde_json::to_string(&stream)?,
        r#"{"kind":"exit","status":0}"#.to_owned(),
    ])
}

/// Builds a stderr stream entry plus exit record for a custom payload.
pub(crate) fn daemon_lines_for_stderr(payload: &str, status: i32) -> anyhow::Result<Vec<String>> {
    let stream = serde_json::json!({
        "kind": "stream",
        "stream": "stderr",
        "data": payload,
    });
    let exit = serde_json::json!({
        "kind": "exit",
        "status": status,
    });
    Ok(vec![
        serde_json::to_string(&stream)?,
        serde_json::to_string(&exit)?,
    ])
}

// ── Fixtures ───────────────────────────────────────────────────────────────────

#[allow_fixture_expansion_lints]
#[fixture]
pub(crate) fn world() -> RefCell<TestWorld> { RefCell::new(TestWorld::default()) }
