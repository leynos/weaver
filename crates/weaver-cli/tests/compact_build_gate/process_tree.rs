//! Process-tree cleanup for deadline-bounded nested commands.
//!
//! Nested commands inherit the test process group, so the runner cannot kill
//! the group without killing the test itself. On deadline expiry it freezes
//! the direct child and repeatedly discovers and stops descendants until a
//! scan finds every process stopped and no new process, then kills the whole
//! frozen tree. Stopping parents before each next scan prevents a process from
//! spawning a replacement while an earlier stop is still in flight.

use std::{
    collections::{BTreeMap, BTreeSet},
    process::{Child, Command, Stdio},
    thread,
    time::Duration,
};

use anyhow::{Context, Result, anyhow, ensure};
use rustix::process::{Pid, Signal, kill_process, test_kill_process};

/// Maximum freeze scans before reporting a persistently spawning tree.
const MAX_FREEZE_SCANS: usize = 128;

/// Delay between process-state scans while freezing descendants.
const FREEZE_SCAN_INTERVAL: Duration = Duration::from_millis(10);

/// Delay between liveness probes after killing a descendant.
const LIVENESS_POLL_INTERVAL: Duration = Duration::from_millis(10);

/// Maximum liveness probes before reporting a surviving descendant.
const LIVENESS_PROBES: usize = 100;

/// Freezes the direct child and every descendant, then kills the whole tree.
///
/// The direct child is stopped before the first scan so it cannot create a
/// child between the inventory and cleanup. Each scan stops newly discovered
/// descendants and repeats until every process is stopped and no new process
/// appears, catching children spawned while an earlier `SIGSTOP` was pending.
pub(super) fn terminate_process_tree(child: &mut Child) -> Result<()> {
    let mut first_error = None;
    let root_pid = child.id();
    record_failure(&mut first_error, signal_raw_pid(root_pid, Signal::STOP));
    let frozen = freeze_descendants(root_pid, &mut first_error);
    stop_direct_child(child, &mut first_error);
    stop_descendants(frozen, &mut first_error);
    child
        .wait()
        .context("reap nested command child after deadline")?;
    first_error.map_or_else(|| Ok(()), Err)
}

/// One snapshot of the direct child and its descendants.
struct TreeSnapshot {
    /// Whether the direct child is stopped, a zombie, or already gone.
    root_frozen: bool,
    /// Descendant PIDs paired with whether each is stopped or a zombie.
    descendants: Vec<(u32, bool)>,
}

/// Outcome of one scan while freezing the descendant tree.
struct FreezeProgress {
    /// Whether any previously unseen descendant appeared in this scan.
    discovered_descendant: bool,
    /// Whether any observed descendant is still running.
    has_active_descendant: bool,
}

/// Freezes every descendant while the direct child is stopped.
///
/// Each pass sends `SIGSTOP` to newly seen processes and inspects process
/// states. It returns only when the direct child and all descendants are
/// stopped or zombies and a complete scan has found no new process.
fn freeze_descendants(root_pid: u32, failures: &mut Option<anyhow::Error>) -> Vec<u32> {
    let mut seen = BTreeSet::new();
    let mut frozen = Vec::new();
    for _ in 0..MAX_FREEZE_SCANS {
        let snapshot = match tree_snapshot(root_pid) {
            Ok(snapshot) => snapshot,
            Err(error) => {
                record_failure(failures, Err(error));
                return frozen;
            }
        };
        let root_frozen = snapshot.root_frozen;
        let progress = freeze_snapshot(snapshot.descendants, &mut seen, &mut frozen, failures);
        let known_tree_frozen = root_frozen && !progress.has_active_descendant;
        if known_tree_frozen && !progress.discovered_descendant {
            return frozen;
        }
        thread::sleep(FREEZE_SCAN_INTERVAL);
    }
    record_failure(
        failures,
        Err(anyhow!(
            "nested command kept spawning descendants during cleanup"
        )),
    );
    frozen
}

/// Stops newly seen descendants from one snapshot and reports freeze progress.
fn freeze_snapshot(
    descendants: Vec<(u32, bool)>,
    seen: &mut BTreeSet<u32>,
    frozen: &mut Vec<u32>,
    failures: &mut Option<anyhow::Error>,
) -> FreezeProgress {
    let mut newly_seen = Vec::new();
    let mut has_active_descendant = false;
    for (raw_pid, is_frozen) in descendants {
        if seen.insert(raw_pid) {
            newly_seen.push(raw_pid);
            frozen.push(raw_pid);
        }
        has_active_descendant |= !is_frozen;
    }
    let discovered_descendant = !newly_seen.is_empty();
    for raw_pid in newly_seen.into_iter().rev() {
        record_failure(failures, signal_raw_pid(raw_pid, Signal::STOP));
    }
    FreezeProgress {
        discovered_descendant,
        has_active_descendant,
    }
}

/// Captures the direct child's frozen state and every descendant's state.
fn tree_snapshot(root_pid: u32) -> Result<TreeSnapshot> {
    let table = process_table()?;
    let root_frozen = table
        .get(&root_pid)
        .is_none_or(|(_, state)| is_frozen_state(*state));
    let mut pending = vec![root_pid];
    let mut descendants = Vec::new();
    while let Some(parent) = pending.pop() {
        for (&process_id, (parent_id, state)) in &table {
            if *parent_id == parent && process_id != root_pid {
                descendants.push((process_id, is_frozen_state(*state)));
                pending.push(process_id);
            }
        }
    }
    Ok(TreeSnapshot {
        root_frozen,
        descendants,
    })
}

/// Reports whether a process is stopped, a zombie, or gone.
const fn is_frozen_state(state: char) -> bool { matches!(state, 'T' | 't' | 'Z' | 'X') }

/// Reads parent PID and state for every process from `ps`.
fn process_table() -> Result<BTreeMap<u32, (u32, char)>> {
    let output = Command::new("ps")
        .args(["-A", "-o", "pid=", "-o", "ppid=", "-o", "stat="])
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
    let mut table = BTreeMap::new();
    for line in text.lines() {
        let mut fields = line.split_whitespace();
        let (Some(process_field), Some(parent_field), Some(state_field)) =
            (fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        let (Ok(process_id), Ok(parent_id), Some(state)) = (
            process_field.parse::<u32>(),
            parent_field.parse::<u32>(),
            state_field.chars().next(),
        ) else {
            continue;
        };
        table.insert(process_id, (parent_id, state));
    }
    Ok(table)
}

/// Stops the direct child, recording a failure to do so.
fn stop_direct_child(child: &mut Child, failures: &mut Option<anyhow::Error>) {
    if let Err(error) = signal_raw_pid(child.id(), Signal::KILL) {
        record_failure(failures, child.kill().map_err(anyhow::Error::from));
        record_failure(failures, Err(error));
    }
}

/// Stops the frozen descendants, recording failures.
fn stop_descendants(descendants: Vec<u32>, failures: &mut Option<anyhow::Error>) {
    for raw in descendants.into_iter().rev() {
        record_failure(failures, signal_raw_pid(raw, Signal::KILL));
    }
}

/// Records the first failure without replacing an earlier one.
fn record_failure(failures: &mut Option<anyhow::Error>, result: Result<()>) {
    if let Err(error) = result {
        failures.get_or_insert(error);
    }
}

/// Sends a signal to a process, treating an already-gone process as success.
fn signal_raw_pid(raw_pid: u32, signal: Signal) -> Result<()> {
    let raw = i32::try_from(raw_pid).context("nested command PID does not fit in i32")?;
    let pid = Pid::from_raw(raw).context("nested command PID must be non-zero")?;
    kill_process(pid, signal)
        .or_else(|error| {
            if error == rustix::io::Errno::SRCH {
                Ok(())
            } else {
                Err(error)
            }
        })
        .context("signal nested command process")
}

/// Reports whether `raw` no longer names a live process.
fn process_is_gone(raw_pid: u32) -> Result<bool> {
    let raw = i32::try_from(raw_pid).context("probe PID does not fit in i32")?;
    let pid = Pid::from_raw(raw).context("probe PID must be non-zero")?;
    match test_kill_process(pid) {
        Ok(()) => Ok(false),
        Err(error) if error == rustix::io::Errno::SRCH => Ok(true),
        Err(error) => Err(error).context("probe nested command descendant"),
    }
}

/// Waits briefly for a killed process to disappear.
pub(super) fn wait_until_gone(raw_pid: u32) -> Result<()> {
    for _ in 0..LIVENESS_PROBES {
        if process_is_gone(raw_pid)? {
            return Ok(());
        }
        thread::sleep(LIVENESS_POLL_INTERVAL);
    }
    Err(anyhow!("process {raw_pid} survived deadline cleanup"))
}
