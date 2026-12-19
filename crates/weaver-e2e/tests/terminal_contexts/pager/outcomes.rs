//! Pager outcome cases for D6: fallbacks, failures, early close, and LESS.

use super::{
    DOCUMENT_MARKER,
    EARLY_CLOSE_PROBE,
    EXIT_1_PROBE,
    EXIT_127_PROBE,
    FAILED_FLAG,
    LESS_PROBE,
    MARKER_FILE,
    NOT_STARTED_NOTICE,
    ProbeOptions,
    ROWS,
    run_probe,
};
use crate::support::{Context, Fixture, RunOptions, run_command};

/// One LESS-probe case: label, extra environment, and expected value.
type LessCase<'a> = (&'a str, &'a [(&'a str, &'a str)], &'a str);

#[test]
fn missing_pager_program_writes_text_with_a_notice() {
    let fixture = Fixture::start_long().expect("start fixture");
    let outcome = run_probe(
        &fixture,
        "missing-pager",
        Context::Terminal,
        ProbeOptions::default(),
    )
    .expect("run probe");
    assert!(
        outcome.status.success(),
        "weaver must succeed: {:?}",
        outcome.status
    );
    let terminal = outcome.terminal_text();
    assert!(
        terminal.contains(DOCUMENT_MARKER),
        "fallback must write the document directly: {terminal:?}"
    );
    assert!(
        terminal.contains(NOT_STARTED_NOTICE),
        "a configured missing pager must be reported: {terminal:?}"
    );
}

#[test]
fn missing_default_less_is_silent() {
    let fixture = Fixture::start_long().expect("start fixture");
    let path = fixture.directory().display().to_string();
    let environment = [("PATH", path.as_str())];
    let options = RunOptions {
        output: "human",
        arguments: &[],
        environment: &environment,
        unset_environment: &["PAGER"],
        rows: ROWS,
    };
    let outcome = run_command(&fixture, Context::Terminal, options).expect("run weaver");
    assert!(
        outcome.status.success(),
        "weaver must succeed: {:?}",
        outcome.status
    );
    let terminal = outcome.terminal_text();
    assert!(
        terminal.contains(DOCUMENT_MARKER),
        "fallback must write the document directly: {terminal:?}"
    );
    assert!(
        !terminal.contains(NOT_STARTED_NOTICE),
        "the implicit default pager is absent silently: {terminal:?}"
    );
}

#[test]
fn pager_exit_127_falls_back_with_a_notice() {
    let fixture = Fixture::start_long().expect("start fixture");
    fixture
        .write_executable("exit127.sh", EXIT_127_PROBE)
        .expect("write probe");
    let outcome = run_probe(
        &fixture,
        "exit127.sh",
        Context::Terminal,
        ProbeOptions::default(),
    )
    .expect("run probe");
    assert!(
        outcome.status.success(),
        "weaver must succeed: {:?}",
        outcome.status
    );
    assert_eq!(
        fixture.read_file(MARKER_FILE).expect("read marker"),
        "ran",
        "the pager program ran"
    );
    let terminal = outcome.terminal_text();
    assert!(
        terminal.contains(DOCUMENT_MARKER),
        "exit 127 must write the document directly: {terminal:?}"
    );
    assert!(
        terminal.contains(NOT_STARTED_NOTICE),
        "exit 127 must print the fallback notice: {terminal:?}"
    );
}

#[test]
fn pager_failure_does_not_write_text_again() {
    let fixture = Fixture::start_long().expect("start fixture");
    fixture
        .write_executable("exit1.sh", EXIT_1_PROBE)
        .expect("write probe");
    let outcome = run_probe(
        &fixture,
        "exit1.sh",
        Context::Terminal,
        ProbeOptions::default(),
    )
    .expect("run probe");
    assert!(
        outcome.status.success(),
        "weaver must succeed: {:?}",
        outcome.status
    );
    assert_eq!(
        fixture.read_file(MARKER_FILE).expect("read marker"),
        "ran",
        "the pager program ran"
    );
    let terminal = outcome.terminal_text();
    assert!(
        !terminal.contains(DOCUMENT_MARKER),
        "a failed pager must not cause a resend: {terminal:?}"
    );
    assert!(
        terminal.contains(FAILED_FLAG),
        "the failure notice must name --no-pager: {terminal:?}"
    );
}

#[test]
fn pager_closing_input_early_is_delivered_without_a_notice() {
    let fixture = Fixture::start_long().expect("start fixture");
    fixture
        .write_executable("early.sh", EARLY_CLOSE_PROBE)
        .expect("write probe");
    let outcome = run_probe(
        &fixture,
        "early.sh",
        Context::Terminal,
        ProbeOptions::default(),
    )
    .expect("run probe");
    assert!(
        outcome.status.success(),
        "weaver must succeed: {:?}",
        outcome.status
    );
    assert_eq!(
        fixture.read_file(MARKER_FILE).expect("read marker"),
        "ran",
        "the pager program ran"
    );
    let terminal = outcome.terminal_text();
    assert!(
        !terminal.contains(DOCUMENT_MARKER),
        "delivered output must not be repeated: {terminal:?}"
    );
    assert!(
        !terminal.contains(NOT_STARTED_NOTICE) && !terminal.contains(FAILED_FLAG),
        "closing input early is delivered without a notice: {terminal:?}"
    );
}

#[test]
fn less_gets_default_flags_when_unset_and_keeps_operator_flags() {
    let cases: [LessCase<'_>; 2] = [
        ("unset LESS", &[], "FRX"),
        ("explicit LESS", &[("LESS", "M")], "M"),
    ];
    for (label, extra, expected) in cases {
        let fixture = Fixture::start_long().expect("start fixture");
        fixture
            .write_executable("less.sh", LESS_PROBE)
            .expect("write probe");
        let options = ProbeOptions {
            environment: extra,
            ..ProbeOptions::default()
        };
        let outcome =
            run_probe(&fixture, "less.sh", Context::Terminal, options).expect("run probe");
        assert!(
            outcome.status.success(),
            "{label}: weaver must succeed: {:?}",
            outcome.status
        );
        assert_eq!(
            fixture.read_file(MARKER_FILE).expect("read marker"),
            expected,
            "{label}: LESS value passed to the pager"
        );
    }
}
