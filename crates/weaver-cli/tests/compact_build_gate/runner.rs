//! Deadline-bounded command runner for the compact-context build gate.
//!
//! Each nested `cargo check` runs in the test process's own process group, so
//! nextest's termination signal reaches Cargo and every compiler it spawned.
//! When the test-body deadline expires first, the runner walks the descendant
//! process tree and kills it before reporting the timeout.

#[cfg(unix)]
use std::collections::BTreeMap;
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
use rustix::process::{Pid, Signal, kill_process};

/// Interval between completion checks while a nested command runs.
const COMMAND_POLL_INTERVAL: Duration = Duration::from_millis(100);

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
        let elapsed = started.elapsed();
        if Instant::now() >= deadline {
            terminate_process_tree(&mut child).with_context(|| {
                format!(
                    "terminate {label_text} after {:.1} s deadline",
                    elapsed.as_secs_f64()
                )
            })?;
            let stdout = join_reader(stdout_reader)
                .with_context(|| format!("collect {label_text} stdout"))?;
            let stderr = join_reader(stderr_reader)
                .with_context(|| format!("collect {label_text} stderr"))?;
            return Err(anyhow!(
                concat!(
                    "{} exceeded the test-body deadline after {:.1} s\n",
                    "stdout:\n{}\nstderr:\n{}",
                ),
                label_text,
                elapsed.as_secs_f64(),
                String::from_utf8_lossy(&stdout),
                String::from_utf8_lossy(&stderr),
            ));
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

/// Terminates the nested command and every descendant process.
#[cfg(unix)]
fn terminate_process_tree(child: &mut Child) -> Result<()> {
    let mut first_error = None;
    let captured_descendants = match descendant_pids(child.id()) {
        Ok(descendants) => Some(descendants),
        Err(error) => {
            record_failure(&mut first_error, Err(error));
            None
        }
    };
    // Stop the direct child first so it cannot spawn more descendants while
    // the captured tree is being killed.
    stop_direct_child(child, &mut first_error);
    if let Some(descendants) = captured_descendants {
        stop_descendants(descendants, &mut first_error);
    }
    child
        .wait()
        .context("reap nested command child after deadline")?;
    if let Some(error) = first_error {
        return Err(error);
    }
    Ok(())
}

/// Stops the direct child, recording a failure to do so.
#[cfg(unix)]
fn stop_direct_child(child: &mut Child, failures: &mut Option<anyhow::Error>) {
    if let Err(error) = kill_raw_pid(child.id()) {
        record_failure(failures, child.kill().map_err(anyhow::Error::from));
        failures.get_or_insert(error);
    }
}

/// Stops the captured descendants, recording failures.
#[cfg(unix)]
fn stop_descendants(descendants: Vec<u32>, failures: &mut Option<anyhow::Error>) {
    for raw in descendants.into_iter().rev() {
        record_failure(failures, kill_raw_pid(raw));
    }
}

/// Records the first failure without replacing an earlier one.
#[cfg(unix)]
fn record_failure(failures: &mut Option<anyhow::Error>, result: Result<()>) {
    if let Err(error) = result {
        failures.get_or_insert(error);
    }
}

/// Terminates the nested command where Unix process trees are unavailable.
#[cfg(not(unix))]
fn terminate_process_tree(child: &mut Child) -> Result<()> {
    child.kill().context("kill nested command after deadline")?;
    child
        .wait()
        .context("reap nested command child after deadline")?;
    Ok(())
}

/// Sends SIGKILL to a process, treating an already-gone process as success.
#[cfg(unix)]
fn kill_raw_pid(raw_pid: u32) -> Result<()> {
    let raw = i32::try_from(raw_pid).context("nested command PID does not fit in i32")?;
    let pid = Pid::from_raw(raw).context("nested command PID must be non-zero")?;
    kill_process(pid, Signal::KILL)
        .or_else(|error| {
            if error == rustix::io::Errno::SRCH {
                Ok(())
            } else {
                Err(error)
            }
        })
        .context("kill nested command process")
}

/// Returns all descendants of `root`, listed children first.
#[cfg(unix)]
fn descendant_pids(root: u32) -> Result<Vec<u32>> {
    let output = Command::new("ps")
        .args(["-A", "-o", "pid=", "-o", "ppid="])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .context("list processes for nested command cleanup")?;
    ensure!(
        output.status.success(),
        "ps failed while listing descendants: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8_lossy(&output.stdout);
    let mut children: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for line in text.lines() {
        let mut fields = line.split_whitespace();
        let (Some(process_field), Some(parent_field)) = (fields.next(), fields.next()) else {
            continue;
        };
        let (Ok(process_id), Ok(parent_id)) =
            (process_field.parse::<u32>(), parent_field.parse::<u32>())
        else {
            continue;
        };
        children.entry(parent_id).or_default().push(process_id);
    }
    let mut pending = vec![root];
    let mut descendants = Vec::new();
    while let Some(parent) = pending.pop() {
        if let Some(kids) = children.get(&parent) {
            for &kid in kids {
                descendants.push(kid);
                pending.push(kid);
            }
        }
    }
    Ok(descendants)
}

/// Reports whether `raw` no longer names a live process.
#[cfg(unix)]
fn process_is_gone(raw_pid: u32) -> Result<bool> {
    let raw = i32::try_from(raw_pid).context("probe PID does not fit in i32")?;
    let pid = Pid::from_raw(raw).context("probe PID must be non-zero")?;
    match rustix::process::test_kill_process(pid) {
        Ok(()) => Ok(false),
        Err(error) if error == rustix::io::Errno::SRCH => Ok(true),
        Err(error) => Err(error).context("probe nested command descendant"),
    }
}

/// Waits briefly for a killed process to disappear.
#[cfg(unix)]
fn wait_until_gone(raw: u32) -> Result<()> {
    for _ in 0..100 {
        if process_is_gone(raw)? {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(10));
    }
    Err(anyhow!("process {raw} survived deadline cleanup"))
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
    wait_until_gone(shell_pid)?;
    wait_until_gone(child_pid)?;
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
