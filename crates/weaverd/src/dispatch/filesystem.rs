//! Capability-based filesystem helpers for dispatch handlers.

use std::{io, path::Path};

use cap_std::fs::Dir;

use crate::cap_fs::open_parent_dir;

/// Reads a file by opening its parent directory as a capability.
pub(super) fn read_to_string(path: &Path) -> io::Result<String> {
    let (dir, filename) = open_parent_dir(path)?;
    dir.read_to_string(filename)
}

/// Reads `relative` through the retained directory capability `dir`.
///
/// Every component is resolved relative to the directory handle, so the read
/// stays beneath the capability even when a directory on the path is replaced
/// by a symlink after an earlier canonicalisation. Callers pass a path already
/// validated as residing beneath the same directory.
pub(super) fn read_to_string_beneath(dir: &Dir, relative: &Path) -> io::Result<String> {
    dir.read_to_string(relative)
}
