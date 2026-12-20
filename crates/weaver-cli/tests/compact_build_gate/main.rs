//! Cargo-driven compile-time checks for the compact-context build refusal.
//!
//! `trybuild` compiles fixture sources but cannot execute a package build
//! script. This test copies the workspace into an isolated directory under the
//! build target, duplicates the pilot record in that copy only, and runs
//! `cargo check -p weaver-cli` with a fresh target directory. The build script
//! must refuse the duplicated pilot before writing either generated output.
//! Restoring the clean file then proves the same invocation succeeds and writes
//! both artefacts. Both nested `cargo` invocations share a deadline inside the
//! nextest test allowance, each runs in the test's process group, and the
//! copied workspace and target are removed when the test ends.
//!
//! The helpers live in sibling modules: `workspace` copies the repository and
//! excludes the active target subtree, `runner` bounds each nested command and
//! reports timeouts, `process_tree` freezes and kills the nested process tree,
//! and `outputs` locates generated files beneath the isolated target.

use std::{
    ffi::OsStr,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, ensure};
use cap_std::{ambient_authority, fs::Dir};

mod outputs;
mod process_tree;
mod runner;
mod workspace;

use outputs::{AGENT_CONTEXT_FILE, MANUAL_PAGE_FILE, generated_outputs};
use runner::run_cargo_check;
use workspace::{active_target_tmp, copy_workspace, isolated_temp_dir, workspace_root};

/// Shared deadline for both nested `cargo check` invocations and setup.
///
/// Nextest terminates this binary after fifteen 120-second periods (1,800 s)
/// in `.config/nextest.toml`; this 29-minute deadline leaves a minute for
/// cleanup and the test harness to finish first, including when `cargo test`
/// runs the suite without nextest.
const TEST_BODY_TIMEOUT: Duration = Duration::from_mins(29);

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

/// Checks that a build script refusal happens before any output is written.
#[test]
fn build_script_refuses_a_duplicated_pilot_without_writing_output() -> Result<()> {
    let deadline = Instant::now() + TEST_BODY_TIMEOUT;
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
    let refused = run_cargo_check(&copy_path, &target_dir, deadline)?;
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
    let accepted = run_cargo_check(&copy_path, &target_dir, deadline)?;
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
