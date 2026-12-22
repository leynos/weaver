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
    support::{
        MessageFragment,
        build_extension,
        ensure_eq,
        ensure_message_contains,
        linked_claiming,
        manifest_claiming,
        pilot_path,
        suffix,
    },
};
use crate::command_surface::PILOT_COMMAND;

/// Unwraps the skill-validation message from a failed check.
fn validation_message(
    extension: &super::WeaverCommandExtension<'_>,
) -> Result<String, CompactContextError> {
    let error = check_skill_links(extension, &[]).err().ok_or_else(|| {
        CompactContextError::SkillValidation {
            message: "expected the claim to be rejected".to_owned(),
        }
    })?;
    let CompactContextError::SkillValidation { message } = error else {
        return Err(CompactContextError::SkillValidation {
            message: format!("expected a skill validation failure, got {error:?}"),
        });
    };
    Ok(message)
}

#[test]
fn a_linked_manifest_resolves_with_positive_coverage() -> Result<(), CompactContextError> {
    let linked = linked_claiming(&["uri", "position"])?;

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
    Ok(())
}

#[test]
fn a_linked_manifest_preserves_its_declared_schema_version() -> Result<(), CompactContextError> {
    let linked = linked_claiming(&["uri"])?;
    check_skill_links(&linked, &[]).expect("a correct pilot claim must validate");
    let bytes = serialize_context(linked.context()).expect("the linked context must serialize");
    let document: AgentContext =
        serde_json::from_slice(&bytes).expect("the produced document must parse");
    let declared = document
        .skill_manifests
        .first()
        .expect("the produced document declares one manifest");

    ensure_eq(
        &declared.id.as_str(),
        &PILOT_SKILL_ID,
        "the manifest id must name the pilot skill",
    )?;
    ensure_eq(
        &declared.manifest_schema_version.as_str(),
        &"v1",
        "the manifest schema version is preserved",
    )?;
    let expected_path = format!("fixtures/definition/{PILOT_SKILL_ID}/SKILL.md");
    ensure_eq(
        &declared.path.as_str(),
        &expected_path.as_str(),
        "the manifest path stays inert metadata",
    )?;
    Ok(())
}

#[rstest]
#[case::unknown_flag(&["uri", "unknown-flag"])]
#[case::dashed_flag(&["uri", "--position"])]
fn a_flag_the_command_does_not_accept_fails(
    #[case] flags: &[&str],
) -> Result<(), CompactContextError> {
    let linked = linked_claiming(flags)?;
    let message = validation_message(&linked)?;

    ensure_message_contains(
        &message,
        MessageFragment("skill.unknown_flag"),
        "a broken flag must be reported",
    )?;
    Ok(())
}

#[test]
fn a_label_shaped_path_is_rejected_as_uncited() -> Result<(), CompactContextError> {
    let message = check_declared_path(&["weaver", "definitions", "definitions get"])?;

    ensure_message_contains(
        &message,
        MessageFragment("weaver definitions get"),
        "the citation is reported",
    )?;
    Ok(())
}

#[test]
fn a_manifest_the_record_does_not_name_is_rejected() -> Result<(), CompactContextError> {
    let linked = linked_claiming(&["uri"])?;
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
        return Err(CompactContextError::SkillValidation {
            message: format!("expected an undeclared-link failure, got {error:?}"),
        });
    };

    ensure_eq(
        &id.as_str(),
        &"unlisted-skill",
        "the undeclared manifest identifier is reported",
    )?;
    ensure_eq(
        &declared.as_slice(),
        &[PILOT_SKILL_ID.to_owned()].as_slice(),
        "the declared skill list is reported",
    )?;
    Ok(())
}

#[test]
fn a_root_only_flag_on_the_pilot_is_rejected() -> Result<(), CompactContextError> {
    // `config-path` is split off before parsing and honoured only ahead of the
    // command tokens, so it is not an option the pilot accepts. Listing it as a
    // global would have made this claim validate; the check must report it.
    let linked = linked_claiming(&["config-path"])?;

    let message = validation_message(&linked)?;

    ensure_message_contains(
        &message,
        MessageFragment("skill.unknown_flag"),
        "a root-only flag on the pilot must be reported as unknown",
    )?;
    Ok(())
}

#[test]
fn duplicate_manifest_ids_are_reported() -> Result<(), CompactContextError> {
    let linked = linked_claiming(&["uri"])?;
    let duplicate = linked
        .context()
        .skill_manifests
        .first()
        .expect("the linked claim declares one manifest")
        .clone();

    let message =
        validation_message(&linked.with_skill_manifests(vec![duplicate.clone(), duplicate]))?;

    ensure_message_contains(
        &message,
        MessageFragment("skill.duplicate_manifest_id"),
        "duplicate IDs",
    )?;
    Ok(())
}

#[test]
fn an_unsupported_example_marks_the_report_partial() -> Result<(), CompactContextError> {
    let linked = linked_claiming(&["uri"])?;
    let unsupported = NormalizedExample {
        manifest_id: PILOT_SKILL_ID.to_owned(),
        command_reference_ordinal: 1,
        path: pilot_path(&linked)?,
        options: Vec::new(),
        positionals: Vec::new(),
        source_ordinal: 1,
        extraction: ExampleExtraction::Unsupported,
    };

    let error = check_skill_links(&linked, &[unsupported])
        .expect_err("an unchecked example must not count as complete");
    let CompactContextError::SkillValidation { message } = error else {
        return Err(CompactContextError::SkillValidation {
            message: format!("expected a skill validation failure, got {error:?}"),
        });
    };

    ensure_message_contains(
        &message,
        MessageFragment("status=Partial"),
        "the report is partial",
    )?;
    ensure_message_contains(&message, MessageFragment("findings=[]"), "not a finding")?;
    ensure_message_contains(
        &message,
        MessageFragment("examples=0/1"),
        "an unsupported example is unchecked",
    )?;
    ensure_message_contains(
        &message,
        MessageFragment("bound=0/1"),
        "an unsupported example is unchecked",
    )?;
    Ok(())
}

#[test]
fn a_bound_example_reaches_its_option_checks() -> Result<(), CompactContextError> {
    use cargo_orthohelp::skill_validation::OptionUse;

    let linked = linked_claiming(&["uri", "position"])?;
    let example = NormalizedExample {
        manifest_id: PILOT_SKILL_ID.to_owned(),
        command_reference_ordinal: 1,
        path: pilot_path(&linked)?,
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

    ensure_eq(
        &report.status,
        &ValidationStatus::Complete,
        "the example must validate completely",
    )?;
    ensure_eq(
        &report.coverage.examples_bound,
        &1,
        "the example must reach its option checks",
    )?;
    Ok(())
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
fn check_declared_path(path: &[&str]) -> Result<String, CompactContextError> {
    let extension = build_extension(PILOT_COMMAND)?;
    let manifest = manifest_claiming(PILOT_SKILL_ID, &suffix(path), &["uri"]);
    let linked = extension.with_skill_manifests(vec![manifest]);
    let error = check_skill_links(&linked, &[]).err().ok_or_else(|| {
        CompactContextError::SkillValidation {
            message: "expected a wrong path to be rejected".to_owned(),
        }
    })?;

    let CompactContextError::PilotPathNotCited { path: cited, .. } = error else {
        return Err(CompactContextError::SkillValidation {
            message: format!("expected a citation failure, got {error:?}"),
        });
    };
    Ok(cited)
}
