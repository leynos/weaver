//! Forwarding and flushing daemon response events to CLI output streams.
//!
//! [`forward_response_into_streams`] drives the pure [`ResponseReader`], writes
//! streamed payloads to standard output or standard error, collects
//! definitions output for one-sink delivery, runs an optional [`ProgressWriter`]
//! on the caller's clock, and flushes both streams. Reading itself lives in
//! `response` and never writes output; the name of this function states the
//! side effects it performs.

use std::io::{self, Read, Write};

use super::{
    OutputSettings,
    ResponseState,
    StreamChunk,
    check_empty_line_limit,
    finish_streams,
    process_stream,
    response::{ResponseEvent, ResponseReader},
};
use crate::{
    AppError,
    IoStreams,
    presentation::progress::{Clock, ProgressWriter},
};

/// The outcome of forwarding one daemon response.
pub(crate) struct ResponseRead {
    /// The daemon's exit status, or the error that ended the stream.
    pub(crate) status: Result<i32, AppError>,
    /// Collected definitions payload awaiting rendering, if any.
    pub(crate) payload: Option<String>,
    /// Terminal rows reported by standard output, when known.
    pub(crate) rows: Option<u16>,
}

/// Flushes standard output and then standard error.
fn flush_streams<S: io::Read, W: io::Write, E: io::Write>(
    io: &mut IoStreams<'_, S, W, E>,
) -> Result<(), AppError> {
    io.stdout.flush().map_err(AppError::ForwardResponse)?;
    io.stderr.flush().map_err(AppError::ForwardResponse)
}

/// Waits for the first response byte, animating progress when supplied.
///
/// The progress line is finished before the first byte is forwarded, and a
/// socket that refuses the read timeout has already disabled progress.
fn wait_for_first_byte<R, W, E, S, C>(
    reader: &mut ResponseReader<R>,
    io: &mut IoStreams<'_, S, W, E>,
    progress: Option<&mut ProgressWriter<C>>,
) -> Result<(), AppError>
where
    R: Read,
    S: Read,
    W: Write,
    E: Write,
    C: Clock,
{
    let Some(writer) = progress else {
        return reader.wait_for_first_byte(|| Ok(()));
    };
    let waited = reader.wait_for_first_byte(|| {
        writer
            .tick(&mut *io.stderr)
            .map_err(AppError::ForwardResponse)
    });
    let finished = writer
        .finish(&mut *io.stderr)
        .map_err(AppError::ForwardResponse);
    waited.and(finished)
}

/// Forwards events until the exit message or end of stream.
///
/// Returns the daemon's exit status, or `None` when the stream ended without
/// one.
fn forward_events<R, W, E, S>(
    reader: &mut ResponseReader<R>,
    io: &mut IoStreams<'_, S, W, E>,
    settings: OutputSettings<'_>,
    state: &mut ResponseState,
) -> Result<Option<i32>, AppError>
where
    R: Read,
    S: Read,
    W: Write,
    E: Write,
{
    loop {
        match reader.next_event()? {
            ResponseEvent::Exit { status } => return Ok(Some(status)),
            ResponseEvent::Stream { stream, data } => {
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
            ResponseEvent::EmptyLineLimit => {
                check_empty_line_limit(io, &mut state.neutralizers.stderr)?;
                return Ok(None);
            }
            ResponseEvent::End => return Ok(None),
        }
    }
}

/// Caller-supplied controls for one response forwarding pass.
///
/// `line_limit` is the transport bound for a single response line
/// (`usize::MAX` for none). `progress`, when supplied, draws a progress line
/// on standard error while waiting for the first byte using its injected
/// clock, and clears it before forwarding begins.
pub(crate) struct ForwardControls<C: Clock> {
    /// Maximum bytes accepted on one response line.
    pub(crate) line_limit: usize,
    /// Optional progress driver for the first-byte wait.
    pub(crate) progress: Option<ProgressWriter<C>>,
}

/// Reads a daemon response, forwards its streams, and flushes the output.
///
/// Streamed chunks reach standard output and standard error as they arrive;
/// definitions standard output is collected and returned in
/// [`ResponseRead::payload`] once the stream ends, so the caller can render and
/// deliver it through one sink. The response-line bound and optional progress
/// driver arrive together in [`ForwardControls`].
///
/// Write and flush failures are reported in [`ResponseRead::status`] as
/// [`AppError::ForwardResponse`], so collected text is never dropped.
pub(crate) fn forward_response_into_streams<R, W, E, S, C>(
    connection: &mut R,
    io: &mut IoStreams<'_, S, W, E>,
    settings: OutputSettings<'_>,
    controls: ForwardControls<C>,
) -> ResponseRead
where
    R: Read,
    S: Read,
    W: Write,
    E: Write,
    C: Clock,
{
    let ForwardControls {
        line_limit,
        mut progress,
    } = controls;
    let mut reader = ResponseReader::new(connection, line_limit);
    let mut state = ResponseState::default();
    let outcome = wait_for_first_byte(&mut reader, io, progress.as_mut())
        .and_then(|()| forward_events(&mut reader, io, settings, &mut state));
    let payload = state.held.take();
    let rows = io.host_facts().stdout_rows();
    let flush = finish_streams(&mut state.neutralizers, io).and_then(|()| flush_streams(io));
    let status = match (outcome, flush) {
        (Ok(exit_status), Ok(())) => exit_status.ok_or(AppError::MissingExit),
        (Err(error), _) | (Ok(_), Err(error)) => Err(error),
    };
    ResponseRead {
        status,
        payload,
        rows,
    }
}
