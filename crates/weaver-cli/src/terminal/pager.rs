//! The process pager adapter.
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

use mockable::Env as _;

use crate::{
    output::delivery::{Pager, PagerOutcome},
    presentation::pager_command::{self, PagerCommand},
};

/// Pager that starts the configured program as a child process.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ProcessPager;

impl Pager for ProcessPager {
    fn page(&mut self, text: &str) -> PagerOutcome {
        let raw_pager = mockable::DefaultEnv.string("PAGER");
        let Some(command) = pager_command::resolve(raw_pager.as_deref()) else {
            return PagerOutcome::NotStarted;
        };
        let Some(signal_hold) = SignalHold::acquire() else {
            return PagerOutcome::NotStarted;
        };
        let mut child = match spawn_pager(&command) {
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
        let raw_pager = mockable::DefaultEnv.string("PAGER");
        pager_command::resolve(raw_pager.as_deref()).is_some_and(|command| command.is_default)
    }
}

/// Spawns the pager with piped input and inherited output descriptors.
fn spawn_pager(command: &PagerCommand) -> std::io::Result<Child> {
    let mut process = Command::new(&command.program);
    process
        .args(&command.arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit());
    if mockable::DefaultEnv.os_string("LESS").is_none() {
        process.env("LESS", "FRX");
    }
    process.spawn()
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
    //! Unit tests for pager status classification.

    use super::{PagerOutcome, classify_status};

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
