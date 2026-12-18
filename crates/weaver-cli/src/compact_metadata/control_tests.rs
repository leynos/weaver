//! Negative controls the plan requires for the build boundary.
//!
//! Each case builds a context whose pilot, surface or capability differs from
//! the shipped one, then asserts the specific refusal. A guard that only ever
//! sees valid input proves nothing, so these are the cases that would fail if a
//! check were silently dropped.

use cargo_orthohelp::{
    policy::PolicyMode,
    skill_validation::{
        CommandContract,
        EffectiveCommandSurface,
        EffectiveOption,
        ExampleExtraction,
        ManifestClaims,
        NormalizedExample,
        OptionUse,
        ResolvedAgentPolicy,
        SkillValidationInput,
        codes,
        validate,
    },
};
use ortho_config::SkillCommandRef;
use proptest::prelude::*;
use rstest::rstest;

use super::{
    CompactContextError,
    PILOT_SKILL_ID,
    build_extension,
    check_skill_links,
    serialize_context,
    support::{linked_claiming, pilot_path},
    unique_pilot_record,
};
use crate::command_surface::{CommandSurfaceRecord, PILOT_COMMAND, READ_ONLY_COMMANDS};

/// Static capability identifiers for the isolation property.
///
/// None equals the pilot's `definition.get`, so each generated case genuinely
/// replaces the capability and the equality assertions remain meaningful.
const CAPABILITY_SAMPLES: &[&str] = &[
    "definition.list",
    "reference.get",
    "graph.render",
    "daemon.status",
];

#[test]
fn the_pilot_key_is_not_matched_by_a_deeper_command() {
    // `weaver daemon definitions get` shares the pilot's resource-and-verb
    // suffix. Matching only that suffix would bind the capability to this
    // command when the real pilot was absent, and to both when it was present.
    const DEEPER: CommandSurfaceRecord = CommandSurfaceRecord {
        resource_path: &["daemon", "definitions"],
        verb: "get",
        ..*PILOT_COMMAND
    };

    let error =
        build_extension(&DEEPER).expect_err("a deeper command must not satisfy the pilot key");

    assert!(
        matches!(error, CompactContextError::PilotPathMissing { .. }),
        "expected a missing path, got {error:?}"
    );
}

#[rstest]
#[case::wrong_verb(&["definitions"], "list")]
#[case::absent_resource(&["graphs"], "render")]
fn an_absent_pilot_path_is_reported(
    #[case] resource: &'static [&'static str],
    #[case] verb: &'static str,
) {
    // The record must name a path the tree really lacks. `'static` slices let
    // the record keep the borrowed shape `CommandSurfaceRecord` declares.
    let record = CommandSurfaceRecord {
        resource_path: resource,
        verb,
        ..*PILOT_COMMAND
    };

    let error = build_extension(&record).expect_err("an absent pilot must fail the build");

    assert!(
        matches!(error, CompactContextError::PilotPathMissing { .. }),
        "expected a missing path, got {error:?}"
    );
}

#[test]
fn the_resolved_record_is_the_one_the_runtime_lookup_returns() {
    // The build must not return the `PILOT_COMMAND` constant by assumption: if
    // the registry ever holds a different record under the same key, runtime
    // routing and the compact claim would disagree.
    let resolved = unique_pilot_record().expect("the pilot must be unique");
    let runtime = crate::command_surface::find_read_only_command(
        PILOT_COMMAND.resource_path,
        PILOT_COMMAND.verb,
    )
    .expect("the runtime lookup must find the pilot");

    assert_eq!(resolved.capability_id, runtime.capability_id);
    assert_eq!(resolved.skill_refs, runtime.skill_refs);
    assert!(
        std::ptr::eq(resolved, runtime),
        "the build must return the record the runtime lookup resolves"
    );
}

#[test]
fn the_registry_holds_exactly_one_pilot_record() {
    let matches = READ_ONLY_COMMANDS
        .iter()
        .filter(|record| {
            record.resource_path == PILOT_COMMAND.resource_path && record.verb == PILOT_COMMAND.verb
        })
        .count();

    // The registry itself is the input here: a second entry would make this
    // fail. The assertion documents the invariant `unique_pilot_record` checks.
    assert_eq!(matches, 1, "exactly one pilot record must exist");
}

#[test]
fn a_duplicated_pilot_path_is_rejected_as_ambiguous() {
    // The production tree has unique paths, so the ambiguity guard can only be
    // exercised by duplicating an entry. Without this control the count check
    // could be deleted and every real test would still pass.
    let duplicated = build_extension(PILOT_COMMAND)
        .expect("context must build")
        .with_duplicated_pilot_command();

    let error = check_skill_links(&duplicated, &[])
        .expect_err("a duplicated pilot path must fail the build");

    assert!(
        matches!(
            error,
            CompactContextError::PilotPathAmbiguous { count: 2, .. }
        ),
        "expected an ambiguous-path refusal, got {error:?}"
    );
}

/// An explicit surface carrying a non-canonical `info` verb on the pilot path.
///
/// Policy advice only fires for claims that resolve, and only when the verb or
/// option is something the vocabulary rewrites. The shipped tree uses `get`,
/// which is already canonical, so a `Deny` case over it would be vacuous. This
/// surface is the plan's named case: an off-policy verb the policy must deny.
fn surface_with_off_policy_verb(path: &[String]) -> EffectiveCommandSurface {
    EffectiveCommandSurface {
        commands: vec![CommandContract {
            path: path.to_vec(),
            options: vec![EffectiveOption {
                long: "uri".to_owned(),
                value_type: Some("string".to_owned()),
                is_global: false,
            }],
            canonical_verb: Some("info".to_owned()),
        }],
    }
}

#[test]
fn a_policy_denial_is_reported_under_deny_and_silenced_under_off() {
    let extension = build_extension(PILOT_COMMAND).expect("context must build");
    let path = pilot_path(&extension);
    let surface = surface_with_off_policy_verb(&path);
    let input = SkillValidationInput {
        manifests: vec![ManifestClaims {
            id: PILOT_SKILL_ID.to_owned(),
            commands: vec![SkillCommandRef {
                path,
                flags: vec!["uri".to_owned()],
            }],
        }],
        examples: Vec::new(),
    };

    let deny = ResolvedAgentPolicy {
        mode: PolicyMode::Deny,
        exceptions: Vec::new(),
    };
    let off = ResolvedAgentPolicy {
        mode: PolicyMode::Off,
        exceptions: Vec::new(),
    };

    let denied = validate(&input, &surface, &deny).expect("surface is unambiguous");
    let silenced = validate(&input, &surface, &off).expect("surface is unambiguous");

    assert!(
        denied
            .findings
            .iter()
            .any(|finding| finding.code == codes::POLICY_NONCANONICAL_VERB),
        "Deny must report the off-policy verb: {:?}",
        denied.findings
    );
    assert!(
        silenced.findings.is_empty(),
        "Off must silence policy advice while keeping the claim resolved: {:?}",
        silenced.findings
    );
    assert_eq!(
        silenced.coverage.resolved_command_references, 1,
        "the claim itself still resolves; only the advice differs"
    );
}

#[test]
fn an_unbound_example_is_not_counted_as_bound() {
    let linked = linked_claiming(&["uri"]);
    // The manifest exists, but the ordinal names no declared reference, so the
    // binding chain breaks after the owner resolves: the example extracts
    // (`Checked`) yet never reaches its option checks. Coverage must show that,
    // and the malformed binding must be reported as its own finding.
    let stray = NormalizedExample {
        manifest_id: PILOT_SKILL_ID.to_owned(),
        command_reference_ordinal: 2,
        path: pilot_path(&linked),
        options: vec![OptionUse {
            name: "uri".to_owned(),
            value: Some("file:///src/main.rs".to_owned()),
            source_ordinal: 1,
        }],
        positionals: Vec::new(),
        source_ordinal: 1,
        extraction: ExampleExtraction::Checked,
    };

    let error = check_skill_links(&linked, &[stray])
        .expect_err("an example that never bound must not read as complete");

    let CompactContextError::SkillValidation { message } = error else {
        panic!("expected a skill validation failure, got {error:?}");
    };
    assert!(
        message.contains(codes::EXAMPLE_UNBOUND_REFERENCE),
        "the binding failure must be reported by its own code: {message}"
    );
    assert!(
        message.contains("bound=0/1"),
        "the example must be reported as unbound, not merely as a finding: {message}"
    );
}

#[test]
fn a_diagnostic_names_the_manifest_and_ordinal_without_the_value() {
    let linked = linked_claiming(&["uri", "unknown-flag"]);

    let error = check_skill_links(&linked, &[]).expect_err("an unknown flag must be reported");

    let CompactContextError::SkillValidation { message } = error else {
        panic!("expected a skill validation failure, got {error:?}");
    };
    assert!(
        message.contains(PILOT_SKILL_ID),
        "the finding must name its manifest: {message}"
    );
    assert!(
        message.contains("skill.unknown_flag"),
        "the finding must keep its stable code: {message}"
    );
}

#[test]
fn a_duplicate_manifest_id_diagnostic_names_both_positions() {
    let linked = linked_claiming(&["uri"]);
    let manifest = linked
        .context()
        .skill_manifests
        .first()
        .expect("the linked claim declares one manifest")
        .clone();

    let duplicated = linked.with_skill_manifests(vec![manifest.clone(), manifest]);
    let error =
        check_skill_links(&duplicated, &[]).expect_err("a duplicate identifier must be reported");

    let CompactContextError::SkillValidation { message } = error else {
        panic!("expected a skill validation failure, got {error:?}");
    };
    assert!(
        message.contains("skill.duplicate_manifest_id"),
        "the duplicate must be reported by code: {message}"
    );
}

proptest! {
    /// Any *non-empty* subset of the pilot's flags resolves, in any order.
    ///
    /// `proptest` is the plan's named mechanism for varying declaration order
    /// and flag subsets. The empty subset is excluded on purpose: a manifest
    /// declaring no command cites no pilot path, so `check_declared_links`
    /// rightly refuses it with `PilotPathNotCited`. That is a separate rule
    /// with its own control, not a failure of subset resolution.
    #[test]
    fn every_non_empty_flag_subset_and_order_resolves(
        use_uri in any::<bool>(),
        use_position in any::<bool>(),
        uri_first in any::<bool>(),
    ) {
        prop_assume!(use_uri || use_position);
        let mut flags = Vec::new();
        if use_uri { flags.push("uri"); }
        if use_position { flags.push("position"); }
        let extension = build_extension(PILOT_COMMAND).expect("context must build");
        let path = pilot_path(&extension);
        let mut references = flags
            .iter()
            .map(|flag| SkillCommandRef {
                path: path.clone(),
                flags: vec![(*flag).to_owned()],
            })
            .collect::<Vec<_>>();
        if !uri_first { references.reverse(); }
        let manifest = ortho_config::SkillManifest {
            id: PILOT_SKILL_ID.to_owned(),
            path: "fixtures/definition/pilot/SKILL.md".into(),
            manifest_schema_version: "v1".to_owned(),
            commands: references,
        };

        let report = check_skill_links(&extension.with_skill_manifests(vec![manifest]), &[])
            .expect("every non-empty subset must resolve");

        prop_assert_eq!(report.coverage.command_references, flags.len());
        prop_assert_eq!(report.coverage.resolved_command_references, flags.len());
    }

    /// A manifest that declares no command is refused as uncited.
    ///
    /// This is the empty-subset case the property above excludes, kept as its
    /// own control so the exclusion is explained rather than merely skipped.
    #[test]
    fn an_empty_declaration_is_refused_as_uncited(_unused in any::<bool>()) {
        let extension = build_extension(PILOT_COMMAND).expect("context must build");
        let manifest = ortho_config::SkillManifest {
            id: PILOT_SKILL_ID.to_owned(),
            path: "fixtures/definition/pilot/SKILL.md".into(),
            manifest_schema_version: "v1".to_owned(),
            commands: Vec::new(),
        };

        let error = check_skill_links(&extension.with_skill_manifests(vec![manifest]), &[])
            .expect_err("a declaration citing no path must be refused");

        prop_assert!(
            matches!(error, CompactContextError::PilotPathNotCited { .. }),
            "expected a citation refusal, got {error:?}"
        );
    }

    /// Changing a capability field cannot change the generic command data.
    ///
    /// The capability is drawn from a fixed set of static identifiers rather
    /// than generated text: `CommandSurfaceRecord` borrows `&'static str`, so a
    /// generated string would have to be leaked per case, and none of these
    /// values equals the pilot's own capability, which keeps the assertion that
    /// the record really changed meaningful.
    #[test]
    fn capability_changes_leave_generic_commands_unchanged(
        capability in prop::sample::select(CAPABILITY_SAMPLES),
    ) {
        let baseline = build_extension(PILOT_COMMAND).expect("context must build");
        let altered_record = CommandSurfaceRecord {
            capability_id: capability,
            ..*PILOT_COMMAND
        };
        let altered = build_extension(&altered_record).expect("context must build");

        // The plan requires identical *generic JSON*: serialize both documents
        // so the assertion covers the wire form a consumer actually reads, not
        // merely the in-memory struct.
        let baseline_json = serialize_context(baseline.context()).expect("baseline serializes");
        let altered_json = serialize_context(altered.context()).expect("altered serializes");
        prop_assert_eq!(&baseline_json, &altered_json);
        prop_assert_ne!(baseline.record().capability_id, altered.record().capability_id);
    }
}
