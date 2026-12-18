//! Table-driven tests over declaration order and valid flag subsets.
//!
//! The two inputs vary over tiny finite domains: three non-empty subsets of the
//! pilot's flags, and two declaration orders. A table states each case directly,
//! where a generator over three values would only add shrink noise.
//!
//! What must not vary is the outcome: each correct claim resolves, and the
//! combined coverage counts are order-independent.

use ortho_config::{SkillCommandRef, SkillManifest};
use proptest::prelude::*;
use rstest::rstest;

use super::{
    CompactContextError,
    PILOT_SKILL_ID,
    build_extension,
    check_skill_links,
    serialize_context,
    support::{PILOT_FLAGS, linked_claiming, pilot_path},
};
use crate::command_surface::{CommandSurfaceRecord, PILOT_COMMAND};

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
        let manifest = SkillManifest {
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
        let manifest = SkillManifest {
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
