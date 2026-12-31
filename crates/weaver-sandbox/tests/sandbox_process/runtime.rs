//! Exercise ELF loader aliases and executable mappings through `/usr/bin/env`.
//!
//! Define `sandbox::full_environment_in_single_thread_child`, registered in
//! `cases::CASES` and run by `runner` in a fresh single-threaded child process.
//! Check Unicode markers in the sandbox and restored worker, while the parent
//! checks that neither marker leaked into its environment.

use std::{env, io::Write as _, process::Command};

use anyhow::{Context as _, Result, ensure};
use cap_std::{ambient_authority, fs::Dir};
use weaver_sandbox::{Sandbox, SandboxCommand, SandboxProfile, process::Stdio};

/// The direct command must run in the same single-threaded worker as the other cases.
pub const NAME: &str = "sandbox::full_environment_in_single_thread_child";

/// Non-ASCII values make accidental transcoding visible.
pub const MARKERS: [(&str, &str); 2] = [("KEEP_ME", "present-λ"), ("DROP_ME", "remove-me-東京")];

/// The worker's environment must not leak into the test runner.
pub fn check_parent(phase: &str) -> Result<()> {
    for (key, value) in MARKERS {
        ensure!(
            env::var_os(key).as_deref() != Some(std::ffi::OsStr::new(value)),
            "parent contains {key} {phase}"
        );
    }
    Ok(())
}

/// Require both exact marker lines from a successful execution.
fn check_output(output: &[u8], label: &str) -> Result<()> {
    let text = std::str::from_utf8(output).context("decode env output")?;
    for (key, value) in MARKERS {
        let marker = format!("{key}={value}");
        ensure!(
            text.lines().any(|line| line == marker),
            "{label} lacks {marker}"
        );
    }
    Ok(())
}

/// Verify successful execution, full inheritance and the worker's restored environment.
pub fn run() -> Result<()> {
    let process = Dir::open_ambient_dir("/proc/self", ambient_authority())?;
    let status = process.read_to_string("status")?;
    let threads = status
        .lines()
        .find(|line| line.starts_with("Threads:"))
        .context("find thread count")?;
    ensure!(
        threads.split_whitespace().eq(["Threads:", "1"]),
        "worker is not single-threaded: {threads}"
    );

    let profile = SandboxProfile::new()
        .allow_executable("/usr/bin/env")
        .allow_full_environment();
    let mut command = SandboxCommand::new("/usr/bin/env");
    command.stdout(Stdio::piped());
    let output = Sandbox::new(profile)
        .spawn(command)
        .context("spawn sandboxed env")?
        .wait_with_output()
        .context("wait for sandboxed env")?;
    ensure!(
        output.status.success(),
        "sandboxed env failed: {}",
        output.status
    );
    check_output(&output.stdout, "sandboxed env")?;

    let restored = Command::new("/usr/bin/env")
        .output()
        .context("run restored env")?;
    ensure!(
        restored.status.success(),
        "restored env failed: {}",
        restored.status
    );
    check_output(&restored.stdout, "restored env")?;
    writeln!(std::io::stdout().lock(), "{threads}").context("report worker thread count")
}
