//! Cargo-driven compile-time checks for the compact-context build refusal.
//!
//! `trybuild` compiles fixture sources but cannot execute a package build
//! script. This test copies the workspace into an isolated directory under the
//! build target, duplicates the pilot record in that copy only, and runs
//! `cargo check -p weaver-cli` with a fresh target directory. The build script
//! must refuse the duplicated pilot before writing either generated output.
//! Restoring the clean file then proves the same invocation succeeds and writes
//! both artefacts. Each nested `cargo` invocation has a deadline and is killed
//! with its process group if it expires; the copied workspace and target are
//! removed when the test ends.

use std::{
    ffi::OsStr,
    io::Read,
    path::{Component, Path, PathBuf},
    process::{Child, Command, Output, Stdio},
    thread,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, anyhow, ensure};
use cap_std::{ambient_authority, fs::Dir};
#[cfg(unix)]
use rustix::process::{Pid, Signal, kill_process_group};
use tempfile::TempDir;

/// Longest one nested `cargo check` may run before it is terminated.
///
/// This matches the nextest override for this test binary, so the same bound
/// applies when `cargo test` runs the suite without nextest.
const CARGO_CHECK_TIMEOUT: Duration = Duration::from_mins(24);

/// Interval between completion checks while a nested `cargo check` runs.
const CARGO_CHECK_POLL_INTERVAL: Duration = Duration::from_millis(100);

/// Relative path of the command-surface registry in the workspace copy.
const COMMAND_SURFACE: &str = "crates/weaver-cli/src/command_surface/mod.rs";

/// Pilot registry declaration in the clean workspace copy.
const PILOT_REGISTRY: &str = concat!(
    "pub(crate) const READ_ONLY_COMMANDS: &[CommandSurfaceRecord] = ",
    "&[DEFINITIONS_GET, REFERENCES_LIST];",
);

/// Registry declaration with the pilot duplicated, used only in the copy.
const DUPLICATED_PILOT_REGISTRY: &str = concat!(
    "pub(crate) const READ_ONLY_COMMANDS: &[CommandSurfaceRecord] = ",
    "&[DEFINITIONS_GET, DEFINITIONS_GET, REFERENCES_LIST];",
);

/// Generated compact context filename written by the build script.
const AGENT_CONTEXT_FILE: &str = "agent-context.json";

/// Generated manual page filename written by the build script.
const MANUAL_PAGE_FILE: &str = "weaver.1";

/// Returns the repository root containing the integration test's crate.
fn workspace_root() -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("../..") }

/// Creates the isolated temporary directory inside the build target.
fn isolated_temp_dir() -> Result<TempDir> {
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
fn active_target_tmp() -> PathBuf { normalized_path(&PathBuf::from(env!("CARGO_TARGET_TMPDIR"))) }

/// Copies the workspace into `destination`, omitting Git and target trees.
///
/// The active target directory may have a custom name when
/// `CARGO_TARGET_DIR` or `build.target-dir` points inside the workspace, so
/// the entry containing `CARGO_TARGET_TMPDIR` is skipped by path rather than by
/// name. Otherwise the copy would descend into its own destination.
fn copy_workspace(source: &Dir, destination: &Dir, active_target_tmp: &Path) -> Result<()> {
    let root = normalized_path(&workspace_root());
    for item in source.entries().context("read workspace root entries")? {
        let entry = item.context("read workspace root entry")?;
        let name = entry.file_name();
        if should_skip_workspace_entry(&name, &root, active_target_tmp) {
            continue;
        }
        copy_entry(source, destination, &name)?;
    }
    Ok(())
}

/// Reports whether a workspace root entry must be omitted from the copy.
fn should_skip_workspace_entry(name: &OsStr, root: &Path, active_target_tmp: &Path) -> bool {
    // `.git` is large and irrelevant; `target` is the default build tree.
    if name == OsStr::new(".git") || name == OsStr::new("target") {
        return true;
    }
    // `CARGO_TARGET_TMPDIR` lies inside the active target directory, so an
    // entry containing it is that directory even when renamed via
    // `CARGO_TARGET_DIR` or `build.target-dir`. Skipping it avoids copying
    // the test's destination into itself.
    active_target_tmp.starts_with(root.join(name))
}

/// Copies one workspace entry, recursing into directories.
fn copy_entry(source: &Dir, destination: &Dir, name: &OsStr) -> Result<()> {
    let file_type = source
        .metadata(name)
        .with_context(|| format!("inspect workspace entry {}", name.to_string_lossy()))?
        .file_type();
    if file_type.is_dir() {
        destination
            .create_dir(name)
            .with_context(|| format!("create copied directory {}", name.to_string_lossy()))?;
        let source_child = source
            .open_dir(name)
            .with_context(|| format!("open workspace directory {}", name.to_string_lossy()))?;
        let destination_child = destination
            .open_dir(name)
            .with_context(|| format!("open copied directory {}", name.to_string_lossy()))?;
        for item in source_child.entries()? {
            let entry = item?;
            copy_entry(&source_child, &destination_child, &entry.file_name())?;
        }
    } else if file_type.is_file() {
        source
            .copy(name, destination, name)
            .with_context(|| format!("copy workspace file {}", name.to_string_lossy()))?;
    } else {
        return Err(anyhow!(
            "unsupported entry in workspace copy: {}",
            name.to_string_lossy()
        ));
    }
    Ok(())
}

/// Runs `cargo check -p weaver-cli` in an isolated workspace copy with a deadline.
fn run_cargo_check(workspace: &Path, target_dir: &Path) -> Result<Output> {
    let started = Instant::now();
    let mut command = Command::new(env!("CARGO"));
    command
        .args(["check", "--locked", "--offline", "-p", "weaver-cli"])
        .current_dir(workspace)
        .env("CARGO_TARGET_DIR", target_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let mut child = command
        .spawn()
        .context("spawn cargo check for the isolated workspace copy")?;
    let child_stdout = child
        .stdout
        .take()
        .context("capture cargo check standard output")?;
    let child_stderr = child
        .stderr
        .take()
        .context("capture cargo check standard error")?;
    let stdout_reader = spawn_reader(child_stdout, "stdout")?;
    let stderr_reader = spawn_reader(child_stderr, "stderr")?;

    let status = loop {
        if let Some(status) = child
            .try_wait()
            .context("poll cargo check for the isolated workspace copy")?
        {
            break status;
        }
        let elapsed = started.elapsed();
        if elapsed >= CARGO_CHECK_TIMEOUT {
            terminate_process_tree(&mut child).with_context(|| {
                format!(
                    "terminate cargo check after {:.1} s deadline",
                    elapsed.as_secs_f64()
                )
            })?;
            let stdout = join_reader(stdout_reader, "stdout")?;
            let stderr = join_reader(stderr_reader, "stderr")?;
            return Err(anyhow!(
                "cargo check exceeded its {} s deadline after {:.1} s\nstdout:\n{}\nstderr:\n{}",
                CARGO_CHECK_TIMEOUT.as_secs(),
                elapsed.as_secs_f64(),
                String::from_utf8_lossy(&stdout),
                String::from_utf8_lossy(&stderr),
            ));
        }
        thread::sleep(CARGO_CHECK_POLL_INTERVAL);
    };

    let stdout = join_reader(stdout_reader, "stdout")?;
    let stderr = join_reader(stderr_reader, "stderr")?;
    Ok(Output {
        status,
        stdout,
        stderr,
    })
}

/// Spawns a thread that drains one child output stream to completion.
fn spawn_reader<R>(
    mut reader: R,
    stream: &'static str,
) -> Result<thread::JoinHandle<Result<Vec<u8>>>>
where
    R: Read + Send + 'static,
{
    thread::Builder::new()
        .name(format!("cargo-check-{stream}"))
        .spawn(move || {
            let mut bytes = Vec::new();
            reader
                .read_to_end(&mut bytes)
                .with_context(|| format!("read cargo check {stream}"))?;
            Ok(bytes)
        })
        .with_context(|| format!("spawn cargo check {stream} reader"))
}

/// Joins one output reader, preserving failures from the reader thread.
fn join_reader(handle: thread::JoinHandle<Result<Vec<u8>>>, stream: &str) -> Result<Vec<u8>> {
    let bytes = handle
        .join()
        .map_err(|_| anyhow!("cargo check {stream} reader panicked"))?;
    bytes.with_context(|| format!("collect cargo check {stream}"))
}

/// Terminates the nested `cargo` process and every process in its group.
#[cfg(unix)]
fn terminate_process_tree(child: &mut Child) -> Result<()> {
    let raw = i32::try_from(child.id()).context("nested cargo PID does not fit in i32")?;
    let pid = Pid::from_raw(raw).context("nested cargo PID must be non-zero")?;
    kill_process_group(pid, Signal::KILL)
        .or_else(|error| {
            if error == rustix::io::Errno::SRCH {
                Ok(())
            } else {
                Err(error)
            }
        })
        .context("kill nested cargo process group")?;
    child
        .wait()
        .context("reap nested cargo child after deadline")?;
    Ok(())
}

/// Terminates the nested `cargo` process where process groups are unavailable.
#[cfg(not(unix))]
fn terminate_process_tree(child: &mut Child) -> Result<()> {
    child
        .kill()
        .context("kill nested cargo child after deadline")?;
    child
        .wait()
        .context("reap nested cargo child after deadline")?;
    Ok(())
}

/// Collects generated compact-context and manual-page files beneath `target`.
fn generated_outputs(target: &Path) -> Result<Vec<PathBuf>> {
    let root = Dir::open_ambient_dir(target, ambient_authority())
        .with_context(|| format!("open isolated target {}", target.display()))?;
    let mut found = Vec::new();
    collect_generated_outputs(&root, Path::new(""), &mut found)
        .with_context(|| format!("scan isolated target {}", target.display()))?;
    Ok(found)
}

/// Reports whether a relative target path is a generated build output.
fn is_generated_output(name: &OsStr, relative: &Path) -> bool {
    name == OsStr::new(AGENT_CONTEXT_FILE)
        || name == OsStr::new(MANUAL_PAGE_FILE)
        || relative.starts_with("generated-man")
}

/// Walks `directory`, recording agent-context, manual-page, or generated-man files.
fn collect_generated_outputs(
    directory: &Dir,
    prefix: &Path,
    found: &mut Vec<PathBuf>,
) -> Result<()> {
    for item in directory.entries()? {
        let entry = item?;
        let name = entry.file_name();
        let relative = prefix.join(&name);
        let file_type = entry.file_type()?;
        if file_type.is_dir() {
            let child = directory.open_dir(&name)?;
            collect_generated_outputs(&child, &relative, found)?;
            continue;
        }
        if file_type.is_file() && is_generated_output(&name, &relative) {
            found.push(relative);
        }
    }
    Ok(())
}

/// Checks that a build script refusal happens before any output is written.
#[test]
fn build_script_refuses_a_duplicated_pilot_without_writing_output() -> Result<()> {
    let temp_dir = isolated_temp_dir()?;
    let target_tmp = active_target_tmp();
    let source = Dir::open_ambient_dir(workspace_root(), ambient_authority())
        .context("open workspace root")?;
    let copy_path = temp_dir.path().join("workspace");
    Dir::create_ambient_dir_all(&copy_path, ambient_authority())
        .context("create copied workspace directory")?;
    let copy = Dir::open_ambient_dir(&copy_path, ambient_authority())
        .context("open copied workspace directory")?;
    copy_workspace(&source, &copy, &target_tmp)?;
    let clean_registry = copy
        .read_to_string(COMMAND_SURFACE)
        .context("read copied command-surface registry")?;
    ensure!(
        clean_registry.contains(PILOT_REGISTRY),
        "the clean copied registry must contain the expected pilot declaration"
    );
    let duplicated = clean_registry.replacen(PILOT_REGISTRY, DUPLICATED_PILOT_REGISTRY, 1);
    copy.write(COMMAND_SURFACE, &duplicated)
        .context("duplicate the pilot registry in the copied workspace")?;
    let target_dir = temp_dir.path().join("target");
    let refused = run_cargo_check(&copy_path, &target_dir)?;
    ensure!(
        !refused.status.success(),
        "a duplicated pilot registry must fail the build script"
    );
    let stderr = String::from_utf8_lossy(&refused.stderr);
    ensure!(
        stderr.contains("failed to run custom build command"),
        "the refusal must come from the build script:\n{stderr}"
    );
    ensure!(
        stderr.contains("PilotRecord") && stderr.contains("count: 2"),
        "the refusal must name PilotRecord with a count of 2:\n{stderr}"
    );
    let refused_outputs = generated_outputs(&target_dir)?;
    ensure!(
        refused_outputs.is_empty(),
        "a refused build must leave no generated outputs: {refused_outputs:?}"
    );
    copy.write(COMMAND_SURFACE, &clean_registry)
        .context("restore the clean command-surface registry in the copied workspace")?;
    let accepted = run_cargo_check(&copy_path, &target_dir)?;
    ensure!(
        accepted.status.success(),
        "the clean workspace copy must pass the build script:\n{}",
        String::from_utf8_lossy(&accepted.stderr)
    );
    let accepted_outputs = generated_outputs(&target_dir)?;
    ensure!(
        accepted_outputs
            .iter()
            .any(|path| path.file_name() == Some(OsStr::new(AGENT_CONTEXT_FILE))),
        "the clean build must write {AGENT_CONTEXT_FILE}: {accepted_outputs:?}"
    );
    ensure!(
        accepted_outputs
            .iter()
            .any(|path| path.file_name() == Some(OsStr::new(MANUAL_PAGE_FILE))),
        "the clean build must write {MANUAL_PAGE_FILE}: {accepted_outputs:?}"
    );
    temp_dir
        .close()
        .context("remove isolated workspace copy and target")?;
    Ok(())
}
