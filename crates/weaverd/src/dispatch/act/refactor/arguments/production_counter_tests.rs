//! Production-counter tests for `act refactor` argument validation.
//!
//! These tests drive the real `AtomicRefactorMetrics` implementation through
//! `parse_refactor_args` and assert that each rejection moves exactly one
//! process-local counter. They share global state, so every case runs serially.

use rstest::rstest;
use serial_test::serial;

use super::{parse_refactor_args, tests::args};
use crate::dispatch::act::refactor::{
    conflicting_position_arguments_count,
    malformed_trailing_arguments_count,
    metrics::{AtomicRefactorMetrics, reset_test_counters},
    missing_flag_value_count,
    missing_required_flags_count,
    position_parse_error_count,
    unsupported_provider_count,
    unsupported_refactoring_count,
};

/// A public counter accessor.
type CounterReader = fn() -> u64;

/// Every production counter and the public accessor that reads it.
const PRODUCTION_COUNTERS: [(&str, CounterReader); 7] = [
    ("missing_required_flags", missing_required_flags_count),
    ("missing_flag_value", missing_flag_value_count),
    ("position_parse_error", position_parse_error_count),
    (
        "conflicting_position_arguments",
        conflicting_position_arguments_count,
    ),
    (
        "malformed_trailing_arguments",
        malformed_trailing_arguments_count,
    ),
    ("unsupported_provider", unsupported_provider_count),
    ("unsupported_refactoring", unsupported_refactoring_count),
];

#[rstest]
#[case::missing_provider(
    args(&["--refactoring", "rename", "--file", "src/main.py", "--position", "1:1"]),
    "missing_required_flags"
)]
#[case::missing_refactoring(
    args(&["--provider", "rope", "--file", "src/main.py", "--position", "1:1"]),
    "missing_required_flags"
)]
#[case::missing_file(args(&[
    "--provider", "rope", "--refactoring", "rename", "--position", "1:1"
]), "missing_required_flags")]
#[case::missing_position(
    args(&["--provider", "rope", "--refactoring", "rename", "--file", "src/main.py"]),
    "missing_required_flags"
)]
#[case::missing_flag_value(
    args(&["--provider", "rope", "--refactoring", "rename", "--file"]),
    "missing_flag_value"
)]
#[case::invalid_position(
    args(&[
        "--provider", "rope", "--refactoring", "rename", "--file", "src/main.py",
        "--position", "1",
    ]),
    "position_parse_error"
)]
#[case::conflicting_position_arguments(
    args(&[
        "--provider", "rope", "--refactoring", "rename", "--file", "src/main.py",
        "--position", "1:1", "offset=4",
    ]),
    "conflicting_position_arguments"
)]
#[case::malformed_trailing_arguments(
    args(&[
        "--provider", "rope", "--refactoring", "rename", "--file", "src/main.py",
        "--position", "1:1", "offset",
    ]),
    "malformed_trailing_arguments"
)]
#[case::interleaved_trailing_arguments(
    args(&[
        "--provider", "rope", "new_name=woven", "--refactoring", "rename",
        "--file", "src/main.py", "--position", "1:1",
    ]),
    "malformed_trailing_arguments"
)]
#[case::unsupported_provider(
    args(&[
        "--provider", "missing-provider", "--refactoring", "rename",
        "--file", "src/main.py", "--position", "1:1",
    ]),
    "unsupported_provider"
)]
#[case::unsupported_refactoring(
    args(&[
        "--provider", "rope", "--refactoring", "extract-method",
        "--file", "src/main.py", "--position", "1:1",
    ]),
    "unsupported_refactoring"
)]
// FIXME(`#148`): `#[serial]` required until global AtomicU64 metrics statics are
// replaced with an encapsulated metrics actor or registry.
#[serial]
fn production_counters_increment_for_invalid_input(
    #[case] arguments: Vec<String>,
    #[case] expected_name: &str,
) {
    reset_test_counters();
    let metrics = AtomicRefactorMetrics;
    let _error = parse_refactor_args(&arguments, &metrics).expect_err("parse should fail");

    for (name, read) in PRODUCTION_COUNTERS {
        let expected = u64::from(name == expected_name);
        assert_eq!(read(), expected, "{name} count");
    }
    reset_test_counters();
}
