//! Reading daemon JSON Lines responses with timeout-driven progress.
//!
//! The response is read through one buffered reader so a read timeout never
//! discards bytes the buffer already holds (D19). While waiting for the first
//! byte a localized progress line follows the resolved policy (D7); afterwards
//! timeout ticks are retried silently until the exit message arrives.
//!
//! ```text
//! let response = read_daemon_messages(&mut connection, &mut io, settings);
//! let status = response.status;
//! ```

use std::io::{self, BufRead, Write};

use serde::Deserialize;

use super::{
    DefinitionsRenderer,
    HeldOutput,
    OutputMode,
    OutputSettings,
    RenderedDefinitions,
    ResponseState,
    StreamChunk,
    StreamTarget,
    check_empty_line_limit,
    finish_streams,
    process_stream,
    render_definitions,
};
use crate::{
    AppError,
    IoStreams,
    output::{
        delivery::CollectedDocument,
        messages::{self, Message},
        text::StreamNeutralizer,
    },
    presentation::{
        ProgressMode,
        progress::{ProgressState, ProgressWriter, is_retryable},
    },
};

/// Largest single response line accepted for human definitions collection,
/// sized for JSON escaping.
///
/// Machine and other human modes keep the previous unbounded line reader so
/// machine output remains byte-for-byte compatible (C1).
pub(super) const MAX_RESPONSE_LINE_BYTES: usize = 64 * 1024 * 1024;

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

/// Returns the response-line bound for `mode`; other modes remain unbounded
/// for byte-for-byte compatibility (C1).
const fn response_line_limit(mode: OutputMode<'_>) -> usize {
    match mode {
        OutputMode::Definitions(_) => MAX_RESPONSE_LINE_BYTES,
        OutputMode::Json | OutputMode::Human => usize::MAX,
    }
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

/// One step of the daemon response reading loop.
enum NextMessage {
    /// The stream ended or the empty-line limit was reached.
    End,
    /// A daemon message was read.
    Message(DaemonMessage),
}

/// Reads response lines until a daemon message arrives or the stream ends.
///
/// Blank keep-alive lines are counted per call; a non-empty line resets the
/// count in the caller's eyes because the loop stops there.
fn next_message<R, W, E, S>(
    reader: &mut io::BufReader<R>,
    io: &mut IoStreams<'_, S, W, E>,
    line_limit: usize,
    stderr_neutralizer: &mut StreamNeutralizer,
) -> Result<NextMessage, AppError>
where
    R: io::Read,
    S: io::Read,
    W: io::Write,
    E: io::Write,
{
    let mut line = String::new();
    let mut consecutive_empty_lines = 0;
    loop {
        line.clear();
        if read_bounded_line(reader, &mut line, line_limit).map_err(AppError::ReadResponse)? == 0 {
            return Ok(NextMessage::End);
        }
        if !line.trim().is_empty() {
            let message = serde_json::from_str(&line).map_err(AppError::ParseMessage)?;
            return Ok(NextMessage::Message(message));
        }
        consecutive_empty_lines += 1;
        if check_empty_line_limit(consecutive_empty_lines, io, stderr_neutralizer)? {
            return Ok(NextMessage::End);
        }
    }
}

/// Reads messages until the exit message or end of stream.
fn read_messages<R, W, E, S>(
    reader: &mut io::BufReader<R>,
    io: &mut IoStreams<'_, S, W, E>,
    settings: OutputSettings<'_>,
    state: &mut ResponseState,
) -> Result<Option<i32>, AppError>
where
    R: io::Read,
    S: io::Read,
    W: io::Write,
    E: io::Write,
{
    let line_limit = response_line_limit(settings.mode);
    loop {
        let NextMessage::Message(message) =
            next_message(reader, io, line_limit, &mut state.neutralizers.stderr)?
        else {
            return Ok(None);
        };
        match message {
            DaemonMessage::Exit { status } => return Ok(Some(status)),
            DaemonMessage::Stream { stream, data } => {
                process_stream(
                    StreamChunk {
                        stream: &stream,
                        data: &data,
                    },
                    io,
                    settings,
                    state,
                )?;
            }
        }
    }
}

/// The outcome of reading one daemon response.
pub(crate) struct ResponseRead {
    /// The daemon's exit status, or the error that ended the stream.
    pub(crate) status: Result<i32, AppError>,
    /// Rendered definitions text awaiting delivery, if any.
    pub(crate) document: Option<CollectedDocument>,
}

/// Writes the localized notice for a malformed definitions payload.
fn write_malformed_notice<E: Write>(
    renderer: &DefinitionsRenderer<'_>,
    stderr: &mut E,
) -> Result<(), AppError> {
    tracing::warn!(
        fallback = "malformed_definitions_payload",
        "definitions payload could not be parsed; writing neutralized text"
    );
    let notice = messages::render(renderer.localizer, Message::PayloadMalformed);
    stderr
        .write_all(notice.as_str().as_bytes())
        .map_err(AppError::ForwardResponse)?;
    stderr.write_all(b"\n").map_err(AppError::ForwardResponse)
}

/// Renders collected definitions text into a deliverable document.
fn collected_document<S: io::Read, W: io::Write, E: io::Write>(
    io: &mut IoStreams<'_, S, W, E>,
    settings: OutputSettings<'_>,
    held: &mut HeldOutput,
) -> Result<Option<CollectedDocument>, AppError> {
    let OutputMode::Definitions(renderer) = settings.mode else {
        return Ok(None);
    };
    let Some(data) = held.take() else {
        return Ok(None);
    };
    let text = match render_definitions(settings.context, renderer, &data) {
        RenderedDefinitions::Structured(text) => text,
        RenderedDefinitions::Fallback(text) => {
            write_malformed_notice(renderer, &mut *io.stderr)?;
            text
        }
    };
    Ok(Some(CollectedDocument {
        text,
        may_page: renderer.policy.may_page,
        rows: io.host_facts().stdout_rows(),
    }))
}

/// Flushes standard output and then standard error.
fn flush_streams<S: io::Read, W: io::Write, E: io::Write>(
    io: &mut IoStreams<'_, S, W, E>,
) -> Result<(), AppError> {
    io.stdout.flush().map_err(AppError::ForwardResponse)?;
    io.stderr.flush().map_err(AppError::ForwardResponse)
}

/// Waits for the first response byte, animating progress when enabled.
///
/// The progress line is finished before the first byte is read, and a socket
/// that refuses the read timeout has already disabled progress.
fn prepare_response<R, W, E, S>(
    reader: &mut io::BufReader<R>,
    io: &mut IoStreams<'_, S, W, E>,
    settings: OutputSettings<'_>,
) -> Result<(), AppError>
where
    R: io::Read,
    S: io::Read,
    W: io::Write,
    E: io::Write,
{
    let Some(state) = progress_state(settings) else {
        return wait_for_first_byte(reader, || Ok(()));
    };
    let columns = io.host_facts().stderr_columns();
    let mut writer = ProgressWriter::new(&mut *io.stderr, state, columns);
    let waited = wait_for_first_byte(reader, || writer.tick().map_err(AppError::ForwardResponse));
    let finished = writer.finish().map_err(AppError::ForwardResponse);
    drop(writer);
    waited.and(finished)
}

/// Reads JSON Lines daemon messages until the exit message arrives.
///
/// Payloads are rendered or forwarded as they arrive; definitions output is
/// collected and rendered into [`ResponseRead::document`] once the exit message
/// is read, so the caller can deliver it through one sink. The daemon's exit
/// status is returned once the stream ends. Collected text is returned even
/// when the stream ends in failure, so nothing is dropped.
pub(crate) fn read_daemon_messages<R, W, E, S>(
    connection: &mut R,
    io: &mut IoStreams<'_, S, W, E>,
    settings: OutputSettings<'_>,
) -> ResponseRead
where
    R: io::Read,
    S: io::Read,
    W: io::Write,
    E: io::Write,
{
    let mut reader = io::BufReader::new(connection);
    let mut state = ResponseState::default();
    let outcome = prepare_response(&mut reader, io, settings)
        .and_then(|()| read_messages(&mut reader, io, settings, &mut state));
    let finish = finish_streams(&mut state.neutralizers, io);

    let (document, flush) = match collected_document(io, settings, &mut state.held) {
        Ok(document) => (document, finish.and_then(|()| flush_streams(io))),
        Err(error) => (None, Err(error)),
    };
    let status = match (outcome, flush) {
        (Ok(exit_status), Ok(())) => exit_status.ok_or(AppError::MissingExit),
        (Err(error), _) | (Ok(_), Err(error)) => Err(error),
    };
    ResponseRead { status, document }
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
