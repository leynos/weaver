//! Exclusive dependency cache for the isolated compact-context build gate.
//!
//! Only the setup and its matching test use this target. Source copies are
//! disposable. The cache keeps compiled dependencies across both invocations.

use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, ensure};
use cap_std::{
    ambient_authority,
    fs::{Dir, File, OpenOptions},
};

use super::outputs::{AGENT_CONTEXT_FILE, MANUAL_PAGE_FILE, generated_outputs};

/// Keeps the OS lock alive through every check and output inspection.
pub(super) struct BuildCache {
    /// Nested Cargo target, distinct from the workspace's build products.
    pub(super) target: PathBuf,
    /// Dropping the handle also releases the lock on early return.
    _lock: File,
}

impl BuildCache {
    /// Refuses concurrent checks instead of racing another copy's output.
    pub(super) fn acquire(parent: &Path) -> Result<Self> {
        let root = Dir::open_ambient_dir(parent, ambient_authority())?;
        // A misleading ancestor called "target" must not attract generated pages.
        let mut target = PathBuf::new();
        for part in ["compact-build-cache-v1", "target", "isolated"] {
            target.push(part);
            root.create_dir_all(&target)?;
            ensure!(
                root.symlink_metadata(&target)?.is_dir(),
                "expected a real cache directory: {}",
                target.display()
            );
        }
        let lock = root
            .open_with(
                target.join("gate.lock"),
                OpenOptions::new()
                    .read(true)
                    .write(true)
                    .create(true)
                    .truncate(false),
            )?
            .into_std();
        fs4::FileExt::try_lock(&lock).context("compact build cache is already in use")?;
        let cache = Self {
            target: parent.join(target),
            _lock: File::from_std(lock),
        };
        // A killed test may have written either output before it stopped.
        cache.clear_outputs()?;
        Ok(cache)
    }

    /// Keep Cargo's dependencies, removing only the gate's two named outputs.
    pub(super) fn clear_outputs(&self) -> Result<()> {
        let dir = Dir::open_ambient_dir(&self.target, ambient_authority())?;
        for path in generated_outputs(&self.target)? {
            let name = path.file_name();
            ensure!(
                name == Some(OsStr::new(AGENT_CONTEXT_FILE))
                    || name == Some(OsStr::new(MANUAL_PAGE_FILE)),
                "unexpected generated output: {}",
                path.display()
            );
            dir.remove_file(path)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    //! A stale page cannot make a rejected build appear successful.

    use super::*;
    use crate::workspace::isolated_temp_dir;

    #[test]
    fn exclusive_cache_preserves_dependencies_across_owners() -> Result<()> {
        let parent = isolated_temp_dir()?;
        let cache = BuildCache::acquire(parent.path())?;
        ensure!(
            BuildCache::acquire(parent.path()).is_err(),
            "a second owner acquired the cache"
        );
        let dir = Dir::open_ambient_dir(&cache.target, ambient_authority())?;
        dir.write("dependency", b"warm")?;
        dir.write(AGENT_CONTEXT_FILE, b"stale")?;
        dir.write(MANUAL_PAGE_FILE, b"stale")?;
        drop(cache);
        let next = BuildCache::acquire(parent.path())?;
        ensure!(
            generated_outputs(&next.target)?.is_empty(),
            "a stale output survived"
        );
        ensure!(dir.read("dependency")? == b"warm", "a dependency was lost");
        Ok(())
    }
}
