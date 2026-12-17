//! Table-driven tests over declaration order and valid flag subsets.
//!
//! The two inputs vary over tiny finite domains: three non-empty subsets of the
//! pilot's flags, and two declaration orders. A table states each case directly,
//! where a generator over three values would only add shrink noise.
//!
//! What must not vary is the outcome: each correct claim resolves, and the
//! combined coverage counts are order-independent.

use ortho_config::{SkillCommandRef, SkillManifest};
use rstest::rstest;

use super::{
    PILOT_SKILL_ID,
    build_extension,
    check_skill_links,
    support::{PILOT_FLAGS, linked_claiming, pilot_path},
};
use crate::command_surface::PILOT_COMMAND;

/// Builds a valid manifest claiming `flags` on the pilot path.
fn claim_naming(path: &[String], flags: &[&str]) -> SkillManifest {
    SkillManifest {
        id: PILOT_SKILL_ID.to_owned(),
        path: "fixtures/definition/pilot/SKILL.md".into(),
        manifest_schema_version: "v1".to_owned(),
        commands: vec![SkillCommandRef {
            path: path.to_vec(),
            flags: flags.iter().map(|flag| (*flag).to_owned()).collect(),
        }],
    }
}

#[rstest]
#[case::uri_only(&["uri"])]
#[case::position_only(&["position"])]
#[case::both(&["uri", "position"])]
fn a_valid_flag_subset_always_resolves(#[case] flags: &[&str]) {
    let linked = linked_claiming(flags);

    let report = check_skill_links(&linked, &[])
        .expect("every non-empty subset of the pilot's flags must resolve");

    assert_eq!(report.coverage.command_references, 1);
    assert_eq!(report.coverage.resolved_command_references, 1);
}

#[rstest]
#[case::uri_first(true)]
#[case::position_first(false)]
fn declaration_order_does_not_change_resolution(#[case] first_uses_uri: bool) {
    // Only the *order* of the two references varies. A single manifest declaring
    // both claims is what the schema permits: two manifests would share an ID
    // and be reported as ambiguous.
    let extension = build_extension(PILOT_COMMAND).expect("context must build");
    let path = pilot_path(&extension);
    let mut references = vec![
        claim_naming(&path, &["uri"]),
        claim_naming(&path, &["position"]),
    ]
    .into_iter()
    .flat_map(|manifest| manifest.commands)
    .collect::<Vec<_>>();
    if !first_uses_uri {
        references.reverse();
    }
    let manifest = SkillManifest {
        id: PILOT_SKILL_ID.to_owned(),
        path: "fixtures/definition/pilot/SKILL.md".into(),
        manifest_schema_version: "v1".to_owned(),
        commands: references,
    };

    let report = check_skill_links(&extension.with_skill_manifests(vec![manifest]), &[])
        .expect("both claims must resolve in either order");

    assert_eq!(report.coverage.command_references, 2);
    assert_eq!(report.coverage.resolved_command_references, 2);
}

/// Guards the case list against a new pilot flag arriving without a case.
///
/// The `rstest` cases are written out so each names a readable scenario; this
/// ties them back to the pilot's declared flags, so adding a flag without a case
/// fails here rather than passing unnoticed.
#[test]
fn every_pilot_flag_has_a_single_flag_case() {
    let single_flag_cases = ["uri", "position"];

    assert_eq!(
        single_flag_cases.as_slice(),
        PILOT_FLAGS,
        "add a `#[case]` for each new pilot flag and update this list",
    );
}
