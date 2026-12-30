//! Progress rows of Table 5 for the human renderer.
//!
//! The daemon delays its reply past the 300-millisecond threshold, so an
//! animated terminal context must show an erase sequence and every suppressed
//! or static context must not. Each presence claim is paired with the absence
//! claims over the same payload. Cases run through the shared `terminal_contexts`
//! PTY and fake-daemon harness in `support.rs`.

use std::time::Duration;

use rstest::rstest;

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

/// One context that must show a single static progress line.
#[derive(Clone, Copy)]
enum StaticContext {
    /// `TERM=dumb` disables animation.
    DumbTerminal,
    /// `--plain` selects a static line and disables decoration.
    Plain,
}

impl StaticContext {
    /// Returns the run options selecting this context.
    fn options(self) -> RunOptions<'static> {
        match self {
            Self::DumbTerminal => RunOptions {
                environment: &[("TERM", "dumb")],
                ..RunOptions::default()
            },
            Self::Plain => RunOptions {
                arguments: &["--plain"],
                ..RunOptions::default()
            },
        }
    }

    /// Returns the case name used in failure messages.
    const fn name(self) -> &'static str {
        match self {
            Self::DumbTerminal => "dumb terminal",
            Self::Plain => "plain mode",
        }
    }
}

#[rstest]
#[case::dumb_terminal(StaticContext::DumbTerminal)]
#[case::plain_mode(StaticContext::Plain)]
fn static_contexts_show_one_line_without_erasing(#[case] context: StaticContext) {
    let name = context.name();
    let (outcome, _payload) =
        run_delayed(DELAY, Context::Terminal, context.options()).expect("run delayed weaver");
    assert!(
        outcome.status.success(),
        "{name}: weaver must succeed: {:?}",
        outcome.status
    );
    let text = outcome.terminal_text();
    assert_eq!(
        text.matches(WAITING_TEXT).count(),
        1,
        "{name}: one static progress line: {text:?}"
    );
    assert!(
        !text.contains('\u{1b}'),
        "{name}: static progress emits no control sequences: {text:?}"
    );
    assert!(
        text.contains("1 definition") || text.contains("File:"),
        "{name}: the result must still follow: {text:?}"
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
