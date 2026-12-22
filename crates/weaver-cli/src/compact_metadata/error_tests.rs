//! Snapshot tests for the rendered build-time diagnostics.
//!
//! Each test pins one variant of [`CompactContextError`] as the build script
//! would print it. The messages carry stable identifiers and codes and never
//! quote argument values or filesystem paths; these snapshots make an accidental
//! change to that contract visible in review.

use std::sync::Arc;

use cargo_orthohelp::skill_validation::CommandSurfaceError;
use ortho_config::{OrthoError, serde_json};

use super::{
    CompactContextError,
    PILOT_SKILL_ID,
    check_skill_links,
    support::{linked_claiming, suffix},
};
use crate::command_ir::ProjectionError;

#[test]
fn project_error_renders_its_boundary_and_cause() {
    let error = CompactContextError::Project(ProjectionError::DepthExceeded { max_depth: 32 });

    insta::assert_snapshot!("error_project", error.to_string());
}

#[test]
fn bridge_error_renders_its_boundary_and_cause() {
    let error = CompactContextError::Bridge(Arc::new(OrthoError::CyclicExtends {
        cycle: "base -> child -> base".to_owned(),
    }));

    insta::assert_snapshot!("error_bridge", error.to_string());
}

#[test]
fn pilot_record_error_names_the_pilot_and_count() {
    let error = CompactContextError::PilotRecord {
        resource: "definitions".to_owned(),
        verb: "get".to_owned(),
        count: 2,
    };

    insta::assert_snapshot!("error_pilot_record", error.to_string());
}

#[test]
fn serialize_error_renders_its_source() {
    let source = serde_json::from_str::<u8>("not-json").expect_err("invalid JSON must fail");
    let error = CompactContextError::Serialize { source };

    insta::assert_snapshot!("error_serialize", error.to_string());
}

#[test]
fn pilot_path_missing_error_names_the_pilot() {
    let error = CompactContextError::PilotPathMissing {
        resource: "definitions".to_owned(),
        verb: "get".to_owned(),
    };

    insta::assert_snapshot!("error_pilot_path_missing", error.to_string());
}

#[test]
fn pilot_path_ambiguous_error_names_the_pilot_and_count() {
    let error = CompactContextError::PilotPathAmbiguous {
        resource: "definitions".to_owned(),
        verb: "get".to_owned(),
        count: 2,
    };

    insta::assert_snapshot!("error_pilot_path_ambiguous", error.to_string());
}

#[test]
fn surface_error_renders_its_cause() {
    let error = CompactContextError::Surface(CommandSurfaceError::EmptyPath { index: 0 });

    insta::assert_snapshot!("error_surface", error.to_string());
}

#[test]
fn skill_validation_error_renders_findings_without_argument_values()
-> Result<(), CompactContextError> {
    let linked = linked_claiming(&["uri", "unknown-flag"])?;
    let error = check_skill_links(&linked, &[]).expect_err("an unknown flag must be reported");

    insta::assert_snapshot!("error_skill_validation", error.to_string());
    Ok(())
}

#[test]
fn undeclared_skill_link_error_names_the_manifest_and_declared_skills() {
    let error = CompactContextError::UndeclaredSkillLink {
        id: "unlisted-skill".to_owned(),
        declared: vec![PILOT_SKILL_ID.to_owned()],
    };

    insta::assert_snapshot!("error_undeclared_skill_link", error.to_string());
}

#[test]
fn pilot_path_not_cited_error_names_the_manifest_and_path() {
    let error = CompactContextError::PilotPathNotCited {
        id: PILOT_SKILL_ID.to_owned(),
        path: suffix(&["weaver", "definitions", "get"]).join(" "),
    };

    insta::assert_snapshot!("error_pilot_path_not_cited", error.to_string());
}
