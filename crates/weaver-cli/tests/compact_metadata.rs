//! Integration tests for the compact agent-context artefact this build ships.
//!
//! The build script writes the artefact under `OUT_DIR` and publishes its path
//! through `WEAVER_AGENT_CONTEXT_PATH`. These tests read that real file, so they
//! check what the build produced rather than re-building in a test process. A
//! stale or missing artefact fails here rather than passing silently; the unit
//! tests in `src/compact_metadata` already cover the builder's own behaviour.

use std::collections::BTreeSet;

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

/// Reads the artefact bytes the build produced.
fn artefact_bytes() -> Vec<u8> {
    std::fs::read(ARTEFACT_PATH)
        .unwrap_or_else(|error| panic!("read compact context at {ARTEFACT_PATH}: {error}"))
}

/// Reads and parses the artefact the build produced.
fn artefact() -> AgentContext {
    ortho_config::serde_json::from_slice(&artefact_bytes())
        .unwrap_or_else(|error| panic!("parse compact context at {ARTEFACT_PATH}: {error}"))
}

#[test]
fn the_build_publishes_each_invocation_path_exactly_once() {
    let context = artefact();
    let observed: Vec<String> = context
        .commands
        .iter()
        .map(|command| command.path.join(" "))
        .collect();
    let unique: BTreeSet<&String> = observed.iter().collect();
    let expected: BTreeSet<String> = EXPECTED_PATHS.iter().map(|path| path.join(" ")).collect();

    assert_eq!(
        unique.iter().map(|p| (*p).clone()).collect::<BTreeSet<_>>(),
        expected,
        "the artefact must declare exactly the invocation paths of the tree"
    );
    assert_eq!(observed.len(), unique.len(), "no path may repeat");
}

#[test]
fn the_build_uses_the_upstream_envelope_and_three_segment_pilot() {
    let context = artefact();

    assert_eq!(context.schema_version, "1");
    assert_eq!(context.package, "weaver");
    assert_eq!(context.kind, "weaver.agent_context");
    let pilot = context
        .commands
        .iter()
        .find(|command| command.path == ["weaver", "definitions", "get"])
        .expect("the pilot must be three segments, not a display label");
    let flags: BTreeSet<&str> = pilot
        .inputs
        .iter()
        .filter_map(|input| input.long.as_deref())
        .collect();
    assert_eq!(flags, BTreeSet::from(["position", "uri"]));
}

#[test]
fn the_build_omits_passthrough_domains_inactive_records_and_manifests() {
    let context = artefact();
    let rendered: Vec<String> = context
        .commands
        .iter()
        .map(|command| command.path.join(" "))
        .collect();

    assert!(
        !rendered
            .iter()
            .any(|path| path.contains("domain-operation")),
        "the free-text passthrough must not be published: {rendered:?}"
    );
    assert!(
        !rendered.iter().any(|path| path.contains("references")),
        "the metadata-only record must not create a path: {rendered:?}"
    );
    assert!(
        context.skill_manifests.is_empty(),
        "the real build declares no downstream manifest"
    );
}

#[test]
fn the_build_artefact_keeps_weaver_fields_out_and_ends_with_a_newline() {
    let bytes = artefact_bytes();
    let text = String::from_utf8(bytes.clone()).expect("the artefact must be valid UTF-8");

    for field in ["capability_id", "provider_policy", "definition.get"] {
        assert!(
            !text.contains(field),
            "Weaver field {field:?} must stay outside the generic document"
        );
    }
    assert!(
        bytes.ends_with(b"\n"),
        "the artefact must end with a newline"
    );
}
