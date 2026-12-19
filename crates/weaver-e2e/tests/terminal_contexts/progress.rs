//! Progress rows of Table 5.
//!
//! The daemon delays its reply past the 300-millisecond threshold, so an
//! animated terminal context must show an erase sequence and every suppressed
//! or static context must not. Each presence claim is paired with the absence
//! claims over the same payload.

use std::time::Duration;

use super::{
    pty::Outcome,
    support::{Context, Fixture, RunOptions, run_command},
};

/// How long the daemon waits before answering, comfortably past the
/// 300-millisecond progress threshold.
const DELAY: Duration = Duration::from_millis(550);

/// The English waiting message the catalogue supplies.
const WAITING_TEXT: &str = "Waiting for the daemon response...";

/// Runs the CLI against a fresh fixture that answers after `delay`.
fn run_delayed(
    delay: Duration,
    context: Context,
    options: RunOptions<'_>,
) -> std::io::Result<(Outcome, String)> {
    let fixture = Fixture::start_after(delay)?;
    let outcome = run_command(&fixture, context, options)?;
    Ok((outcome, fixture.payload.clone()))
}

#[test]
fn animated_progress_appears_on_a_terminal_and_is_erased() {
    let (outcome, _payload) =
        run_delayed(DELAY, Context::Terminal, RunOptions::default()).expect("run delayed weaver");
    assert!(
        outcome.status.success(),
        "weaver must succeed: {:?}",
        outcome.status
    );
    let terminal = outcome.terminal_text();
    assert!(
        terminal.contains(WAITING_TEXT),
        "the localized waiting text must appear on the terminal: {terminal:?}"
    );
    assert!(
        terminal.contains("\u{1b}[K"),
        "animated progress must erase before redrawing: {terminal:?}"
    );
    assert!(
        !terminal.contains("\u{1b}[?"),
        "progress must never hide the cursor: {terminal:?}"
    );
    assert!(
        terminal.contains("1 definition"),
        "the result must follow the cleared progress line: {terminal:?}"
    );
}

#[test]
fn progress_is_absent_when_standard_error_is_piped() {
    let (outcome, _payload) = run_delayed(DELAY, Context::PipedStderr, RunOptions::default())
        .expect("run delayed weaver");
    assert!(
        outcome.status.success(),
        "weaver must succeed: {:?}",
        outcome.status
    );
    assert_eq!(
        outcome.stderr_text(),
        "",
        "a piped standard error receives no progress"
    );
    let terminal = outcome.terminal_text();
    assert!(
        !terminal.contains(WAITING_TEXT),
        "progress needs a terminal on standard error: {terminal:?}"
    );
    assert!(
        !terminal.contains("\u{1b}[K"),
        "no progress erase may appear when standard error is piped: {terminal:?}"
    );
}

#[test]
fn progress_is_absent_in_json_mode() {
    let (outcome, payload) = run_delayed(
        DELAY,
        Context::TerminalStderr,
        RunOptions {
            output: "json",
            ..RunOptions::default()
        },
    )
    .expect("run delayed weaver");
    assert!(
        outcome.status.success(),
        "weaver must succeed: {:?}",
        outcome.status
    );
    assert_eq!(
        outcome.terminal_text(),
        "",
        "JSON mode shows no progress on a terminal standard error"
    );
    assert_eq!(
        outcome.stdout_text(),
        payload,
        "JSON mode forwards the daemon payload unchanged"
    );
}

#[test]
fn dumb_and_plain_terminals_show_one_static_line_without_erasing() {
    let (dumb, _dumb_payload) = run_delayed(
        DELAY,
        Context::Terminal,
        RunOptions {
            environment: &[("TERM", "dumb")],
            ..RunOptions::default()
        },
    )
    .expect("run delayed weaver");
    assert!(
        dumb.status.success(),
        "weaver must succeed: {:?}",
        dumb.status
    );
    let dumb_text = dumb.terminal_text();
    assert_eq!(
        dumb_text.matches(WAITING_TEXT).count(),
        1,
        "a dumb terminal sees one static progress line: {dumb_text:?}"
    );
    assert!(
        !dumb_text.contains('\u{1b}'),
        "static progress emits no control sequences: {dumb_text:?}"
    );

    let (plain, _plain_payload) = run_delayed(
        DELAY,
        Context::Terminal,
        RunOptions {
            arguments: &["--plain"],
            ..RunOptions::default()
        },
    )
    .expect("run delayed weaver");
    assert!(
        plain.status.success(),
        "weaver must succeed: {:?}",
        plain.status
    );
    let plain_text = plain.terminal_text();
    assert_eq!(
        plain_text.matches(WAITING_TEXT).count(),
        1,
        "plain mode sees one static progress line: {plain_text:?}"
    );
    assert!(
        !plain_text.contains('\u{1b}'),
        "plain mode and static progress emit no control sequences: {plain_text:?}"
    );
    assert!(
        plain_text.contains("1 definition") || plain_text.contains("File:"),
        "the result must still follow: {plain_text:?}"
    );
}

#[test]
fn fast_reply_shows_no_progress_on_a_terminal() {
    let (outcome, _payload) = run_delayed(Duration::ZERO, Context::Terminal, RunOptions::default())
        .expect("run delayed weaver");
    assert!(
        outcome.status.success(),
        "weaver must succeed: {:?}",
        outcome.status
    );
    let terminal = outcome.terminal_text();
    assert!(
        !terminal.contains(WAITING_TEXT),
        "a fast reply must not show progress: {terminal:?}"
    );
    assert!(
        !terminal.contains("\u{1b}[K"),
        "a fast reply must not erase a progress line: {terminal:?}"
    );
}
