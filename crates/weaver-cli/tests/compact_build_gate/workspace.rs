//! Workspace-copy helpers for the compact-context build gate.
//!
//! The build gate copies the repository into a fresh directory under Cargo's
//! target tree. The copy omits Git metadata, the default `target` directory,
//! and the active target directory wherever it sits, including a custom target
//! nested beneath a workspace source directory. Skipping only the target
//! subtree keeps sibling workspace members and the registry file available to
//! the nested build.

use std::{
    ffi::OsStr,
    path::{Component, Path, PathBuf},
};

use anyhow::{Context, Result, anyhow, ensure};
use cap_fs_ext::DirExt;
use cap_std::{ambient_authority, fs::Dir};
use tempfile::TempDir;

/// Returns the repository root containing the integration test's crate.
pub(super) fn workspace_root() -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("../..") }

/// Creates the isolated temporary directory inside the build target.
pub(super) fn isolated_temp_dir() -> Result<TempDir> {
    let parent = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    Dir::create_ambient_dir_all(&parent, ambient_authority())
        .with_context(|| format!("create test temporary directory {}", parent.display()))?;
    tempfile::Builder::new()
        .prefix("compact-build-gate-")
        .tempdir_in(&parent)
        .context("create isolated workspace directory")
}

/// Removes `.` and `..` components lexically without touching the filesystem.
fn normalized_path(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            other => normalized.push(other.as_os_str()),
        }
    }
    normalized
}

/// Returns the normalized path of Cargo's active target temporary root.
pub(super) fn active_target_tmp() -> PathBuf {
    normalized_path(&PathBuf::from(env!("CARGO_TARGET_TMPDIR")))
}

/// Copies the workspace into `destination`, omitting Git and target trees.
pub(super) fn copy_workspace(
    source: &Dir,
    destination: &Dir,
    active_target_tmp: &Path,
) -> Result<()> {
    copy_workspace_from(&workspace_root(), source, destination, active_target_tmp)
}

/// Copies a workspace rooted at `root` into `destination`.
///
/// `active_target_tmp` is Cargo's `<target>/tmp` directory. Its parent is the
/// active target directory, which is skipped at any depth so a custom target
/// such as `<workspace>/crates/build-cache` does not hide the `crates` entry.
fn copy_workspace_from(
    root: &Path,
    source: &Dir,
    destination: &Dir,
    active_target_tmp: &Path,
) -> Result<()> {
    WorkspaceCopy::new(root, active_target_tmp).copy_root(source, destination)
}

/// Resolved workspace paths shared by every directory in one copy.
struct WorkspaceCopy {
    /// Normalized workspace root.
    root: PathBuf,
    /// Normalized active target subtree when nested beneath the root.
    target_subtree: Option<PathBuf>,
}

impl WorkspaceCopy {
    /// Resolves `root` and the active target directory beneath it.
    fn new(root: &Path, active_target_tmp: &Path) -> Self {
        let normalized_root = normalized_path(root);
        let target_subtree = active_target_tmp
            .parent()
            .map(normalized_path)
            .filter(|target| target != &normalized_root && target.starts_with(&normalized_root));
        Self {
            root: normalized_root,
            target_subtree,
        }
    }

    /// Copies the workspace root into `destination`.
    fn copy_root(&self, source: &Dir, destination: &Dir) -> Result<()> {
        CopyDir::new(self, source, destination, &self.root).run()
    }

    /// Reports whether an entry at `source_dir/name` must be omitted from the copy.
    fn should_skip(&self, name: &OsStr, source_dir: &Path) -> bool {
        if source_dir == self.root && is_ignored_root_entry(name) {
            return true;
        }
        self.is_target_subtree(name, source_dir)
    }

    /// Reports whether `source_dir/name` is the active target subtree.
    fn is_target_subtree(&self, name: &OsStr, source_dir: &Path) -> bool {
        self.target_subtree
            .as_deref()
            .is_some_and(|target| source_dir.join(name) == target)
    }
}

/// Reports whether a root entry is Git metadata or the default target tree.
fn is_ignored_root_entry(name: &OsStr) -> bool {
    [OsStr::new(".git"), OsStr::new("target")].contains(&name)
}

/// One source and destination directory pair in the recursive copy.
struct CopyDir<'a> {
    /// Resolved workspace paths shared across the copy.
    workspace: &'a WorkspaceCopy,
    /// Source directory being copied.
    source: &'a Dir,
    /// Destination directory receiving the copy.
    destination: &'a Dir,
    /// Normalized source path used for target-subtree matching.
    source_path: &'a Path,
}

impl<'a> CopyDir<'a> {
    /// Binds one directory pair and its normalized source path.
    const fn new(
        workspace: &'a WorkspaceCopy,
        source: &'a Dir,
        destination: &'a Dir,
        source_path: &'a Path,
    ) -> Self {
        Self {
            workspace,
            source,
            destination,
            source_path,
        }
    }

    /// Copies every non-skipped entry of this directory.
    fn run(&self) -> Result<()> {
        for item in self.source.entries().context("read workspace entries")? {
            let entry = item.context("read workspace entry")?;
            let name = entry.file_name();
            if self.workspace.should_skip(&name, self.source_path) {
                continue;
            }
            self.copy_entry(&name)?;
        }
        Ok(())
    }

    /// Copies one workspace entry, recursing into directories.
    fn copy_entry(&self, name: &OsStr) -> Result<()> {
        let entry_path = self.source_path.join(name);
        let display = entry_path.display();
        let file_type = self
            .source
            .symlink_metadata(name)
            .with_context(|| format!("inspect workspace entry {display}"))?
            .file_type();
        // An alias can lead back into the destination under the active target.
        if file_type.is_symlink() {
            return Ok(());
        }
        if file_type.is_dir() {
            self.destination
                .create_dir(name)
                .with_context(|| format!("create copied directory {display}"))?;
            let source_child = self
                .source
                .open_dir(name)
                .with_context(|| format!("open workspace directory {display}"))?;
            let destination_child = self
                .destination
                .open_dir(name)
                .with_context(|| format!("open copied directory {display}"))?;
            CopyDir::new(
                self.workspace,
                &source_child,
                &destination_child,
                &entry_path,
            )
            .run()?;
        } else if file_type.is_file() {
            self.source
                .copy(name, self.destination, name)
                .with_context(|| format!("copy workspace file {display}"))?;
            // Cargo compares source mtimes with the cached dependency build.
            // Recopying an unchanged member must not mark it dirty.
            let modified = self.source.metadata(name)?.modified()?;
            self.destination
                .set_mtime(name, modified.into())
                .with_context(|| format!("preserve modification time for {display}"))?;
        } else {
            return Err(anyhow!("unsupported entry in workspace copy: {display}"));
        }
        Ok(())
    }
}

/// Reports whether `directory` has an entry at `path`.
fn entry_exists(directory: &Dir, path: &Path) -> bool { directory.metadata(path).is_ok() }

#[test]
fn a_nested_target_subtree_is_skipped_without_hiding_its_workspace_parent() -> Result<()> {
    let temp_dir = isolated_temp_dir()?;
    let root = temp_dir.path().join("workspace");
    for relative in [
        "",
        ".git",
        "target",
        "crates/weaver-cli/src",
        "crates/build-cache",
    ] {
        let path = if relative.is_empty() {
            root.clone()
        } else {
            root.join(relative)
        };
        Dir::create_ambient_dir_all(&path, ambient_authority())
            .with_context(|| format!("create fixture directory {}", path.display()))?;
    }
    let fixture = Dir::open_ambient_dir(&root, ambient_authority())?;
    fixture.write("Cargo.toml", "workspace = true\n")?;
    let fixed = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
    fixture.set_mtime(
        "Cargo.toml",
        cap_std::time::SystemTime::from_std(fixed).into(),
    )?;
    fixture.write(".git/HEAD", "ref: refs/heads/main\n")?;
    fixture.write("target/artifact", "default target\n")?;
    fixture.write("crates/weaver-cli/src/lib.rs", "pub fn surface() {}\n")?;
    fixture.write("crates/build-cache/artifact", "custom target\n")?;

    #[cfg(unix)]
    fixture.symlink("crates/build-cache", "cache-link")?;

    let destination_path = temp_dir.path().join("copy");
    Dir::create_ambient_dir_all(&destination_path, ambient_authority())?;
    let destination = Dir::open_ambient_dir(&destination_path, ambient_authority())?;
    let active_target_tmp = root.join("crates/build-cache/tmp");

    copy_workspace_from(&root, &fixture, &destination, &active_target_tmp)?;

    ensure!(
        destination.read_to_string("Cargo.toml")? == "workspace = true\n",
        "the workspace manifest must survive the copy"
    );
    ensure!(
        destination.read_to_string("crates/weaver-cli/src/lib.rs")? == "pub fn surface() {}\n",
        "a workspace member beside the nested target must be copied"
    );
    ensure!(
        destination.metadata("Cargo.toml")?.modified()?
            == fixture.metadata("Cargo.toml")?.modified()?,
        "copying an unchanged Cargo input must preserve its modification time"
    );
    #[cfg(unix)]
    ensure!(
        destination
            .symlink_metadata("cache-link")
            .is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound),
        "a symbolic link to the target must be skipped"
    );
    ensure!(
        !entry_exists(&destination, Path::new("crates/build-cache")),
        "the active target subtree must not be copied"
    );
    ensure!(
        !entry_exists(&destination, Path::new(".git"))
            && !entry_exists(&destination, Path::new("target")),
        "Git metadata and the default target tree must not be copied"
    );
    Ok(())
}
