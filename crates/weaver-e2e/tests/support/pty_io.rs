//! Descriptor plumbing for the pseudo-terminal harness.
//!
//! The helpers here open a pseudo-terminal pair, attach its slave to a child
//! command, and drain the master and piped streams on background threads.

use std::{
    io::{self, Read, Write},
    os::{fd::OwnedFd, unix::process::CommandExt},
    process::{Child, ChildStdin, Command, Stdio},
    thread,
};

use rustix::{
    fs::{Mode, OFlags, open},
    io::Errno,
    process::{Pid, Signal, ioctl_tiocsctty, kill_process_group, setsid},
    pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt},
    termios::{Winsize, tcsetwinsize},
};

use super::pty::StreamMode;

/// One open pseudo-terminal pair.
pub(super) struct PtyPair {
    /// Master descriptor kept by the harness.
    pub(super) master: OwnedFd,
    /// Slave descriptor attached to the child.
    pub(super) slave: OwnedFd,
}

/// Opens a pseudo-terminal pair sized to `columns` by `rows`.
pub(super) fn open_pair(columns: u16, rows: u16) -> io::Result<PtyPair> {
    let master = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY | OpenptFlags::CLOEXEC)?;
    grantpt(&master)?;
    unlockpt(&master)?;
    let name = ptsname(&master, Vec::new())?;
    let slave = open(
        &name,
        OFlags::RDWR | OFlags::NOCTTY | OFlags::CLOEXEC,
        Mode::empty(),
    )?;
    tcsetwinsize(
        &slave,
        Winsize {
            ws_row: rows,
            ws_col: columns,
            ws_xpixel: 0,
            ws_ypixel: 0,
        },
    )?;
    Ok(PtyPair { master, slave })
}

/// Builds the standard stream for one attachment choice.
pub(super) fn stdio_for(mode: StreamMode, slave: Option<&OwnedFd>) -> io::Result<Stdio> {
    match (mode, slave) {
        (StreamMode::Terminal, Some(slave_fd)) => Ok(Stdio::from(slave_fd.try_clone()?)),
        (StreamMode::Pipe, _) => Ok(Stdio::piped()),
        (StreamMode::Terminal, None) => Err(io::Error::other(
            "a terminal stream needs a pseudo-terminal",
        )),
    }
}

/// Starts the child in a new session with `terminal` as its controlling
/// terminal.
///
/// `setsid` must run before the terminal is claimed, and both must run after
/// the fork and before the exec; `pre_exec` is the only hook at that point.
#[expect(
    unsafe_code,
    reason = "CommandExt::pre_exec is the only way to call setsid and TIOCSCTTY between fork and \
              exec"
)]
pub(super) fn attach_controlling_terminal(command: &mut Command, terminal: OwnedFd) {
    // SAFETY: the closure runs in the forked child before exec. It performs
    // only async-signal-safe rustix syscalls and moves no shared state.
    unsafe {
        command.pre_exec(move || {
            setsid()?;
            ioctl_tiocsctty(&terminal)?;
            Ok(())
        });
    }
}

/// Starts the child in its own process group so a deadline can kill it.
///
/// A piped child has no pseudo-terminal to claim, so it needs an explicit
/// process group; without one, `kill_process_group` targets a group that does
/// not exist and a stalled child outlives the timeout.
pub(super) fn start_process_group(command: &mut Command) {
    // `process_group` records the pgid to use for the next fork; it performs
    // no syscall or state change until spawn.
    command.process_group(0);
}

/// Writes `bytes` to the child's input, then closes a piped standard input.
pub(super) fn write_input(
    master: Option<&OwnedFd>,
    stdin: Option<ChildStdin>,
    bytes: &[u8],
) -> io::Result<()> {
    if let Some(master_fd) = master {
        return write_all(master_fd, bytes);
    }
    let Some(mut stdin_handle) = stdin else {
        return Err(io::Error::other("piped input without a stdin handle"));
    };
    stdin_handle.write_all(bytes)
}

/// Writes every byte of `bytes` to `fd`.
pub(super) fn write_all(fd: &OwnedFd, bytes: &[u8]) -> io::Result<()> {
    let mut written = 0usize;
    while written < bytes.len() {
        let Some(remaining) = bytes.get(written..) else {
            break;
        };
        match rustix::io::write(fd, remaining) {
            Ok(count) => written += count,
            Err(Errno::INTR) => {}
            Err(error) => return Err(error.into()),
        }
    }
    Ok(())
}

/// Starts a thread draining a descriptor to end of file.
pub(super) fn spawn_reader<R>(mut source: R) -> thread::JoinHandle<io::Result<Vec<u8>>>
where
    R: Read + Send + 'static,
{
    thread::spawn(move || {
        let mut collected = Vec::new();
        source.read_to_end(&mut collected)?;
        Ok(collected)
    })
}

/// Reads a terminal master until every slave descriptor is closed.
pub(super) fn read_terminal(master: &OwnedFd) -> io::Result<Vec<u8>> {
    let mut collected = Vec::new();
    let mut buffer = [0u8; 8192];
    loop {
        match rustix::io::read(master, &mut buffer) {
            Ok(0) | Err(Errno::IO) => break,
            Ok(count) => {
                if let Some(chunk) = buffer.get(..count) {
                    collected.extend_from_slice(chunk);
                }
            }
            Err(Errno::INTR) => {}
            Err(error) => return Err(error.into()),
        }
    }
    Ok(collected)
}

/// Joins a reader thread, treating an absent thread as empty output.
pub(super) fn join_reader(
    reader: Option<thread::JoinHandle<io::Result<Vec<u8>>>>,
) -> io::Result<Vec<u8>> {
    let Some(join_handle) = reader else {
        return Ok(Vec::new());
    };
    join_handle
        .join()
        .map_err(|_| io::Error::other("a stream reader panicked"))?
}

/// Kills the child's process group, which is the child's own session.
pub(super) fn kill_group(child: &Child) {
    let _kill_result = kill_process_group(Pid::from_child(child), Signal::KILL);
}

/// Replaces carriage-return line feeds with line feeds, undoing `ONLCR`.
pub(super) fn normalise_newlines(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len());
    let mut iter = raw.iter().copied().peekable();
    while let Some(byte) = iter.next() {
        if byte == b'\r' && iter.peek() == Some(&b'\n') {
            continue;
        }
        out.push(byte);
    }
    out
}
