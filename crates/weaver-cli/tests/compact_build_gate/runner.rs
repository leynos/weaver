//! Deadline-bounded command runner for the compact-context build gate.
//!
//! Each nested `cargo check` runs in the test process's own process group, so
//! nextest's termination signal reaches Cargo and every compiler it spawned.
//! When the test-body deadline expires first, the runner delegates process-tree
//! cleanup to the sibling `process_tree` module before reporting the timeout.

use std::{
    io::Read,
    path::Path,
    process::{Child, Command, Output, Stdio},
    thread,
    time::{Duration, Instant},
};

#[cfg(unix)]
use anyhow::ensure;
use anyhow::{Context, Result, anyhow};
#[cfg(unix)]
use rustix::process::Pid;

/// Interval between completion checks while a nested command runs.
const COMMAND_POLL_INTERVAL: Duration = Duration::from_millis(100);

/// Output reader threads owned by one running nested command.
struct OutputReaders {
    /// Thread draining the command's standard output.
    stdout: thread::JoinHandle<Result<Vec<u8>>>,
    /// Thread draining the command's standard error.
    stderr: thread::JoinHandle<Result<Vec<u8>>>,
}

/// Human-readable command label for diagnostics.
#[derive(Clone, Copy)]
enum CommandLabel {
    /// The nested `cargo check` invocation.
    CargoCheck,
    /// The short timeout regression command.
    ShortTest,
}

impl CommandLabel {
    /// Returns the diagnostic label for this command.
    const fn as_str(self) -> &'static str {
        match self {
            Self::CargoCheck => "cargo check",
            Self::ShortTest => "short test command",
        }
    }
}

/// Runs `cargo check -p weaver-cli` in an isolated workspace copy before `deadline`.
pub(super) fn run_cargo_check(
    workspace: &Path,
    target_dir: &Path,
    deadline: Instant,
) -> Result<Output> {
    let mut command = Command::new(env!("CARGO"));
    command
        .args(["check", "--locked", "--offline", "-p", "weaver-cli"])
        .current_dir(workspace)
        .env("CARGO_TARGET_DIR", target_dir);
    run_before_deadline(&mut command, deadline, CommandLabel::CargoCheck)
}

/// Runs `command` with captured output until it exits or `deadline` passes.
fn run_before_deadline(
    command: &mut Command,
    deadline: Instant,
    label: CommandLabel,
) -> Result<Output> {
    let label_text = label.as_str();
    if Instant::now() >= deadline {
        return Err(anyhow!(
            "{label_text} could not start before the test-body deadline"
        ));
    }
    let started = Instant::now();
    let mut child = spawn_child(command)?;
    let child_stdout = child
        .stdout
        .take()
        .with_context(|| format!("capture {label_text} standard output"))?;
    let child_stderr = child
        .stderr
        .take()
        .with_context(|| format!("capture {label_text} standard error"))?;
    let stdout_reader = spawn_reader(child_stdout)?;
    let stderr_reader = spawn_reader(child_stderr)?;

    let status = loop {
        if let Some(status) = child
            .try_wait()
            .with_context(|| format!("poll {label_text}"))?
        {
            break status;
        }
        if Instant::now() >= deadline {
            return finish_timed_out_command(
                &mut child,
                OutputReaders {
                    stdout: stdout_reader,
                    stderr: stderr_reader,
                },
                label_text,
                started.elapsed().as_secs_f64(),
            );
        }
        thread::sleep(COMMAND_POLL_INTERVAL);
    };

    let stdout =
        join_reader(stdout_reader).with_context(|| format!("collect {label_text} stdout"))?;
    let stderr =
        join_reader(stderr_reader).with_context(|| format!("collect {label_text} stderr"))?;
    Ok(Output {
        status,
        stdout,
        stderr,
    })
}

/// Terminates a timed-out command and reports its captured output.
fn finish_timed_out_command(
    child: &mut Child,
    readers: OutputReaders,
    label_text: &str,
    elapsed_seconds: f64,
) -> Result<Output> {
    let termination = super::process_tree::terminate_process_tree(child)
        .with_context(|| format!("terminate {label_text} after {elapsed_seconds:.1} s deadline"));
    if let Err(error) = termination {
        // A failed cleanup may leave an output pipe open; joining the readers
        // here could block forever.
        drop(readers.stdout);
        drop(readers.stderr);
        return Err(error);
    }
    let stdout =
        join_reader(readers.stdout).with_context(|| format!("collect {label_text} stdout"))?;
    let stderr =
        join_reader(readers.stderr).with_context(|| format!("collect {label_text} stderr"))?;
    Err(anyhow!(
        concat!(
            "{} exceeded the test-body deadline after {:.1} s\n",
            "stdout:\n{}\nstderr:\n{}",
        ),
        label_text,
        elapsed_seconds,
        String::from_utf8_lossy(&stdout),
        String::from_utf8_lossy(&stderr),
    ))
}

/// Spawns `command` with null stdin and piped output streams.
fn spawn_child(command: &mut Command) -> Result<Child> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("spawn nested command")
}

/// Spawns a thread that drains one child output stream to completion.
fn spawn_reader<R>(mut reader: R) -> Result<thread::JoinHandle<Result<Vec<u8>>>>
where
    R: Read + Send + 'static,
{
    thread::Builder::new()
        .name("nested-command-output".to_owned())
        .spawn(move || {
            let mut bytes = Vec::new();
            reader
                .read_to_end(&mut bytes)
                .context("read nested command output")?;
            Ok(bytes)
        })
        .context("spawn nested command output reader")
}

/// Joins one output reader, preserving failures from the reader thread.
fn join_reader(handle: thread::JoinHandle<Result<Vec<u8>>>) -> Result<Vec<u8>> {
    let bytes = handle
        .join()
        .map_err(|_| anyhow!("nested command output reader panicked"))?;
    bytes.context("collect nested command output")
}

/// A command past its deadline is killed with every descendant.
#[cfg(unix)]
#[test]
fn a_command_past_its_deadline_is_killed_with_its_descendants() -> Result<()> {
    let temp_dir = super::workspace::isolated_temp_dir()?;
    let pid_file = temp_dir.path().join("pids");
    let mut command = Command::new("sh");
    command.env("PID_FILE", &pid_file).args([
        "-c",
        "sleep 30 & printf '%s %s\\n' \"$$\" \"$!\" > \"$PID_FILE\"; wait",
    ]);
    let deadline = Instant::now() + Duration::from_secs(2);

    let error = run_before_deadline(&mut command, deadline, CommandLabel::ShortTest)
        .expect_err("the short deadline must stop the command");

    ensure!(
        error.to_string().contains("deadline"),
        "the failure must identify the deadline: {error}"
    );
    let dir = cap_std::fs::Dir::open_ambient_dir(temp_dir.path(), cap_std::ambient_authority())?;
    let pids = dir.read_to_string("pids")?;
    let mut fields = pids.split_whitespace();
    let shell_pid = fields
        .next()
        .context("the shell must record its PID")?
        .parse::<u32>()?;
    let child_pid = fields
        .next()
        .context("the shell must record its child PID")?
        .parse::<u32>()?;
    super::process_tree::wait_until_gone(shell_pid)?;
    super::process_tree::wait_until_gone(child_pid)?;
    Ok(())
}

/// Cleanup also kills descendants spawned while the deadline sweep runs.
#[cfg(unix)]
#[test]
fn a_process_spawning_during_deadline_cleanup_is_killed_with_its_descendants() -> Result<()> {
    let temp_dir = super::workspace::isolated_temp_dir()?;
    let pid_file = temp_dir.path().join("spawned-pids");
    let mut command = Command::new("sh");
    command.env("PID_FILE", &pid_file).args([
        "-c",
        concat!(
            "printf '%s\\n' \"$$\" > \"$PID_FILE\"; ",
            "while :; do sleep 30 & printf '%s\\n' \"$!\" >> \"$PID_FILE\"; sleep 0.01; done",
        ),
    ]);
    let deadline = Instant::now() + Duration::from_millis(400);

    let error = run_before_deadline(&mut command, deadline, CommandLabel::ShortTest)
        .expect_err("the short deadline must stop the spawning command");

    ensure!(
        error.to_string().contains("deadline"),
        "the failure must identify the deadline: {error}"
    );
    let dir = cap_std::fs::Dir::open_ambient_dir(temp_dir.path(), cap_std::ambient_authority())?;
    let pids = dir.read_to_string("spawned-pids")?;
    let mut observed = 0_usize;
    for field in pids.split_whitespace() {
        let raw_pid = field.parse::<u32>()?;
        super::process_tree::wait_until_gone(raw_pid)?;
        observed += 1;
    }
    ensure!(
        observed >= 3,
        "the spawning regression must observe concurrent descendants: {pids}"
    );
    Ok(())
}

/// Nested commands inherit the test process group so parent termination reaches them.
#[cfg(unix)]
#[test]
fn nested_commands_keep_the_test_process_group() -> Result<()> {
    let mut command = Command::new("sleep");
    command.arg("30");
    let mut child = spawn_child(&mut command)?;
    let raw = i32::try_from(child.id()).context("probe PID does not fit in i32")?;
    let pid = Pid::from_raw(raw).context("probe PID must be non-zero")?;
    let observed = rustix::process::getpgid(Some(pid)).context("read probe process group")?;
    ensure!(
        observed == rustix::process::getpgrp(),
        "nested commands must stay in the test process group"
    );
    child.kill().context("stop process-group probe")?;
    child.wait().context("reap process-group probe")?;
    Ok(())
}
