//! Daemon response handling and output rendering.
//!
//! Owns parsing daemon messages and forwarding rendered output to the CLI
//! streams. In machine mode payloads pass through unchanged. In human mode a
//! definitions result is collected until the exit message, rendered once, and
//! delivered, because a layout that wraps and fits needs the whole answer
//! (D17); other human operations and diagnostics stream as they arrive.
//!
//! The reading half lives in [`response`], which owns the buffered reader and
//! timeout-driven progress; this module owns the output modes and rendering.

use std::io::{Read, Write};

use crate::{AppError, EMPTY_LINE_LIMIT, IoStreams, OutputContext, render_human_output};

mod response;

pub(crate) use self::response::{ResponseRead, read_daemon_messages};

#[cfg(test)]
mod tests;

/// Largest standard-output payload held for one definitions render (D17).
const MAX_COLLECTED_BYTES: usize = 16 * 1024 * 1024;

/// How daemon payloads become output for this invocation.
#[derive(Clone, Copy)]
pub(crate) enum OutputMode<'a> {
    /// Forward payloads unchanged for machine consumers.
    Json,
    /// Render through the shared human renderer, for other operations.
    Human,
    /// Collect and render through the definitions renderer.
    Definitions(&'a DefinitionsRenderer<'a>),
}

/// Settings for rendering daemon output.
///
/// All fields are cheap to copy, so handlers receive the settings by value
/// without disturbing the borrow of the command context.
#[derive(Clone, Copy)]
pub(crate) struct OutputSettings<'a> {
    /// How payloads become output for this invocation.
    pub(crate) mode: OutputMode<'a>,
    /// Command context consulted when rendering human-readable output.
    pub(crate) context: &'a OutputContext,
}

/// The definitions renderer, fixed for one invocation.
pub(crate) struct DefinitionsRenderer<'a> {
    /// The resolved presentation policy.
    pub(crate) policy: crate::presentation::Policy,
    /// Resolves the renderer's prose.
    pub(crate) localizer: &'a dyn ortho_config::Localizer,
    /// Reads source files for context.
    pub(crate) sources: &'a dyn crate::output::definitions::source::SourceProvider,
}

/// Standard-output text held for one definitions render.
#[derive(Default)]
enum HeldOutput {
    /// No standard-output text has arrived.
    #[default]
    Empty,
    /// Text is being collected.
    Text(String),
    /// The collection cap was reached; the rest streams neutralized.
    Overflowed,
}

impl HeldOutput {
    /// Appends one standard-output chunk.
    ///
    /// Returns text to write immediately, neutralized, when the collection cap
    /// is exceeded. The held text is flushed with the overflowing chunk rather
    /// than dropped, so no result is lost when collection stops (D17).
    fn push(&mut self, chunk: &str) -> Option<String> {
        match self {
            Self::Empty => {
                *self = Self::Text(chunk.to_owned());
                None
            }
            Self::Text(text) if text.len() + chunk.len() <= MAX_COLLECTED_BYTES => {
                text.push_str(chunk);
                None
            }
            Self::Text(text) => {
                let mut flushed = std::mem::take(text);
                flushed.push_str(chunk);
                *self = Self::Overflowed;
                Some(flushed)
            }
            Self::Overflowed => Some(chunk.to_owned()),
        }
    }

    /// Takes the collected text, if any is still held.
    fn take(&mut self) -> Option<String> {
        match std::mem::take(self) {
            Self::Text(text) => Some(text),
            Self::Empty | Self::Overflowed => None,
        }
    }
}

/// One stream chunk from the daemon, paired with its destination.
#[derive(Clone, Copy)]
pub(super) struct StreamChunk<'a> {
    /// Stream named by the daemon message.
    pub(super) stream: &'a StreamTarget,
    /// Payload text carried by the message.
    pub(super) data: &'a str,
}

/// Processes a single daemon message, writing output to the appropriate stream.
fn process_stream<W, E, S>(
    chunk: StreamChunk<'_>,
    io: &mut IoStreams<'_, S, W, E>,
    settings: OutputSettings<'_>,
    held: &mut HeldOutput,
) -> Result<(), AppError>
where
    S: Read,
    W: Write,
    E: Write,
{
    let StreamChunk { stream, data } = chunk;
    if matches!(stream, StreamTarget::Stderr) {
        return if matches!(settings.mode, OutputMode::Json) {
            write_stderr(io, data)
        } else {
            write_stderr(io, &neutralize_payload(data))
        };
    }

    match settings.mode {
        OutputMode::Json => write_stdout(io, data),
        OutputMode::Human => {
            let rendered = render_human_output(settings.context, data)
                .unwrap_or_else(|| neutralize_payload(data));
            write_stdout(io, &rendered)
        }
        OutputMode::Definitions(_) => {
            if let Some(overflow) = held.push(data) {
                write_stdout(io, &neutralize_payload(&overflow))?;
            }
            Ok(())
        }
    }
}

/// Renders a collected definitions payload.
///
/// An unrecognized payload falls through to the shared human renderer, then to
/// neutralized text: daemon text is foreign input and must not reach the
/// terminal verbatim.
fn render_definitions(
    context: &OutputContext,
    renderer: &DefinitionsRenderer<'_>,
    data: &str,
) -> String {
    if let Some(definitions) = crate::output::models::parse_definitions(data) {
        let request = crate::output::definitions::RenderRequest {
            policy: renderer.policy,
            localizer: renderer.localizer,
            sources: renderer.sources,
        };
        return crate::output::definitions::render(&definitions, &request);
    }
    render_human_output(context, data).unwrap_or_else(|| neutralize_payload(data))
}

/// Neutralizes each line of a forwarded payload, preserving line breaks.
fn neutralize_payload(data: &str) -> String {
    let mut output = String::with_capacity(data.len());
    for (index, line) in crate::output::text::neutralize_lines(data)
        .iter()
        .enumerate()
    {
        if index > 0 {
            output.push('\n');
        }
        output.push_str(line.as_str());
    }
    output
}

/// Writes `payload` to standard output.
fn write_stdout<W, E, S>(io: &mut IoStreams<'_, S, W, E>, payload: &str) -> Result<(), AppError>
where
    S: Read,
    W: Write,
    E: Write,
{
    io.stdout
        .write_all(payload.as_bytes())
        .map_err(AppError::ForwardResponse)
}

/// Writes `payload` to standard error.
fn write_stderr<W, E, S>(io: &mut IoStreams<'_, S, W, E>, payload: &str) -> Result<(), AppError>
where
    S: Read,
    W: Write,
    E: Write,
{
    io.stderr
        .write_all(payload.as_bytes())
        .map_err(AppError::ForwardResponse)
}

/// Checks if the empty line limit has been reached and writes a warning if so.
fn check_empty_line_limit<W, E, S>(
    consecutive_empty_lines: usize,
    io: &mut IoStreams<'_, S, W, E>,
) -> Result<bool, AppError>
where
    S: Read,
    W: Write,
    E: Write,
{
    if consecutive_empty_lines >= EMPTY_LINE_LIMIT {
        writeln!(
            io.stderr,
            "Warning: received {EMPTY_LINE_LIMIT} consecutive empty lines from daemon; aborting."
        )
        .map_err(AppError::ForwardResponse)?;
        return Ok(true);
    }
    Ok(false)
}

/// Destination stream named by a daemon stream message.
#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum StreamTarget {
    /// Standard output of the CLI process.
    Stdout,
    /// Standard error of the CLI process.
    Stderr,
}
