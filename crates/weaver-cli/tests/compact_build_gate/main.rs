//! Cargo-driven compile-time checks for the compact-context build refusal.
//!
//! `trybuild` compiles fixture sources but cannot execute a package build
//! script. This test copies the workspace into an isolated directory under the
//! build target, duplicates the pilot record in that copy only, and runs
//! `cargo check -p weaver-cli` with a dedicated dependency cache. The build script
//! must refuse the duplicated pilot before writing either generated output.
//! The same copy then exercises three invalid skill inputs. Restoring the
//! clean files proves that the same invocation succeeds and writes
//! both artefacts. All nested `cargo` invocations share a deadline inside the
//! nextest test allowance, each has a watchdog on Unix, and the
//! copied workspace and generated pages are removed when the test ends.
//!
//! The helpers live in sibling modules: `workspace` copies the repository and
//! excludes the active target subtree, `runner` bounds each nested command and
//! reports timeouts, `process_tree` owns nested command cleanup,
//! and `outputs` locates generated files beneath the isolated target.

use std::{
    ffi::OsStr,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, ensure};
use cap_std::{ambient_authority, fs::Dir};

mod cache;
mod outputs;
mod process_tree;
mod runner;
mod workspace;

use outputs::{AGENT_CONTEXT_FILE, MANUAL_PAGE_FILE, generated_outputs};
use runner::run_cargo_check;
use workspace::{active_target_tmp, copy_workspace, workspace_root};

/// Shared deadline for all nested `cargo check` invocations and setup.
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

/// Warm the exact dependency graph with a genuine refusal and no outputs.
#[test]
#[ignore = "invoked explicitly by the compact build gate setup"]
fn warm_compact_dependencies() -> Result<()> { check_workspace(false) }

/// Checks that a build script refusal happens before any output is written.
#[test]
fn build_script_refuses_invalid_metadata_without_writing_output() -> Result<()> {
    check_workspace(true)
}

/// Setup stops after the pilot refusal. The timed check also exercises the
/// skill refusals, clean generation and freshness in its own workspace copy.
fn check_workspace(check_recovery: bool) -> Result<()> {
    let deadline = Instant::now() + TEST_BODY_TIMEOUT;
    let target_tmp = active_target_tmp();
    let mut cache = cache::BuildCache::acquire(&target_tmp)?;
    let temp_dir = cache.fresh_workspace()?;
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
    let target_dir = &cache.target;
    verify_pilot_refusal(&copy_path, target_dir, deadline)?;
    if !check_recovery {
        return Ok(());
    }

    copy.write(COMMAND_SURFACE, &clean_registry)
        .context("restore the clean command-surface registry in the copied workspace")?;
    verify_skill_refusals(&copy, &copy_path, target_dir, deadline)?;
    let accepted = run_cargo_check(&copy_path, target_dir, deadline)?;
    ensure!(
        accepted.status.success(),
        "the clean workspace copy must pass the build script:\n{}",
        String::from_utf8_lossy(&accepted.stderr)
    );
    let accepted_outputs = generated_outputs(target_dir)?;
    let context = accepted_outputs
        .iter()
        .find(|path| path.file_name() == Some(OsStr::new(AGENT_CONTEXT_FILE)))
        .with_context(|| format!("missing {AGENT_CONTEXT_FILE}: {accepted_outputs:?}"))?;
    ensure!(
        accepted_outputs.contains(&context.with_file_name(MANUAL_PAGE_FILE)),
        "the manual must share the context's Cargo output directory: {accepted_outputs:?}"
    );
    // A missing rerun-if-changed input regenerates both artefacts on every
    // check, even when the generated bytes would be identical.
    outputs::verify_fresh_build(&run_cargo_check(&copy_path, target_dir, deadline)?)?;
    cache.clear_outputs()?;
    temp_dir.close().context("remove isolated workspace copy")?;
    Ok(())
}

/// Confirm that the invalid source reached the validator and wrote nothing.
fn verify_pilot_refusal(
    copy_path: &std::path::Path,
    target_dir: &std::path::Path,
    deadline: Instant,
) -> Result<()> {
    let refused = run_cargo_check(copy_path, target_dir, deadline)?;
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
    let refused_outputs = generated_outputs(target_dir)?;
    ensure!(
        refused_outputs.is_empty(),
        "a refused build must leave no generated outputs: {refused_outputs:?}"
    );
    Ok(())
}

/// Supply claims only in the copied builder, leaving the validation call,
/// error propagation and both build-script writes under test. All cases
/// share the dependency cache and the original deadline.
fn verify_skill_refusals(
    copy: &Dir,
    workspace: &std::path::Path,
    target: &std::path::Path,
    deadline: Instant,
) -> Result<()> {
    const BUILDER: &str = "crates/weaver-cli/src/compact_metadata/build.rs";
    let clean = copy.read_to_string(BUILDER)?;
    // Compile one fixture builder. Each refusal still executes Cargo and
    // the real build script, with a different input in that child only.
    copy.write(BUILDER, builder_with_claims(&clean))?;
    for (fixture, expected) in [
        ("bad-flag", "skill.unknown_flag"),
        ("missing-link", "UndeclaredSkillLink"),
        ("bad-ordinal", "skill.example.unbound_reference"),
    ] {
        let output = runner::check_with_fixture(workspace, target, deadline, fixture)?;
        let stderr = String::from_utf8_lossy(&output.stderr);
        ensure!(!output.status.success(), "build accepted {expected}");
        ensure!(
            stderr.contains("failed to run custom build command") && stderr.contains(expected),
            "expected build-script refusal {expected}: {stderr}"
        );
        ensure!(
            generated_outputs(target)?.is_empty(),
            "{expected} wrote output"
        );
    }
    copy.write(BUILDER, clean)?;
    Ok(())
}

/// Replace the shipped empty input with a declaration for the resolved pilot.
/// The registry holds only IDs, so it cannot supply flags or example ordinals.
fn builder_with_claims(clean: &str) -> String {
    let claim = r#"
    use mockable::{DefaultEnv, Env};
    println!("cargo:rerun-if-env-changed=WEAVER_COMPACT_TEST_CLAIM");
    let fixture = DefaultEnv.string("WEAVER_COMPACT_TEST_CLAIM").unwrap_or_default();
    let (id, flag) = match fixture.as_str() {
        "bad-flag" => ("code-reading-loop", "unknown-flag"),
        "missing-link" => ("unlisted", "uri"),
        "bad-ordinal" => ("code-reading-loop", "uri"),
        _ => panic!("missing compact test claim"),
    };
    let path = extension.pilot_path()?;
    let mut context = extension.context().clone();
    context.skill_manifests = vec![ortho_config::SkillManifest {
        id: id.to_owned(),
        path: "fixtures/definition/SKILL.md".into(),
        manifest_schema_version: "v1".to_owned(),
        commands: vec![ortho_config::SkillCommandRef {
            path,
            flags: vec![flag.to_owned()],
        }],
    }];
    let extension = WeaverCommandExtension::new(context, pilot);
    let mut examples = Vec::new();
    if fixture == "bad-ordinal" {
        examples.push(cargo_orthohelp::skill_validation::NormalizedExample {
            manifest_id: "code-reading-loop".to_owned(),
            command_reference_ordinal: 2,
            path: extension.pilot_path()?,
            options: vec![],
            positionals: vec![],
            source_ordinal: 1,
            extraction: cargo_orthohelp::skill_validation::ExampleExtraction::Checked,
        });
    }
    "#;
    let anchor = "let extension = build_extension(pilot)?;";
    clean
        .replacen(anchor, &format!("{anchor}{claim}"), 1)
        .replacen(
            "check_skill_links(&extension, &[])",
            "check_skill_links(&extension, &examples)",
            1,
        )
}
