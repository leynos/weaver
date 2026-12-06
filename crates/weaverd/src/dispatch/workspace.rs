//! Retained capability for the dispatch workspace boundary.
//!
//! The daemon captures its workspace root once at start-up. Handlers that
//! validate client-supplied paths use this retained directory capability rather
//! than resolving the root pathname again per request, so a directory replaced
//! after start-up cannot redirect a read outside the workspace the daemon was
//! launched in. The canonical path and the requested root are opened and
//! compared so acquisition does not silently pair a path with a different
//! directory, and the root pathname is rechecked against the retained handle on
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
    /// dispatcher accepts requests. The canonical path and the requested root
    /// are opened and compared, so a mismatch between them is rejected. The
    /// capability defines the workspace from this point; [`Self::verify_binding`]
    /// rejects requests if the stored root later stops naming it. Callers that
    /// hold the returned value keep operating on the directory actually
    /// opened, even if its pathname is replaced later.
    ///
    /// # Errors
    ///
    /// Returns the IO error when the root cannot be canonicalised or opened,
    /// or when the two opens name different directories.
    pub(crate) fn open(root: PathBuf) -> io::Result<Self> {
        let canonical_root = root.canonicalize()?;
        let named = Dir::open_ambient_dir(&canonical_root, cap_std::ambient_authority())?;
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
        // Opening as a directory uses `O_DIRECTORY`, so a non-directory
        // replacement such as a FIFO is rejected without blocking.
        let named = Dir::open_ambient_dir(&self.root, cap_std::ambient_authority())?;
        ensure_same_directory(&named, &self.dir)
    }
}

/// Fails unless `named` and `dir` are capabilities for the same directory.
fn ensure_same_directory(named: &Dir, dir: &Dir) -> io::Result<()> {
    let named_handle = FileHandle::from_file(named.try_clone()?.into_std_file())?;
    let opened_handle = FileHandle::from_file(dir.try_clone()?.into_std_file())?;
    if named_handle == opened_handle {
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

        let named = open_child(&base_dir, "first")?;
        let same = open_child(&base_dir, "first")?;
        ensure_same_directory(&named, &same)
            .map_err(|error| format!("same directory should bind: {error}"))?;

        let other = open_child(&base_dir, "second")?;
        match ensure_same_directory(&named, &other) {
            Err(error)
                if error.to_string() == "workspace root changed while it was being opened" =>
            {
                Ok(())
            }
            Err(error) => Err(format!("unexpected rejection message: {error}")),
            Ok(()) => Err(String::from("a different directory must be rejected")),
        }
    }

    /// Replacing the root with a regular file must fail the binding check.
    #[test]
    fn verify_binding_rejects_a_regular_file_root() -> Result<(), String> {
        let base = TempDir::new().map_err(|error| format!("temp dir: {error}"))?;
        let workspace_path = base.path().join("ws");
        crate::tests::support::fs::create_dir_all(&workspace_path)
            .map_err(|error| format!("create workspace: {error}"))?;
        let boundary = WorkspaceBoundary::open(workspace_path.clone())
            .map_err(|error| format!("open boundary: {error}"))?;

        let base_dir = Dir::open_ambient_dir(base.path(), cap_std::ambient_authority())
            .map_err(|error| format!("open base: {error}"))?;
        base_dir
            .rename("ws", &base_dir, "ws-original")
            .map_err(|error| format!("rename workspace: {error}"))?;
        base_dir
            .write("ws", b"not a directory")
            .map_err(|error| format!("write replacement: {error}"))?;

        match boundary.verify_binding() {
            Err(_) => Ok(()),
            Ok(()) => Err(String::from("a regular-file root must be rejected")),
        }
    }

    /// A FIFO at the root must be rejected without a blocking open.
    #[cfg(unix)]
    #[test]
    fn verify_binding_rejects_a_fifo_root_without_blocking() -> Result<(), String> {
        use std::{os::fd::AsFd, sync::mpsc, time::Duration};

        let base = TempDir::new().map_err(|error| format!("temp dir: {error}"))?;
        let workspace_path = base.path().join("ws");
        crate::tests::support::fs::create_dir_all(&workspace_path)
            .map_err(|error| format!("create workspace: {error}"))?;
        let boundary = WorkspaceBoundary::open(workspace_path.clone())
            .map_err(|error| format!("open boundary: {error}"))?;

        let base_dir = Dir::open_ambient_dir(base.path(), cap_std::ambient_authority())
            .map_err(|error| format!("open base: {error}"))?;
        base_dir
            .rename("ws", &base_dir, "ws-original")
            .map_err(|error| format!("rename workspace: {error}"))?;
        rustix::fs::mkfifoat(
            base_dir.as_fd(),
            "ws",
            rustix::fs::Mode::RUSR | rustix::fs::Mode::WUSR,
        )
        .map_err(|error| format!("create fifo: {error}"))?;

        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let _send = sender.send(boundary.verify_binding().is_err());
        });
        match receiver.recv_timeout(Duration::from_secs(5)) {
            Ok(true) => Ok(()),
            Ok(false) => Err(String::from("a FIFO root must be rejected")),
            Err(_) => Err(String::from("verify_binding blocked on a FIFO root")),
        }
    }
}
