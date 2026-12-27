//! Each invalid request must increment exactly one count in its own registry.

use rstest::rstest;

use super::{parse_refactor_args, tests::args};
use crate::dispatch::act::refactor::metrics::CountingRefactorMetrics;

/// Reads one counter in the current request.
type CounterReader = fn(&CountingRefactorMetrics) -> u64;

/// The production registry must classify each rejection unambiguously.
const PRODUCTION_COUNTERS: [(&str, CounterReader); 8] = [
    (
        "position_conversion_error",
        CountingRefactorMetrics::position_conversion_errors,
    ),
    (
        "missing_required_flags",
        CountingRefactorMetrics::missing_required_flags,
    ),
    (
        "missing_flag_value",
        CountingRefactorMetrics::missing_flag_values,
    ),
    (
        "position_parse_error",
        CountingRefactorMetrics::position_parse_errors,
    ),
    (
        "conflicting_position_arguments",
        CountingRefactorMetrics::conflicting_position_arguments,
    ),
    (
        "malformed_trailing_arguments",
        CountingRefactorMetrics::malformed_trailing_arguments,
    ),
    (
        "unsupported_provider",
        CountingRefactorMetrics::unsupported_providers,
    ),
    (
        "unsupported_refactoring",
        CountingRefactorMetrics::unsupported_refactorings,
    ),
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
fn production_counters_increment_for_invalid_input(
    #[case] arguments: Vec<String>,
    #[case] expected_name: &str,
) {
    let metrics = CountingRefactorMetrics::default();
    let _error = parse_refactor_args(&arguments, &metrics).expect_err("parse should fail");

    for (name, read) in PRODUCTION_COUNTERS {
        let expected = u64::from(name == expected_name);
        assert_eq!(read(&metrics), expected, "{name} count");
    }
}
