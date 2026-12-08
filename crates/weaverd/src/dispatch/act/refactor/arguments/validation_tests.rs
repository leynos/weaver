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

mod tracing_tests {
    //! Validation decisions are visible as structured events inside spans.

    use tracing::Level;

    use super::super::{parse_refactor_args, tests::args};
    use crate::dispatch::{
        act::refactor::metrics::CountingRefactorMetrics,
        router::DISPATCH_TARGET,
        trace_capture::{CapturedEvent, CapturedSpan, CapturedTrace, capture_trace},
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

    /// The metrics and captured trace from one rejected parse.
    struct ParseFailureTrace {
        /// Metrics recorded during the parse.
        metrics: CountingRefactorMetrics,
        /// Events and spans captured during the parse.
        trace: CapturedTrace,
    }

    fn parse_failure_trace(arguments: &[String]) -> ParseFailureTrace {
        let metrics = CountingRefactorMetrics::default();
        let trace = capture_trace(|| {
            let _error = parse_refactor_args(arguments, &metrics);
        });
        ParseFailureTrace { metrics, trace }
    }

    #[track_caller]
    fn assert_warning(event: &CapturedEvent) {
        assert_eq!(event.level, Level::WARN, "warning level");
        assert_eq!(event.target, DISPATCH_TARGET, "warning target");
    }

    #[track_caller]
    fn assert_warning_event<'a>(
        events: &'a [CapturedEvent],
        name: &str,
        expected_fields: &[(&str, &str)],
    ) -> &'a CapturedEvent {
        let warning = event_named(events, name);
        assert_warning(warning);
        assert_event_fields(warning, expected_fields);
        warning
    }

    #[track_caller]
    fn assert_event_fields(event: &CapturedEvent, expected: &[(&str, &str)]) {
        for (name, value) in expected {
            assert_eq!(event_field(event, name), *value, "{name} field");
        }
    }

    #[track_caller]
    fn assert_inside_validation_spans(event: &CapturedEvent, spans: &[CapturedSpan]) {
        assert!(
            event
                .span_path
                .iter()
                .any(|span| span == "parse_refactor_args"),
            "warning should be recorded inside the parse span"
        );
        assert!(
            event
                .span_path
                .iter()
                .any(|span| span == "validate_provider"),
            "warning should be recorded inside the provider validation span"
        );
        assert!(
            spans.iter().any(|span| span.name == "validate_provider"),
            "provider validation span should be created"
        );
    }

    #[test]
    fn unsupported_provider_emits_warning_inside_validation_span() {
        let failure = parse_failure_trace(&args(&[
            "--provider",
            "missing-provider",
            "--refactoring",
            "rename",
            "--file",
            "src/main.py",
            "--position",
            "1:1",
        ]));

        let warning = assert_warning_event(
            &failure.trace.events,
            "unsupported_provider",
            &[("kind", "provider"), ("value", "missing-provider")],
        );
        assert_inside_validation_spans(warning, &failure.trace.spans);
    }

    #[test]
    fn parse_span_records_the_argument_count() {
        let failure = parse_failure_trace(&args(&["--provider", "rope"]));

        let span = failure
            .trace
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
        let failure = parse_failure_trace(&args(&["--refactoring", "rename"]));

        assert_warning_event(
            &failure.trace.events,
            "missing_required_flags",
            &[("flag", "--provider")],
        );
        assert_eq!(
            failure.metrics.missing_required_flags(),
            1,
            "missing-required-flag counter"
        );
    }

    #[test]
    fn invalid_position_emits_warning_with_the_offending_value() {
        let failure = parse_failure_trace(&args(&[
            "--provider",
            "rope",
            "--refactoring",
            "rename",
            "--file",
            "src/main.py",
            "--position",
            "1",
        ]));

        assert_warning_event(
            &failure.trace.events,
            "invalid_position",
            &[("position", "1")],
        );
        assert_eq!(
            failure.metrics.position_parse_errors(),
            1,
            "position parse counter"
        );
    }

    #[test]
    fn malformed_trailing_arguments_redact_token_values() {
        let failure = parse_failure_trace(&args(&[
            "--provider",
            "rope",
            "--refactoring",
            "rename",
            "--file",
            "src/main.py",
            "--position",
            "1:1",
            "secret-token",
        ]));

        let warning = assert_warning_event(
            &failure.trace.events,
            "malformed_trailing_arguments",
            &[("reason", "invalid_key_value"), ("rejected_count", "1")],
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
