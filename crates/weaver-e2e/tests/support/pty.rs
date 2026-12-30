//! Pseudo-terminal harness for terminal-context end-to-end tests.
//!
//! A real terminal is the only way to prove that a control sequence, an
//! animation, or a pager appears in a terminal context and stays absent
//! elsewhere. Each standard stream is attached independently to either a pipe
//! or one pseudo-terminal pair, so a test can mix a terminal with a pipe in the
//! same invocation.
//!
//! The child starts in a new session with the pseudo-terminal as its
//! controlling terminal, making it the terminal's foreground process group so
//! a `\x03` written to the master interrupts the pager as Ctrl-C would. The
//! parent drops its slave copy before reading, so the master reaches
//! end-of-file (`EIO`) once every child holding the terminal has closed it.
//!
//! Output read from the master is normalized for `ONLCR`: the terminal turns
//! each line feed into carriage-return line feed, and tests compare lines.

use std::{
    ffi::OsString,
    io,
    os::fd::OwnedFd,
    path::Path,
    process::{Child, Command, ExitStatus},
    thread,
    time::{Duration, Instant},
};

use rustix::termios::{LocalModes, tcgetattr};

use super::pty_io::{
    attach_controlling_terminal,
    join_reader,
    kill_group,
    normalise_newlines,
    open_pair,
    read_terminal,
    spawn_reader,
    start_process_group,
    stdio_for,
    write_all,
    write_input,
};

/// How long the harness waits for a spinning child between status checks.
const POLL_INTERVAL: Duration = Duration::from_millis(5);

/// How one standard stream is attached to the child.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum StreamMode {
    /// A pipe the harness drains into its own buffer.
    Pipe,
    /// The pseudo-terminal the harness owns.
    Terminal,
}

/// Describes one child process and the streams it is attached to.
pub(crate) struct LaunchSpec<'a> {
    /// Executable path.
    pub(crate) program: &'a Path,
    /// Arguments after the program name.
    pub(crate) arguments: &'a [OsString],
    /// Environment variables; the child starts with an empty environment.
    pub(crate) environment: &'a [(OsString, OsString)],
    /// Attachment for standard input.
    pub(crate) stdin: StreamMode,
    /// Attachment for standard output.
    pub(crate) stdout: StreamMode,
    /// Attachment for standard error.
    pub(crate) stderr: StreamMode,
    /// Terminal width in columns; ignored when no stream is a terminal.
    pub(crate) columns: u16,
    /// Terminal height in rows; ignored when no stream is a terminal.
    pub(crate) rows: u16,
    /// Bytes written to standard input after spawn, then closed for EOF.
    pub(crate) input: &'a [u8],
}

impl<'a> LaunchSpec<'a> {
    /// Builds a fully piped launch at 100 columns by 30 rows with no input.
    pub(crate) const fn piped(
        program: &'a Path,
        arguments: &'a [OsString],
        environment: &'a [(OsString, OsString)],
    ) -> Self {
        Self {
            program,
            arguments,
            environment,
            stdin: StreamMode::Pipe,
            stdout: StreamMode::Pipe,
            stderr: StreamMode::Pipe,
            columns: 100,
            rows: 30,
            input: &[],
        }
    }
}

/// What one completed child produced on each attached stream.
pub(crate) struct Outcome {
    /// Exit status of the child.
    pub(crate) status: ExitStatus,
    /// Bytes read from a piped standard output; empty when it was a terminal.
    pub(crate) stdout: Vec<u8>,
    /// Bytes read from a piped standard error; empty when it was a terminal.
    pub(crate) stderr: Vec<u8>,
    /// Bytes read from the terminal master, with `ONLCR` normalized.
    pub(crate) terminal: Vec<u8>,
    /// Whether the deadline elapsed and the harness killed the process group.
    pub(crate) timed_out: bool,
}

impl Outcome {
    /// Returns the piped standard output as text.
    pub(crate) fn stdout_text(&self) -> String {
        String::from_utf8_lossy(&self.stdout).into_owned()
    }

    /// Returns the piped standard error as text.
    pub(crate) fn stderr_text(&self) -> String {
        String::from_utf8_lossy(&self.stderr).into_owned()
    }

    /// Returns the terminal output as text.
    pub(crate) fn terminal_text(&self) -> String {
        String::from_utf8_lossy(&self.terminal).into_owned()
    }
}

/// A spawned child whose streams and terminal the harness still owns.
pub(crate) struct Session {
    /// The child process.
    child: Child,
    /// Master descriptor kept for input injection and terminal inspection.
    master: Option<OwnedFd>,
    /// Local line-discipline flags before the child started.
    initial_local_modes: Option<LocalModes>,
    /// Reader for the terminal master.
    master_reader: Option<thread::JoinHandle<io::Result<Vec<u8>>>>,
    /// Reader for a piped standard output.
    stdout_reader: Option<thread::JoinHandle<io::Result<Vec<u8>>>>,
    /// Reader for a piped standard error.
    stderr_reader: Option<thread::JoinHandle<io::Result<Vec<u8>>>>,
}

impl Session {
    /// Spawns a child according to `spec`.
    ///
    /// # Errors
    ///
    /// Returns an I/O error when the terminal or child cannot be created, or an
    /// input write fails.
    pub(crate) fn spawn(spec: &LaunchSpec<'_>) -> io::Result<Self> {
        let uses_terminal = [spec.stdin, spec.stdout, spec.stderr]
            .into_iter()
            .any(|mode| mode == StreamMode::Terminal);
        let pair = if uses_terminal {
            Some(open_pair(spec.columns, spec.rows)?)
        } else {
            None
        };
        let slave = pair.as_ref().map(|opened| &opened.slave);
        let initial_local_modes = match slave {
            Some(slave_fd) => Some(tcgetattr(slave_fd)?.local_modes),
            None => None,
        };
        let stdin = stdio_for(spec.stdin, slave)?;
        let stdout = stdio_for(spec.stdout, slave)?;
        let stderr = stdio_for(spec.stderr, slave)?;

        let mut command = Command::new(spec.program);
        command
            .args(spec.arguments)
            .stdin(stdin)
            .stdout(stdout)
            .stderr(stderr)
            .env_clear();
        for (key, value) in spec.environment {
            command.env(key, value);
        }
        if let Some(slave_fd) = slave {
            attach_controlling_terminal(&mut command, slave_fd.try_clone()?);
        } else {
            start_process_group(&mut command);
        }
        let mut child = command.spawn()?;
        // The closure holding a slave copy and the pair's own slave must not
        // outlive the spawn in the parent, or the master never sees `EIO`.
        drop(command);
        let master = pair.map(|opened| opened.master);

        let master_reader = match &master {
            Some(master_fd) => {
                let reader_fd = master_fd.try_clone()?;
                Some(thread::spawn(move || read_terminal(&reader_fd)))
            }
            None => None,
        };
        let stdout_reader = child.stdout.take().map(spawn_reader);
        let stderr_reader = child.stderr.take().map(spawn_reader);

        if !spec.input.is_empty() {
            write_input(master.as_ref(), child.stdin.take(), spec.input)?;
        }
        drop(child.stdin.take());

        Ok(Self {
            child,
            master,
            initial_local_modes,
            master_reader,
            stdout_reader,
            stderr_reader,
        })
    }

    /// Waits for the child to exit, collecting every stream.
    ///
    /// When `timeout` elapses first, the child's process group is killed and
    /// the outcome reports [`Outcome::timed_out`].
    ///
    /// # Errors
    ///
    /// Returns an I/O error when waiting for the child or joining a reader
    /// fails.
    pub(crate) fn wait(&mut self, timeout: Duration) -> io::Result<Outcome> {
        let deadline = Instant::now() + timeout;
        let timed_out = loop {
            if self.child.try_wait()?.is_some() {
                break false;
            }
            if Instant::now() >= deadline {
                kill_group(&self.child);
                break true;
            }
            thread::sleep(POLL_INTERVAL);
        };
        let status = self.child.wait()?;
        let stdout = join_reader(self.stdout_reader.take())?;
        let stderr = join_reader(self.stderr_reader.take())?;
        let terminal = normalise_newlines(&join_reader(self.master_reader.take())?);
        Ok(Outcome {
            status,
            stdout,
            stderr,
            terminal,
            timed_out,
        })
    }

    /// Writes `bytes` to the terminal master as typed input.
    ///
    /// # Errors
    ///
    /// Returns an I/O error when no terminal is attached or the write fails.
    pub(crate) fn send_input(&self, bytes: &[u8]) -> io::Result<()> {
        let Some(master) = &self.master else {
            return Err(io::Error::other("no pseudo-terminal for typed input"));
        };
        write_all(master, bytes)
    }

    /// Returns the terminal local modes captured before the child started.
    pub(crate) const fn initial_local_modes(&self) -> Option<LocalModes> {
        self.initial_local_modes
    }

    /// Reads the terminal's current local modes.
    ///
    /// # Errors
    ///
    /// Returns an I/O error when querying the terminal fails.
    pub(crate) fn current_local_modes(&self) -> io::Result<Option<LocalModes>> {
        match &self.master {
            Some(master) => Ok(Some(tcgetattr(master)?.local_modes)),
            None => Ok(None),
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if let Ok(None) = self.child.try_wait() {
            kill_group(&self.child);
            let _wait_result = self.child.wait();
        }
    }
}
