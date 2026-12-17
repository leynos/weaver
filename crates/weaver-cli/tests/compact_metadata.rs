//! Integration tests for the compact agent-context artefact this build ships.
//!
//! The build script writes the artefact under `OUT_DIR` and publishes its path
//! through `WEAVER_AGENT_CONTEXT_PATH`. These tests read that real file, so they
//! check what the build produced rather than re-building in a test process. A
//! stale or missing artefact fails here rather than passing silently; the unit
//! tests in `src/compact_metadata` already cover the builder's own behaviour.
//!
//! File access goes through `cap_std` rather than `std::fs`, per the workspace
//! capability policy. Assertions use `anyhow::ensure!` and every test returns
//! `Result`, so no test panics and no helper needs `expect` or `unwrap`.

use std::collections::BTreeSet;

use anyhow::{Result, ensure};
use camino::Utf8Path;
use cap_std::{ambient_authority, fs::Dir};
use ortho_config::AgentContext;

/// Path the build script published for the generated artefact.
const ARTEFACT_PATH: &str = env!("WEAVER_AGENT_CONTEXT_PATH");

/// Invocation paths the command tree must yield.
const EXPECTED_PATHS: &[&[&str]] = &[
    &["weaver"],
    &["weaver", "daemon"],
    &["weaver", "daemon", "start"],
    &["weaver", "daemon", "status"],
    &["weaver", "daemon", "stop"],
    &["weaver", "definitions"],
    &["weaver", "definitions", "get"],
];

/// Reads the artefact through a capability-scoped directory handle.
fn read_artefact_bytes() -> Result<Vec<u8>> {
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
fn read_artefact() -> Result<AgentContext> {
    let bytes = read_artefact_bytes()?;
    Ok(ortho_config::serde_json::from_slice(&bytes)?)
}

#[test]
fn the_build_publishes_each_invocation_path_exactly_once() -> Result<()> {
    let context = read_artefact()?;
    let observed: Vec<String> = context
        .commands
        .iter()
        .map(|command| command.path.join(" "))
        .collect();
    let unique: BTreeSet<&String> = observed.iter().collect();
    let expected: BTreeSet<String> = EXPECTED_PATHS.iter().map(|path| path.join(" ")).collect();

    ensure!(
        unique
            .iter()
            .map(|path| (*path).clone())
            .collect::<BTreeSet<_>>()
            == expected,
        "the artefact must declare exactly the invocation paths of the tree; got {observed:?}"
    );
    ensure!(
        observed.len() == unique.len(),
        "no path may repeat: {observed:?}"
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
    let pilot = context
        .commands
        .iter()
        .find(|command| command.path == ["weaver", "definitions", "get"])
        .ok_or_else(|| anyhow::anyhow!("the pilot must be three segments, not a display label"))?;
    let flags: BTreeSet<&str> = pilot
        .inputs
        .iter()
        .filter_map(|input| input.long.as_deref())
        .collect();

    ensure!(
        flags == BTreeSet::from(["position", "uri"]),
        "the pilot must publish exactly uri and position; got {flags:?}"
    );
    Ok(())
}

#[test]
fn the_build_omits_passthrough_domains_inactive_records_and_manifests() -> Result<()> {
    let context = read_artefact()?;
    let rendered: Vec<String> = context
        .commands
        .iter()
        .map(|command| command.path.join(" "))
        .collect();

    ensure!(
        !rendered
            .iter()
            .any(|path| path.contains("domain-operation")),
        "the free-text passthrough must not be published: {rendered:?}"
    );
    ensure!(
        !rendered.iter().any(|path| path.contains("references")),
        "the metadata-only record must not create a path: {rendered:?}"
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

    for field in ["capability_id", "provider_policy", "definition.get"] {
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
