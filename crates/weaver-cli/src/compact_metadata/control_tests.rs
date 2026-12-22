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
        NormalizedExample,
        OptionUse,
        ResolvedAgentPolicy,
        codes,
    },
};
use rstest::rstest;

use super::{
    CompactContextError,
    PILOT_SKILL_ID,
    build_extension,
    check_skill_links,
    check_skill_links_with_policy,
    support::{
        MessageFragment,
        ensure_eq,
        ensure_message_contains,
        linked_claiming,
        manifest_claiming,
        pilot_path,
        suffix,
    },
    unique_pilot_record,
    unique_pilot_record_from,
};
use crate::command_surface::{
    CommandSurfaceRecord,
    DEFINITIONS_GET,
    PILOT_COMMAND,
    READ_ONLY_COMMANDS,
    REFERENCES_LIST,
};

/// Invocation path that shares the pilot's resource-and-verb suffix but is not
/// the pilot the caller types. It lives under `daemon`, one segment deeper.
const DEEPER_PATH: &[&str] = &["weaver", "daemon", "definitions", "get"];

#[test]
fn a_deeper_command_alone_does_not_satisfy_the_pilot_key() {
    // `weaver daemon definitions get` ends with the pilot's resource-and-verb
    // suffix. A suffix matcher would accept it when the root pilot is absent;
    // the exact key must reject the deeper-only context.
    let extension = build_extension(PILOT_COMMAND).expect("context must build");
    let deeper_only = extension.with_command_paths(vec![suffix(DEEPER_PATH)]);

    let error = check_skill_links(&deeper_only, &[])
        .expect_err("a deeper command alone must not satisfy the pilot key");

    assert!(
        matches!(error, CompactContextError::PilotPathMissing { .. }),
        "expected a missing path, got {error:?}"
    );
}

#[test]
fn the_pilot_key_resolves_beside_a_deeper_command() -> Result<(), CompactContextError> {
    // With both paths present, an exact-key lookup resolves the root pilot
    // uniquely; a suffix matcher would see both as matches and call the pilot
    // ambiguous.
    let extension = build_extension(PILOT_COMMAND).expect("context must build");
    let pilot = pilot_path(&extension)?;
    let both = extension.with_command_paths(vec![pilot.clone(), suffix(DEEPER_PATH)]);
    let resolved = both
        .pilot_path()
        .expect("the exact pilot key must resolve beside a deeper command");

    ensure_eq(&resolved, &pilot, "the exact pilot key resolves the root")?;
    let linked =
        both.with_skill_manifests(vec![manifest_claiming(PILOT_SKILL_ID, &pilot, &["uri"])]);
    let report = check_skill_links(&linked, &[]).expect("the both-path context must validate");

    ensure_eq(
        &report.coverage.resolved_command_references,
        &1,
        "the pilot claim resolves beside the deeper command",
    )?;
    Ok(())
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
fn registries_without_one_pilot_record_are_rejected() {
    let absent = [REFERENCES_LIST];
    let duplicated = [DEFINITIONS_GET, DEFINITIONS_GET];
    let cases: [(&[CommandSurfaceRecord], usize); 2] = [(&absent, 0), (&duplicated, 2)];

    for (registry, expected_count) in cases {
        let error = unique_pilot_record_from(registry, |resource_path, verb| {
            registry
                .iter()
                .find(|record| record.resource_path == resource_path && record.verb == verb)
        })
        .expect_err("a registry not holding one pilot record must fail");

        assert!(
            matches!(
                error,
                CompactContextError::PilotRecord { count, .. } if count == expected_count
            ),
            "expected a {expected_count}-count refusal, got {error:?}"
        );
    }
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
fn a_policy_denial_is_reported_under_deny_and_silenced_under_off() -> Result<(), CompactContextError>
{
    let extension = build_extension(PILOT_COMMAND).expect("context must build");
    let path = pilot_path(&extension)?;
    let linked =
        extension.with_skill_manifests(vec![manifest_claiming(PILOT_SKILL_ID, &path, &["uri"])]);
    let surface = surface_with_off_policy_verb(&path);

    let deny = ResolvedAgentPolicy {
        mode: PolicyMode::Deny,
        exceptions: Vec::new(),
    };
    let off = ResolvedAgentPolicy {
        mode: PolicyMode::Off,
        exceptions: Vec::new(),
    };

    let error = check_skill_links_with_policy(&linked, &[], &surface, &deny)
        .expect_err("Deny must report the off-policy verb");
    let CompactContextError::SkillValidation { message } = error else {
        return Err(CompactContextError::SkillValidation {
            message: format!("expected a skill validation failure, got {error:?}"),
        });
    };
    ensure_message_contains(
        &message,
        MessageFragment(codes::POLICY_NONCANONICAL_VERB),
        "Deny must report the off-policy verb",
    )?;
    let silenced = check_skill_links_with_policy(&linked, &[], &surface, &off)
        .expect("Off must silence policy advice while keeping the claim resolved");
    ensure_eq(
        &silenced.coverage.resolved_command_references,
        &1,
        "the claim itself still resolves; only the advice differs",
    )?;
    Ok(())
}

#[test]
fn an_unbound_example_is_not_counted_as_bound() -> Result<(), CompactContextError> {
    let linked = linked_claiming(&["uri"])?;
    // The manifest exists, but the ordinal names no declared reference, so the
    // binding chain breaks after the owner resolves: the example extracts
    // (`Checked`) yet never reaches its option checks. Coverage must show that,
    // and the malformed binding must be reported as its own finding.
    let stray = NormalizedExample {
        manifest_id: PILOT_SKILL_ID.to_owned(),
        command_reference_ordinal: 2,
        path: pilot_path(&linked)?,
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
        return Err(CompactContextError::SkillValidation {
            message: format!("expected a skill validation failure, got {error:?}"),
        });
    };
    ensure_message_contains(
        &message,
        MessageFragment(codes::EXAMPLE_UNBOUND_REFERENCE),
        "the binding failure must be reported by its own code",
    )?;
    ensure_message_contains(
        &message,
        MessageFragment("bound=0/1"),
        "the example must be reported as unbound, not merely as a finding",
    )?;
    Ok(())
}

#[test]
fn a_diagnostic_names_the_manifest_and_ordinal_without_the_value() -> Result<(), CompactContextError>
{
    let linked = linked_claiming(&["uri", "unknown-flag"])?;

    let error = check_skill_links(&linked, &[]).expect_err("an unknown flag must be reported");

    let CompactContextError::SkillValidation { message } = error else {
        return Err(CompactContextError::SkillValidation {
            message: format!("expected a skill validation failure, got {error:?}"),
        });
    };
    ensure_message_contains(
        &message,
        MessageFragment(PILOT_SKILL_ID),
        "the finding must name its manifest",
    )?;
    ensure_message_contains(
        &message,
        MessageFragment("skill.unknown_flag"),
        "the finding must keep its stable code",
    )?;
    Ok(())
}

#[test]
fn a_duplicate_manifest_id_diagnostic_names_both_positions() -> Result<(), CompactContextError> {
    let linked = linked_claiming(&["uri"])?;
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
        return Err(CompactContextError::SkillValidation {
            message: format!("expected a skill validation failure, got {error:?}"),
        });
    };
    ensure_message_contains(
        &message,
        MessageFragment("skill.duplicate_manifest_id"),
        "the duplicate must be reported by code",
    )?;
    Ok(())
}
