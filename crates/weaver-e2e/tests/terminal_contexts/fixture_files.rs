//! Fixture helpers used only by the terminal-context test target.
//!
//! The shared `support/fixture_io.rs` module is compiled into several
//! integration-test targets, so helpers only this target needs live here to
//! avoid dead-code diagnostics in the others.

use std::path::{Path, PathBuf};

use cap_std::fs::{Dir, Permissions, PermissionsExt as _};
use tempfile::TempDir;

/// Writes `relative`, creating parent directories beneath `temp_dir`.
pub(super) fn write_nested_fixture(
    temp_dir: &TempDir,
    relative: &str,
    content: &str,
) -> std::io::Result<PathBuf> {
    let dir = open_fixture_dir(temp_dir)?;
    if let Some(parent) = Path::new(relative).parent()
        && !parent.as_os_str().is_empty()
    {
        dir.create_dir_all(parent)?;
    }
    dir.write(relative, content)?;
    Ok(temp_dir.path().join(relative))
}

/// Writes an executable script fixture and returns its path.
///
/// Probe scripts stand in for a human's pager or a misbehaving program, so
/// they must carry the execute bit before the CLI can spawn them.
pub(super) fn write_executable(
    temp_dir: &TempDir,
    file_name: &str,
    content: &str,
) -> std::io::Result<PathBuf> {
    let dir = open_fixture_dir(temp_dir)?;
    dir.write(file_name, content)?;
    dir.set_permissions(file_name, Permissions::from_mode(0o755))?;
    Ok(temp_dir.path().join(file_name))
}

/// Reads a fixture file beneath `temp_dir` as text.
pub(super) fn read_fixture(temp_dir: &TempDir, relative: &str) -> std::io::Result<String> {
    open_fixture_dir(temp_dir)?.read_to_string(relative)
}

/// Reports whether `relative` exists beneath `temp_dir`.
pub(super) fn fixture_exists(temp_dir: &TempDir, relative: &str) -> std::io::Result<bool> {
    open_fixture_dir(temp_dir)?.try_exists(relative)
}

fn open_fixture_dir(temp_dir: &TempDir) -> std::io::Result<Dir> {
    Dir::open_ambient_dir(temp_dir.path(), cap_std::ambient_authority())
}
