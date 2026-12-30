//! Property tests over declaration order, irrelevant records and valid flag
//! subsets.
//!
//! The property inputs vary over concrete domains: flag subsets including the
//! empty one, flag and reference order, arbitrary runs of registry records that
//! name no pilot, and replacement capability identifiers. What must not vary is
//! the outcome: each valid claim resolves with matching coverage, irrelevant
//! records leave pilot resolution and the generic document unchanged, and only
//! capability data varies without changing the generic JSON.

use ortho_config::{SkillCommandRef, SkillManifest};
use proptest::prelude::*;
use rstest::rstest;

use super::{
    CompactContextError,
    PILOT_SKILL_ID,
    build_extension,
    check_skill_links,
    serialize_context,
    support::{PILOT_FLAGS, ensure_eq, linked_claiming, pilot_path},
    unique_pilot_record_from,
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

/// Registry keys that name no pilot command.
///
/// Every key differs from the pilot's `definitions get` key, so these records
/// are irrelevant to pilot resolution: they may appear in any number or order
/// without changing which record the pilot lookup returns.
const IRRELEVANT_KEYS: &[(&[&str], &str)] = &[
    (&["references"], "list"),
    (&["definitions"], "list"),
    (&["graphs"], "render"),
    (&["daemon"], "status"),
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
#[case::none(&[])]
#[case::uri_only(&["uri"])]
#[case::position_only(&["position"])]
#[case::plain_only(&["plain"])]
#[case::no_pager_only(&["no-pager"])]
#[case::width_only(&["width"])]
#[case::color_only(&["color"])]
#[case::both(&["uri", "position"])]
#[case::all(&["uri", "position", "plain", "no-pager", "width", "color"])]
fn a_valid_flag_subset_always_resolves(#[case] flags: &[&str]) -> Result<(), CompactContextError> {
    let linked = linked_claiming(flags)?;

    let report =
        check_skill_links(&linked, &[]).expect("every subset of the pilot's flags must resolve");

    ensure_eq(
        &report.coverage.command_references,
        &1,
        "a valid subset declares one command reference",
    )?;
    ensure_eq(
        &report.coverage.resolved_command_references,
        &1,
        "a valid subset resolves its one command reference",
    )?;
    Ok(())
}

#[rstest]
#[case::uri_first(true)]
#[case::position_first(false)]
fn declaration_order_does_not_change_resolution(
    #[case] first_uses_uri: bool,
) -> Result<(), CompactContextError> {
    // Only the *order* of the two references varies. A single manifest declaring
    // both claims is what the schema permits: two manifests would share an ID
    // and be reported as ambiguous.
    let extension = build_extension(PILOT_COMMAND).expect("context must build");
    let path = pilot_path(&extension)?;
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

    ensure_eq(
        &report.coverage.command_references,
        &2,
        "both references are declared regardless of order",
    )?;
    ensure_eq(
        &report.coverage.resolved_command_references,
        &2,
        "both references resolve regardless of order",
    )?;
    Ok(())
}

/// Guards the declared pilot flags against the shipped command surface.
///
/// The pilot's flags are read from the context the build really produces, not
/// from the test fixture list, so a new flag on the pilot is visible here even
/// if no case names it yet.
#[test]
fn the_pilot_flags_match_the_shipped_command_surface() -> Result<(), CompactContextError> {
    let extension = build_extension(PILOT_COMMAND).expect("context must build");
    let path = pilot_path(&extension)?;
    let command = extension
        .context()
        .commands
        .iter()
        .find(|command| command.path == path)
        .expect("the pilot command must have an entry");
    let mut shipped = command
        .inputs
        .iter()
        .filter_map(|input| input.long.as_deref())
        .collect::<Vec<_>>();
    shipped.sort_unstable();

    let mut expected = PILOT_FLAGS.to_vec();
    expected.sort_unstable();

    ensure_eq(
        &shipped,
        &expected,
        "update the flag cases with the surface",
    )?;
    Ok(())
}

proptest! {
    /// Any subset of the pilot's flags resolves, in any order.
    ///
    /// The empty subset is modelled as one command reference that cites the
    /// pilot path with an empty flag list. That is a valid claim; dropping the
    /// reference entirely is the separate uncited-declaration control below.
    #[test]
    fn every_flag_subset_and_order_resolves(
        use_uri in any::<bool>(),
        use_position in any::<bool>(),
        use_plain in any::<bool>(),
        use_no_pager in any::<bool>(),
        use_width in any::<bool>(),
        use_color in any::<bool>(),
        uri_first in any::<bool>(),
    ) {
        let selections = [
            ("uri", use_uri),
            ("position", use_position),
            ("plain", use_plain),
            ("no-pager", use_no_pager),
            ("width", use_width),
            ("color", use_color),
        ];
        let flags: Vec<&str> = selections
            .into_iter()
            .filter_map(|(flag, selected)| selected.then_some(flag))
            .collect();
        let extension = build_extension(PILOT_COMMAND).expect("context must build");
        let path = pilot_path(&extension).expect("the shipped pilot path must resolve");
        let mut references = flags
            .iter()
            .map(|flag| SkillCommandRef {
                path: path.clone(),
                flags: vec![(*flag).to_owned()],
            })
            .collect::<Vec<_>>();
        if references.is_empty() {
            references.push(SkillCommandRef {
                path: path.clone(),
                flags: Vec::new(),
            });
        } else if !uri_first {
            references.reverse();
        }
        let manifest = SkillManifest {
            id: PILOT_SKILL_ID.to_owned(),
            path: "fixtures/definition/pilot/SKILL.md".into(),
            manifest_schema_version: "v1".to_owned(),
            commands: references,
        };
        let expected_references = flags.len().max(1);

        let report = check_skill_links(&extension.with_skill_manifests(vec![manifest]), &[])
            .expect("every flag subset must resolve");

        prop_assert_eq!(report.coverage.command_references, expected_references);
        prop_assert_eq!(report.coverage.resolved_command_references, expected_references);
    }

    /// Registry records naming other commands leave the pilot binding unchanged.
    ///
    /// `unique_pilot_record_from` accepts the pilot only when the registry holds
    /// exactly one pilot-keyed record. Arbitrary irrelevant records around the
    /// pilot in either position must neither hide it nor alter the document
    /// built from the resolved record.
    #[test]
    fn irrelevant_records_leave_pilot_resolution_unchanged(
        irrelevant in prop::collection::vec(prop::sample::select(IRRELEVANT_KEYS.to_vec()), 0..=8),
        pilot_first in any::<bool>(),
    ) {
        let mut registry: Vec<CommandSurfaceRecord> = irrelevant
            .iter()
            .map(|(resource_path, verb)| CommandSurfaceRecord {
                resource_path,
                verb,
                ..*PILOT_COMMAND
            })
            .collect();
        let pilot = *PILOT_COMMAND;
        if pilot_first {
            registry.insert(0, pilot);
        } else {
            registry.push(pilot);
        }
        let resolved = unique_pilot_record_from(&registry, |resource_path, verb| {
            registry
                .iter()
                .find(|record| record.resource_path == resource_path && record.verb == verb)
        })
        .expect("irrelevant records must leave one unambiguous pilot");

        prop_assert_eq!(resolved.capability_id, PILOT_COMMAND.capability_id);
        prop_assert_eq!(resolved.skill_refs, PILOT_COMMAND.skill_refs);
        let baseline = build_extension(PILOT_COMMAND).expect("context must build");
        let via_registry = build_extension(resolved).expect("context must build");
        let baseline_json =
            serialize_context(baseline.context()).expect("baseline serializes");
        let registry_json =
            serialize_context(via_registry.context()).expect("registry context serializes");
        prop_assert_eq!(baseline_json, registry_json);
    }

    /// A manifest that declares no command is refused as uncited.
    ///
    /// This differs from the empty flag list above: the manifest removes the
    /// command reference entirely and so cites no pilot path.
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
