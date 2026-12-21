//! Own nested commands independently of changing parent PID links.
//!
//! For the build gate driven by `main.rs`, `runner.rs` uses `nested_command`
//! to launch each Unix command in a dedicated process group. A watchdog
//! kills that group if the test's control pipe closes. On timeout,
//! `terminate_process_tree` kills the group before reaping its leader.
//! Other platforms kill and reap only the direct child. Unix regressions
//! use `wait_until_gone` to distinguish live descendants from zombies.

use std::process::{Child, Command, Stdio};

use anyhow::{Context, Result};
#[cfg(unix)]
use {
    anyhow::anyhow,
    rustix::process::{Pid, Signal, kill_process_group, test_kill_process},
    std::{os::unix::process::CommandExt, thread, time::Duration},
};

/// Wrap a program such as Cargo before appending its arguments and environment.
///
/// The shell becomes the group leader and then execs the program in place.
/// A background reader inherits the control pipe explicitly because shells
/// redirect asynchronous stdin to /dev/null. Even if nextest kills the test,
/// closing the sole writer releases the reader to kill its own group.
/// Passing the program through "$@" keeps paths and arguments out of shell syntax.
#[cfg(unix)]
pub(super) fn nested_command(program: &str) -> Command {
    let mut command = Command::new("sh");
    command.process_group(0).stdin(Stdio::piped()).args([
        "-c",
        r#"exec 3<&0
            (read -r _ <&3 || kill -KILL "-$$") &
            exec "$@" </dev/null 3<&-"#,
        "compact-build-gate",
        program,
    ]);
    command
}

/// On other platforms run the program directly with no interactive input.
#[cfg(not(unix))]
pub(super) fn nested_command(program: &str) -> Command {
    let mut command = Command::new(program);
    command.stdin(Stdio::null());
    command
}

/// Kill the owned group before reaping its leader, preventing PID reuse.
#[cfg(unix)]
pub(super) fn terminate_process_tree(child: &mut Child) -> Result<()> {
    let raw = i32::try_from(child.id()).context("nested PID out of range")?;
    let pid = Pid::from_raw(raw).context("invalid group leader")?;
    kill_process_group(pid, Signal::KILL).context("kill nested process group")?;
    child.wait().context("reap nested command")?;
    Ok(())
}

/// Reap the direct child on platforms without Unix process groups.
#[cfg(not(unix))]
pub(super) fn terminate_process_tree(child: &mut Child) -> Result<()> {
    child.kill().context("kill nested command")?;
    child.wait().context("reap nested command")?;
    Ok(())
}

/// Reports whether `raw` no longer names a live process.
#[cfg(unix)]
fn process_is_gone(raw_pid: u32) -> Result<bool> {
    let raw = i32::try_from(raw_pid).context("probe PID does not fit in i32")?;
    let pid = Pid::from_raw(raw).context("probe PID must be non-zero")?;
    match test_kill_process(pid) {
        Ok(()) => {
            // An orphan may have exited without its adopter collecting its
            // status. Only a positive zombie observation counts as an exit.
            let output = Command::new("ps")
                .args(["-p", &raw_pid.to_string(), "-o", "stat="])
                .output()
                .context("inspect descendant state")?;
            Ok(output.status.success()
                && String::from_utf8_lossy(&output.stdout)
                    .trim_start()
                    .starts_with('Z'))
        }
        Err(error) if error == rustix::io::Errno::SRCH => Ok(true),
        Err(error) => Err(error).context("probe nested command descendant"),
    }
}

/// Waits briefly for a process to exit, regardless of when it is reaped.
#[cfg(unix)]
pub(super) fn wait_until_gone(raw_pid: u32) -> Result<()> {
    for _ in 0..100 {
        if process_is_gone(raw_pid)? {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(10));
    }
    Err(anyhow!("process {raw_pid} survived deadline cleanup"))
}

/// An exited child remains observable until this test explicitly reaps it.
#[cfg(unix)]
#[test]
fn an_unreaped_exit_counts_as_gone() -> Result<()> {
    let mut child = Command::new("sh").args(["-c", "exit 0"]).spawn()?;
    let observed = wait_until_gone(child.id());
    let status = child.wait()?;
    anyhow::ensure!(status.success(), "exit probe failed");
    observed
}
