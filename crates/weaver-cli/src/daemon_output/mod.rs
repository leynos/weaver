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

use crate::{
    AppError,
    EMPTY_LINE_LIMIT,
    IoStreams,
    OutputContext,
    output::text::StreamNeutralizer,
    render_human_output,
};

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

/// The result of appending one standard-output chunk to [`HeldOutput`].
enum Pushed<'a> {
    /// The chunk was collected and nothing is written yet.
    Held,
    /// Collection overflowed; `held` and `chunk` must stream neutralized.
    Stream {
        /// Text collected before the cap was crossed, when any.
        held: Option<String>,
        /// The chunk that crossed or followed the cap.
        chunk: &'a str,
    },
}

impl HeldOutput {
    /// Appends one standard-output chunk.
    ///
    /// The held text and the overflowing chunk are returned separately so the
    /// caller can stream both through the stateful neutralizer without copying
    /// a large combined string. The held text is never dropped when collection
    /// stops (D17).
    fn push<'a>(&mut self, chunk: &'a str) -> Pushed<'a> {
        match self {
            Self::Empty if chunk.len() <= MAX_COLLECTED_BYTES => {
                *self = Self::Text(chunk.to_owned());
                Pushed::Held
            }
            Self::Empty => {
                *self = Self::Overflowed;
                Pushed::Stream { held: None, chunk }
            }
            Self::Text(text) if text.len().saturating_add(chunk.len()) <= MAX_COLLECTED_BYTES => {
                text.push_str(chunk);
                Pushed::Held
            }
            Self::Text(text) => {
                let held = std::mem::take(text);
                *self = Self::Overflowed;
                Pushed::Stream {
                    held: Some(held),
                    chunk,
                }
            }
            Self::Overflowed => Pushed::Stream { held: None, chunk },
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

/// Streamed-output state shared across every daemon message in one response.
#[derive(Default)]
struct ResponseState {
    /// Standard-output text held for definitions rendering.
    held: HeldOutput,
    /// Neutralizer state for each stream that receives streamed foreign text.
    neutralizers: StreamNeutralizers,
}

/// Per-stream neutralizers carried across daemon message chunks.
#[derive(Default)]
struct StreamNeutralizers {
    /// State for standard output written incrementally.
    stdout: StreamNeutralizer,
    /// State for standard error written incrementally.
    stderr: StreamNeutralizer,
}

/// Flushes pending carriage returns in streamed neutralizers.
fn finish_streams<S: Read, W: Write, E: Write>(
    neutralizers: &mut StreamNeutralizers,
    io: &mut IoStreams<'_, S, W, E>,
) -> Result<(), AppError> {
    neutralizers
        .stdout
        .finish_to(&mut *io.stdout)
        .map_err(AppError::ForwardResponse)?;
    neutralizers
        .stderr
        .finish_to(&mut *io.stderr)
        .map_err(AppError::ForwardResponse)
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
    state: &mut ResponseState,
) -> Result<(), AppError>
where
    S: Read,
    W: Write,
    E: Write,
{
    let StreamChunk { stream, data } = chunk;
    if matches!(stream, StreamTarget::Stderr) {
        return write_diagnostic(
            data,
            &mut *io.stderr,
            settings.mode,
            &mut state.neutralizers.stderr,
        );
    }

    match settings.mode {
        OutputMode::Json => write_stream(&mut *io.stdout, data),
        OutputMode::Human => write_human_stdout(
            data,
            &mut *io.stdout,
            settings.context,
            &mut state.neutralizers.stdout,
        ),
        OutputMode::Definitions(_) => stream_definitions(data, io, state),
    }
}

/// Writes a standard-error chunk, preserving machine bytes when JSON.
fn write_diagnostic<W: Write>(
    data: &str,
    stderr: &mut W,
    mode: OutputMode<'_>,
    neutralizer: &mut StreamNeutralizer,
) -> Result<(), AppError> {
    if matches!(mode, OutputMode::Json) {
        return write_stream(stderr, data);
    }
    neutralizer
        .write_to(data, stderr)
        .map_err(AppError::ForwardResponse)
}

/// Writes a human-mode standard-output chunk through the renderer or fallback.
fn write_human_stdout<W: Write>(
    data: &str,
    stdout: &mut W,
    context: &OutputContext,
    neutralizer: &mut StreamNeutralizer,
) -> Result<(), AppError> {
    if let Some(rendered) = render_human_output(context, data) {
        neutralizer
            .finish_to(stdout)
            .map_err(AppError::ForwardResponse)?;
        write_stream(stdout, &rendered)?;
        neutralizer.reset();
        return Ok(());
    }
    neutralizer
        .write_to(data, stdout)
        .map_err(AppError::ForwardResponse)
}

/// Streams an overflowing definitions payload through the stdout neutralizer.
fn stream_definitions<W, E, S>(
    data: &str,
    io: &mut IoStreams<'_, S, W, E>,
    state: &mut ResponseState,
) -> Result<(), AppError>
where
    S: Read,
    W: Write,
    E: Write,
{
    match state.held.push(data) {
        Pushed::Held => Ok(()),
        Pushed::Stream { held, chunk } => {
            if let Some(held_text) = held {
                state
                    .neutralizers
                    .stdout
                    .write_to(&held_text, &mut *io.stdout)
                    .map_err(AppError::ForwardResponse)?;
            }
            state
                .neutralizers
                .stdout
                .write_to(chunk, &mut *io.stdout)
                .map_err(AppError::ForwardResponse)
        }
    }
}

/// The result of rendering a collected definitions payload.
enum RenderedDefinitions {
    /// The payload parsed and rendered through the definitions renderer.
    Structured(String),
    /// The payload did not parse; callers report the notice and use this text.
    Fallback(String),
}

/// Renders a collected definitions payload without performing any side effects.
///
/// An unrecognized payload falls through to the shared human renderer, then to
/// neutralized text. The caller decides how to report the fallback; this
/// function only computes the document text.
fn render_definitions(
    context: &OutputContext,
    renderer: &DefinitionsRenderer<'_>,
    data: &str,
) -> RenderedDefinitions {
    if let Some(definitions) = crate::output::models::parse_definitions(data) {
        let request = crate::output::definitions::RenderRequest {
            policy: renderer.policy,
            localizer: renderer.localizer,
            sources: renderer.sources,
        };
        return RenderedDefinitions::Structured(crate::output::definitions::render(
            &definitions,
            &request,
        ));
    }
    let fallback = render_human_output(context, data).unwrap_or_else(|| neutralize_payload(data));
    RenderedDefinitions::Fallback(fallback)
}

/// Neutralizes a forwarded payload as a complete stream.
fn neutralize_payload(data: &str) -> String { StreamNeutralizer::neutralize(data) }

/// Writes `payload` to one output stream.
fn write_stream<W: Write>(stream: &mut W, payload: &str) -> Result<(), AppError> {
    stream
        .write_all(payload.as_bytes())
        .map_err(AppError::ForwardResponse)
}

/// Checks if the empty line limit has been reached and writes a warning if so.
///
/// A pending carriage return in `stderr_neutralizer` is finalized before the
/// warning so the escape stays attached to the daemon text that produced it.
fn check_empty_line_limit<W, E, S>(
    consecutive_empty_lines: usize,
    io: &mut IoStreams<'_, S, W, E>,
    stderr_neutralizer: &mut StreamNeutralizer,
) -> Result<bool, AppError>
where
    S: Read,
    W: Write,
    E: Write,
{
    if consecutive_empty_lines >= EMPTY_LINE_LIMIT {
        stderr_neutralizer
            .finish_to(&mut *io.stderr)
            .map_err(AppError::ForwardResponse)?;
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
