//! Property tests over declaration order and valid flag subsets.
//!
//! The claims below vary inputs the build cannot control: which valid subset of
//! the pilot's flags a declaration names, and the order records are supplied
//! in. What must not vary is the outcome: each correct claim resolves, and the
//! combined coverage counts are order-independent.

use ortho_config::{SkillCommandRef, SkillManifest};
use proptest::prelude::*;

use super::{
    PILOT_SKILL_ID,
    build_extension,
    check_skill_links,
    support::{PILOT_FLAGS, linked_claiming, pilot_path},
};
use crate::command_surface::PILOT_COMMAND;

/// A non-empty subset of the pilot's declared flags.
fn flag_subset() -> impl Strategy<Value = Vec<&'static str>> {
    prop::sample::subsequence(PILOT_FLAGS.to_vec(), 1..=PILOT_FLAGS.len())
}

/// Builds a valid manifest claiming one flag on the pilot path.
fn claim_naming(path: &[String], flag: &str) -> SkillManifest {
    SkillManifest {
        id: PILOT_SKILL_ID.to_owned(),
        path: format!("fixtures/definition/single-{flag}/SKILL.md").into(),
        manifest_schema_version: "v1".to_owned(),
        commands: vec![SkillCommandRef {
            path: path.to_vec(),
            flags: vec![flag.to_owned()],
        }],
    }
}

proptest! {
    #[test]
    fn a_valid_flag_subset_always_resolves(flags in flag_subset()) {
        let linked = linked_claiming(&flags);

        let report = check_skill_links(&linked, &[])
            .expect("every non-empty subset of the pilot's flags must resolve");

        prop_assert_eq!(report.coverage.command_references, 1);
        prop_assert_eq!(report.coverage.resolved_command_references, 1);
    }

    #[test]
    fn declaration_order_does_not_change_resolution(first_uses_uri in any::<bool>()) {
        // Only the *order* of the two references varies. A single manifest
        // declaring both claims is what the schema permits: two manifests would
        // share an ID and be reported as ambiguous.
        let extension = build_extension(PILOT_COMMAND).expect("context must build");
        let path = pilot_path(&extension);
        let mut references = vec![
            claim_naming(&path, "uri"),
            claim_naming(&path, "position"),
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

        prop_assert_eq!(report.coverage.command_references, 2);
        prop_assert_eq!(report.coverage.resolved_command_references, 2);
    }
}
