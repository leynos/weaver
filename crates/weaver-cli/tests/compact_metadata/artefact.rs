//! Checks the compact agent-context artefact that the build ships.
//!
//! The checks guard the artefact's command paths, schema envelope, pilot
//! command, required flags and omitted manifests against the upstream bridge
//! result. The subject is the file `crates/weaver-cli/build.rs` writes under
//! `OUT_DIR`, located through `WEAVER_AGENT_CONTEXT_PATH`. It is a child
//! module of `tests/compact_metadata.rs`; `tests/compact_metadata/scenarios.rs`
//! and `tests/compact_metadata/world.rs` use the same artefact.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Result, ensure};
use camino::Utf8Path;
use cap_std::{ambient_authority, fs::Dir};
use ortho_config::{AgentCommand, AgentContext};

use crate::{command_ir, command_surface::PILOT_COMMAND, command_tree, compact_metadata};

/// Path the build script published for the generated artefact.
pub(crate) const ARTEFACT_PATH: &str = env!("WEAVER_AGENT_CONTEXT_PATH");

/// Invocation paths the command tree must yield.
pub(crate) const EXPECTED_PATHS: &[&[&str]] = &[
    &["weaver"],
    &["weaver", "daemon"],
    &["weaver", "daemon", "start"],
    &["weaver", "daemon", "status"],
    &["weaver", "daemon", "stop"],
    &["weaver", "definitions"],
    &["weaver", "definitions", "get"],
];

/// Returns the expected invocation paths as owned segment vectors.
pub(crate) fn expected_paths() -> Vec<Vec<String>> {
    EXPECTED_PATHS
        .iter()
        .map(|path| path.iter().map(|segment| (*segment).to_owned()).collect())
        .collect()
}

/// Returns the pilot's expected invocation path as owned segments.
pub(crate) fn expected_pilot_path() -> Vec<String> {
    ["weaver", "definitions", "get"]
        .iter()
        .map(|segment| (*segment).to_owned())
        .collect()
}

/// Reads the artefact bytes through a capability-scoped directory handle.
pub(crate) fn read_artefact_bytes() -> Result<Vec<u8>> {
    let path = Utf8Path::new(ARTEFACT_PATH);
    let parent = path
        .parent()
        .ok_or_else(|| anyhow::anyhow!("artefact path {ARTEFACT_PATH} has no parent directory"))?;
    let file_name = path
        .file_name()
        .ok_or_else(|| anyhow::anyhow!("artefact path {ARTEFACT_PATH} has no file name"))?;
    let dir = Dir::open_ambient_dir(parent, ambient_authority())?;
    Ok(dir.read(file_name)?)
}

/// Returns the artefact parsed into the upstream schema.
pub(crate) fn read_artefact() -> Result<AgentContext> {
    let bytes = read_artefact_bytes()?;
    Ok(ortho_config::serde_json::from_slice(&bytes)?)
}

/// Returns the requiredness of each long flag a command declares.
pub(crate) fn declared_flags(command: &AgentCommand) -> BTreeMap<&str, bool> {
    command
        .inputs
        .iter()
        .filter_map(|input| input.long.as_deref().map(|long| (long, input.required)))
        .collect()
}

/// Finds the pilot command in a compact context.
pub(crate) fn pilot_command(context: &AgentContext) -> Result<&AgentCommand> {
    let expected = expected_pilot_path();
    context
        .commands
        .iter()
        .find(|command| command.path == expected)
        .ok_or_else(|| anyhow::anyhow!("the pilot must be three segments, not a display label"))
}

#[test]
fn the_build_publishes_each_invocation_path_exactly_once() -> Result<()> {
    let context = read_artefact()?;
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
    let generated = compact_metadata::build_extension(PILOT_COMMAND)?.command_paths();
    ensure!(
        observed == generated,
        "the artefact paths must equal the production builder's paths; got {observed:?}"
    );
    Ok(())
}

#[test]
fn the_build_uses_the_upstream_envelope_and_three_segment_pilot() -> Result<()> {
    let context = read_artefact()?;

    ensure!(context.schema_version == "1", "schema version must be 1");
    ensure!(context.package == "weaver", "package must be weaver");
    ensure!(
        context.kind == "weaver.agent_context",
        "kind must be the weaver agent-context discriminator"
    );
    let pilot = pilot_command(&context)?;

    ensure!(
        declared_flags(pilot)
            == BTreeMap::from([
                ("color", false),
                ("no-pager", false),
                ("plain", false),
                ("position", true),
                ("uri", true),
                ("width", false),
            ]),
        "the pilot must declare uri and position as required and the presentation flags as \
         optional; got {:?}",
        declared_flags(pilot)
    );
    Ok(())
}

#[test]
fn the_build_matches_the_direct_upstream_bridge_result() {
    let context = read_artefact().expect("the shipped artefact must parse");
    let metadata = command_ir::project_with_style(
        command_tree::root(),
        command_ir::CommandNameStyle::new(true),
    )
    .expect("the command tree must project");
    let expected = cargo_orthohelp::agent_context::bridge_ir_to_agent_context(
        &metadata,
        compact_metadata::PACKAGE_NAME,
        None,
    )
    .expect("the direct upstream bridge must succeed");

    pretty_assertions::assert_eq!(
        context,
        expected,
        "the shipped artefact must equal the direct upstream bridge result"
    );
}

#[test]
fn the_build_omits_passthrough_domains_inactive_records_and_manifests() -> Result<()> {
    let context = read_artefact()?;
    let paths: Vec<Vec<String>> = context
        .commands
        .iter()
        .map(|command| command.path.clone())
        .collect();

    ensure!(
        !paths.iter().any(|path| path
            .iter()
            .any(|segment| segment.contains("domain-operation"))),
        "the free-text passthrough must not be published: {paths:?}"
    );
    ensure!(
        !paths
            .iter()
            .any(|path| path.iter().any(|segment| segment.contains("references"))),
        "the metadata-only record must not create a path: {paths:?}"
    );
    let domains = command_tree::domain_operations();
    ensure!(
        !domains.is_empty(),
        "the command tree must still declare its passthrough domains"
    );
    ensure!(
        !paths.iter().any(|path| path
            .iter()
            .any(|segment| domains.iter().any(|domain| domain.domain == segment))),
        "passthrough domain names must not become compact paths: {paths:?}"
    );
    ensure!(
        context.skill_manifests.is_empty(),
        "the real build declares no downstream manifest"
    );
    Ok(())
}

#[test]
fn the_build_artefact_keeps_weaver_fields_out_and_ends_with_a_newline() -> Result<()> {
    let bytes = read_artefact_bytes()?;
    let text = String::from_utf8(bytes.clone())?;
    let capability = compact_metadata::pilot_capability()?;

    ensure!(
        capability == "definition.get",
        "the pilot capability must stay stable"
    );
    for field in ["capability_id", "provider_policy", capability] {
        ensure!(
            !text.contains(field),
            "Weaver field {field:?} must stay outside the generic document"
        );
    }
    ensure!(
        bytes.ends_with(b"\n"),
        "the artefact must end with a newline"
    );
    Ok(())
}

#[test]
fn the_display_projection_still_uses_resource_and_verb_labels() -> Result<()> {
    let display = command_ir::project(command_tree::root())?;
    let definitions = display
        .subcommands
        .iter()
        .find(|command| command.app_name == "definitions")
        .ok_or_else(|| anyhow::anyhow!("the display projection must expose definitions"))?;
    let get = definitions
        .subcommands
        .first()
        .ok_or_else(|| anyhow::anyhow!("definitions projection must include get"))?;

    ensure!(
        get.app_name == "definitions get",
        "display projection must keep the resource-and-verb label, got {:?}",
        get.app_name
    );
    Ok(())
}

#[test]
fn a_duplicated_pilot_path_is_refused_in_the_integration_target() -> Result<()> {
    let duplicated =
        compact_metadata::build_extension(PILOT_COMMAND)?.with_duplicated_pilot_command();
    let error = compact_metadata::check_skill_links(&duplicated, &[])
        .err()
        .ok_or_else(|| anyhow::anyhow!("a duplicated pilot path must be refused"))?;

    ensure!(
        matches!(
            error,
            compact_metadata::CompactContextError::PilotPathAmbiguous { count: 2, .. }
        ),
        "expected an ambiguous-path refusal, got {error:?}"
    );
    Ok(())
}

#[test]
fn a_deeper_path_alone_does_not_satisfy_the_pilot_key() -> Result<()> {
    let deeper: Vec<String> = ["weaver", "daemon", "definitions", "get"]
        .iter()
        .map(|segment| (*segment).to_owned())
        .collect();
    let deeper_only =
        compact_metadata::build_extension(PILOT_COMMAND)?.with_command_paths(vec![deeper]);
    let error = compact_metadata::check_skill_links(&deeper_only, &[])
        .err()
        .ok_or_else(|| anyhow::anyhow!("a deeper path alone must not satisfy the pilot key"))?;

    ensure!(
        matches!(
            error,
            compact_metadata::CompactContextError::PilotPathMissing { .. }
        ),
        "expected a missing-path refusal, got {error:?}"
    );
    Ok(())
}
