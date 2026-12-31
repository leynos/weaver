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

    /// Recreate the disposable source tree at the same path under the lock.
    ///
    /// Cargo records absolute paths for local dependencies. Keep the path
    /// stable without trusting files left by an interrupted test.
    pub(super) fn fresh_workspace(&mut self) -> Result<tempfile::TempDir> {
        let parent = self.target.parent().context("missing cache parent")?;
        let root = Dir::open_ambient_dir(parent, ambient_authority())?;
        let name = "compact-source";
        if root.try_exists(name)? {
            ensure!(
                root.symlink_metadata(name)?.is_dir(),
                "unexpected workspace entry"
            );
            root.remove_dir_all(name)?;
        }
        Ok(tempfile::Builder::new()
            .prefix(name)
            .rand_bytes(0)
            .tempdir_in(parent)?)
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
    fn interrupted_workspace_is_replaced_at_the_same_path() -> Result<()> {
        let parent = isolated_temp_dir()?;
        let mut cache = BuildCache::acquire(parent.path())?;
        let previous = cache.fresh_workspace()?.keep();
        Dir::open_ambient_dir(&previous, ambient_authority())?.write("stale", b"old")?;
        drop(cache);
        let mut next = BuildCache::acquire(parent.path())?;
        let fresh = next.fresh_workspace()?;
        ensure!(fresh.path() == previous, "workspace path changed");
        ensure!(
            !Dir::open_ambient_dir(fresh.path(), ambient_authority())?.try_exists("stale")?,
            "interrupted build contaminated the next copy"
        );
        Ok(())
    }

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

    proptest::proptest! {
        #![proptest_config(proptest::test_runner::Config::with_cases(24))]
        #[test]
        fn cache_transitions_preserve_dependencies_and_clear_outputs(
            operations in proptest::collection::vec((0_u8..5, proptest::num::u8::ANY), 1..40),
        ) {
            let parent = isolated_temp_dir().map_err(|error| proptest::test_runner::TestCaseError::fail(error.to_string()))?;
            let mut owner = Some(BuildCache::acquire(parent.path()).map_err(|error| proptest::test_runner::TestCaseError::fail(error.to_string()))?);
            let target = owner.as_ref().expect("initial owner").target.clone();
            let directory = Dir::open_ambient_dir(&target, ambient_authority())?;
            let mut dependency = None;
            let mut outputs = [false; 2];
            for (operation, value) in operations {
                match operation {
                    0 => {
                        if owner.is_some() {
                            proptest::prop_assert!(BuildCache::acquire(parent.path()).is_err());
                        } else {
                            owner = Some(BuildCache::acquire(parent.path()).map_err(|error| proptest::test_runner::TestCaseError::fail(error.to_string()))?);
                            outputs = [false; 2];
                        }
                    }
                    1 => { owner = None; }
                    2 => {
                        directory.write("dependency", [value])?;
                        dependency = Some(value);
                    }
                    3 => {
                        directory.write(AGENT_CONTEXT_FILE, b"stale")?;
                        outputs[0] = true;
                    }
                    _ => {
                        directory.write(MANUAL_PAGE_FILE, b"stale")?;
                        outputs[1] = true;
                    }
                }
                if owner.is_some() {
                    proptest::prop_assert!(BuildCache::acquire(parent.path()).is_err());
                }
                for (name, present) in [AGENT_CONTEXT_FILE, MANUAL_PAGE_FILE].into_iter().zip(outputs) {
                    proptest::prop_assert_eq!(directory.exists(name), present);
                }
                if let Some(expected_byte) = dependency {
                    proptest::prop_assert_eq!(directory.read("dependency")?, vec![expected_byte]);
                }
            }
            drop(owner);
            let next = BuildCache::acquire(parent.path()).map_err(|error| proptest::test_runner::TestCaseError::fail(error.to_string()))?;
            proptest::prop_assert!(generated_outputs(&next.target).map_err(|error| proptest::test_runner::TestCaseError::fail(error.to_string()))?.is_empty());
            if let Some(expected_byte) = dependency {
                proptest::prop_assert_eq!(directory.read("dependency")?, vec![expected_byte]);
            }
        }
    }
}
