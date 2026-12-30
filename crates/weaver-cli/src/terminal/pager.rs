//! The process pager adapter.
//!
//! Spawns the selected pager process and feeds it the rendered document,
//! implementing the `Pager` port that `output::delivery::Deliverer` calls.
//!
//! [`ProcessPager`] runs the command resolved from `PAGER` without a shell,
//! feeds it the document through a pipe on standard input, and lets it inherit
//! the real standard output and error descriptors (D6). While the child runs,
//! Weaver holds conditional default handlers for the interrupt and quit
//! signals, so a terminal `^C` reaches the pager without killing Weaver and
//! the default action is restored once the child has been waited for.

use std::{
    io::Write as _,
    process::{Child, Command, ExitStatus, Stdio},
};

use mockable::Env;

use crate::{
    output::delivery::{Pager, PagerOutcome},
    presentation::pager_command::{self, PagerCommand},
};

/// Pager that starts a resolved pager program as a child process.
#[derive(Clone, Debug, Default)]
pub(crate) struct ProcessPager {
    /// The resolved pager command, or `None` when paging is disabled.
    command: Option<PagerCommand>,
    /// Whether `LESS` was already present in the process environment.
    less_is_set: bool,
}

impl ProcessPager {
    /// Builds an adapter for an already resolved command and `LESS` state.
    pub(crate) const fn new(command: Option<PagerCommand>, less_is_set: bool) -> Self {
        Self {
            command,
            less_is_set,
        }
    }

    /// Resolves the pager command and `LESS` presence once from `environment`.
    pub(crate) fn from_environment(environment: &impl Env) -> Self {
        let command = pager_command::resolve(environment.string("PAGER").as_deref());
        let less_is_set = environment.os_string("LESS").is_some();
        Self::new(command, less_is_set)
    }
}

impl Pager for ProcessPager {
    fn page(&mut self, text: &str) -> PagerOutcome {
        let Some(command) = self.command.as_ref() else {
            return PagerOutcome::NotStarted;
        };
        let Some(signal_hold) = SignalHold::acquire() else {
            return PagerOutcome::NotStarted;
        };
        let mut child = match spawn_pager(command, self.less_is_set) {
            Ok(child) => child,
            Err(error) => {
                tracing::warn!(
                    error_kind = ?error.kind(),
                    "could not start the pager; writing output directly"
                );
                drop(signal_hold);
                return PagerOutcome::NotStarted;
            }
        };
        write_document(&mut child, text);
        let outcome = match child.wait() {
            Ok(status) => classify_status(status),
            Err(error) => {
                tracing::warn!(
                    error_kind = ?error.kind(),
                    "could not wait for the pager process"
                );
                PagerOutcome::Failed
            }
        };
        drop(signal_hold);
        outcome
    }

    fn stays_silent_when_not_started(&self) -> bool {
        self.command
            .as_ref()
            .is_some_and(|command| command.is_default)
    }
}

/// Builds the pager child command with piped input and inherited descriptors.
fn pager_process(command: &PagerCommand, less_is_set: bool) -> Command {
    let mut process = Command::new(&command.program);
    process
        .args(&command.arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit());
    if !less_is_set {
        process.env("LESS", "FRX");
    }
    process
}

/// Spawns the pager configured for one invocation.
fn spawn_pager(command: &PagerCommand, less_is_set: bool) -> std::io::Result<Child> {
    pager_process(command, less_is_set).spawn()
}

/// Writes the document to the pager input, tolerating an early close.
fn write_document(child: &mut Child, text: &str) {
    if let Some(mut input) = child.stdin.take()
        && let Err(error) = input.write_all(text.as_bytes())
    {
        tracing::debug!(
            error_kind = ?error.kind(),
            "pager closed its input before reading the whole document"
        );
    }
}

/// Maps the pager's wait status to an outcome (D6).
fn classify_status(status: ExitStatus) -> PagerOutcome {
    if status.success() {
        return PagerOutcome::Delivered;
    }
    match status.code() {
        Some(126 | 127) => PagerOutcome::NotStarted,
        Some(_) => PagerOutcome::Failed,
        None => classify_signal(status),
    }
}

/// Reports whether a terminating signal still counts as delivery (D6).
#[cfg(unix)]
const fn is_delivered_signal(signal: i32) -> bool {
    matches!(signal, libc::SIGINT | libc::SIGQUIT | libc::SIGPIPE)
}

/// Treats an interrupted, quit, or broken-pipe pager as delivered.
#[cfg(unix)]
fn classify_signal(status: ExitStatus) -> PagerOutcome {
    use std::os::unix::process::ExitStatusExt as _;

    match status.signal() {
        Some(signal) if is_delivered_signal(signal) => PagerOutcome::Delivered,
        _ => PagerOutcome::Failed,
    }
}

/// Reports any other terminating signal as a failure on non-Unix platforms.
#[cfg(not(unix))]
fn classify_signal(_status: ExitStatus) -> PagerOutcome { PagerOutcome::Failed }

/// Holds conditional default handlers while the pager runs.
struct SignalHold {
    /// Flips to `true` once the pager has been waited for, restoring the
    /// default action for any later signal.
    #[cfg(unix)]
    condition: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl SignalHold {
    /// Installs conditional default handlers for interrupt and quit.
    #[cfg(unix)]
    fn acquire() -> Option<Self> {
        use std::sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        };

        let condition = Arc::new(AtomicBool::new(false));
        for signal in [
            signal_hook::consts::signal::SIGINT,
            signal_hook::consts::signal::SIGQUIT,
        ] {
            if let Err(error) =
                signal_hook::flag::register_conditional_default(signal, Arc::clone(&condition))
            {
                tracing::warn!(
                    %error,
                    signal,
                    "could not install a pager signal handler"
                );
                condition.store(true, Ordering::SeqCst);
                return None;
            }
        }
        Some(Self { condition })
    }

    /// Installs no signal handlers on non-Unix platforms.
    #[cfg(not(unix))]
    const fn acquire() -> Option<Self> { Some(Self {}) }
}

impl Drop for SignalHold {
    fn drop(&mut self) {
        #[cfg(unix)]
        self.condition
            .store(true, std::sync::atomic::Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    //! Unit tests for pager configuration, spawning, and status classification.

    use std::ffi::{OsStr, OsString};

    use super::{PagerOutcome, ProcessPager, classify_status, pager_process};
    use crate::{
        output::delivery::Pager as _,
        presentation::pager_command::{self, PagerCommand},
    };

    /// Builds an exit status with `code` on Unix.
    #[cfg(unix)]
    fn exit_code(code: i32) -> std::process::ExitStatus {
        use std::os::unix::process::ExitStatusExt as _;
        std::process::ExitStatus::from_raw(code << 8)
    }

    /// Builds a terminating-signal status on Unix.
    #[cfg(unix)]
    fn signal(signal: i32) -> std::process::ExitStatus {
        use std::os::unix::process::ExitStatusExt as _;
        std::process::ExitStatus::from_raw(signal)
    }

    #[test]
    fn from_environment_resolves_the_command_and_less_once() {
        let mut environment = mockable::MockEnv::new();
        environment.expect_string().returning(|key| match key {
            "PAGER" => Some("custom-pager -F".to_owned()),
            _ => None,
        });
        environment.expect_os_string().returning(|key| match key {
            "LESS" => Some(OsString::from("-R")),
            _ => None,
        });

        let pager = ProcessPager::from_environment(&environment);

        assert_eq!(
            pager
                .command
                .as_ref()
                .map(|command| command.program.as_str()),
            Some("custom-pager")
        );
        assert_eq!(
            pager
                .command
                .as_ref()
                .map(|command| command.arguments.clone()),
            Some(vec!["-F".to_owned()])
        );
        assert!(pager.less_is_set);
    }

    #[test]
    fn stays_silent_when_not_started_matches_the_resolved_default() {
        let default = pager_command::resolve(None).expect("unset PAGER resolves to default");
        let custom =
            pager_command::resolve(Some("custom-pager -F")).expect("custom PAGER resolves");
        assert!(pager_command::resolve(Some("cat")).is_none());
        assert!(ProcessPager::new(Some(default), false).stays_silent_when_not_started());
        assert!(!ProcessPager::new(Some(custom), false).stays_silent_when_not_started());
        assert!(!ProcessPager::new(None, false).stays_silent_when_not_started());
    }

    #[test]
    fn pager_process_uses_the_configured_program_and_less_defaults() {
        let command = PagerCommand {
            program: "custom-pager".to_owned(),
            arguments: vec!["-F".to_owned()],
            is_default: false,
        };

        let process = pager_process(&command, false);
        assert_eq!(process.get_program(), OsStr::new("custom-pager"));
        assert_eq!(
            process.get_args().collect::<Vec<_>>(),
            vec![OsStr::new("-F")]
        );
        assert!(
            process.get_envs().any(|(key, value)| {
                key == OsStr::new("LESS") && value == Some(OsStr::new("FRX"))
            })
        );

        let inherited = pager_process(&command, true);
        assert!(
            inherited
                .get_envs()
                .all(|(key, _)| key != OsStr::new("LESS")),
            "an existing LESS value must be preserved"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_configured_program_is_the_process_that_spawns() {
        let command = PagerCommand {
            program: "/bin/sh".to_owned(),
            arguments: vec!["-c".to_owned(), "exit 42".to_owned()],
            is_default: false,
        };
        let mut pager = ProcessPager::new(Some(command), true);

        assert_eq!(
            pager.page("document"),
            PagerOutcome::Failed,
            "the configured command's exit status must classify the run"
        );
    }

    #[cfg(unix)]
    #[test]
    fn success_is_delivered() {
        assert_eq!(classify_status(exit_code(0)), PagerOutcome::Delivered);
    }

    #[cfg(unix)]
    #[test]
    fn missing_program_exit_codes_are_not_started() {
        assert_eq!(classify_status(exit_code(126)), PagerOutcome::NotStarted);
        assert_eq!(classify_status(exit_code(127)), PagerOutcome::NotStarted);
    }

    #[cfg(unix)]
    #[test]
    fn other_failures_are_failed() {
        assert_eq!(classify_status(exit_code(1)), PagerOutcome::Failed);
    }

    #[cfg(unix)]
    #[test]
    fn interrupt_quit_and_broken_pipe_are_delivered() {
        for signal_number in [libc::SIGINT, libc::SIGQUIT, libc::SIGPIPE] {
            assert_eq!(
                classify_status(signal(signal_number)),
                PagerOutcome::Delivered
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn other_signals_are_failed() {
        assert_eq!(classify_status(signal(libc::SIGTERM)), PagerOutcome::Failed);
    }
}
