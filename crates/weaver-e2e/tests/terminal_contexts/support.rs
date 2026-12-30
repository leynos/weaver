//! Shared fixture and invocation helpers for terminal-context tests.
//!
//! Builds each [`Fixture`] from a temporary source file and its `file://` URI
//! and starts the fake daemon that answers one request with the test payload.
//! `run`, `spawn_command`, and `run_command` then launch the compiled `weaver`
//! binary through the PTY harness in `pty.rs` (`Session`, `LaunchSpec`,
//! `StreamMode`) so the progress, pager, and JSON-matrix suites in this
//! directory exercise the same terminal and daemon setup.

use std::{
    ffi::OsString,
    io,
    path::{Path, PathBuf},
    time::Duration,
};

use tempfile::TempDir;

use super::{
    fake_daemon::{FakeDaemon, Reply},
    fixture_files::{fixture_exists, read_fixture, write_executable, write_nested_fixture},
    fixture_io::write_fixture_path,
    pty::{LaunchSpec, Outcome, Session, StreamMode},
    weaver_binary,
};

/// How long one CLI invocation may run before the harness kills its group.
pub(super) const RUN_TIMEOUT: Duration = Duration::from_secs(30);

/// Converts `path` to a `file://` URI, escaping characters such as `#` and `%`.
fn file_uri(path: &Path) -> io::Result<String> {
    url::Url::from_file_path(path)
        .map(|url| url.to_string())
        .map_err(|()| io::Error::new(io::ErrorKind::InvalidInput, "path has no file URI"))
}

/// One prepared fixture: a source file, its URI, and a daemon reply.
pub(super) struct Fixture {
    /// Keeps the temporary directory alive for the run.
    directory: TempDir,
    /// The `file://` URI of the fixture source, built once at setup.
    uri: String,
    /// The payload the daemon sends on standard output.
    pub(super) payload: String,
    /// Daemon serving the payload once.
    pub(super) daemon: FakeDaemon,
}

impl Fixture {
    /// Writes `source.rs` and starts a one-shot daemon with one definition.
    pub(super) fn start() -> io::Result<Self> { Self::start_after(Duration::ZERO) }

    /// Writes `source.rs` and starts a daemon answering after `delay`.
    pub(super) fn start_after(delay: Duration) -> io::Result<Self> {
        let source = "pub fn load() -> Settings {\n    Settings::default()\n}\n";
        Self::with_lines(source, &[1], delay)
    }

    /// Starts a fixture whose rendered document spans many terminal rows.
    pub(super) fn start_long() -> io::Result<Self> {
        let source = (1..=40)
            .map(|line| format!("pub const VALUE_{line}: u32 = {line};"))
            .collect::<Vec<_>>()
            .join("\n");
        Self::with_lines(&source, &[4, 8, 12, 16, 20, 24, 28, 32], Duration::ZERO)
    }

    /// Writes `source` and a payload of definitions at `lines`.
    fn with_lines(source: &str, lines: &[u32], delay: Duration) -> io::Result<Self> {
        let directory = TempDir::new()?;
        let path = write_fixture_path(&directory, "source.rs", source)?;
        let uri = file_uri(&path)?;
        let definitions: Vec<_> = lines
            .iter()
            .map(|line| {
                serde_json::json!({
                    "uri": uri,
                    "line": line,
                    "column": 1,
                })
            })
            .collect();
        let payload = serde_json::Value::Array(definitions).to_string();
        let daemon = FakeDaemon::start(vec![Reply {
            stream: "stdout",
            data: payload.clone(),
            status: 0,
        }])?;
        daemon.respond_after(delay);
        Ok(Self {
            directory,
            uri,
            payload,
            daemon,
        })
    }

    /// Returns the fixture directory path.
    pub(super) fn directory(&self) -> &Path { self.directory.path() }

    /// Returns the `tcp://` endpoint of the fixture daemon.
    pub(super) fn endpoint(&self) -> String { self.daemon.endpoint() }

    /// Returns the fixture URI.
    pub(super) fn uri(&self) -> String { self.uri.clone() }

    /// Writes a fixture file beneath the temporary directory.
    pub(super) fn write_file(&self, relative: &str, content: &str) -> io::Result<PathBuf> {
        write_nested_fixture(&self.directory, relative, content)
    }

    /// Writes an executable probe script beneath the temporary directory.
    pub(super) fn write_executable(&self, name: &str, content: &str) -> io::Result<PathBuf> {
        write_executable(&self.directory, name, content)
    }

    /// Reads a fixture file as text.
    pub(super) fn read_file(&self, relative: &str) -> io::Result<String> {
        read_fixture(&self.directory, relative)
    }

    /// Reports whether a fixture file exists.
    pub(super) fn try_exists(&self, relative: &str) -> io::Result<bool> {
        fixture_exists(&self.directory, relative)
    }
}

/// How the child's three streams are attached.
#[derive(Clone, Copy)]
pub(super) enum Context {
    /// All three streams are the pseudo-terminal.
    Terminal,
    /// All three streams are pipes.
    Piped,
    /// Standard output is a terminal while standard error is a pipe.
    PipedStderr,
    /// Standard error is a terminal while standard output is a pipe.
    TerminalStderr,
    /// Standard input is a pipe while output and error are terminals.
    PipedInput,
    /// Standard output is a pipe while input and error are terminals.
    PipedStdout,
    /// Standard error is a pipe while input and output are terminals.
    PipedError,
}

/// Options for one CLI invocation beyond its terminal context.
#[derive(Clone, Copy)]
pub(super) struct RunOptions<'a> {
    /// Value passed to `--output`.
    pub(super) output: &'a str,
    /// Extra command-line arguments after the position.
    pub(super) arguments: &'a [&'a str],
    /// Extra environment entries for the child.
    pub(super) environment: &'a [(&'a str, &'a str)],
    /// Environment keys removed from the child environment.
    pub(super) unset_environment: &'a [&'a str],
    /// Terminal height in rows.
    pub(super) rows: u16,
}

impl Default for RunOptions<'_> {
    fn default() -> Self {
        Self {
            output: "human",
            arguments: &[],
            environment: &[],
            unset_environment: &[],
            rows: 30,
        }
    }
}

/// Runs one CLI invocation with a freshly prepared short fixture.
pub(super) fn run(context: Context, options: RunOptions<'_>) -> io::Result<Outcome> {
    let fixture = Fixture::start()?;
    run_command(&fixture, context, options)
}

/// Spawns the CLI against `fixture` without waiting for it to exit.
pub(super) fn spawn_command(
    fixture: &Fixture,
    context: Context,
    options: RunOptions<'_>,
) -> io::Result<Session> {
    let binary =
        self::weaver_binary::resolve_or_build_weaver_binary_path().map_err(io::Error::other)?;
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
    environment.retain(|(key, _)| {
        options
            .unset_environment
            .iter()
            .all(|unset| key.as_os_str() != *unset)
    });
    let mut spec = LaunchSpec::piped(binary, &arguments, &environment);
    spec.columns = 100;
    spec.rows = options.rows;
    match context {
        Context::Terminal => {
            spec.stdin = StreamMode::Terminal;
            spec.stdout = StreamMode::Terminal;
            spec.stderr = StreamMode::Terminal;
        }
        Context::Piped => {}
        Context::PipedStderr => spec.stdout = StreamMode::Terminal,
        Context::TerminalStderr => spec.stderr = StreamMode::Terminal,
        Context::PipedInput => {
            spec.stdout = StreamMode::Terminal;
            spec.stderr = StreamMode::Terminal;
        }
        Context::PipedStdout => {
            spec.stdin = StreamMode::Terminal;
            spec.stderr = StreamMode::Terminal;
        }
        Context::PipedError => {
            spec.stdin = StreamMode::Terminal;
            spec.stdout = StreamMode::Terminal;
        }
    }
    Session::spawn(&spec)
}

/// Runs the CLI against `fixture` and waits for it to finish.
pub(super) fn run_command(
    fixture: &Fixture,
    context: Context,
    options: RunOptions<'_>,
) -> io::Result<Outcome> {
    let mut session = spawn_command(fixture, context, options)?;
    let outcome = session.wait(RUN_TIMEOUT)?;
    if outcome.timed_out {
        return Err(io::Error::other(
            "weaver did not finish before the deadline",
        ));
    }
    Ok(outcome)
}

/// Builds the isolated environment shared by every child.
pub(super) fn base_environment(home: &Path) -> Vec<(OsString, OsString)> {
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
