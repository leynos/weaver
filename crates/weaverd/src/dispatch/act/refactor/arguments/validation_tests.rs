//! Validation metrics and tracing tests for `act refactor` arguments.
//!
//! These tests assert that each rejection reason moves exactly one failure
//! counter and that the rejection is visible as a structured event inside the
//! parse span.

mod metric_tests {
    //! Failure counters move exactly once per rejected reason.

    use rstest::rstest;

    use super::super::{parse_refactor_args, tests::args};
    use crate::dispatch::act::refactor::metrics::CountingRefactorMetrics;

    /// One failure counter that a validation rejection can increment.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum FailureCounter {
        MissingRequiredFlags,
        MissingFlagValue,
        PositionParseError,
        ConflictingPositionArguments,
        MalformedTrailingArguments,
        UnsupportedProvider,
        UnsupportedRefactoring,
    }

    impl FailureCounter {
        /// Every counter a rejected request may increment.
        const ALL: [Self; 7] = [
            Self::MissingRequiredFlags,
            Self::MissingFlagValue,
            Self::PositionParseError,
            Self::ConflictingPositionArguments,
            Self::MalformedTrailingArguments,
            Self::UnsupportedProvider,
            Self::UnsupportedRefactoring,
        ];

        /// Returns this counter's operator-facing name and current value.
        const fn snapshot(self, metrics: &CountingRefactorMetrics) -> (&'static str, u64) {
            match self {
                Self::MissingRequiredFlags => {
                    ("missing_required_flags", metrics.missing_required_flags())
                }
                Self::MissingFlagValue => ("missing_flag_value", metrics.missing_flag_values()),
                Self::PositionParseError => {
                    ("position_parse_error", metrics.position_parse_errors())
                }
                Self::ConflictingPositionArguments => (
                    "conflicting_position_arguments",
                    metrics.conflicting_position_arguments(),
                ),
                Self::MalformedTrailingArguments => (
                    "malformed_trailing_arguments",
                    metrics.malformed_trailing_arguments(),
                ),
                Self::UnsupportedProvider => {
                    ("unsupported_provider", metrics.unsupported_providers())
                }
                Self::UnsupportedRefactoring => (
                    "unsupported_refactoring",
                    metrics.unsupported_refactorings(),
                ),
            }
        }
    }

    fn parse_failure_counters(arguments: &[String]) -> CountingRefactorMetrics {
        let metrics = CountingRefactorMetrics::default();
        let _error = parse_refactor_args(arguments, &metrics).expect_err("parse should fail");
        metrics
    }

    #[rstest]
    #[case::missing_provider(
        args(&["--refactoring", "rename", "--file", "src/main.py", "--position", "1:1"]),
        FailureCounter::MissingRequiredFlags
    )]
    #[case::missing_refactoring(
        args(&["--provider", "rope", "--file", "src/main.py", "--position", "1:1"]),
        FailureCounter::MissingRequiredFlags
    )]
    #[case::missing_file(
        args(&["--provider", "rope", "--refactoring", "rename", "--position", "1:1"]),
        FailureCounter::MissingRequiredFlags
    )]
    #[case::missing_position(
        args(&["--provider", "rope", "--refactoring", "rename", "--file", "src/main.py"]),
        FailureCounter::MissingRequiredFlags
    )]
    #[case::missing_flag_value(
        args(&["--provider", "rope", "--refactoring", "rename", "--file"]),
        FailureCounter::MissingFlagValue
    )]
    #[case::invalid_position(
        args(&[
            "--provider", "rope", "--refactoring", "rename",
            "--file", "src/main.py", "--position", "1",
        ]),
        FailureCounter::PositionParseError
    )]
    #[case::conflicting_position_arguments(
        args(&[
            "--provider", "rope", "--refactoring", "rename", "--file", "src/main.py",
            "--position", "1:1", "offset=4",
        ]),
        FailureCounter::ConflictingPositionArguments
    )]
    #[case::malformed_trailing_arguments(
        args(&[
            "--provider", "rope", "--refactoring", "rename", "--file", "src/main.py",
            "--position", "1:1", "offset",
        ]),
        FailureCounter::MalformedTrailingArguments
    )]
    #[case::interleaved_trailing_arguments(
        args(&[
            "--provider", "rope", "new_name=woven", "--refactoring", "rename",
            "--file", "src/main.py", "--position", "1:1",
        ]),
        FailureCounter::MalformedTrailingArguments
    )]
    #[case::unsupported_provider(
        args(&[
            "--provider", "missing-provider", "--refactoring", "rename",
            "--file", "src/main.py", "--position", "1:1",
        ]),
        FailureCounter::UnsupportedProvider
    )]
    #[case::unsupported_refactoring(
        args(&[
            "--provider", "rope", "--refactoring", "extract-method",
            "--file", "src/main.py", "--position", "1:1",
        ]),
        FailureCounter::UnsupportedRefactoring
    )]
    fn rejected_arguments_increment_one_failure_counter(
        #[case] arguments: Vec<String>,
        #[case] expected: FailureCounter,
    ) {
        let metrics = parse_failure_counters(&arguments);

        let (expected_name, expected_count) = expected.snapshot(&metrics);
        assert_eq!(expected_count, 1, "{expected_name} count");
        for other in FailureCounter::ALL {
            if other != expected {
                let (other_name, other_count) = other.snapshot(&metrics);
                assert_eq!(other_count, 0, "{other_name} should stay at zero");
            }
        }
    }

    #[test]
    fn accepted_arguments_increment_no_failure_counter() {
        let metrics = CountingRefactorMetrics::default();
        let arguments = args(&[
            "--provider",
            "rope",
            "--refactoring",
            "rename",
            "--file",
            "src/main.py",
            "--position",
            "1:1",
        ]);

        let _parsed = parse_refactor_args(&arguments, &metrics).expect("parse succeeds");

        for counter in FailureCounter::ALL {
            let (name, count) = counter.snapshot(&metrics);
            assert_eq!(count, 0, "{name} count");
        }
        assert_eq!(
            metrics.position_conversion_errors(),
            0,
            "position conversion errors should stay at zero"
        );
    }
}
