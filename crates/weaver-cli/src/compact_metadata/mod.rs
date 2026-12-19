//! Mount point for the build-time compact-context consumer and its unit tests.
//!
//! The production code lives in [`production`], which both the build script and
//! the `compact_metadata` integration target include by `#[path]`. The test
//! modules stay here so including the production file does not pull unit tests
//! into that target and so their module paths, and snapshot names, stay stable.
//! See the production module for the design and invariants.

#[path = "production.rs"]
mod production;

// Unit tests reach the registry guard directly; the integration target uses
// the production `build` entry point instead, so these stay out of
// `production.rs` to avoid an unused re-export there.
#[cfg(test)]
pub(crate) use production::build::{unique_pilot_record, unique_pilot_record_from};
#[cfg(test)]
pub(crate) use production::check::{ensure_complete, is_complete_report};
pub(crate) use production::*;

#[cfg(test)]
mod support;

#[cfg(test)]
#[path = "projection_tests.rs"]
mod projection_tests;

#[cfg(test)]
#[path = "claim_tests.rs"]
mod claim_tests;

#[cfg(test)]
#[path = "property_tests.rs"]
mod property_tests;

#[cfg(test)]
#[path = "control_tests.rs"]
mod control_tests;

#[cfg(test)]
#[path = "completeness_tests.rs"]
mod completeness_tests;

#[cfg(test)]
#[path = "error_tests.rs"]
mod error_tests;
