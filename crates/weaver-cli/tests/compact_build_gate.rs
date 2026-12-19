//! Cargo-driven compile-time checks for the compact-context build refusal.
//!
//! `trybuild` compiles fixture sources but cannot execute a package build
//! script. This test copies the workspace into an isolated directory under the
//! build target, duplicates the pilot record in that copy only, and runs
//! `cargo check -p weaver-cli` with a fresh target directory. The build script
//! must refuse the duplicated pilot before writing either generated output.
//! Restoring the clean file then proves the same invocation succeeds and writes
//! both artefacts. The copied workspace and target are removed when the test
//! ends.

use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
    process::{Command, Output},
};

use anyhow::{Context, Result, anyhow, ensure};
use cap_std::{ambient_authority, fs::Dir};
use tempfile::TempDir;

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

/// Copies the workspace into `destination`, omitting build and Git trees.
fn copy_workspace(source: &Dir, destination: &Dir) -> Result<()> {
    for item in source.entries().context("read workspace root entries")? {
        let entry = item.context("read workspace root entry")?;
        let name = entry.file_name();
        if name == OsStr::new("target") || name == OsStr::new(".git") {
            continue;
        }
        copy_entry(source, destination, &name)?;
    }
    Ok(())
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

/// Runs `cargo check -p weaver-cli` in an isolated workspace copy.
fn run_cargo_check(workspace: &Path, target_dir: &Path) -> Result<Output> {
    Command::new(env!("CARGO"))
        .args(["check", "--locked", "--offline", "-p", "weaver-cli"])
        .current_dir(workspace)
        .env("CARGO_TARGET_DIR", target_dir)
        .output()
        .context("run cargo check for the isolated workspace copy")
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
    let source = Dir::open_ambient_dir(workspace_root(), ambient_authority())
        .context("open workspace root")?;
    let copy_path = temp_dir.path().join("workspace");
    Dir::create_ambient_dir_all(&copy_path, ambient_authority())
        .context("create copied workspace directory")?;
    let copy = Dir::open_ambient_dir(&copy_path, ambient_authority())
        .context("open copied workspace directory")?;
    copy_workspace(&source, &copy)?;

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
