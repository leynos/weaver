//! Unit tests for the timeout diagnostics in [`super`].
//!
//! Every branch of `describe_wait` and `describe_failed_kill` produces a
//! message that an operator reads when a plugin is killed for overrunning its
//! deadline, so each branch is pinned here rather than being left to the
//! process-level tests, which can only reach one of them per run.

use std::io;
#[cfg(unix)]
use std::os::unix::process::ExitStatusExt;

use super::{describe_failed_kill, describe_wait};

/// Builds an exit status for the current platform.
#[cfg(unix)]
fn exit_status(code: i32) -> std::process::ExitStatus { std::process::ExitStatus::from_raw(code) }

/// Builds a sample I/O error for the message templates.
fn sample_error() -> io::Error { io::Error::other("kill failed") }

// The status text itself comes from `ExitStatus`'s own `Display` impl and is
// platform-specific, so the expected message is built with `format!` from the
// same value. That pins every crate-owned byte without hard-coding the
// platform's rendering.
#[cfg(unix)]
#[test]
fn describe_wait_reports_the_status_after_a_successful_kill() {
    let status = exit_status(3 << 8);

    let message = describe_wait(Ok(status));

    assert_eq!(
        message,
        format!("terminated timed-out process with status {status}")
    );
}

#[test]
fn describe_wait_reports_a_wait_failure_after_a_successful_kill() {
    let message = describe_wait(Err(sample_error()));

    assert_eq!(
        message,
        "failed to wait for timed-out process after kill: kill failed"
    );
}

#[cfg(unix)]
#[test]
fn describe_failed_kill_reports_a_process_that_had_already_exited() {
    let status = exit_status(9 << 8);

    let message = describe_failed_kill(&sample_error(), Ok(Some(status)));

    assert_eq!(
        message,
        format!(
            "failed to kill timed-out process: kill failed; process had already exited with \
             status {status}"
        )
    );
}

#[test]
fn describe_failed_kill_reports_a_process_that_is_still_running() {
    let message = describe_failed_kill(&sample_error(), Ok(None));

    assert_eq!(
        message,
        "failed to kill timed-out process: kill failed; process is still running"
    );
}

#[test]
fn describe_failed_kill_reports_a_failed_poll() {
    let message = describe_failed_kill(&sample_error(), Err(io::Error::other("poll failed")));

    assert_eq!(
        message,
        concat!(
            "failed to kill timed-out process: kill failed; additionally failed to poll ",
            "timed-out process: poll failed"
        )
    );
}

use std::{
    process::{Child, Command, ExitStatus, Stdio},
    time::{Duration, Instant},
};

use proptest::prelude::*;
use rstest::rstest;

use super::{ChildControl, Invocation, Pipes, PluginError, PluginResponse, progress::Progress};

/// Exercise the same runner with actual OS pipes outside the single-thread sandbox.
struct Fixture {
    /// Controlled child process.
    child: Child,
    /// Simulate a cleanup error only after the actual reap.
    fail_reap: bool,
    /// Count successful collections, including simulated failures.
    collected: usize,
}

impl ChildControl for Fixture {
    fn stop(&mut self) -> io::Result<()> { self.child.kill() }

    fn reap(&mut self) -> io::Result<ExitStatus> {
        let status = self.child.wait()?;
        self.collected += 1;
        if self.fail_reap {
            Err(io::Error::other("cleanup failed"))
        } else {
            Ok(status)
        }
    }

    fn poll(&mut self) -> io::Result<Option<ExitStatus>> {
        let status = self.child.try_wait()?;
        self.collected += usize::from(status.is_some());
        Ok(status)
    }
}

/// No shell grandchildren retain descriptors after cancellation.
fn invoke(
    script: &str,
    request: &[u8],
    budget: Duration,
    fail_reap: bool,
) -> anyhow::Result<Result<PluginResponse, PluginError>> {
    let child = Command::new("/bin/sh")
        .args(["-c", script])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut fixture = Fixture {
        child,
        fail_reap,
        collected: 0,
    };
    let pipes = Pipes {
        stdin: fixture.child.stdin.take(),
        stdout: fixture.child.stdout.take(),
        stderr: fixture.child.stderr.take(),
    };
    let owner = Invocation {
        name: "fixture",
        start: Instant::now(),
        timeout: budget,
    };
    let result = owner.run(&mut fixture, pipes, request);
    anyhow::ensure!(
        fixture.collected == 1,
        "the owner must collect exactly once"
    );
    Ok(result)
}

#[test]
fn full_pipes_progress_before_request_delivery() -> anyhow::Result<()> {
    let script = r#"printf '{"success":false,"output":{"kind":"empty"}}'
        head -c 1048576 /dev/zero >&2
        printf '\n'
        cat >/dev/null"#;
    let response = invoke(script, &vec![0; 1 << 20], Duration::from_secs(10), false)??;
    anyhow::ensure!(
        !response.is_success(),
        "the fixture returns a failure response"
    );
    Ok(())
}

#[rstest]
#[case("exec sleep 30", 1 << 20)]
#[case(
    r#"echo '{"success":false,"output":{"kind":"empty"}}'; exec 1>&- 2>&-; exec sleep 30"#,
    0
)]
fn silence_cannot_restart_the_budget(
    #[case] script: &str,
    #[case] size: usize,
) -> anyhow::Result<()> {
    let result = invoke(script, &vec![0; size], Duration::from_millis(100), false)?;
    anyhow::ensure!(
        matches!(result, Err(PluginError::Timeout { .. })),
        "a blocked exchange must time out, got {result:?}"
    );
    Ok(())
}

#[test]
fn early_exit_reports_empty_response() -> anyhow::Result<()> {
    let result = invoke("exit 0", &[], Duration::from_secs(5), false)?;
    anyhow::ensure!(
        matches!(result, Err(PluginError::InvalidOutput { .. })),
        "expected EOF, got {result:?}"
    );
    Ok(())
}

#[rstest]
#[case("exec 0<&-; exec sleep 30", 1 << 20, false, false)]
#[case("echo invalid; exec sleep 30", 0, true, true)]
fn pipe_failure_survives_cleanup(
    #[case] script: &str,
    #[case] size: usize,
    #[case] fail_reap: bool,
    #[case] malformed: bool,
) -> anyhow::Result<()> {
    let result = invoke(script, &vec![0; size], Duration::from_secs(5), fail_reap)?;
    anyhow::ensure!(
        matches!(
            (&result, malformed),
            (Err(PluginError::DeserializeResponse { .. }), true)
                | (Err(PluginError::Io { .. }), false)
        ),
        "primary pipe failure must survive cleanup, got {result:?}"
    );
    Ok(())
}

#[test]
fn timeout_retains_failed_reap() -> anyhow::Result<()> {
    let result = invoke("exec sleep 30", &[], Duration::from_millis(100), true)?;
    anyhow::ensure!(
        matches!(result, Err(PluginError::Timeout { message, .. })
        if message.contains("failed to wait") && message.contains("cleanup failed")),
        "timeout must retain the failed reap diagnostic"
    );
    Ok(())
}

#[test]
fn large_stdout_progresses_before_stdin() -> anyhow::Result<()> {
    let script = r#"printf '{"success":false,"output":{"kind":"empty"},"padding":"'
        head -c 131072 /dev/zero | tr '\000' 'x'
        printf '"}\n'
        cat >/dev/null"#;
    let response = invoke(script, &vec![0; 1 << 20], Duration::from_secs(10), false)??;
    anyhow::ensure!(!response.is_success(), "fixture reports failure");
    Ok(())
}

proptest! {
    #[test]
    fn first_terminal_event_wins(events in prop::collection::vec((0_u8..10, any::<bool>()), 3..10)) {
        let mut state = Progress::Pending(3);
        let mut elapsed = 0_u16;
        let mut outcomes = Vec::new();
        for (delta, failed) in events {
            elapsed += u16::from(delta);
            state = state.observe(elapsed >= 12, failed);
            outcomes.push((elapsed, failed));
        }
        let expected = outcomes.iter().take(3).find_map(|&(time, failed)| {
            if time >= 12 { Some(Progress::Expired) } else { failed.then_some(Progress::Failed) }
        }).unwrap_or(Progress::Ready);
        prop_assert_eq!(state, expected);
    }
}
