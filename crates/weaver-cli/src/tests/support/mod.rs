//! Test support utilities for Weaver CLI behavioural coverage.
//!
//! Supplies harness types for starting fake daemons, capturing CLI output, and
//! loading fixtures so step definitions and unit tests remain focused on their
//! assertions.

mod cli_harness;
mod fake_daemon;
mod helpers;
mod lifecycle;
mod loader;

use std::{
    collections::HashMap,
    ffi::OsString,
    path::{Component, PathBuf},
    process::ExitCode,
    sync::Arc,
};

use anyhow::{Context, Result, ensure};
pub(crate) use cli_harness::{EXPECTED_SHARED_CONFIG_HELP_FLAGS, run_with_panicking_loader};
#[cfg(unix)]
pub(super) use fake_daemon::accept_unix_connection;
pub(super) use fake_daemon::{FakeDaemon, accept_tcp_connection, respond_to_request};
pub(crate) use helpers::{
    daemon_lines_for_stderr,
    daemon_lines_for_stdout,
    decode_utf8,
    default_daemon_lines,
    ensure_relative_dirs,
    read_fixture,
    world,
    write_test_file,
};
pub(super) use lifecycle::{LifecycleCall, TestLifecycle};
pub(crate) use lifecycle::{temp_paths, write_health_json, write_health_snapshot};
pub(crate) use loader::{PseudoLocalizer, StaticConfigLoader};
use tempfile::TempDir;
use url::Url;
use weaver_config::{CapabilityDirective, CapabilityOverride, Config, SocketEndpoint};

use crate::{IoStreams, TestRunnerConfig, lifecycle::LifecycleError, run_with_daemon_binary};

/// Test world holding CLI state, daemon instance, and captured output.
#[derive(Default)]
pub(super) struct TestWorld {
    pub config: Config,
    pub daemon: Option<FakeDaemon>,
    pub stdin: Vec<u8>,
    pub stdout: Vec<u8>,
    /// Controls whether stdout is treated as a terminal for output selection.
    pub stdout_is_terminal: bool,
    /// Terminal width reported when stdout is a terminal.
    pub terminal_columns: Option<u16>,
    /// Environment variables visible to the presentation layers and host facts.
    pub environment: HashMap<String, String>,
    /// Inject the pseudo-locale localizer into the run.
    pub pseudo_locale: bool,
    /// Response lines a scenario prepared for its next daemon start.
    pub pending_daemon_lines: Option<Vec<String>>,
    /// Start an idle daemon that records but never answers a connection.
    pub idle_daemon: bool,
    /// Configuration file path used when an invalid width came from a file.
    pub last_config_file: Option<String>,
    /// Keeps a scenario's configuration directory alive for its run.
    pub config_temp_dir: Option<TempDir>,
    pub stderr: Vec<u8>,
    pub exit_code: Option<ExitCode>,
    pub requests: Vec<String>,
    pub lifecycle: TestLifecycle,
    /// Optional override for daemon binary path, used instead of env var mutation.
    pub daemon_binary: Option<OsString>,
    /// Temporary directory holding the latest source fixture.
    pub temp_dir: Option<TempDir>,
    /// URI for the latest source fixture.
    pub source_uri: Option<String>,
    /// Filesystem path for the latest source fixture.
    pub source_path: Option<PathBuf>,
}

impl TestWorld {
    pub fn start_daemon(&mut self) -> Result<()> {
        self.start_daemon_with_lines(default_daemon_lines())
    }

    pub fn start_daemon_with_lines(&mut self, lines: Vec<String>) -> Result<()> {
        let daemon = FakeDaemon::spawn(lines)?;
        self.config.daemon_socket = SocketEndpoint::tcp("127.0.0.1", daemon.port());
        self.daemon = Some(daemon);
        Ok(())
    }

    pub fn configure_capability_override(&mut self) {
        self.config.capability_overrides = vec![CapabilityDirective::new(
            "python",
            "act.rename-symbol",
            CapabilityOverride::Force,
        )];
    }

    /// Configures the test to trigger auto-start behaviour that will fail.
    ///
    /// Sets up a socket endpoint that refuses connections and ensures the
    /// daemon binary lookup will fail, allowing us to observe the "Waiting for
    /// daemon start..." message before the failure error.
    pub fn configure_auto_start_failure(&mut self) {
        // Use a TCP endpoint on a high unprivileged port that's not listening.
        // Port 1 is privileged and may return PermissionDenied rather than
        // ConnectionRefused on some systems, so we use a high port instead.
        // The CLI will try to connect, fail, then attempt auto-start.
        self.config.daemon_socket = SocketEndpoint::tcp("127.0.0.1", 65535);
        // Point to a non-existent binary so spawn fails quickly.
        self.daemon_binary = Some(OsString::from("/nonexistent/weaverd"));
    }

    /// Creates a source file fixture and stores its location metadata.
    pub fn create_source_file(&mut self, filename: &str, content: &str) -> Result<()> {
        let (temp_dir, path, uri) = Self::prepare_source_location(filename)?;
        write_test_file(&path, content.as_bytes())?;
        self.store_source_location(temp_dir, path, uri);
        Ok(())
    }

    /// Stores a missing source fixture so callers can reference its URI.
    pub fn create_missing_source(&mut self, filename: &str) -> Result<()> {
        let (temp_dir, path, uri) = Self::prepare_source_location(filename)?;
        self.store_source_location(temp_dir, path, uri);
        Ok(())
    }

    fn prepare_source_location(filename: &str) -> Result<(TempDir, PathBuf, String)> {
        let candidate = PathBuf::from(filename);
        ensure!(
            !candidate.is_absolute(),
            "source filename must be relative: {filename}"
        );
        ensure!(
            !candidate
                .components()
                .any(|component| matches!(component, Component::ParentDir | Component::Prefix(_))),
            "source filename must not traverse outside the temp dir: {filename}"
        );
        let temp_dir = tempfile::tempdir()?;
        let path = temp_dir.path().join(&candidate);
        if let Some(parent) = candidate.parent() {
            ensure_relative_dirs(temp_dir.path(), parent)?;
        }
        let uri = Url::from_file_path(&path)
            .map_err(|()| anyhow::anyhow!("failed to convert path to URI"))?
            .to_string();
        Ok((temp_dir, path, uri))
    }

    fn store_source_location(&mut self, temp_dir: TempDir, path: PathBuf, uri: String) {
        self.temp_dir = Some(temp_dir);
        self.source_uri = Some(uri);
        self.source_path = Some(path);
    }

    /// Returns the most recent source URI recorded for the test world.
    pub fn source_uri(&self) -> Result<&str> {
        self.source_uri
            .as_deref()
            .context("source URI missing from test world")
    }

    pub fn run(&mut self, command: &str) -> Result<()> {
        self.stdout.clear();
        self.stderr.clear();
        self.requests.clear();
        self.ensure_daemon_started()?;
        let mut args = Self::build_args(command);
        self.append_definition_location(&mut args)?;
        let isolation = tempfile::tempdir()?;
        let presentation_env = Arc::new(self.build_presentation_env(isolation.path()));
        let loader = StaticConfigLoader::new(self.config.clone(), presentation_env);
        let daemon_binary = self.daemon_binary.as_deref();
        let mut input = std::io::Cursor::new(self.stdin.clone());
        let facts = self.host_facts();
        let mut io = IoStreams::new(&mut input, &mut self.stdout, &mut self.stderr, facts);
        let pseudo = PseudoLocalizer;
        // The default localizer is the embedded en-US catalogue, as in the
        // binary: `NoOpLocalizer` returns the raw fallback text, whose Fluent
        // placeholders (`{$count}`) are not interpolated.
        let english = if self.pseudo_locale {
            None
        } else {
            Some(
                crate::localizer::try_build_localizer().expect("the embedded catalogue must parse"),
            )
        };
        let localizer: &dyn ortho_config::Localizer = if self.pseudo_locale {
            &pseudo
        } else {
            english
                .as_ref()
                .map_or(&ortho_config::NoOpLocalizer, |built| {
                    built as &dyn ortho_config::Localizer
                })
        };
        let mut pager = crate::output::delivery::NoPager;
        let exit = run_with_daemon_binary(
            args,
            &mut io,
            TestRunnerConfig {
                loader: &loader,
                daemon_binary,
                pager: &mut pager,
                localizer,
            },
            |invocation, context, output| self.lifecycle.handle(&invocation, context, output),
        );
        self.exit_code = Some(exit);
        if let Some(daemon) = self.daemon.as_mut() {
            self.requests = daemon.take_requests()?;
        }
        self.daemon = None;
        Ok(())
    }

    /// Starts the prepared or idle daemon for a `When` step when none is running.
    fn ensure_daemon_started(&mut self) -> Result<()> {
        if self.daemon.is_some() {
            return Ok(());
        }
        if self.idle_daemon {
            let daemon = FakeDaemon::spawn_idle()?;
            self.config.daemon_socket = SocketEndpoint::tcp("127.0.0.1", daemon.port());
            self.daemon = Some(daemon);
        } else if let Some(lines) = self.pending_daemon_lines.clone() {
            self.start_daemon_with_lines(lines)?;
        }
        Ok(())
    }

    /// Builds the isolated environment presentation layers read from.
    fn build_presentation_env(&self, isolation: &std::path::Path) -> ortho_config::MapEnv {
        let mut environment = ortho_config::MapEnv::new()
            .with_current_dir(isolation)
            .with_var("HOME", isolation)
            .with_var("XDG_CONFIG_HOME", isolation.join("xdg-config"));
        for (key, value) in &self.environment {
            environment = environment.with_var(key, value);
        }
        environment
    }

    pub fn set_stdin(&mut self, data: &str) { self.stdin = data.as_bytes().to_vec(); }

    /// Builds the host facts the CLI would probe for this test world.
    fn host_facts(&self) -> crate::HostFacts {
        struct Probe {
            is_tty: bool,
            columns: u16,
        }
        impl crate::StreamProbe for Probe {
            fn is_terminal(&self, stream: crate::StandardStream) -> bool {
                self.is_tty && stream == crate::StandardStream::Output
            }
            fn size(&self, stream: crate::StandardStream) -> Option<(u16, u16)> {
                (self.is_tty && stream == crate::StandardStream::Output)
                    .then_some((self.columns, 24))
            }
        }
        let mut values: HashMap<String, String> = HashMap::new();
        if self.stdout_is_terminal {
            values.insert(String::from("TERM"), String::from("xterm-256color"));
            values.insert(String::from("LANG"), String::from("en_GB.UTF-8"));
        }
        for (key, value) in &self.environment {
            values.insert(key.clone(), value.clone());
        }
        let mut environment = mockable::MockEnv::new();
        environment
            .expect_string()
            .returning(move |key| values.get(key).cloned());
        crate::HostFacts::probe(
            &environment,
            &Probe {
                is_tty: self.stdout_is_terminal,
                columns: self.terminal_columns.unwrap_or(80),
            },
        )
    }

    /// Appends the prepared definition location to a `definitions get`
    /// command that omits it.
    fn append_definition_location(&self, args: &mut Vec<OsString>) -> Result<()> {
        let tokens: Vec<String> = args
            .iter()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        let has_token = |wanted: &str| tokens.iter().any(|token| token == wanted);
        let is_definitions_get = has_token("definitions") && has_token("get");
        if !is_definitions_get || has_token("--uri") {
            return Ok(());
        }
        let uri = self.source_uri()?.to_owned();
        args.push(OsString::from("--uri"));
        args.push(OsString::from(uri));
        if !has_token("--position") {
            args.push(OsString::from("--position"));
            args.push(OsString::from("2:5"));
        }
        Ok(())
    }

    fn build_args(command: &str) -> Vec<OsString> {
        let mut args = vec![OsString::from("weaver")];
        let trimmed = command.trim();
        if !trimmed.is_empty() {
            args.extend(
                trimmed
                    .split_whitespace()
                    .map(|token| OsString::from(token.trim_matches('"'))),
            );
        }
        args
    }

    pub fn stdout_text(&self) -> Result<String> { decode_utf8(self.stdout.clone(), "stdout") }

    pub fn stderr_text(&self) -> Result<String> { decode_utf8(self.stderr.clone(), "stderr") }

    pub fn assert_exit_code(&self, expected: u8) -> Result<()> {
        let exit = self.exit_code.context("exit code recorded")?;
        ensure!(
            exit == ExitCode::from(expected),
            "expected exit code {expected}, got {exit:?}"
        );
        Ok(())
    }

    pub fn assert_failure(&self) -> Result<()> {
        let exit = self.exit_code.context("exit code recorded")?;
        ensure!(
            exit == ExitCode::FAILURE,
            "expected failure exit code, got {exit:?}"
        );
        Ok(())
    }

    pub fn assert_golden_request(&self, fixture: &str) -> Result<()> {
        ensure!(
            self.requests.len() == 1,
            "expected single request but found {}",
            self.requests.len()
        );
        let expected = read_fixture(fixture)?;
        let actual = self.requests.first().context("request missing")?;
        ensure!(
            actual == &expected,
            "request mismatch: expected {expected:?}, got {actual:?}"
        );
        Ok(())
    }

    pub fn assert_capabilities_output(&self, fixture: &str) -> Result<()> {
        let expected = read_fixture(fixture)?;
        let stdout = self.stdout_text()?;
        ensure!(
            stdout == expected,
            "capabilities output mismatch: expected {expected:?}, got {stdout:?}"
        );
        Ok(())
    }

    pub fn lifecycle_calls(&self) -> Vec<LifecycleCall> { self.lifecycle.record() }

    pub fn lifecycle_enqueue_success(&self) { self.lifecycle.enqueue(Ok(ExitCode::SUCCESS)); }

    pub fn lifecycle_enqueue_error(&self, error: LifecycleError) {
        self.lifecycle.enqueue(Err(error));
    }

    pub fn assert_no_daemon_requests(&self) -> Result<()> {
        ensure!(
            self.requests.is_empty(),
            "expected no daemon requests but found {:?}",
            self.requests
        );
        Ok(())
    }
}
