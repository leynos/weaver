//! Retained capability for the dispatch workspace boundary.
//!
//! The daemon captures its workspace root once at start-up. Handlers that
//! validate client-supplied paths use this retained directory capability rather
//! than resolving the root pathname again per request, so a directory replaced
//! after start-up cannot redirect a read outside the workspace the daemon was
//! launched in.

use std::{
    io,
    path::{Path, PathBuf},
};

use cap_std::fs::Dir;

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
    /// dispatcher accepts requests. Callers that hold the returned value keep
    /// operating on the directory actually opened, even if its pathname is
    /// replaced later.
    ///
    /// # Errors
    ///
    /// Returns the IO error when the root cannot be canonicalised or opened.
    pub(crate) fn open(root: PathBuf) -> io::Result<Self> {
        let canonical_root = root.canonicalize()?;
        let dir = Dir::open_ambient_dir(root, cap_std::ambient_authority())?;
        Ok(Self {
            root: canonical_root,
            dir,
        })
    }

    /// Returns the canonical workspace root.
    pub(crate) fn root(&self) -> &Path { &self.root }

    /// Returns the retained directory capability.
    pub(crate) const fn dir(&self) -> &Dir { &self.dir }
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

        let reopened = WorkspaceBoundary::open(base.path().join("workspace"))
            .map_err(|error| format!("reopen boundary: {error}"))?;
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
}
