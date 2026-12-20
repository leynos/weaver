//! Unit tests for the compact-context projection and pilot extension.
//!
//! These cover the generic document: path completeness, the upstream envelope,
//! the pilot's declared arguments, passthrough exclusion, and the guarantee
//! that Weaver capability fields stay outside the wire shape.

use std::collections::BTreeMap;

use ortho_config::{AGENT_CONTEXT_KIND_SUFFIX, AgentContext, ORTHO_AGENT_CONTEXT_SCHEMA_VERSION};
use rstest::rstest;

use super::{
    CompactContextError,
    PACKAGE_NAME,
    WeaverCommandExtension,
    build,
    build_extension,
    pilot_capability,
    serialize_context,
    support::{
        EXPECTED_PATHS,
        ensure_condition,
        ensure_eq,
        expected_paths,
        linked_claiming,
        pilot_path,
        shipped_extension,
        suffix,
    },
    unique_pilot_record,
};
use crate::command_surface::{CommandSurfaceRecord, PILOT_COMMAND, ProviderPolicy};

#[rstest]
fn compact_context_declares_every_invocation_path_once(
    shipped_extension: Result<WeaverCommandExtension<'_>, CompactContextError>,
) -> Result<(), CompactContextError> {
    let extension = shipped_extension?;
    let paths = extension.command_paths();

    // The bridge sorts by path, so comparing sorted sets proves completeness
    // and uniqueness without depending on traversal order.
    let mut sorted = expected_paths();
    sorted.sort();
    let mut observed = paths.clone();
    observed.sort();

    ensure_eq(
        &observed,
        &sorted,
        "compact paths must equal P exactly once",
    )?;
    ensure_eq(
        &extension.context().commands.len(),
        &EXPECTED_PATHS.len(),
        "path count must match the independent enumeration",
    )?;
    Ok(())
}

#[rstest]
fn compact_context_uses_invocation_tokens_not_display_labels(
    shipped_extension: Result<WeaverCommandExtension<'_>, CompactContextError>,
) -> Result<(), CompactContextError> {
    let extension = shipped_extension?;
    let path = pilot_path(&extension)?;

    ensure_eq(
        &path,
        &suffix(&["weaver", "definitions", "get"]),
        "the nested pilot must occupy separate segments, not `definitions get`",
    )?;
    Ok(())
}

#[rstest]
fn compact_context_carries_the_upstream_envelope(
    shipped_extension: Result<WeaverCommandExtension<'_>, CompactContextError>,
) -> Result<(), CompactContextError> {
    let extension = shipped_extension?;
    let context = extension.context();

    ensure_eq(
        &context.schema_version,
        &ORTHO_AGENT_CONTEXT_SCHEMA_VERSION,
        "the schema version matches the upstream constant",
    )?;
    ensure_eq(&context.schema_version, &"1", "the schema version is one")?;
    ensure_eq(&context.package, &PACKAGE_NAME, "the package name matches")?;
    let expected_kind = format!("{PACKAGE_NAME}.{AGENT_CONTEXT_KIND_SUFFIX}");
    ensure_eq(
        &context.kind,
        &expected_kind,
        "the kind matches the package suffix",
    )?;
    ensure_eq(
        &context.kind,
        &"weaver.agent_context",
        "the wire kind is fixed",
    )?;
    Ok(())
}

#[rstest]
fn compact_context_declares_the_pilot_arguments(
    shipped_extension: Result<WeaverCommandExtension<'_>, CompactContextError>,
) -> Result<(), CompactContextError> {
    let extension = shipped_extension?;
    let path = pilot_path(&extension)?;
    let command = extension
        .context()
        .commands
        .iter()
        .find(|command| command.path == path)
        .expect("the pilot command must have an entry");

    let options: BTreeMap<&str, bool> = command
        .inputs
        .iter()
        .filter_map(|input| input.long.as_deref().map(|long| (long, input.required)))
        .collect();

    ensure_eq(&options.get("uri"), &Some(&true), "uri must be required")?;
    ensure_eq(
        &options.get("position"),
        &Some(&true),
        "position must be required",
    )?;
    Ok(())
}

#[rstest]
fn compact_context_excludes_passthrough_and_inactive_records(
    shipped_extension: Result<WeaverCommandExtension<'_>, CompactContextError>,
) -> Result<(), CompactContextError> {
    let extension = shipped_extension?;
    let paths = extension.command_paths();
    let rendered: Vec<String> = paths.iter().map(|path| path.join(" ")).collect();

    ensure_condition(
        !rendered
            .iter()
            .any(|path| path.contains("domain-operation")),
        format!("the free-text daemon passthrough must not contribute a path: {rendered:?}"),
    )?;
    ensure_condition(
        !rendered.iter().any(|path| path.contains("references")),
        format!("the metadata-only references record must not create a path: {rendered:?}"),
    )?;
    ensure_condition(
        rendered
            .iter()
            .any(|path| path == "weaver daemon start" && path.split(' ').count() == 3),
        format!("daemon management must keep separate segments: {rendered:?}"),
    )?;
    Ok(())
}

#[rstest]
fn pilot_capability_is_attached_outside_the_generic_document(
    shipped_extension: Result<WeaverCommandExtension<'_>, CompactContextError>,
) -> Result<(), CompactContextError> {
    let extension = shipped_extension?;
    let capability = pilot_capability().expect("the pilot record must be unique");

    ensure_eq(
        &capability,
        &"definition.get",
        "the pilot capability is definition.get",
    )?;
    ensure_eq(
        &extension.record().capability_id,
        &capability,
        "the extension record carries the pilot capability",
    )?;
    ensure_eq(
        &extension.record().provider_policy,
        &ProviderPolicy::Auto,
        "the pilot uses automatic provider policy",
    )?;
    ensure_eq(
        &unique_pilot_record().expect("one match").capability_id,
        &capability,
        "the unique pilot record carries the pilot capability",
    )?;
    Ok(())
}

#[test]
fn serialized_context_is_byte_stable_across_repeated_builds() {
    let first = build().expect("first build must succeed");
    let second = build().expect("second build must succeed");

    assert_eq!(
        first, second,
        "compact context generation must be deterministic"
    );
    assert!(
        first.ends_with(b"\n"),
        "the artefact must end with a newline"
    );
}

#[test]
fn a_missing_pilot_is_reported_rather_than_silently_dropped() {
    // A record naming a command the tree does not contain must fail loudly.
    const ABSENT: CommandSurfaceRecord = CommandSurfaceRecord {
        resource_path: &["graphs"],
        verb: "render",
        ..*PILOT_COMMAND
    };

    let error = build_extension(&ABSENT).expect_err("an absent pilot must fail the build");

    let CompactContextError::PilotPathMissing { resource, verb } = error else {
        panic!("expected a missing pilot path, got {error:?}");
    };
    assert_eq!(resource, "graphs");
    assert_eq!(verb, "render");
}

#[test]
fn generated_context_deserializes_back_into_the_upstream_schema() {
    let bytes = build().expect("build must succeed");
    let parsed: AgentContext =
        serde_json::from_slice(&bytes).expect("the artefact must round-trip through the schema");

    assert_eq!(parsed.package, PACKAGE_NAME);
    assert_eq!(parsed.commands.len(), EXPECTED_PATHS.len());
}

/// The shipped document has one machine format, so a single focused snapshot
/// pins its shape. Semantic assertions above cover what must hold; this catches
/// a field appearing or vanishing without any test naming it.
#[test]
fn shipped_compact_document_matches_its_snapshot() {
    let bytes = build().expect("build must succeed");
    let text = String::from_utf8(bytes).expect("the artefact must be UTF-8");

    insta::assert_snapshot!("shipped_compact_context", text);
}

/// The linked document has its own focused snapshot beside the empty one, so
/// a manifest field or command-claim change is visible without making the
/// shipped snapshot depend on a fixture declaration.
#[test]
fn linked_compact_document_matches_its_snapshot() -> Result<(), CompactContextError> {
    let linked = linked_claiming(&["uri", "position"])?;
    let bytes = serialize_context(linked.context()).expect("linked context must serialize");
    let text = String::from_utf8(bytes).expect("the linked artefact must be UTF-8");

    insta::assert_snapshot!("linked_compact_context", text);
    Ok(())
}
