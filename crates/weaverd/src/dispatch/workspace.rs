//! Retained capability for the dispatch workspace boundary.
//!
//! The daemon captures its workspace root once at start-up. Handlers that
//! validate client-supplied paths use this retained directory capability rather
//! than resolving the root pathname again per request, so a directory replaced
//! after start-up cannot redirect a read outside the workspace the daemon was
//! launched in. The identity the path named before opening is checked against
//! the opened handle, and the root pathname is rechecked against that handle on
//! every request that uses it, so a pathname whose meaning has changed is
//! rejected instead of silently mapping into a different directory.

use std::{
    io,
    path::{Path, PathBuf},
};

use cap_std::fs::Dir;
use same_file::Handle as FileHandle;

/// A canonical workspace root and a capability opened at that root.
pub(crate) struct WorkspaceBoundary {
    /// Canonical path of the workspace the capability was opened at.
    root: PathBuf,
    /// Directory capability retained for the daemon's lifetime.
    dir: Dir,
}

impl WorkspaceBoundary {
    /// Canonicalises `root` and opens it as a directory capability.
    ///
    /// Acquisition happens once during daemon construction, before the
    /// dispatcher accepts requests. The identity recorded before the open is
    /// checked against the opened handle, so a root swapped during acquisition
    /// is rejected instead of binding the boundary to a different directory.
    /// Callers that hold the returned value keep operating on the directory
    /// actually opened, even if its pathname is replaced later.
    ///
    /// # Errors
    ///
    /// Returns the IO error when the root cannot be canonicalised or opened,
    /// or when the opened directory is not the one the path named.
    pub(crate) fn open(root: PathBuf) -> io::Result<Self> {
        let canonical_root = root.canonicalize()?;
        let named = FileHandle::from_path(&canonical_root)?;
        let dir = Dir::open_ambient_dir(root, cap_std::ambient_authority())?;
        ensure_same_directory(&named, &dir)?;
        Ok(Self {
            root: canonical_root,
            dir,
        })
    }

    /// Returns the canonical workspace root.
    pub(crate) fn root(&self) -> &Path { &self.root }

    /// Returns the retained directory capability.
    pub(crate) const fn dir(&self) -> &Dir { &self.dir }

    /// Ensures the stored root pathname still names the retained directory.
    ///
    /// Handlers call this before validating a client path. If the root was
    /// moved or replaced after acquisition, the stored pathname and the
    /// retained handle no longer agree, and continuing would map client paths
    /// through a namespace that does not describe the directory actually read.
    ///
    /// # Errors
    ///
    /// Returns an IO error when the stored root cannot be inspected or names a
    /// different directory from the retained handle.
    pub(crate) fn verify_binding(&self) -> io::Result<()> {
        let named = FileHandle::from_path(&self.root)?;
        ensure_same_directory(&named, &self.dir)
    }
}

/// Fails unless `dir` is the directory that `named` identified.
fn ensure_same_directory(named: &FileHandle, dir: &Dir) -> io::Result<()> {
    let opened = FileHandle::from_file(dir.try_clone()?.into_std_file())?;
    if named == &opened {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "workspace root changed while it was being opened",
        ))
    }
}

#[cfg(test)]
mod tests {
    //! Behaviour tests for capability retention across root replacement.

    use tempfile::TempDir;

    use super::*;

    /// Opens `workspace` beneath `base`, failing the test with `context`.
    fn open_child(base: &Dir, child: &str) -> Result<Dir, String> {
        base.open_dir(child)
            .map_err(|error| format!("open {child}: {error}"))
    }

    #[test]
    fn retained_capability_reads_the_original_directory_after_replacement() -> Result<(), String> {
        let base = TempDir::new().map_err(|error| format!("temp dir: {error}"))?;
        let base_dir = Dir::open_ambient_dir(base.path(), cap_std::ambient_authority())
            .map_err(|error| format!("open base: {error}"))?;
        base_dir
            .create_dir("workspace")
            .map_err(|error| format!("create workspace: {error}"))?;
        open_child(&base_dir, "workspace")?
            .write("source.rs", "original\n")
            .map_err(|error| format!("write original: {error}"))?;

        let boundary = WorkspaceBoundary::open(base.path().join("workspace"))
            .map_err(|error| format!("open boundary: {error}"))?;
        boundary
            .verify_binding()
            .map_err(|error| format!("the fresh boundary should bind: {error}"))?;

        // Replace the root pathname with a fresh directory holding different
        // content. A pathname-based reopen would observe the replacement.
        base_dir
            .rename("workspace", &base_dir, "workspace-original")
            .map_err(|error| format!("rename original: {error}"))?;
        base_dir
            .create_dir("workspace")
            .map_err(|error| format!("create replacement: {error}"))?;
        open_child(&base_dir, "workspace")?
            .write("source.rs", "replacement\n")
            .map_err(|error| format!("write replacement: {error}"))?;

        let retained = boundary
            .dir()
            .read_to_string("source.rs")
            .map_err(|error| format!("read retained: {error}"))?;
        if retained != "original\n" {
            return Err(format!(
                "retained capability should read the original directory, got {retained:?}"
            ));
        }
        if boundary.verify_binding().is_ok() {
            return Err(String::from(
                "a replaced root pathname must no longer bind to the retained directory",
            ));
        }

        let reopened = WorkspaceBoundary::open(base.path().join("workspace"))
            .map_err(|error| format!("reopen boundary: {error}"))?;
        reopened
            .verify_binding()
            .map_err(|error| format!("the replacement boundary should bind: {error}"))?;
        let replacement = reopened
            .dir()
            .read_to_string("source.rs")
            .map_err(|error| format!("read replacement: {error}"))?;
        if replacement != "replacement\n" {
            return Err(format!(
                "a fresh boundary should observe the replacement, got {replacement:?}"
            ));
        }
        Ok(())
    }

    #[test]
    fn identity_check_binds_only_the_named_directory() -> Result<(), String> {
        let base = TempDir::new().map_err(|error| format!("temp dir: {error}"))?;
        let base_dir = Dir::open_ambient_dir(base.path(), cap_std::ambient_authority())
            .map_err(|error| format!("open base: {error}"))?;
        base_dir
            .create_dir("first")
            .map_err(|error| format!("create first: {error}"))?;
        base_dir
            .create_dir("second")
            .map_err(|error| format!("create second: {error}"))?;

        let first_path = base.path().join("first");
        let named = FileHandle::from_path(&first_path)
            .map_err(|error| format!("identify first: {error}"))?;
        let same = Dir::open_ambient_dir(&first_path, cap_std::ambient_authority())
            .map_err(|error| format!("open first: {error}"))?;
        ensure_same_directory(&named, &same)
            .map_err(|error| format!("same directory should bind: {error}"))?;

        let other = Dir::open_ambient_dir(base.path().join("second"), cap_std::ambient_authority())
            .map_err(|error| format!("open second: {error}"))?;
        if ensure_same_directory(&named, &other).is_ok() {
            return Err(String::from("a different directory must be rejected"));
        }
        Ok(())
    }
}
