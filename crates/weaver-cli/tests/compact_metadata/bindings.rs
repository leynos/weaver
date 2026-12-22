//! Scenario bindings for the compact-metadata feature file.
//!
//! Each binding names one scenario explicitly, because the `scenario` attribute
//! otherwise targets only the first scenario in the feature.

use std::cell::RefCell;

use rstest_bdd_macros::scenario;

use super::{scenarios::world, world::ClaimsWorld};

/// Binds one named Gherkin scenario to a test function.
macro_rules! compact_scenario {
    ($name:ident, $title:literal) => {
        #[scenario(
                                            path = "tests/features/compact_metadata.feature",
                                            name = $title
                                        )]
        fn $name(world: RefCell<ClaimsWorld>) { let _ = world; }
    };
}

compact_scenario!(
    shipped_artefact,
    "The shipped build artefact matches the checked compact context"
);
compact_scenario!(
    absent_declaration,
    "An absent declaration passes with zero references"
);
compact_scenario!(
    populated_declaration,
    "A populated declaration resolves with positive coverage"
);
compact_scenario!(
    unknown_flag,
    "A declaration naming an unknown flag is rejected"
);
compact_scenario!(
    dashed_flag,
    "A declaration naming a dashed flag is rejected"
);
compact_scenario!(
    root_only_flag,
    "A declaration naming a root-only flag is rejected"
);
compact_scenario!(
    wrong_resource,
    "A declaration citing another resource is rejected"
);
compact_scenario!(
    display_label,
    "A declaration citing the display label instead of the path is rejected"
);
compact_scenario!(
    duplicate_id,
    "Two declarations sharing an identifier are rejected"
);
compact_scenario!(
    unlisted_skill,
    "A declaration naming an unlisted skill is rejected"
);
compact_scenario!(invalid_example, "An invalid example binding is rejected");
compact_scenario!(
    unsupported_example,
    "An unsupported example extraction reports partial coverage"
);
compact_scenario!(policy_denial, "A policy denial under deny is reported");
compact_scenario!(
    changed_capability,
    "A changed capability leaves the generic document unchanged"
);
compact_scenario!(absent_pilot, "The build guard rejects a missing pilot path");
