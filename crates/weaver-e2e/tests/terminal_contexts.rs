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
#[path = "support/fixture_io.rs"]
mod fixture_io;
#[path = "terminal_contexts/progress.rs"]
mod progress;
#[path = "support/pty.rs"]
mod pty;
#[path = "support/weaver_binary.rs"]
mod weaver_binary;

use std::{ffi::OsString, time::Duration};

use fake_daemon::{FakeDaemon, Reply};
use fixture_io::write_fixture_path;
use pty::{LaunchSpec, Outcome, Session, StreamMode};
use tempfile::TempDir;

/// How long one CLI invocation may run before the harness kills its group.
const RUN_TIMEOUT: Duration = Duration::from_secs(30);

/// The SGR sequences Table 4 permits.
const TABLE_4_SEQUENCES: [&str; 5] = [
    "\u{1b}[1m",
    "\u{1b}[1;36m",
    "\u{1b}[1;32m",
    "\u{1b}[33m",
    "\u{1b}[0m",
];

/// One prepared fixture: a source file, its URI, and a daemon that answers
/// with one definition at the first cell.
struct Fixture {
    /// Keeps the temporary directory alive for the run.
    directory: TempDir,
    /// The payload the daemon sends on standard output.
    payload: String,
    /// Daemon serving the payload once.
    daemon: FakeDaemon,
}

impl Fixture {
    /// Writes `source.rs` and starts the one-shot daemon.
    fn start() -> std::io::Result<Self> { Self::start_after(Duration::ZERO) }

    /// Writes `source.rs` and starts a daemon that answers after `delay`.
    fn start_after(delay: Duration) -> std::io::Result<Self> {
        let directory = TempDir::new()?;
        let path = write_fixture_path(
            &directory,
            "source.rs",
            "pub fn load() -> Settings {\n    Settings::default()\n}\n",
        )?;
        let uri = format!("file://{}", path.display());
        let payload = serde_json::json!([{"uri": uri, "line": 1, "column": 1}]).to_string();
        let daemon = FakeDaemon::start(vec![Reply {
            stream: "stdout",
            data: payload.clone(),
            status: 0,
        }])?;
        daemon.respond_after(delay);
        Ok(Self {
            directory,
            payload,
            daemon,
        })
    }

    /// Returns the fixture directory path.
    fn directory(&self) -> &std::path::Path { self.directory.path() }

    /// Returns the fixture URI.
    fn uri(&self) -> String {
        let path = self.directory.path().join("source.rs");
        format!("file://{}", path.display())
    }
}

/// How the child's three streams are attached.
#[derive(Clone, Copy)]
enum Context {
    /// All three streams are the pseudo-terminal.
    Terminal,
    /// All three streams are pipes.
    Piped,
    /// Standard output is a terminal while standard error is a pipe.
    PipedStderr,
    /// Standard error is a terminal while standard output is a pipe.
    TerminalStderr,
}

/// Options for one CLI invocation beyond its terminal context.
#[derive(Clone, Copy)]
struct RunOptions<'a> {
    /// Value passed to `--output`.
    output: &'a str,
    /// Extra command-line arguments after the position.
    arguments: &'a [&'a str],
    /// Extra environment entries for the child.
    environment: &'a [(&'a str, &'a str)],
}

impl Default for RunOptions<'_> {
    fn default() -> Self {
        Self {
            output: "human",
            arguments: &[],
            environment: &[],
        }
    }
}

/// Runs one CLI invocation with a freshly prepared fixture.
fn run(context: Context, options: RunOptions<'_>) -> std::io::Result<Outcome> {
    let fixture = Fixture::start()?;
    run_command(&fixture, context, options)
}

/// Runs the CLI against `fixture` with the requested output format.
fn run_command(
    fixture: &Fixture,
    context: Context,
    options: RunOptions<'_>,
) -> std::io::Result<Outcome> {
    let binary =
        weaver_binary::resolve_or_build_weaver_binary_path().map_err(std::io::Error::other)?;
    let endpoint = fixture.daemon.endpoint();
    let mut arguments: Vec<OsString> = vec![
        OsString::from("--daemon-socket"),
        OsString::from(endpoint),
        OsString::from("--output"),
        OsString::from(options.output),
        OsString::from("definitions"),
        OsString::from("get"),
        OsString::from("--uri"),
        OsString::from(fixture.uri()),
        OsString::from("--position"),
        OsString::from("1:1"),
    ];
    for extra in options.arguments {
        arguments.push(OsString::from(*extra));
    }
    let home = fixture.directory().to_path_buf();
    let mut environment = base_environment(&home);
    for (key, value) in options.environment {
        environment.push((OsString::from(*key), OsString::from(*value)));
    }
    let mut spec = LaunchSpec::piped(binary, &arguments, &environment);
    spec.columns = 100;
    spec.rows = 30;
    match context {
        Context::Terminal => {
            spec.stdin = StreamMode::Terminal;
            spec.stdout = StreamMode::Terminal;
            spec.stderr = StreamMode::Terminal;
        }
        Context::Piped => {}
        Context::PipedStderr => spec.stdout = StreamMode::Terminal,
        Context::TerminalStderr => spec.stderr = StreamMode::Terminal,
    }
    let mut session = Session::spawn(&spec)?;
    let outcome = session.wait(RUN_TIMEOUT)?;
    if outcome.timed_out {
        return Err(std::io::Error::other(
            "weaver did not finish before the deadline",
        ));
    }
    Ok(outcome)
}

/// Builds the isolated environment shared by every child.
fn base_environment(home: &std::path::Path) -> Vec<(OsString, OsString)> {
    let mut environment: Vec<(OsString, OsString)> = vec![
        (OsString::from("HOME"), home.as_os_str().to_owned()),
        (
            OsString::from("XDG_CONFIG_HOME"),
            home.join("xdg-config").into_os_string(),
        ),
        (
            OsString::from("XDG_CACHE_HOME"),
            home.join("xdg-cache").into_os_string(),
        ),
        (OsString::from("TERM"), OsString::from("xterm-256color")),
        (OsString::from("LANG"), OsString::from("en_GB.UTF-8")),
    ];
    environment.shrink_to_fit();
    environment
}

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

/// Asserts that `text` carries no escape byte.
fn assert_unstyled(text: &str, context: &str) {
    assert!(
        !text.contains('\u{1b}'),
        "{context}: styling must be absent in {text:?}"
    );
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
fn no_color_and_never_disable_colour_on_a_terminal() {
    let no_color = run(
        Context::Terminal,
        RunOptions {
            environment: &[("NO_COLOR", "1")],
            ..RunOptions::default()
        },
    )
    .expect("run weaver");
    assert!(
        no_color.status.success(),
        "weaver must succeed: {:?}",
        no_color.status
    );
    assert_unstyled(&no_color.terminal_text(), "PTY with NO_COLOR");

    let never = run(
        Context::Terminal,
        RunOptions {
            arguments: &["--color", "never"],
            ..RunOptions::default()
        },
    )
    .expect("run weaver");
    assert!(
        never.status.success(),
        "weaver must succeed: {:?}",
        never.status
    );
    assert_unstyled(&never.terminal_text(), "PTY with --color never");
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
fn lower_layer_always_behaves_as_auto() {
    let forced_lower = run(
        Context::Piped,
        RunOptions {
            environment: &[("WEAVER_COLOR", "always")],
            ..RunOptions::default()
        },
    )
    .expect("run weaver");
    assert!(
        forced_lower.status.success(),
        "weaver must succeed: {:?}",
        forced_lower.status
    );
    assert_unstyled(
        &forced_lower.stdout_text(),
        "piped with WEAVER_COLOR=always",
    );

    let never_lower = run(
        Context::Terminal,
        RunOptions {
            environment: &[("WEAVER_COLOR", "never")],
            ..RunOptions::default()
        },
    )
    .expect("run weaver");
    assert!(
        never_lower.status.success(),
        "weaver must succeed: {:?}",
        never_lower.status
    );
    assert_unstyled(&never_lower.terminal_text(), "PTY with WEAVER_COLOR=never");
}

#[test]
fn json_output_ignores_presentation_settings() {
    let fixture = Fixture::start().expect("start fixture");
    let binary =
        weaver_binary::resolve_or_build_weaver_binary_path().expect("resolve the weaver binary");
    let endpoint = fixture.daemon.endpoint();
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
    let environment = base_environment(fixture.directory());
    let mut spec = LaunchSpec::piped(binary, &arguments, &environment);
    spec.stdout = StreamMode::Terminal;
    spec.columns = 100;
    spec.rows = 30;
    let mut session = Session::spawn(&spec).expect("spawn weaver");
    let outcome = session.wait(RUN_TIMEOUT).expect("wait for weaver");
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
