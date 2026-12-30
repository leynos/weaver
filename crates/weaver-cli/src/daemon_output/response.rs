//! Pure reading of daemon JSON Lines responses.
//!
//! [`ResponseReader`] owns one buffered reader so a read timeout never
//! discards bytes the buffer already holds (D19). It parses response lines
//! into [`ResponseEvent`] values, enforces the caller-supplied line bound, and
//! reports the empty-line limit as an event. It has no output handles: it
//! never writes to standard output or standard error, never renders progress,
//! and never collects definitions payloads. Forwarding, flushing, collection,
//! and presentation live in the sibling `forward` module and in `runner_glue`.
//!
//! While waiting for the first byte a retryable read timeout invokes an
//! injected tick callback, which the caller may use to draw progress. After
//! the first byte, timeout ticks are retried silently until the exit message
//! arrives.
//!
//! ```text
//! let mut reader = ResponseReader::new(connection, MAX_RESPONSE_LINE_BYTES);
//! reader.wait_for_first_byte(|| Ok(()))?;
//! let event = reader.next_event()?;
//! ```

use std::io::{self, BufRead};

use serde::Deserialize;

use crate::{AppError, EMPTY_LINE_LIMIT, presentation::progress::is_retryable};

/// Largest single response line accepted for human definitions collection,
/// sized for JSON escaping.
///
/// Machine and other human modes keep the previous unbounded line reader so
/// machine output remains byte-for-byte compatible (C1).
pub(crate) const MAX_RESPONSE_LINE_BYTES: usize = 64 * 1024 * 1024;

/// Destination stream named by a daemon stream message.
#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum StreamTarget {
    /// Standard output of the CLI process.
    Stdout,
    /// Standard error of the CLI process.
    Stderr,
}

/// One event read from a daemon response stream.
#[derive(Debug)]
pub(crate) enum ResponseEvent {
    /// A chunk of output that belongs on a stream.
    Stream {
        /// Destination stream for `data`.
        stream: StreamTarget,
        /// Payload text forwarded or rendered by the caller.
        data: String,
    },
    /// The daemon's final exit status.
    Exit {
        /// Process exit status reported by the daemon.
        status: i32,
    },
    /// The consecutive empty-line limit was reached.
    ///
    /// The caller decides how to report this before treating the stream as
    /// ended.
    EmptyLineLimit,
    /// The response stream ended without an exit message.
    End,
}

/// One JSON Lines message emitted by the daemon.
#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum DaemonMessage {
    /// A chunk of output that belongs on a stream.
    Stream {
        /// Destination stream for `data`.
        stream: StreamTarget,
        /// Payload text forwarded or rendered before writing.
        data: String,
    },
    /// The daemon's final exit status.
    Exit {
        /// Process exit status reported by the daemon.
        status: i32,
    },
}

impl From<DaemonMessage> for ResponseEvent {
    fn from(message: DaemonMessage) -> Self {
        match message {
            DaemonMessage::Stream { stream, data } => Self::Stream { stream, data },
            DaemonMessage::Exit { status } => Self::Exit { status },
        }
    }
}

/// Builds the error for a response line over the 64 MiB bound.
fn line_too_long() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "daemon response line exceeds the 64 MiB limit",
    )
}

/// Splits `available` after its first newline, if any.
fn split_at_newline(available: &[u8]) -> (usize, bool) {
    available
        .iter()
        .position(|byte| *byte == b'\n')
        .map_or((available.len(), false), |index| (index + 1, true))
}

/// Appends one buffered chunk to `bytes`, returning `true` when more of the
/// line remains.
fn append_next_chunk<R: BufRead>(
    reader: &mut R,
    bytes: &mut Vec<u8>,
    limit: usize,
) -> io::Result<bool> {
    loop {
        let (take, more) = {
            let available = match reader.fill_buf() {
                Ok(available) => available,
                Err(error) if is_retryable(&error) => continue,
                Err(error) => return Err(error),
            };
            if available.is_empty() {
                return Ok(false);
            }
            let (take, has_newline) = split_at_newline(available);
            if bytes.len().saturating_add(take) > limit {
                return Err(line_too_long());
            }
            bytes.extend_from_slice(available.get(..take).unwrap_or_default());
            (take, !has_newline)
        };
        reader.consume(take);
        return Ok(more);
    }
}

/// Decodes one complete response line as UTF-8.
fn decode_line(bytes: Vec<u8>) -> io::Result<String> {
    String::from_utf8(bytes).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "daemon response line is not valid UTF-8",
        )
    })
}

/// Reads one daemon line, enforcing `limit` (`usize::MAX` disables the bound)
/// and retrying timeout ticks throughout the response (D19).
fn read_bounded_line<R: BufRead>(
    reader: &mut R,
    line: &mut String,
    limit: usize,
) -> io::Result<usize> {
    let mut bytes: Vec<u8> = Vec::new();
    while append_next_chunk(reader, &mut bytes, limit)? {}
    if bytes.is_empty() {
        return Ok(0);
    }
    let text = decode_line(bytes)?;
    let read = text.len();
    line.push_str(&text);
    Ok(read)
}

/// Reads daemon response events from one connection without writing output.
pub(crate) struct ResponseReader<R: io::Read> {
    /// Buffered connection reader shared across the whole response (D19).
    reader: io::BufReader<R>,
    /// Maximum bytes accepted on one response line (`usize::MAX` for none).
    line_limit: usize,
    /// Whether the stream has ended or hit the empty-line limit.
    ended: bool,
}

impl<R: io::Read> ResponseReader<R> {
    /// Builds a reader over `connection` with the caller's `line_limit`.
    pub(crate) fn new(connection: R, line_limit: usize) -> Self {
        Self {
            reader: io::BufReader::new(connection),
            line_limit,
            ended: false,
        }
    }

    /// Waits until the buffered reader holds at least one byte or reaches end
    /// of stream, calling `on_tick` for each retryable read error (D19).
    ///
    /// # Errors
    ///
    /// Returns [`AppError::ReadResponse`] for a non-retryable read failure, or
    /// whatever `on_tick` returns when it aborts the wait.
    pub(crate) fn wait_for_first_byte<F>(&mut self, mut on_tick: F) -> Result<(), AppError>
    where
        F: FnMut() -> Result<(), AppError>,
    {
        loop {
            match self.reader.fill_buf() {
                Ok(_) => return Ok(()),
                Err(error) if is_retryable(&error) => on_tick()?,
                Err(error) => return Err(AppError::ReadResponse(error)),
            }
        }
    }

    /// Reads the next response event.
    ///
    /// Blank keep-alive lines are skipped and counted until a message arrives
    /// or [`EMPTY_LINE_LIMIT`] consecutive empty lines are seen. A message
    /// resets the count because the next call starts a fresh run.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::ReadResponse`] for a read or line-limit failure and
    /// [`AppError::ParseMessage`] for a line that is not a valid message.
    pub(crate) fn next_event(&mut self) -> Result<ResponseEvent, AppError> {
        if self.ended {
            return Ok(ResponseEvent::End);
        }
        let mut consecutive_empty_lines = 0usize;
        loop {
            let mut line = String::new();
            let read = read_bounded_line(&mut self.reader, &mut line, self.line_limit)
                .map_err(AppError::ReadResponse)?;
            if read == 0 {
                self.ended = true;
                return Ok(ResponseEvent::End);
            }
            if !line.trim().is_empty() {
                let message: DaemonMessage =
                    serde_json::from_str(&line).map_err(AppError::ParseMessage)?;
                return Ok(message.into());
            }
            consecutive_empty_lines += 1;
            if consecutive_empty_lines >= EMPTY_LINE_LIMIT {
                self.ended = true;
                return Ok(ResponseEvent::EmptyLineLimit);
            }
        }
    }
}
