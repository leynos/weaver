//! Validation decisions are visible as structured events inside spans.

use rstest::rstest;
use tracing::Level;

use super::{parse_refactor_args, tests::args};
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
fn assert_inside_spans(event: &CapturedEvent, spans: &[CapturedSpan], names: &[&str]) {
    for name in names {
        assert!(
            event.span_path.iter().any(|span| span == *name),
            "warning should be recorded inside the {name} span"
        );
        assert!(
            spans.iter().any(|span| span.name == *name),
            "{name} span should be created"
        );
    }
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
    assert_inside_spans(
        warning,
        &failure.trace.spans,
        &["parse_refactor_args", "validate_provider"],
    );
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

#[test]
fn unsupported_refactoring_emits_warning_inside_validation_span() {
    let failure = parse_failure_trace(&args(&[
        "--provider",
        "rope",
        "--refactoring",
        "extract-method",
        "--file",
        "src/main.py",
        "--position",
        "1:1",
    ]));

    let warning = assert_warning_event(
        &failure.trace.events,
        "unsupported_refactoring",
        &[("kind", "refactoring"), ("value", "extract-method")],
    );
    assert_inside_spans(
        warning,
        &failure.trace.spans,
        &["parse_refactor_args", "validate_refactoring"],
    );
    assert_eq!(
        failure.metrics.unsupported_refactorings(),
        1,
        "unsupported-refactoring counter"
    );
}

#[test]
fn missing_flag_value_emits_warning_with_the_flag() {
    let failure = parse_failure_trace(&args(&[
        "--provider",
        "rope",
        "--refactoring",
        "rename",
        "--file",
    ]));

    assert_warning_event(
        &failure.trace.events,
        "missing_flag_value",
        &[("flag", "--file")],
    );
    assert_eq!(
        failure.metrics.missing_flag_values(),
        1,
        "missing-flag-value counter"
    );
}

/// A warning event and the counter it must move.
#[derive(Debug)]
struct CounterWarningCase {
    /// Arguments that trigger the warning.
    arguments: Vec<String>,
    /// Warning event name.
    event: &'static str,
    /// Expected event fields.
    fields: &'static [(&'static str, &'static str)],
    /// Counter accessor.
    read: fn(&CountingRefactorMetrics) -> u64,
    /// Counter name used in assertion messages.
    counter_name: &'static str,
}

#[rstest]
#[case::conflicting_position_arguments(CounterWarningCase {
    arguments: args(&[
        "--provider", "rope", "--refactoring", "rename", "--file", "src/main.py",
        "--position", "1:1", "offset=4",
    ]),
    event: "conflicting_position_arguments",
    fields: &[("flag", "--position"), ("conflicting", "offset=")],
    read: CountingRefactorMetrics::conflicting_position_arguments,
    counter_name: "conflicting-position",
})]
#[case::interleaved_trailing_arguments(CounterWarningCase {
    arguments: args(&[
        "--provider", "rope", "new_name=woven", "--refactoring", "rename",
        "--file", "src/main.py", "--position", "1:1",
    ]),
    event: "malformed_trailing_arguments",
    fields: &[("flag", "--refactoring"), ("reason", "interleaved")],
    read: CountingRefactorMetrics::malformed_trailing_arguments,
    counter_name: "malformed-trailing-arguments",
})]
fn warning_events_move_the_expected_counter(#[case] case: CounterWarningCase) {
    let failure = parse_failure_trace(&case.arguments);

    assert_warning_event(&failure.trace.events, case.event, case.fields);
    assert_eq!(
        (case.read)(&failure.metrics),
        1,
        "{} counter",
        case.counter_name
    );
}

#[test]
fn accepted_path_emits_debug_decisions_and_validation_span() {
    let arguments = args(&[
        "--provider",
        "rope",
        "--refactoring",
        "rename",
        "--file",
        "src/main.py",
        "--position",
        "1:1",
        "new_name=woven",
    ]);
    let metrics = CountingRefactorMetrics::default();
    let trace = capture_trace(|| {
        let _parsed =
            parse_refactor_args(&arguments, &metrics).expect("valid arguments should parse");
    });

    let cases: [(&str, &[(&str, &str)]); 6] = [
        ("flag_accepted", &[("flag", "--provider")]),
        ("position_accepted", &[("position", "1:1")]),
        (
            "position_contract_accepted",
            &[("position_present", "true"), ("offset_present", "false")],
        ),
        ("trailing_arguments_accepted", &[("argument_count", "1")]),
        (
            "provider_supported",
            &[("kind", "provider"), ("value", "rope")],
        ),
        (
            "refactoring_supported",
            &[("kind", "refactoring"), ("value", "rename")],
        ),
    ];

    for (event_name, expected_fields) in cases {
        let event = event_named(&trace.events, event_name);
        assert_eq!(event.level, Level::DEBUG, "{event_name} level");
        assert_eq!(event.target, DISPATCH_TARGET, "{event_name} target");
        assert_inside_spans(event, &trace.spans, &["parse_refactor_args"]);
        assert_event_fields(event, expected_fields);
    }
    assert!(
        trace
            .spans
            .iter()
            .any(|span| span.name == "validate_refactor_args"),
        "validation span should be created"
    );
}

#[test]
fn separate_rejections_each_log_their_first_increment() {
    for _ in 0..2 {
        let failure = parse_failure_trace(&args(&["--provider", "rope"]));
        let mut increments = failure
            .trace
            .events
            .iter()
            .filter(|event| event.fields.contains_key("counter"));
        let increment = increments.next().expect("expected an increment event");
        assert_eq!(increment.level, Level::DEBUG, "counter event level");
        assert_event_fields(
            increment,
            &[("counter", "missing_required_flags"), ("count", "1")],
        );
        assert!(increments.next().is_none(), "one increment per rejection");
    }
}
