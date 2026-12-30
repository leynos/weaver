//! Behavioural scenarios for the compact-metadata integration boundary.
//!
//! Each scenario drives the production builder or checker through the world in
//! `super::world`. Negative scenarios assert the specific refusal and that no
//! successful document exists; positive scenarios assert positive coverage.

use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
};

use anyhow::{Result, ensure};
use cargo_orthohelp::skill_validation::ValidationStatus;
use ortho_config::AgentContext;
use rstest::fixture;
use rstest_bdd_macros::{given, then, when};
use weaver_test_macros::allow_fixture_expansion_lints;

use super::{
    artefact::{declared_flags, expected_paths, pilot_command},
    world::{ClaimsWorld, ExampleChoice, PolicyChoice, RecordChoice},
};
use crate::{
    command_ir,
    command_tree,
    compact_metadata::{CompactContextError, PACKAGE_NAME},
};

/// Returns `segments` as owned strings.
fn suffix(segments: &[&str]) -> Vec<String> {
    segments
        .iter()
        .map(|segment| (*segment).to_owned())
        .collect()
}

/// Removes the quoting Gherkin placeholders retain around a value.
fn unquote(value: &str) -> String { value.trim_matches('"').to_owned() }

/// Returns the parsed artefact a scenario loaded.
fn require_artefact(world: &ClaimsWorld) -> Result<&AgentContext> {
    world
        .artefact
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("the shipped artefact must be read first"))
}

/// Asserts a successful check resolved `expected` references completely.
fn ensure_success_with(world: &ClaimsWorld, expected: usize) -> Result<()> {
    ensure!(
        world.refusal.is_none(),
        "the check was expected to succeed, got {:?}",
        world.refusal
    );
    ensure!(
        world.resolved == expected,
        "expected {expected} resolved references, got {}",
        world.resolved
    );
    ensure!(
        world.status == Some(ValidationStatus::Complete),
        "expected complete validation coverage, got {:?}",
        world.status
    );
    Ok(())
}

#[fixture]
#[allow_fixture_expansion_lints]
pub(crate) fn world() -> RefCell<ClaimsWorld> { RefCell::new(ClaimsWorld::default()) }

#[given("the shipped compact agent context artefact")]
fn given_artefact(world: &RefCell<ClaimsWorld>) -> Result<()> { world.borrow_mut().load_artefact() }

#[given("the pilot record declares no skill manifests")]
fn given_absent_manifests(world: &RefCell<ClaimsWorld>) {
    world.borrow_mut().absent_manifests = true;
}

#[given("a pilot declaration claiming the flag {flag}")]
fn given_one_flag(world: &RefCell<ClaimsWorld>, flag: String) {
    world.borrow_mut().flags = vec![unquote(&flag)];
}

#[given("a pilot declaration claiming the flags {first} and {second}")]
fn given_two_flags(world: &RefCell<ClaimsWorld>, first: String, second: String) {
    world.borrow_mut().flags = vec![unquote(&first), unquote(&second)];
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

#[given("a pilot declaration citing another resource as its path")]
fn given_other_resource(world: &RefCell<ClaimsWorld>) {
    let mut state = world.borrow_mut();
    state.flags = vec!["uri".to_owned()];
    state.path = Some(suffix(&["weaver", "daemon", "start"]));
}

#[given("a pilot declaration naming an unlisted skill")]
fn given_unlisted_skill(world: &RefCell<ClaimsWorld>) {
    let mut state = world.borrow_mut();
    state.flags = vec!["uri".to_owned()];
    state.manifest_id = Some("unlisted-skill".to_owned());
}

#[given("an example bound to a missing command reference")]
fn given_unbound_example(world: &RefCell<ClaimsWorld>) {
    world.borrow_mut().example = ExampleChoice::UnboundReference;
}

#[given("an example whose extraction is unsupported")]
fn given_unsupported_example(world: &RefCell<ClaimsWorld>) {
    world.borrow_mut().example = ExampleChoice::UnsupportedExtraction;
}

#[given("the command surface marks the pilot verb as off-policy")]
fn given_off_policy_surface(world: &RefCell<ClaimsWorld>) {
    world.borrow_mut().policy = PolicyChoice::DenyOffPolicy;
}

#[given("the agent policy denies policy findings")]
fn given_deny_policy(world: &RefCell<ClaimsWorld>) {
    world.borrow_mut().policy = PolicyChoice::DenyOffPolicy;
}

#[given("a pilot record whose capability identifier is changed")]
fn given_changed_capability(world: &RefCell<ClaimsWorld>) {
    world.borrow_mut().record = RecordChoice::ChangedCapability;
}

#[given("a pilot record naming a command the tree does not contain")]
fn given_absent_pilot(world: &RefCell<ClaimsWorld>) {
    world.borrow_mut().record = RecordChoice::Missing;
}

#[when("the compact metadata is checked")]
fn when_checked(world: &RefCell<ClaimsWorld>) -> Result<()> { world.borrow_mut().run() }

#[when("the compact metadata is built")]
fn when_built(world: &RefCell<ClaimsWorld>) { world.borrow_mut().run_build(); }

#[then("the build output matches the shipped artefact bytes")]
fn then_build_matches_artefact(world: &RefCell<ClaimsWorld>) -> Result<()> {
    let borrowed = world.borrow();
    let expected = borrowed
        .artefact_bytes
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("the shipped artefact must be read first"))?;
    let document = borrowed
        .document
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("the build must produce a document"))?;
    ensure!(
        document == expected,
        "the build output must match the shipped artefact bytes"
    );
    Ok(())
}

#[then("the shipped artefact matches the direct upstream bridge result")]
fn then_matches_direct_bridge(world: &RefCell<ClaimsWorld>) -> Result<()> {
    let borrowed = world.borrow();
    let context = require_artefact(&borrowed)?;
    let metadata = command_ir::project_with_style(
        command_tree::root(),
        command_ir::CommandNameStyle::new(true),
    )?;
    let expected =
        cargo_orthohelp::agent_context::bridge_ir_to_agent_context(&metadata, PACKAGE_NAME, None)
            .map_err(|error| anyhow::anyhow!("direct bridge failed: {error}"))?;
    ensure!(
        context == &expected,
        "the shipped artefact must equal the direct upstream bridge result:\n{}",
        pretty_assertions::Comparison::new(context, &expected)
    );
    Ok(())
}

#[then("the shipped artefact declares the expected invocation paths exactly once")]
fn then_expected_paths_once(world: &RefCell<ClaimsWorld>) -> Result<()> {
    let borrowed = world.borrow();
    let context = require_artefact(&borrowed)?;
    let observed: Vec<Vec<String>> = context
        .commands
        .iter()
        .map(|command| command.path.clone())
        .collect();
    let unique: BTreeSet<Vec<String>> = observed.iter().cloned().collect();
    let expected: BTreeSet<Vec<String>> = expected_paths().into_iter().collect();
    ensure!(
        unique == expected,
        "the artefact must declare exactly the invocation paths of the tree; got {observed:?}"
    );
    ensure!(
        observed.len() == unique.len(),
        "no path may repeat: {observed:?}"
    );
    Ok(())
}

#[then("the pilot requires only the uri and position flags")]
fn then_pilot_required_flags(world: &RefCell<ClaimsWorld>) -> Result<()> {
    let borrowed = world.borrow();
    let context = require_artefact(&borrowed)?;
    let pilot = pilot_command(context)?;
    let required: BTreeMap<&str, bool> = declared_flags(pilot)
        .into_iter()
        .filter(|(_, is_required)| *is_required)
        .collect();
    ensure!(
        required == BTreeMap::from([("position", true), ("uri", true)]),
        "the pilot must require only uri and position; got {:?}",
        declared_flags(pilot)
    );
    Ok(())
}

#[then("no skill manifest is declared")]
fn then_no_manifests(world: &RefCell<ClaimsWorld>) -> Result<()> {
    let borrowed = world.borrow();
    let context = require_artefact(&borrowed)?;
    ensure!(
        context.skill_manifests.is_empty(),
        "the real build declares no downstream manifest"
    );
    Ok(())
}

#[then("the check fails with code {code}")]
fn then_fails_with(world: &RefCell<ClaimsWorld>, code: String) -> Result<()> {
    let wanted = code.trim_matches('"');
    let reported = world.borrow().refusal_code()?;
    ensure!(
        reported.contains(wanted) || reported == wanted,
        "expected {wanted:?} but got: {reported}"
    );
    Ok(())
}

#[then("the build guard reports a missing pilot path")]
fn then_missing_pilot_path(world: &RefCell<ClaimsWorld>) -> Result<()> {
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
    ensure_success_with(&world.borrow(), 1)
}

#[then("the check succeeds with zero resolved references")]
fn then_resolves_zero(world: &RefCell<ClaimsWorld>) -> Result<()> {
    ensure_success_with(&world.borrow(), 0)
}

#[then("a compact document is produced")]
fn then_document_produced(world: &RefCell<ClaimsWorld>) -> Result<()> {
    let borrowed = world.borrow();
    ensure!(
        borrowed.refusal.is_none(),
        "the check was expected to succeed, got {:?}",
        borrowed.refusal
    );
    ensure!(
        borrowed.document.is_some(),
        "a successful check must serialize a document"
    );
    Ok(())
}

#[then("no compact document is produced")]
fn then_no_document(world: &RefCell<ClaimsWorld>) -> Result<()> {
    let borrowed = world.borrow();
    ensure!(
        borrowed.refusal.is_some(),
        "a refusal must be recorded before asserting no output"
    );
    ensure!(
        borrowed.document.is_none(),
        "no successful compact document may be produced"
    );
    Ok(())
}

#[then("the example remains unbound")]
fn then_example_unbound(world: &RefCell<ClaimsWorld>) -> Result<()> {
    let borrowed = world.borrow();
    let message = borrowed.validation_message()?;
    ensure!(
        message.contains("bound=0/1"),
        "the example must be reported as unbound: {message}"
    );
    Ok(())
}

#[then("the check reports partial coverage with no findings")]
fn then_partial_coverage(world: &RefCell<ClaimsWorld>) -> Result<()> {
    let borrowed = world.borrow();
    let message = borrowed.validation_message()?;
    ensure!(
        message.contains("status=Partial"),
        "coverage must be partial: {message}"
    );
    ensure!(
        message.contains("findings=[]"),
        "partial coverage is not a finding: {message}"
    );
    ensure!(
        message.contains("examples=0/1") && message.contains("bound=0/1"),
        "an unsupported example is unchecked: {message}"
    );
    Ok(())
}

#[then("both compact documents serialize identically and the record differs")]
fn then_documents_identical(world: &RefCell<ClaimsWorld>) -> Result<()> {
    let borrowed = world.borrow();
    let baseline = borrowed
        .baseline_document
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("the baseline document must exist"))?;
    let altered = borrowed
        .altered_document
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("the altered document must exist"))?;
    ensure!(
        baseline == altered,
        "changing the capability record must not change the generic document:\n{}",
        pretty_assertions::StrComparison::new(
            &String::from_utf8_lossy(baseline),
            &String::from_utf8_lossy(altered),
        )
    );
    ensure!(
        borrowed.capability_changed,
        "the altered record must carry a different capability identifier"
    );
    Ok(())
}
