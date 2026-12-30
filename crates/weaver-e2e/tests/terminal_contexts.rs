#![cfg(unix)]
//! Paired terminal-context tests for the human renderer.
//!
//! Every presence claim has an absence claim over the same input, so a test
//! suite that silently stopped reaching a terminal could not pass by omission:
//! a terminal context must show colour while the piped, `NO_COLOR`, or
//! `--color never` context must not. The compiled `weaver` binary runs against
//! a scripted one-shot daemon, with each standard stream attached
//! independently to a real pseudo-terminal (PTY) or a pipe.

#[path = "support/fake_daemon.rs"]
mod fake_daemon;
#[path = "terminal_contexts/fixture_files.rs"]
mod fixture_files;
#[path = "support/fixture_io.rs"]
mod fixture_io;
#[path = "terminal_contexts/json_matrix.rs"]
mod json_matrix;
#[path = "terminal_contexts/pager/mod.rs"]
mod pager;
#[path = "terminal_contexts/progress.rs"]
mod progress;
#[path = "support/pty.rs"]
mod pty;
#[path = "support/pty_io.rs"]
mod pty_io;
#[path = "terminal_contexts/support.rs"]
mod support;
#[path = "support/weaver_binary.rs"]
mod weaver_binary;

use std::ffi::OsString;

use pty::{LaunchSpec, Session, StreamMode};
use support::{Context, Fixture, RunOptions, run};
use weaver_binary::resolve_or_build_weaver_binary_path;

/// The SGR sequences Table 4 permits.
const TABLE_4_SEQUENCES: [&str; 5] = [
    "\u{1b}[1m",
    "\u{1b}[1;36m",
    "\u{1b}[1;32m",
    "\u{1b}[33m",
    "\u{1b}[0m",
];

/// Asserts that `text` carries at least one Table 4 sequence and no other
/// escape sequence.
fn assert_styled(text: &str, context: &str) {
    assert!(
        text.contains('\u{1b}'),
        "{context}: expected a colour sequence in {text:?}"
    );
    let mut remainder = text;
    while let Some(index) = remainder.find('\u{1b}') {
        let tail = remainder.get(index..).unwrap_or_default();
        let Some(sequence) = TABLE_4_SEQUENCES
            .iter()
            .find(|sequence| tail.starts_with(**sequence))
        else {
            panic!("{context}: unexpected escape sequence in {tail:?}");
        };
        remainder = tail.get(sequence.len()..).unwrap_or_default();
    }
}

/// Reports whether `text` carries no escape byte.
fn unstyled_verdict(text: &str, context: &str) -> Result<(), String> {
    if text.contains('\u{1b}') {
        Err(format!("{context}: styling must be absent in {text:?}"))
    } else {
        Ok(())
    }
}

/// Asserts that `text` carries no escape byte.
fn assert_unstyled(text: &str, context: &str) {
    if let Err(message) = unstyled_verdict(text, context) {
        panic!("{message}");
    }
}

/// Runs one invocation and asserts its visible output is unstyled.
fn assert_unstyled_run(
    context: Context,
    options: RunOptions<'_>,
    label: &str,
) -> Result<(), String> {
    let outcome = run(context, options).map_err(|error| format!("{label}: {error}"))?;
    let status = &outcome.status;
    if !status.success() {
        return Err(format!("{label}: weaver must succeed: {status:?}"));
    }
    let text = match context {
        Context::Terminal => outcome.terminal_text(),
        _ => outcome.stdout_text(),
    };
    unstyled_verdict(&text, label)
}

#[test]
fn colour_follows_the_output_terminal() {
    let outcome = run(Context::Terminal, RunOptions::default()).expect("run weaver");
    assert!(
        outcome.status.success(),
        "weaver must succeed: {:?}",
        outcome.status
    );
    let terminal = outcome.terminal_text();
    assert_styled(&terminal, "PTY terminal output");
    assert!(
        terminal.contains("1 definition"),
        "terminal output must show the summary: {terminal:?}"
    );
}

#[test]
fn colour_is_forced_on_piped_output_only_with_color_always() {
    let forced = run(
        Context::Piped,
        RunOptions {
            arguments: &["--color", "always"],
            ..RunOptions::default()
        },
    )
    .expect("run weaver");
    assert!(
        forced.status.success(),
        "weaver must succeed: {:?}",
        forced.status
    );
    assert_styled(&forced.stdout_text(), "piped --color always stdout");

    let unforced = run(Context::Piped, RunOptions::default()).expect("run weaver");
    assert!(
        unforced.status.success(),
        "weaver must succeed: {:?}",
        unforced.status
    );
    assert_unstyled(&unforced.stdout_text(), "piped stdout");
}

#[test]
fn no_color_never_and_lower_layer_settings_cannot_force_colour() {
    let terminal_disablers = [
        (
            Context::Terminal,
            RunOptions {
                environment: &[("NO_COLOR", "1")],
                ..RunOptions::default()
            },
            "PTY with NO_COLOR",
        ),
        (
            Context::Terminal,
            RunOptions {
                arguments: &["--color", "never"],
                ..RunOptions::default()
            },
            "PTY with --color never",
        ),
    ];
    for (context, options, label) in terminal_disablers {
        assert_unstyled_run(context, options, label).expect("run weaver");
    }

    let lower_layer_settings = [
        (
            Context::Piped,
            RunOptions {
                environment: &[("WEAVER_COLOR", "always")],
                ..RunOptions::default()
            },
            "piped with WEAVER_COLOR=always",
        ),
        (
            Context::Terminal,
            RunOptions {
                environment: &[("WEAVER_COLOR", "never")],
                ..RunOptions::default()
            },
            "PTY with WEAVER_COLOR=never",
        ),
    ];
    for (context, options, label) in lower_layer_settings {
        assert_unstyled_run(context, options, label).expect("run weaver");
    }
}

#[test]
fn plain_removes_colour_even_when_forced() {
    let outcome = run(
        Context::Terminal,
        RunOptions {
            arguments: &["--plain", "--color", "always"],
            ..RunOptions::default()
        },
    )
    .expect("run weaver");
    assert!(
        outcome.status.success(),
        "weaver must succeed: {:?}",
        outcome.status
    );
    assert_unstyled(&outcome.terminal_text(), "PTY with --plain --color always");
}

#[test]
fn json_output_ignores_presentation_settings() {
    let fixture = Fixture::start().expect("start fixture");
    let binary = resolve_or_build_weaver_binary_path().expect("resolve the weaver binary");
    let endpoint = fixture.endpoint();
    let uri = fixture.uri();
    let arguments: Vec<OsString> = [
        "--daemon-socket",
        endpoint.as_str(),
        "--output",
        "json",
        "definitions",
        "get",
        "--uri",
        uri.as_str(),
        "--position",
        "1:1",
        "--plain",
        "--color",
        "always",
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    let environment = support::base_environment(fixture.directory());
    let mut spec = LaunchSpec::piped(binary, &arguments, &environment);
    spec.stdout = StreamMode::Terminal;
    spec.columns = 100;
    spec.rows = 30;
    let mut session = Session::spawn(&spec).expect("spawn weaver");
    let outcome = session.wait(support::RUN_TIMEOUT).expect("wait for weaver");
    assert!(
        !outcome.timed_out,
        "weaver did not finish before the deadline"
    );
    assert!(
        outcome.status.success(),
        "weaver must succeed: {:?}",
        outcome.status
    );
    assert_eq!(
        outcome.terminal_text(),
        fixture.payload,
        "JSON output must forward the daemon payload unchanged"
    );
}
