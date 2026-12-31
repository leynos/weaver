//! Compose profile policy into Birdcage exceptions and launch commands.
//!
//! Validate the initial command against canonical caller grants before adding
//! private runtime mounts from `SandboxProfile`. Preserve environment state with
//! `EnvGuard` around the single-threaded launch.

use std::{
    fmt,
    fs,
    path::{Path, PathBuf},
};

use birdcage::{
    Birdcage,
    Exception,
    Sandbox as BirdcageTrait,
    process::{Child, Command, Output},
};

use crate::{
    env_guard::EnvGuard,
    error::SandboxError,
    profile::{NetworkPolicy, SandboxProfile},
    runtime::thread_count,
};

/// Builder for sandboxed commands.
pub type SandboxCommand = Command;
/// Handle to a running sandboxed process.
pub type SandboxChild = Child;
/// Captured output from a sandboxed process.
pub type SandboxOutput = Output;

/// Launches commands inside a restrictive sandbox.
pub struct Sandbox {
    /// Policy applied to every command launched through this sandbox.
    profile: SandboxProfile,
    /// Reads the host's live thread count before each spawn.
    thread_counter: Box<dyn Fn() -> Result<usize, std::io::Error> + Send + Sync>,
}

impl fmt::Debug for Sandbox {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Sandbox")
            .field("profile", &self.profile)
            .finish_non_exhaustive()
    }
}

impl Sandbox {
    /// Creates a sandbox with the supplied profile.
    #[must_use]
    pub fn new(profile: SandboxProfile) -> Self {
        Self {
            profile,
            thread_counter: Box::new(thread_count),
        }
    }

    /// Creates a sandbox with the supplied profile and a stub thread counter.
    #[cfg(test)]
    pub fn with_thread_counter_for_tests(
        profile: SandboxProfile,
        counter: Box<dyn Fn() -> Result<usize, std::io::Error> + Send + Sync>,
    ) -> Self {
        Self {
            profile,
            thread_counter: counter,
        }
    }

    /// Spawns the provided command inside the configured sandbox.
    ///
    /// The command's program path must be absolute and whitelisted on the
    /// profile. When more than one thread exists in the current process the
    /// function returns [`SandboxError::MultiThreaded`] to avoid triggering the
    /// single-thread assertion enforced by `birdcage`.
    ///
    /// # Errors
    ///
    /// Returns [`SandboxError::MultiThreaded`] when the host has more than one
    /// thread, [`SandboxError::ThreadCountUnavailable`] when the thread count
    /// cannot be read, and errors from program validation or `birdcage`.
    pub fn spawn(&self, command: SandboxCommand) -> Result<SandboxChild, SandboxError> {
        self.ensure_single_threaded()?;
        let program = Self::canonical_program(Path::new(command.get_program()))?;
        self.ensure_program_whitelisted(&program)?;

        let env_guard = EnvGuard::capture();
        let exceptions = self.collect_exceptions(&program)?;

        let mut sandbox = Birdcage::new();
        for exception in exceptions {
            sandbox.add_exception(exception)?;
        }

        let child = sandbox.spawn(command)?;
        drop(env_guard);
        Ok(child)
    }

    /// Rejects a spawn when `birdcage`'s single-thread invariant would be broken.
    fn ensure_single_threaded(&self) -> Result<(), SandboxError> {
        let threads = (self.thread_counter)()
            .map_err(|source| SandboxError::ThreadCountUnavailable { source })?;
        if threads > 1 {
            return Err(SandboxError::MultiThreaded {
                thread_count: threads,
            });
        }
        Ok(())
    }

    /// Rejects a program that the profile does not authorise.
    fn ensure_program_whitelisted(&self, program: &Path) -> Result<(), SandboxError> {
        let authorised = self.profile.executable_paths_canonicalised()?;
        if authorised.iter().any(|p| p == program) {
            return Ok(());
        }
        Err(SandboxError::ExecutableNotAuthorised {
            program: program.to_path_buf(),
        })
    }

    /// Builds the `birdcage` exceptions implied by the profile.
    fn collect_exceptions(&self, _program: &Path) -> Result<Vec<Exception>, SandboxError> {
        let mut exceptions = Vec::new();
        let read_only = self.profile.read_only_paths_canonicalised()?;
        let read_write = self.profile.read_write_paths_canonicalised()?;
        let executables = self.profile.executable_paths_canonicalised()?;

        // Keep original aliases: Birdcage recreates paths such as `/lib64`
        // inside the sandbox when mounting their canonical targets.
        for path in self.profile.runtime_paths() {
            exceptions.push(Exception::ExecuteAndRead(path.clone()));
        }
        for path in read_only {
            exceptions.push(Exception::Read(path.clone()));
        }
        for path in read_write {
            exceptions.push(Exception::WriteAndRead(path.clone()));
        }
        for path in executables {
            exceptions.push(Exception::ExecuteAndRead(path.clone()));
        }

        exceptions.extend(self.profile.environment_policy().to_exceptions());

        if matches!(self.profile.network_policy(), NetworkPolicy::Allow) {
            exceptions.push(Exception::Networking);
        }

        Ok(exceptions)
    }

    /// Resolves an absolute program path, failing when it does not exist.
    fn canonical_program(program: &Path) -> Result<PathBuf, SandboxError> {
        if !program.is_absolute() {
            return Err(SandboxError::ProgramNotAbsolute(program.to_path_buf()));
        }

        canonicalise(program, true)
    }
}

/// Canonicalises each path, tolerating paths that do not exist yet.
pub(crate) fn canonicalised_set(paths: &[PathBuf]) -> Result<Vec<PathBuf>, SandboxError> {
    paths.iter().map(|path| canonicalise(path, false)).collect()
}

/// Canonicalises `path`, optionally requiring that it exists.
fn canonicalise(path: &Path, require_exists: bool) -> Result<PathBuf, SandboxError> {
    match fs::canonicalize(path) {
        Ok(resolved) => Ok(resolved),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            if require_exists {
                return Err(SandboxError::MissingPath {
                    path: path.to_path_buf(),
                });
            }

            rebuild_from_existing_ancestor(path)
        }
        Err(source) => Err(SandboxError::CanonicalisationFailed {
            path: path.to_path_buf(),
            source,
        }),
    }
}

/// Rebuilds a non-existent path from its nearest existing ancestor.
fn rebuild_from_existing_ancestor(path: &Path) -> Result<PathBuf, SandboxError> {
    let Some(existing) = path.ancestors().find(|candidate| candidate.exists()) else {
        return Err(SandboxError::MissingPath {
            path: path.to_path_buf(),
        });
    };

    let base =
        fs::canonicalize(existing).map_err(|source| SandboxError::CanonicalisationFailed {
            path: existing.to_path_buf(),
            source,
        })?;

    // `existing` comes from `path.ancestors()`, so this prefix relationship
    // should always hold. If it does not, treat it as an internal invariant
    // break rather than a caller error.
    let tail = path
        .strip_prefix(existing)
        .map_err(|_| SandboxError::CanonicalisationFailed {
            path: path.to_path_buf(),
            source: std::io::Error::other("strip_prefix failed for known ancestor"),
        })?;

    Ok(base.join(tail))
}

#[cfg(all(
    test,
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
mod tests {
    //! Exact initial-command authorization stays separate from runtime mounts.

    use std::path::Path;

    use super::Sandbox;
    use crate::{SandboxError, SandboxProfile};

    proptest::proptest! {
        #[test]
        fn initial_command_grants_are_exact(
            name in "[a-zA-Z0-9_]{1,24}",
            grants in proptest::collection::vec(proptest::bool::ANY, 5),
            redundant_components in 0_usize..8,
        ) {
            use std::{collections::BTreeSet, fs, path::PathBuf};

            let directory = tempfile::tempdir().expect("create caller command directory");
            let command = directory.path().join(format!("command-{name}"));
            fs::write(&command, b"caller command").expect("create caller command");
            let alias = directory.path().join("alias");
            std::os::unix::fs::symlink(&command, &alias).expect("create command alias");
            #[cfg(target_arch = "x86_64")]
            let (root, loader) = ("/lib64", "ld-linux-x86-64.so.2");
            #[cfg(target_arch = "aarch64")]
            let (root, loader) = ("/lib", "ld-linux-aarch64.so.1");
            let mut runtime_command = PathBuf::from(root);
            for _ in 0..redundant_components {
                runtime_command.push(".");
            }
            runtime_command.push(loader);
            let candidates = [
                command, alias, directory.path().to_path_buf(),
                runtime_command, PathBuf::from(root),
            ];
            // Use the OS canonicalizer and a set as an independent admission
            // oracle. Include parent directories to catch prefix-based grants.
            let mut expected = BTreeSet::new();
            let mut profile = SandboxProfile::new();
            for (candidate, granted) in candidates.iter().zip(grants) {
                if granted {
                    expected.insert(fs::canonicalize(candidate).expect("canonicalize grant"));
                    profile = profile.allow_executable(candidate);
                }
            }
            let sandbox = Sandbox::new(profile);
            for candidate in candidates {
                let canonical = Sandbox::canonical_program(&candidate)
                    .expect("canonicalize candidate program");
                let admitted = sandbox.ensure_program_whitelisted(&canonical).is_ok();
                proptest::prop_assert_eq!(admitted, expected.contains(&canonical),
                    "candidate {:?} with canonical grants {:?}", candidate, expected);
            }
        }
    }

    #[test]
    fn runtime_loader_is_not_an_initial_command_grant() {
        let sandbox = Sandbox::new(SandboxProfile::new().allow_executable("/usr/bin/env"));
        #[cfg(target_arch = "x86_64")]
        let program = Path::new("/lib64/ld-linux-x86-64.so.2");
        #[cfg(target_arch = "aarch64")]
        let program = Path::new("/lib/ld-linux-aarch64.so.1");
        assert!(
            program.exists(),
            "host dynamic loader must exist for this test"
        );
        let canonical_program =
            Sandbox::canonical_program(program).expect("host loader must canonicalize");
        let error = sandbox
            .ensure_program_whitelisted(&canonical_program)
            .expect_err("runtime mount must not authorize an initial command");
        assert!(
            matches!(error, SandboxError::ExecutableNotAuthorised { program: denied } if denied == canonical_program),
            "runtime root must stay outside caller executable allowlist"
        );
    }
}
