//! Unit tests for the skill-link checks.
//!
//! A declaration must name a skill the record lists, cite the pilot path, and
//! claim only flags the command accepts. Each broken case fails the build; the
//! linked case proves the populated route resolves with positive coverage.

use cargo_orthohelp::skill_validation::{ExampleExtraction, NormalizedExample, ValidationStatus};
use googletest::prelude::*;
use ortho_config::{AgentContext, SkillManifest};
use rstest::rstest;

use super::{
    CompactContextError,
    PILOT_SKILL_ID,
    build,
    check_skill_links,
    serialize_context,
    support::{build_extension, linked_claiming, manifest_claiming, pilot_path, suffix},
};
use crate::command_surface::PILOT_COMMAND;

/// Unwraps the skill-validation message from a failed check.
fn validation_message(extension: &super::WeaverCommandExtension<'_>) -> String {
    let error = check_skill_links(extension, &[]).expect_err("the claim must be rejected");
    let CompactContextError::SkillValidation { message } = error else {
        panic!("expected a skill validation failure, got {error:?}");
    };
    message
}

#[test]
fn a_linked_manifest_resolves_with_positive_coverage() {
    let linked = linked_claiming(&["uri", "position"]);

    let report = check_skill_links(&linked, &[]).expect("a correct pilot claim must validate");

    // The plan requires matcher-based assertions for findings and coverage:
    // they name the property that failed rather than only the observed value.
    assert_that!(report.findings, is_empty());
    assert_that!(report.coverage.command_references, eq(1));
    assert_that!(
        report.coverage.resolved_command_references,
        eq(1) // the claim must resolve, not merely be accepted
    );
    assert_that!(report.status, eq(ValidationStatus::Complete));
}

#[test]
fn a_linked_manifest_preserves_its_declared_schema_version() {
    let linked = linked_claiming(&["uri"]);
    check_skill_links(&linked, &[]).expect("a correct pilot claim must validate");
    let bytes = serialize_context(linked.context()).expect("the linked context must serialize");
    let document: AgentContext =
        serde_json::from_slice(&bytes).expect("the produced document must parse");
    let declared = document
        .skill_manifests
        .first()
        .expect("the produced document declares one manifest");

    assert_eq!(declared.id, PILOT_SKILL_ID);
    assert_eq!(declared.manifest_schema_version, "v1");
    assert_eq!(
        declared.path.as_str(),
        format!("fixtures/definition/{PILOT_SKILL_ID}/SKILL.md"),
        "the manifest path stays inert metadata"
    );
}

#[rstest]
#[case::unknown_flag(&["uri", "unknown-flag"])]
#[case::dashed_flag(&["uri", "--position"])]
fn a_flag_the_command_does_not_accept_fails(#[case] flags: &[&str]) {
    let message = validation_message(&linked_claiming(flags));

    assert!(
        message.contains("skill.unknown_flag"),
        "a broken flag must be reported: {message}"
    );
}

#[test]
fn a_label_shaped_path_is_rejected_as_uncited() {
    let message = check_declared_path(&["weaver", "definitions", "definitions get"]);

    assert!(message.contains("weaver definitions get"), "{message}");
}

#[test]
fn a_manifest_the_record_does_not_name_is_rejected() {
    let linked = linked_claiming(&["uri"]);
    let renamed = SkillManifest {
        id: "unlisted-skill".to_owned(),
        ..linked
            .context()
            .skill_manifests
            .first()
            .expect("the linked claim declares one manifest")
            .clone()
    };

    let error = check_skill_links(&linked.with_skill_manifests(vec![renamed]), &[])
        .expect_err("an undeclared manifest must be rejected");
    let CompactContextError::UndeclaredSkillLink { id, declared } = error else {
        panic!("expected an undeclared-link failure, got {error:?}");
    };

    assert_eq!(id, "unlisted-skill");
    assert_eq!(declared, vec![PILOT_SKILL_ID.to_owned()]);
}

#[test]
fn a_root_only_flag_on_the_pilot_is_rejected() {
    // `config-path` is split off before parsing and honoured only ahead of the
    // command tokens, so it is not an option the pilot accepts. Listing it as a
    // global would have made this claim validate; the check must report it.
    let linked = linked_claiming(&["config-path"]);

    let message = validation_message(&linked);

    assert!(
        message.contains("skill.unknown_flag"),
        "a root-only flag on the pilot must be reported as unknown: {message}"
    );
}

#[test]
fn duplicate_manifest_ids_are_reported() {
    let linked = linked_claiming(&["uri"]);
    let duplicate = linked
        .context()
        .skill_manifests
        .first()
        .expect("the linked claim declares one manifest")
        .clone();

    let message =
        validation_message(&linked.with_skill_manifests(vec![duplicate.clone(), duplicate]));

    assert!(message.contains("skill.duplicate_manifest_id"), "{message}");
}

#[test]
fn an_unsupported_example_marks_the_report_partial() {
    let linked = linked_claiming(&["uri"]);
    let unsupported = NormalizedExample {
        manifest_id: PILOT_SKILL_ID.to_owned(),
        command_reference_ordinal: 1,
        path: pilot_path(&linked),
        options: Vec::new(),
        positionals: Vec::new(),
        source_ordinal: 1,
        extraction: ExampleExtraction::Unsupported,
    };

    let error = check_skill_links(&linked, &[unsupported])
        .expect_err("an unchecked example must not count as complete");
    let CompactContextError::SkillValidation { message } = error else {
        panic!("expected a skill validation failure, got {error:?}");
    };

    assert!(message.contains("status=Partial"), "{message}");
    assert!(message.contains("findings=[]"), "not a finding: {message}");
    assert!(
        message.contains("examples=0/1") && message.contains("bound=0/1"),
        "an unsupported example is unchecked, never checked: {message}"
    );
}

#[test]
fn a_bound_example_reaches_its_option_checks() {
    use cargo_orthohelp::skill_validation::OptionUse;

    let linked = linked_claiming(&["uri", "position"]);
    let example = NormalizedExample {
        manifest_id: PILOT_SKILL_ID.to_owned(),
        command_reference_ordinal: 1,
        path: pilot_path(&linked),
        options: vec![
            OptionUse {
                name: "uri".to_owned(),
                value: Some("file:///src/main.rs".to_owned()),
                source_ordinal: 1,
            },
            OptionUse {
                name: "position".to_owned(),
                value: Some("10:5".to_owned()),
                source_ordinal: 2,
            },
        ],
        positionals: Vec::new(),
        source_ordinal: 1,
        extraction: ExampleExtraction::Checked,
    };

    let report = check_skill_links(&linked, &[example]).expect("the example must validate");

    assert_eq!(report.status, ValidationStatus::Complete);
    assert_eq!(report.coverage.examples_bound, 1);
}

#[test]
fn the_pilot_record_names_a_skill_but_supplies_no_manifest() {
    assert!(PILOT_COMMAND.skill_refs.contains(&PILOT_SKILL_ID));
    let bytes = build().expect("the production build must succeed");
    let document: AgentContext =
        serde_json::from_slice(&bytes).expect("the production document must parse");
    assert!(
        document.skill_manifests.is_empty(),
        "an identifier alone supplies neither a path nor a version"
    );
}

/// Builds an extension whose single manifest cites `path`, then returns the
/// diagnostic from checking it.
fn check_declared_path(path: &[&str]) -> String {
    let extension = build_extension(PILOT_COMMAND).expect("context must build");
    let manifest = manifest_claiming(PILOT_SKILL_ID, &suffix(path), &["uri"]);
    let linked = extension.with_skill_manifests(vec![manifest]);
    let error = check_skill_links(&linked, &[]).expect_err("a wrong path must be rejected");

    let CompactContextError::PilotPathNotCited { path: cited, .. } = error else {
        panic!("expected a citation failure, got {error:?}");
    };
    cited
}
