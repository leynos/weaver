//! Lifecycle command types and output abstractions.
//!
//! Defines the payloads and IO wrappers shared across lifecycle commands so the
//! controller can remain agnostic of concrete writers.

use std::{
    ffi::{OsStr, OsString},
    fmt,
    io::Write,
};

use weaver_config::Config;

use super::LifecycleError;
use crate::DaemonAction;

/// Supported lifecycle commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LifecycleCommand {
    /// Start the daemon and wait for it to report readiness.
    Start,
    /// Stop a running daemon.
    Stop,
    /// Report the daemon's current status.
    Status,
}

impl fmt::Display for LifecycleCommand {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Start => formatter.write_str("start"),
            Self::Stop => formatter.write_str("stop"),
            Self::Status => formatter.write_str("status"),
        }
    }
}

/// Invocation payload forwarded from the CLI runtime.
#[derive(Debug, Clone)]
pub struct LifecycleInvocation {
    /// The lifecycle command requested by the operator.
    pub command: LifecycleCommand,
    /// Trailing arguments supplied after the command.
    pub arguments: Vec<String>,
}

/// Shared configuration context available to lifecycle handlers.
#[derive(Debug, Clone, Copy)]
pub struct LifecycleContext<'a> {
    /// The resolved daemon configuration for this invocation.
    pub config: &'a Config,
    /// Raw configuration arguments forwarded when spawning the daemon.
    pub config_arguments: &'a [OsString],
    /// Optional override for the daemon binary path, primarily for testing.
    ///
    /// When `None`, the daemon binary is resolved from the `WEAVERD_BIN`
    /// environment variable or defaults to `"weaverd"`.
    pub daemon_binary: Option<&'a OsStr>,
}

/// Output handle abstracting over stdout/stderr writers.
pub struct LifecycleOutput<W: Write, E: Write> {
    /// Writer receiving lifecycle command output.
    pub stdout: W,
    /// Writer receiving lifecycle diagnostics and guidance.
    pub stderr: E,
}

impl<W: Write, E: Write> LifecycleOutput<W, E> {
    /// Bundles the output writers used by lifecycle handlers.
    pub const fn new(stdout: W, stderr: E) -> Self { Self { stdout, stderr } }

    /// Writes one formatted, terminal-safe line to standard output.
    ///
    /// Every formatted argument is foreign text and is neutralized before it
    /// reaches the terminal; line feeds split lines as in the renderer.
    ///
    /// # Errors
    ///
    /// Returns [`LifecycleError::Io`] when the write or flush fails.
    pub fn stdout_line(&mut self, args: fmt::Arguments<'_>) -> Result<(), LifecycleError> {
        write_safe_line(&mut self.stdout, &format!("{args}"))
    }

    /// Writes one formatted, terminal-safe line to standard error.
    ///
    /// # Errors
    ///
    /// Returns [`LifecycleError::Io`] when the write or flush fails.
    pub fn stderr_line(&mut self, args: fmt::Arguments<'_>) -> Result<(), LifecycleError> {
        write_safe_line(&mut self.stderr, &format!("{args}"))
    }
}

/// Writes one neutralized line to `stream`, preserving embedded line breaks.
fn write_safe_line<W: Write>(stream: &mut W, rendered: &str) -> Result<(), LifecycleError> {
    let mut payload = String::with_capacity(rendered.len() + 1);
    for (index, line) in crate::output::text::neutralize_lines(rendered)
        .iter()
        .enumerate()
    {
        if index > 0 {
            payload.push('\n');
        }
        payload.push_str(line.as_str());
    }
    payload.push('\n');
    stream
        .write_all(payload.as_bytes())
        .map_err(LifecycleError::Io)?;
    stream.flush().map_err(LifecycleError::Io)
}

impl From<DaemonAction> for LifecycleCommand {
    fn from(action: DaemonAction) -> Self {
        match action {
            DaemonAction::Start => Self::Start,
            DaemonAction::Stop => Self::Stop,
            DaemonAction::Status => Self::Status,
        }
    }
}

#[cfg(test)]
mod tests {
    //! Unit tests for lifecycle output neutralization.

    use super::*;

    #[test]
    fn lifecycle_output_neutralizes_foreign_arguments() {
        let mut output = LifecycleOutput::new(Vec::new(), Vec::new());
        output
            .stdout_line(format_args!("pid path {}", "a\u{1b}[31m"))
            .expect("write stdout line");
        output
            .stderr_line(format_args!("path {}", "b\r\nc"))
            .expect("write stderr line");

        assert_eq!(
            String::from_utf8(output.stdout).expect("stdout is UTF-8"),
            "pid path a<U+001B>[31m\n"
        );
        assert_eq!(
            String::from_utf8(output.stderr).expect("stderr is UTF-8"),
            "path b\nc\n"
        );
    }
}
