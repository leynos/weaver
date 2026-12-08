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

        /// Returns this counter's current value in `metrics`.
        const fn count(self, metrics: &CountingRefactorMetrics) -> u64 {
            match self {
                Self::MissingRequiredFlags => metrics.missing_required_flags(),
                Self::MissingFlagValue => metrics.missing_flag_values(),
                Self::PositionParseError => metrics.position_parse_errors(),
                Self::ConflictingPositionArguments => metrics.conflicting_position_arguments(),
                Self::MalformedTrailingArguments => metrics.malformed_trailing_arguments(),
                Self::UnsupportedProvider => metrics.unsupported_providers(),
                Self::UnsupportedRefactoring => metrics.unsupported_refactorings(),
            }
        }

        /// Returns this counter's operator-facing name for assertions.
        const fn name(self) -> &'static str {
            match self {
                Self::MissingRequiredFlags => "missing_required_flags",
                Self::MissingFlagValue => "missing_flag_value",
                Self::PositionParseError => "position_parse_error",
                Self::ConflictingPositionArguments => "conflicting_position_arguments",
                Self::MalformedTrailingArguments => "malformed_trailing_arguments",
                Self::UnsupportedProvider => "unsupported_provider",
                Self::UnsupportedRefactoring => "unsupported_refactoring",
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

        assert_eq!(expected.count(&metrics), 1, "{} count", expected.name());
        for other in FailureCounter::ALL {
            if other != expected {
                assert_eq!(
                    other.count(&metrics),
                    0,
                    "{} should stay at zero",
                    other.name()
                );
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
            assert_eq!(counter.count(&metrics), 0, "{} count", counter.name());
        }
        assert_eq!(
            metrics.position_conversion_errors(),
            0,
            "position conversion errors should stay at zero"
        );
    }
}

mod tracing_tests {
    //! Validation decisions are visible as structured events inside spans.

    use tracing::Level;

    use super::super::{parse_refactor_args, tests::args};
    use crate::dispatch::{
        act::refactor::metrics::CountingRefactorMetrics,
        router::DISPATCH_TARGET,
        trace_capture::{CapturedEvent, capture_trace},
    };

    fn event_named<'a>(events: &'a [CapturedEvent], name: &str) -> &'a CapturedEvent {
        events
            .iter()
            .find(|event| event.fields.get("event").map(String::as_str) == Some(name))
            .expect("expected the named event")
    }

    fn event_field<'a>(event: &'a CapturedEvent, name: &str) -> &'a str {
        event
            .fields
            .get(name)
            .map(String::as_str)
            .expect("expected the named event field")
    }

    #[test]
    fn unsupported_provider_emits_warning_inside_validation_span() {
        let metrics = CountingRefactorMetrics::default();
        let arguments = args(&[
            "--provider",
            "missing-provider",
            "--refactoring",
            "rename",
            "--file",
            "src/main.py",
            "--position",
            "1:1",
        ]);
        let trace = capture_trace(|| {
            let _error = parse_refactor_args(&arguments, &metrics);
        });

        let warning = event_named(&trace.events, "unsupported_provider");
        assert_eq!(warning.level, Level::WARN, "warning level");
        assert_eq!(warning.target, DISPATCH_TARGET, "warning target");
        assert_eq!(
            event_field(warning, "provider"),
            "missing-provider",
            "provider field"
        );
        assert!(
            warning
                .span_path
                .iter()
                .any(|span| span == "parse_refactor_args"),
            "warning should be recorded inside the parse span"
        );
        assert!(
            warning
                .span_path
                .iter()
                .any(|span| span == "validate_provider"),
            "warning should be recorded inside the provider validation span"
        );
        assert!(
            trace
                .spans
                .iter()
                .any(|span| span.name == "validate_provider"),
            "provider validation span should be created"
        );
    }

    #[test]
    fn parse_span_records_the_argument_count() {
        let metrics = CountingRefactorMetrics::default();
        let arguments = args(&["--provider", "rope"]);
        let trace = capture_trace(|| {
            let _error = parse_refactor_args(&arguments, &metrics);
        });

        let span = trace
            .spans
            .iter()
            .find(|span| span.name == "parse_refactor_args")
            .expect("parse span should be created");
        assert_eq!(
            span.fields.get("argument_count").map(String::as_str),
            Some("2"),
            "parse span argument count"
        );
    }

    #[test]
    fn missing_required_flag_emits_warning_with_the_missing_flag() {
        let metrics = CountingRefactorMetrics::default();
        let arguments = args(&["--refactoring", "rename"]);
        let trace = capture_trace(|| {
            let _error = parse_refactor_args(&arguments, &metrics);
        });

        let warning = event_named(&trace.events, "missing_required_flags");
        assert_eq!(warning.level, Level::WARN, "warning level");
        assert_eq!(warning.target, DISPATCH_TARGET, "warning target");
        assert_eq!(event_field(warning, "flag"), "--provider", "flag field");
        assert_eq!(
            metrics.missing_required_flags(),
            1,
            "missing-required-flag counter"
        );
    }

    #[test]
    fn invalid_position_emits_warning_with_the_offending_value() {
        let metrics = CountingRefactorMetrics::default();
        let arguments = args(&[
            "--provider",
            "rope",
            "--refactoring",
            "rename",
            "--file",
            "src/main.py",
            "--position",
            "1",
        ]);
        let trace = capture_trace(|| {
            let _error = parse_refactor_args(&arguments, &metrics);
        });

        let warning = event_named(&trace.events, "invalid_position");
        assert_eq!(warning.level, Level::WARN, "warning level");
        assert_eq!(warning.target, DISPATCH_TARGET, "warning target");
        assert_eq!(event_field(warning, "position"), "1", "position field");
        assert_eq!(metrics.position_parse_errors(), 1, "position parse counter");
    }

    #[test]
    fn malformed_trailing_arguments_redact_token_values() {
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
            "secret-token",
        ]);
        let trace = capture_trace(|| {
            let _error = parse_refactor_args(&arguments, &metrics);
        });

        let warning = event_named(&trace.events, "malformed_trailing_arguments");
        assert_eq!(warning.level, Level::WARN, "warning level");
        assert_eq!(warning.target, DISPATCH_TARGET, "warning target");
        assert_eq!(
            event_field(warning, "reason"),
            "invalid_key_value",
            "reason field"
        );
        assert_eq!(
            event_field(warning, "rejected_count"),
            "1",
            "rejected token count"
        );
        assert!(
            !warning
                .fields
                .values()
                .any(|value| value.contains("secret-token")),
            "warning must not log trailing argument values"
        );
    }
}
