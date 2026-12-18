//! Reading daemon JSON Lines responses with timeout-driven progress.
//!
//! The response is read through one buffered reader so a read timeout never
//! discards bytes the buffer already holds (D19). While waiting for the first
//! byte a localized progress line follows the resolved policy (D7); afterwards
//! timeout ticks are retried silently until the exit message arrives.
//!
//! ```text
//! let status = read_daemon_messages(&mut connection, &mut io, settings)?;
//! ```

use std::io::{self, BufRead};

use serde::Deserialize;

use super::{
    HeldOutput,
    OutputMode,
    OutputSettings,
    StreamChunk,
    StreamTarget,
    check_empty_line_limit,
    process_stream,
    render_definitions,
    write_stdout,
};
use crate::{
    AppError,
    IoStreams,
    output::messages::{self, Message},
    presentation::{
        ProgressMode,
        progress::{ProgressState, ProgressWriter, is_retryable},
    },
};

/// Largest single response line accepted, sized for JSON escaping.
const MAX_RESPONSE_LINE_BYTES: usize = 64 * 1024 * 1024;

/// Builds the error for a response line over the 64 MiB bound.
fn line_too_long() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "daemon response line exceeds the 64 MiB limit",
    )
}

/// Reads one daemon line through the response-line bound, retrying timeout
/// ticks throughout the response (D19).
fn read_bounded_line<R: BufRead>(reader: &mut R, line: &mut String) -> io::Result<usize> {
    let mut bytes: Vec<u8> = Vec::new();
    loop {
        let (take, complete) = {
            let available = match reader.fill_buf() {
                Ok(available) => available,
                Err(error) if is_retryable(&error) => continue,
                Err(error) => return Err(error),
            };
            if available.is_empty() {
                break;
            }
            let newline = available.iter().position(|byte| *byte == b'\n');
            let take = newline.map_or(available.len(), |index| index + 1);
            if bytes.len().saturating_add(take) > MAX_RESPONSE_LINE_BYTES {
                return Err(line_too_long());
            }
            bytes.extend_from_slice(available.get(..take).unwrap_or_default());
            (take, newline.is_some())
        };
        reader.consume(take);
        if complete {
            break;
        }
    }
    if bytes.is_empty() {
        return Ok(0);
    }
    let text = String::from_utf8(bytes).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "daemon response line is not valid UTF-8",
        )
    })?;
    let read = text.len();
    line.push_str(&text);
    Ok(read)
}

/// Waits until the buffered reader holds at least one byte or reaches end of
/// stream, calling `on_tick` for each retryable read error (D19).
fn wait_for_first_byte<R: io::Read>(
    reader: &mut io::BufReader<R>,
    mut on_tick: impl FnMut() -> Result<(), AppError>,
) -> Result<(), AppError> {
    loop {
        match reader.fill_buf() {
            Ok(_) => return Ok(()),
            Err(error) if is_retryable(&error) => on_tick()?,
            Err(error) => return Err(AppError::ReadResponse(error)),
        }
    }
}

/// Builds the progress state machine for this invocation, when progress is
/// enabled for the definitions renderer.
fn progress_state(settings: OutputSettings<'_>) -> Option<ProgressState> {
    let OutputMode::Definitions(renderer) = settings.mode else {
        return None;
    };
    if renderer.policy.progress == ProgressMode::None {
        return None;
    }
    let text = messages::render(renderer.localizer, Message::ProgressWaiting);
    Some(ProgressState::new(renderer.policy.progress, text))
}

/// Reads messages until the exit message or end of stream.
fn read_messages<R, W, E, S>(
    reader: &mut io::BufReader<R>,
    io: &mut IoStreams<'_, S, W, E>,
    settings: OutputSettings<'_>,
    held: &mut HeldOutput,
) -> Result<Option<i32>, AppError>
where
    R: io::Read,
    S: io::Read,
    W: io::Write,
    E: io::Write,
{
    let mut line = String::new();
    let mut exit_status = None;
    let mut consecutive_empty_lines = 0;

    loop {
        line.clear();
        if read_bounded_line(reader, &mut line).map_err(AppError::ReadResponse)? == 0 {
            break;
        }
        if line.trim().is_empty() {
            consecutive_empty_lines += 1;
            if check_empty_line_limit(consecutive_empty_lines, io)? {
                break;
            }
            continue;
        }
        consecutive_empty_lines = 0;
        let message: DaemonMessage = serde_json::from_str(&line).map_err(AppError::ParseMessage)?;
        match message {
            DaemonMessage::Exit { status } => {
                exit_status = Some(status);
                break;
            }
            DaemonMessage::Stream { stream, data } => {
                process_stream(
                    StreamChunk {
                        stream: &stream,
                        data: &data,
                    },
                    io,
                    settings,
                    held,
                )?;
            }
        }
    }

    Ok(exit_status)
}

/// Delivers any held output and flushes both streams.
fn deliver<W, E, S>(
    io: &mut IoStreams<'_, S, W, E>,
    settings: OutputSettings<'_>,
    held: &mut HeldOutput,
) -> Result<(), AppError>
where
    S: io::Read,
    W: io::Write,
    E: io::Write,
{
    if let OutputMode::Definitions(renderer) = settings.mode
        && let Some(data) = held.take()
    {
        let rendered = render_definitions(settings.context, renderer, &data);
        write_stdout(io, &rendered)?;
    }
    io.stdout.flush().map_err(AppError::ForwardResponse)?;
    io.stderr.flush().map_err(AppError::ForwardResponse)?;
    Ok(())
}

/// Reads JSON Lines daemon messages until the exit message arrives.
///
/// Payloads are rendered or forwarded as they arrive; definitions output is
/// collected and rendered once the exit message is read. The daemon's exit
/// status is returned once the stream ends. Text already collected is
/// delivered even when the stream ends in failure, so nothing is dropped.
///
/// # Errors
///
/// Returns [`AppError::ReadResponse`] when reading from the connection fails or
/// a response line exceeds the 64 MiB bound, [`AppError::ParseMessage`] when a
/// line is not a valid message, [`AppError::ForwardResponse`] when writing or
/// flushing output fails, and [`AppError::MissingExit`] when the stream ends
/// without an exit message.
pub(crate) fn read_daemon_messages<R, W, E, S>(
    connection: &mut R,
    io: &mut IoStreams<'_, S, W, E>,
    settings: OutputSettings<'_>,
) -> Result<i32, AppError>
where
    R: io::Read,
    S: io::Read,
    W: io::Write,
    E: io::Write,
{
    let mut reader = io::BufReader::new(connection);
    let mut held = HeldOutput::default();
    let outcome = match progress_state(settings) {
        Some(state) => {
            let columns = io.host_facts().stderr_columns();
            let mut writer = ProgressWriter::new(&mut *io.stderr, state, columns);
            let waited = wait_for_first_byte(&mut reader, || {
                writer.tick().map_err(AppError::ForwardResponse)
            });
            let finished = writer.finish().map_err(AppError::ForwardResponse);
            drop(writer);
            match waited.and(finished) {
                Ok(()) => read_messages(&mut reader, io, settings, &mut held),
                Err(error) => Err(error),
            }
        }
        None => match wait_for_first_byte(&mut reader, || Ok(())) {
            Ok(()) => read_messages(&mut reader, io, settings, &mut held),
            Err(error) => Err(error),
        },
    };

    match (outcome, deliver(io, settings, &mut held)) {
        (Ok(exit_status), Ok(())) => exit_status.ok_or(AppError::MissingExit),
        (Err(error), _) | (Ok(_), Err(error)) => Err(error),
    }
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
