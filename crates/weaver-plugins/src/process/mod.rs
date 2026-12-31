//! Process-based plugin execution using the Weaver sandbox.
//!
//! [`SandboxExecutor`] implements the [`PluginExecutor`] trait by spawning a
//! sandboxed child process, writing the request to stdin as a single JSONL
//! line, reading the response from stdout, and enforcing a timeout. This
//! module is the primary integration point with the `weaver-sandbox` crate.

use std::{
    io::{self, Read, Write},
    process::ExitStatus,
    sync::Arc,
    time::{Duration, Instant},
};

use tracing::{debug, warn};
use weaver_sandbox::{SandboxProfile, process::Stdio};

use crate::{
    error::PluginError,
    manifest::PluginManifest,
    protocol::{PluginRequest, PluginResponse},
    runner::PluginExecutor,
};

mod diagnostics;
mod pipes;
mod progress;

use pipes::Pipes;

use crate::protocol::codec::encode_request;

/// Tracing target for plugin process operations.
const PLUGIN_TARGET: &str = "weaver_plugins::process";

/// Executes plugins by spawning sandboxed child processes.
///
/// The executor builds a [`SandboxProfile`] from the manifest, spawns the
/// plugin command with stdin and stdout piped, writes the JSONL request,
/// reads the JSONL response, and waits for exit with a timeout.
///
/// # Example
///
/// ```rust,no_run
/// use std::path::PathBuf;
///
/// use weaver_plugins::{
///     PluginKind,
///     PluginManifest,
///     PluginMetadata,
///     PluginRequest,
///     process::SandboxExecutor,
///     runner::PluginExecutor,
/// };
///
/// let executor = SandboxExecutor;
/// let meta = PluginMetadata::new("example", "0.1.0", PluginKind::Actuator);
/// let manifest = PluginManifest::new(
///     meta,
///     vec!["python".into()],
///     PathBuf::from("/usr/bin/example-plugin"),
/// );
/// let request = PluginRequest::new("rename", vec![]);
/// // let response = executor.execute(&manifest, &request);
/// ```
pub struct SandboxExecutor;

impl PluginExecutor for SandboxExecutor {
    fn execute(
        &self,
        manifest: &PluginManifest,
        request: &PluginRequest,
    ) -> Result<PluginResponse, PluginError> {
        execute_in_sandbox(manifest, request)
    }
}

/// Builds the sandbox profile for a plugin.
fn build_profile(manifest: &PluginManifest) -> SandboxProfile {
    SandboxProfile::new().allow_executable(manifest.executable())
}

/// Spawns the plugin process, writes the request, reads the response.
#[tracing::instrument(skip_all, fields(plugin = manifest.name()))]
fn execute_in_sandbox(
    manifest: &PluginManifest,
    request: &PluginRequest,
) -> Result<PluginResponse, PluginError> {
    let name = manifest.name();
    let profile = build_profile(manifest);
    let sandbox = weaver_sandbox::Sandbox::new(profile);

    let mut command = weaver_sandbox::SandboxCommand::new(manifest.executable());
    command.args(manifest.args());
    command.stdin(Stdio::piped());
    command.stdout(Stdio::piped());
    command.stderr(Stdio::piped());

    debug!(
        target: PLUGIN_TARGET,
        plugin = name,
        executable = %manifest.executable().display(),
        "spawning plugin process"
    );

    let bytes = encode_request(name, request)?;
    let owner = Invocation {
        name,
        start: Instant::now(),
        timeout: Duration::from_secs(manifest.timeout_secs()),
    };
    let mut child = sandbox.spawn(command).map_err(|err| PluginError::Sandbox {
        name: name.to_owned(),
        message: err.to_string(),
    })?;

    let pipes = Pipes {
        stdin: child.stdin.take(),
        stdout: child.stdout.take(),
        stderr: child.stderr.take(),
    };
    owner.run(&mut child, pipes, &bytes)
}

/// Clock shared by the child owner and scoped workers.
struct Invocation<'a> {
    /// Plugin identifier for failures.
    name: &'a str,
    /// Monotonic origin avoids overflowing Instant for very large timeouts.
    start: Instant,
    /// Total budget, never restarted at a pipe boundary.
    timeout: Duration,
}

impl Invocation<'_> {
    /// Report a failure without moving a pipe handle into the diagnostic.
    fn io(&self, source: io::Error) -> PluginError {
        PluginError::Io {
            name: self.name.to_owned(),
            source: Arc::new(source),
        }
    }

    /// Keep termination details separate until cleanup completes.
    fn timeout(&self, phase: &str) -> PluginError {
        warn!(target: PLUGIN_TARGET, plugin = self.name, phase, timeout_secs = self.timeout.as_secs(), elapsed_ms = self.start.elapsed().as_millis(), "plugin deadline expired");
        PluginError::Timeout {
            name: self.name.to_owned(),
            timeout_secs: self.timeout.as_secs(),
            message: format!(
                "phase {phase}, elapsed {} ms",
                self.start.elapsed().as_millis()
            ),
        }
    }

    /// Every blocking receive and sleep uses the same absolute budget.
    fn remaining(&self, phase: &str) -> Result<Duration, PluginError> {
        let left = self.timeout.saturating_sub(self.start.elapsed());
        if left.is_zero() {
            Err(self.timeout(phase))
        } else {
            Ok(left)
        }
    }

    /// Cancellation must precede the scope's implicit joins to release blocked pipes.
    fn run(
        &self,
        child: &mut impl ChildControl,
        pipes: Pipes<impl Write + Send, impl Read + Send, impl Read + Send>,
        request: &[u8],
    ) -> Result<PluginResponse, PluginError> {
        std::thread::scope(|scope| {
            let result = self
                .remaining("exchange")
                .and_then(|_| self.exchange(scope, pipes, request))
                .and_then(|response| self.wait(child).map(|status| (response, status)));
            let (response, status) = result.map_err(|mut error| {
                self.record_cleanup(&mut error, terminate(child));
                error
            })?;
            handle_exited(self.name, status)?;
            Ok(response)
        })
    }

    /// Annotate timeouts and keep other errors intact.
    fn record_cleanup(&self, error: &mut PluginError, outcome: String) {
        metrics::describe_counter!(
            "weaver_plugin_cleanup_failures_total",
            "Plugin cleanup failures"
        );
        if outcome.starts_with("failed") {
            metrics::counter!("weaver_plugin_cleanup_failures_total").increment(1);
        }
        if let PluginError::Timeout { message, .. } = error {
            metrics::describe_counter!(
                "weaver_plugin_timeouts_total",
                "Plugin invocations exceeding their deadline"
            );
            metrics::counter!("weaver_plugin_timeouts_total").increment(1);
            message.push_str("; ");
            message.push_str(&outcome);
        }
        warn!(target: PLUGIN_TARGET, plugin = self.name, %outcome, "plugin cleanup");
    }

    /// Poll only after pipe completion so a reaped PID is never killed on a pipe error.
    fn wait(&self, child: &mut impl ChildControl) -> Result<ExitStatus, PluginError> {
        loop {
            let left = self.remaining("exit")?;
            if let Some(status) = child.poll().map_err(|e| self.io(e))? {
                return Ok(status);
            }
            std::thread::sleep(left.min(Duration::from_millis(10)));
        }
    }
}

/// Keep Birdcage ownership in production while exercising real child pipes in tests.
trait ChildControl {
    /// Request termination.
    fn stop(&mut self) -> io::Result<()>;
    /// Collect a terminated child.
    fn reap(&mut self) -> io::Result<ExitStatus>;
    /// Collect an already exited child without blocking.
    fn poll(&mut self) -> io::Result<Option<ExitStatus>>;
}

impl ChildControl for weaver_sandbox::SandboxChild {
    fn stop(&mut self) -> io::Result<()> { self.kill() }
    fn reap(&mut self) -> io::Result<ExitStatus> { self.wait() }
    fn poll(&mut self) -> io::Result<Option<ExitStatus>> { self.try_wait() }
}

/// Handles a child process that has exited.
fn handle_exited(name: &str, status: std::process::ExitStatus) -> Result<(), PluginError> {
    debug!(
        target: PLUGIN_TARGET,
        plugin = name,
        ?status,
        "plugin process exited"
    );
    if status.success() {
        return Ok(());
    }
    Err(PluginError::NonZeroExit {
        name: name.to_owned(),
        status: status.code().unwrap_or(-1),
    })
}

/// Record cleanup separately so a second failure cannot mask the primary error.
fn terminate(child: &mut impl ChildControl) -> String {
    match child.stop() {
        Ok(()) => describe_wait(child.reap()),
        Err(error) => describe_failed_kill(&error, child.poll()),
    }
}

/// Describes the exit status observed after a timed-out child was killed.
fn describe_wait(result: std::io::Result<std::process::ExitStatus>) -> String {
    match result {
        Ok(status) => format!("terminated timed-out process with status {status}"),
        Err(error) => format!("failed to wait for timed-out process after kill: {error}"),
    }
}

/// Describes why a timed-out child survived the kill, using a fresh poll.
fn describe_failed_kill(
    error: &std::io::Error,
    poll: std::io::Result<Option<std::process::ExitStatus>>,
) -> String {
    match poll {
        Ok(Some(status)) => format!(
            "failed to kill timed-out process: {error}; process had already exited with status \
             {status}"
        ),
        Ok(None) => format!("failed to kill timed-out process: {error}; process is still running"),
        Err(wait_error) => format!(
            "failed to kill timed-out process: {error}; additionally failed to poll timed-out \
             process: {wait_error}"
        ),
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod diagnostics_trace_tests;
