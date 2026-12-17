//! Behavioural scenarios for the compact metadata build boundary.
//!
//! These bind the production builder and checker, not a test double, so a
//! scenario that passes here is evidence about the real build. Negative cases
//! assert the specific refusal and that no successful document is produced.

use std::cell::RefCell;

use anyhow::{Result, bail, ensure};
use ortho_config::SkillManifest;
use rstest::fixture;
use rstest_bdd_macros::{given, scenario, then, when};
use weaver_test_macros::allow_fixture_expansion_lints;

use super::{
    CompactContextError,
    PILOT_SKILL_ID,
    check_skill_links,
    support::{build_extension, manifest_claiming, pilot_path, suffix},
};
use crate::command_surface::{CommandSurfaceRecord, PILOT_COMMAND};

/// Scenario state: either a linked declaration or the outcome of a check.
#[derive(Default)]
struct ClaimsWorld {
    /// The declaration under test, when a scenario supplies one.
    flags: Vec<String>,
    /// The declared path, when a scenario overrides it.
    path: Option<Vec<String>>,
    /// The identifier a scenario uses; defaults to the pilot skill.
    manifest_id: Option<String>,
    /// Whether two declarations share one identifier.
    duplicate_id: bool,
    /// Whether the prior check or build rejected the input.
    refusal: Option<CompactContextError>,
    /// Coverage from a successful check.
    resolved: usize,
}

impl ClaimsWorld {
    /// Builds the single declaration this world describes.
    fn manifest(&self, path: &[String]) -> SkillManifest {
        let id = self.manifest_id.as_deref().unwrap_or(PILOT_SKILL_ID);
        let flags: Vec<&str> = self.flags.iter().map(String::as_str).collect();
        manifest_claiming(id, path, &flags)
    }

    /// Runs the check against a declaration built from this world's state.
    fn run(&mut self) -> Result<()> {
        let extension = build_extension(PILOT_COMMAND)?;
        let path = self.path.clone().unwrap_or_else(|| pilot_path(&extension));
        let manifest = self.manifest(&path);
        let linked = if self.duplicate_id {
            extension.with_skill_manifests(vec![manifest.clone(), manifest])
        } else {
            extension.with_skill_manifests(vec![manifest])
        };

        match check_skill_links(&linked, &[]) {
            Ok(report) => self.resolved = report.coverage.resolved_command_references,
            Err(error) => self.refusal = Some(error),
        }
        Ok(())
    }

    /// Returns the refusal code a negative scenario expects.
    fn refusal_code(&self) -> Result<String> {
        let Some(error) = &self.refusal else {
            bail!("the check was expected to fail");
        };
        match error {
            CompactContextError::SkillValidation { message } => Ok(message.clone()),
            // A missing citation carries no validation message; give the
            // scenario a stable token to assert on.
            CompactContextError::PilotPathNotCited { .. } => Ok("pilot.path.not_cited".to_owned()),
            other => bail!("unexpected refusal kind: {other}"),
        }
    }
}

#[fixture]
#[allow_fixture_expansion_lints]
fn world() -> RefCell<ClaimsWorld> { RefCell::new(ClaimsWorld::default()) }

#[given("a pilot declaration claiming the flag {flag}")]
fn given_one_flag(world: &RefCell<ClaimsWorld>, flag: String) {
    world.borrow_mut().flags = vec![flag];
}

#[given("a pilot declaration claiming the flags {first} and {second}")]
fn given_two_flags(world: &RefCell<ClaimsWorld>, first: String, second: String) {
    world.borrow_mut().flags = vec![first, second];
}

#[given("two pilot declarations sharing one identifier")]
fn given_duplicate_id(world: &RefCell<ClaimsWorld>) {
    let mut state = world.borrow_mut();
    state.flags = vec!["uri".to_owned()];
    state.duplicate_id = true;
}

#[given("a pilot declaration citing the display label as its path")]
fn given_display_label(world: &RefCell<ClaimsWorld>) {
    let mut state = world.borrow_mut();
    state.flags = vec!["uri".to_owned()];
    state.path = Some(suffix(&["weaver", "definitions", "definitions get"]));
}

#[given("a pilot record naming a command the tree does not contain")]
fn given_absent_pilot(world: &RefCell<ClaimsWorld>) {
    const ABSENT: CommandSurfaceRecord = CommandSurfaceRecord {
        resource_path: &["graphs"],
        verb: "render",
        ..*PILOT_COMMAND
    };
    match build_extension(&ABSENT) {
        Ok(_) => {}
        Err(error) => world.borrow_mut().refusal = Some(error),
    }
}

#[when("the compact metadata is checked")]
fn when_checked(world: &RefCell<ClaimsWorld>) -> Result<()> { world.borrow_mut().run() }

#[when("the compact metadata is built")]
fn when_built(world: &RefCell<ClaimsWorld>) { let _ = world; }

#[then("the check fails with code {code}")]
fn then_fails_with(world: &RefCell<ClaimsWorld>, code: String) -> Result<()> {
    // The feature quotes each placeholder, so strip the wrapping quotes before
    // matching. A citation refusal yields the token exactly; a validation
    // failure yields a summary that names the finding code.
    let wanted = code.trim_matches('"');
    let reported = world.borrow().refusal_code()?;
    ensure!(
        reported.contains(wanted) || reported == wanted,
        "expected {wanted:?} but got: {reported}"
    );
    Ok(())
}

#[then("the build fails because the pilot path is missing")]
fn then_build_missing_path(world: &RefCell<ClaimsWorld>) -> Result<()> {
    let borrowed = world.borrow();
    ensure!(
        matches!(
            borrowed.refusal,
            Some(CompactContextError::PilotPathMissing { .. })
        ),
        "expected a missing pilot path, got {:?}",
        borrowed.refusal
    );
    Ok(())
}

#[then("the check succeeds and resolves one reference")]
fn then_resolves_one(world: &RefCell<ClaimsWorld>) -> Result<()> {
    let borrowed = world.borrow();
    ensure!(
        borrowed.refusal.is_none(),
        "the check was expected to succeed, got {:?}",
        borrowed.refusal
    );
    ensure!(
        borrowed.resolved == 1,
        "expected one resolved reference, got {}",
        borrowed.resolved
    );
    Ok(())
}

#[scenario(path = "tests/features/compact_metadata.feature")]
fn compact_metadata_behaviour(world: RefCell<ClaimsWorld>) { let _ = world; }
