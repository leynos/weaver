//! Actionable guidance formatter for CLI error messages.
//!
//! Provides a unified three-part error template per roadmap 2.3.3:
//!   `error: <problem statement>`
//!
//!   `<alternatives block>`
//!
//!   Next command:
//!     `<exact command>`

use std::{
    ffi::OsStr,
    io::{self, Write},
    path::Path,
};

use crate::lifecycle::LifecycleError;

/// Guidance structure for the unified three-part error template.
#[derive(Debug, Clone)]
pub(crate) struct ActionableGuidance {
    /// The problem statement, without a leading `"error: "` prefix
    /// (e.g., `"unknown domain 'foo'"`).
    ///
    /// [`write_actionable_guidance`] prepends the `"error: "` prefix when it
    /// renders this message.
    pub(crate) problem: String,
    /// Alternative options or context (e.g., valid domains, usage info)
    pub(crate) alternatives: Vec<String>,
    /// The recommended next command to run
    pub(crate) next_command: String,
}

impl ActionableGuidance {
    /// Creates new actionable guidance.
    pub(crate) fn new(
        problem: impl Into<String>,
        alternatives: Vec<String>,
        next_command: impl Into<String>,
    ) -> Self {
        Self {
            problem: problem.into(),
            alternatives,
            next_command: next_command.into(),
        }
    }
}

/// Removes a leading `"error: "` or `"error:"` prefix from `problem`.
fn strip_error_prefix(problem: &str) -> &str {
    problem
        .strip_prefix("error: ")
        .or_else(|| problem.strip_prefix("error:"))
        .unwrap_or(problem)
}

/// Quotes `value` for a POSIX shell, escaping embedded single quotes.
fn shell_quote(value: &str) -> String {
    let escaped = value.replace('\'', "'\\''");
    format!("'{escaped}'")
}

/// Quotes `value` for PowerShell, doubling embedded single quotes.
fn powershell_quote(value: &str) -> String {
    let escaped = value.replace('\'', "''");
    format!("'{escaped}'")
}

/// Reports whether `binary` names an explicit path instead of a bare command.
///
/// Absolute paths and values carrying a parent directory bypass `PATH`
/// resolution, which determines the verification command shown to the user.
pub(crate) fn has_configured_binary_path(binary: &OsStr) -> bool {
    let path = Path::new(binary);
    path.is_absolute()
        || path
            .parent()
            .is_some_and(|parent| !parent.as_os_str().is_empty())
}

/// Extracts the file name of `binary`, falling back to the whole value.
fn launch_binary_name(binary: &OsStr) -> String {
    Path::new(binary)
        .file_name()
        .unwrap_or(binary)
        .to_string_lossy()
        .into_owned()
}

/// Returns the shell check command for a Unix environment.
fn unix_binary_check_command(binary_str: &str, configured: bool) -> String {
    if configured {
        format!(
            "test -x {} || echo {}",
            shell_quote(binary_str),
            shell_quote(&format!("{binary_str} is not executable"))
        )
    } else {
        format!(
            "command -v {} || echo {}",
            shell_quote(binary_str),
            shell_quote(&format!("{binary_str} not found in PATH"))
        )
    }
}

/// Returns the PowerShell check command for a Windows environment.
fn windows_binary_check_command(binary_str: &str, configured: bool) -> String {
    if configured {
        format!("Test-Path {}", powershell_quote(binary_str))
    } else {
        format!("Get-Command {}", powershell_quote(binary_str))
    }
}

/// Builds the shell command that verifies the daemon binary is usable.
fn launch_binary_check_command(binary: &OsStr) -> String {
    let binary_str = binary.to_string_lossy();
    let configured = has_configured_binary_path(binary);
    if cfg!(unix) {
        unix_binary_check_command(&binary_str, configured)
    } else if cfg!(windows) {
        windows_binary_check_command(&binary_str, configured)
    } else {
        format!(
            "Ensure {} is installed and runnable",
            shell_quote(&binary_str)
        )
    }
}

/// Builds the alternatives block shown when the daemon binary cannot launch.
fn launch_binary_alternatives(binary: &OsStr) -> Vec<String> {
    let binary_name = launch_binary_name(binary);
    let verify_binary = if has_configured_binary_path(binary) {
        format!("  - Verify {binary_name} exists and is executable")
    } else {
        format!("  - Verify {binary_name} is installed and in your PATH")
    };

    vec![
        "The daemon binary could not be found or executed.".to_owned(),
        String::new(),
        "Valid alternatives:".to_owned(),
        verify_binary,
        "  - Set WEAVERD_BIN to the full path to the daemon binary".to_owned(),
    ]
}

/// The platform default daemon socket shown when no health path is known.
const fn default_daemon_socket() -> &'static str {
    if cfg!(unix) {
        "$XDG_RUNTIME_DIR/weaver/weaverd.sock"
    } else {
        "127.0.0.1:9779"
    }
}

/// The command that retries daemon startup while showing its output.
const fn startup_retry_command() -> &'static str {
    if cfg!(unix) {
        "WEAVER_FOREGROUND=1 weaver daemon start"
    } else {
        "weaver daemon start"
    }
}

/// The hint explaining how to capture daemon startup output.
const fn startup_output_hint() -> &'static str {
    if cfg!(unix) {
        "  - Run with WEAVER_FOREGROUND=1 to see startup output"
    } else {
        "  - Run 'weaver daemon start' again and inspect the daemon logs"
    }
}

/// Describes where to look for the daemon's health information.
fn startup_socket_hint(path: Option<&Path>) -> String {
    path.map_or_else(
        || {
            format!(
                "  - Check whether the daemon is listening on {}",
                default_daemon_socket()
            )
        },
        |socket_path| format!("  - Check health snapshot at {}", socket_path.display()),
    )
}

/// Builds guidance for a daemon binary that could not be spawned.
fn launch_daemon_guidance(binary: &OsStr, runtime_dir: &Path) -> ActionableGuidance {
    let binary_str = binary.to_string_lossy();
    let problem = format!("failed to spawn daemon binary '{binary_str}'");
    let mut alternatives = launch_binary_alternatives(binary);
    alternatives.push(format!(
        "  - Inspect runtime artefacts under {}",
        runtime_dir.display()
    ));
    let next_command = launch_binary_check_command(binary);
    ActionableGuidance::new(problem, alternatives, next_command)
}

/// Builds the shared structure for "the daemon did not become ready" guidance.
///
/// The three readiness failures differ only in their problem statement,
/// explanation, and advice, so the template and the health-snapshot hint live
/// here rather than being repeated in each builder.
fn startup_readiness_guidance(
    problem: String,
    explanation: &str,
    advice: &str,
    health_path: &Path,
) -> ActionableGuidance {
    let alternatives = vec![
        explanation.to_owned(),
        String::new(),
        "Valid alternatives:".to_owned(),
        format!("  - {advice}"),
        startup_socket_hint(Some(health_path)),
        startup_output_hint().to_owned(),
    ];
    ActionableGuidance::new(problem, alternatives, startup_retry_command())
}

/// Builds guidance for a daemon that exited before reporting readiness.
fn startup_failed_guidance(exit_status: Option<i32>, health_path: &Path) -> ActionableGuidance {
    startup_readiness_guidance(
        format!("daemon exited before reporting ready (status: {exit_status:?})"),
        "The daemon started but failed to become ready.",
        "Check the daemon logs for errors",
        health_path,
    )
}

/// Builds guidance for a daemon that missed its readiness deadline.
fn startup_timeout_guidance(health_path: &Path) -> ActionableGuidance {
    startup_readiness_guidance(
        "timed out waiting for daemon to become ready".to_owned(),
        "The daemon did not report ready within the timeout period.",
        "Check if the daemon is stuck or slow to start",
        health_path,
    )
}

/// Builds guidance for a daemon that reported `stopping` before readiness.
fn startup_aborted_guidance(path: &Path) -> ActionableGuidance {
    startup_readiness_guidance(
        "daemon reported 'stopping' before reaching ready".to_owned(),
        "The daemon started but shut down before becoming ready.",
        "Check the health snapshot for shutdown reason",
        path,
    )
}

/// Writes actionable guidance to the given writer using the three-part template.
///
/// Every fragment is neutralized before it reaches the writer: a guidance line
/// can carry a binary path, a socket path, or a lifecycle error message, all of
/// which are foreign text.
///
/// # Errors
///
/// Returns `io::Error` if writing to the underlying stream fails.
pub(crate) fn write_actionable_guidance<W: Write>(
    writer: &mut W,
    guidance: &ActionableGuidance,
) -> io::Result<()> {
    // Part 1: Problem statement
    writeln!(writer, "error: {}", safe(&guidance.problem))?;
    writeln!(writer)?;

    // Part 2: Alternatives block
    for line in &guidance.alternatives {
        writeln!(writer, "{}", safe(line))?;
    }
    writeln!(writer)?;

    // Part 3: Next command
    writeln!(writer, "Next command:")?;
    writeln!(writer, "  {}", safe(&guidance.next_command))?;

    Ok(())
}

/// Neutralizes `text` for a human sink.
fn safe(text: &str) -> String { crate::output::text::neutralize(text).as_str().to_owned() }

/// Writes actionable guidance for bare invocation (no arguments).
pub(crate) fn write_bare_invocation_guidance<W: Write>(
    writer: &mut W,
    localizer: &dyn ortho_config::Localizer,
) -> io::Result<()> {
    use crate::localizer::bare_help;

    let msg = |entry: &(&str, &str)| localizer.message(entry.0, None, entry.1);

    let usage = msg(&bare_help::USAGE);
    let observe = msg(&bare_help::OBSERVE);
    let act = msg(&bare_help::ACT);
    let verify = msg(&bare_help::VERIFY);
    let problem = msg(&bare_help::COMMAND_DOMAIN_REQUIRED);

    let guidance = ActionableGuidance::new(
        problem,
        vec![
            usage,
            String::new(),
            msg(&bare_help::HEADER),
            format!("  {observe}"),
            format!("  {act}"),
            format!("  {verify}"),
        ],
        "weaver --help",
    );

    write_actionable_guidance(writer, &guidance)
}

/// Writes actionable guidance for lifecycle/startup errors.
///
/// Per roadmap 2.3.3, provides installation checks and `WEAVERD_BIN` guidance.
pub(crate) fn write_startup_guidance<W: Write>(
    writer: &mut W,
    error: &LifecycleError,
) -> io::Result<()> {
    let guidance = match error {
        LifecycleError::LaunchDaemon {
            binary,
            runtime_dir,
            ..
        } => launch_daemon_guidance(binary, runtime_dir),
        LifecycleError::StartupFailed {
            exit_status,
            health_path,
            ..
        } => startup_failed_guidance(*exit_status, health_path),
        LifecycleError::StartupTimeout { health_path, .. } => startup_timeout_guidance(health_path),
        LifecycleError::StartupAborted { path } => startup_aborted_guidance(path),
        other => {
            let problem = strip_error_prefix(&other.to_string()).to_owned();
            ActionableGuidance::new(
                problem,
                vec!["See error details above.".to_owned()],
                "weaver daemon status",
            )
        }
    };

    write_actionable_guidance(writer, &guidance)
}
