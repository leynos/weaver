//! Daemon response handling and output rendering.
//!
//! Owns parsing daemon messages and forwarding rendered output to the CLI
//! streams. In machine mode payloads pass through unchanged. In human mode a
//! definitions result is collected until the exit message, rendered once, and
//! delivered, because a layout that wraps and fits needs the whole answer
//! (D17); other human operations and diagnostics stream as they arrive.

use std::io::{self, BufRead, Read, Write};

use serde::Deserialize;

use crate::{AppError, EMPTY_LINE_LIMIT, IoStreams, OutputContext, render_human_output};

/// Largest single response line accepted, sized for JSON escaping.
const MAX_RESPONSE_LINE_BYTES: usize = 64 * 1024 * 1024;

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

/// Processes a single daemon message, writing output to the appropriate stream.
fn process_stream<W, E, S>(
    stream: &StreamTarget,
    data: &str,
    io: &mut IoStreams<'_, S, W, E>,
    settings: OutputSettings<'_>,
    held: &mut HeldOutput,
) -> Result<(), AppError>
where
    S: Read,
    W: Write,
    E: Write,
{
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

/// Reads one daemon line through the response-line bound.
fn read_bounded_line<R: BufRead>(reader: &mut R, line: &mut String) -> io::Result<usize> {
    let mut limited = Read::take(&mut *reader, MAX_RESPONSE_LINE_BYTES as u64 + 1);
    let read = limited.read_line(line)?;
    if read > MAX_RESPONSE_LINE_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "daemon response line exceeds the 64 MiB limit",
        ));
    }
    Ok(read)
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
    S: Read,
    W: Write,
    E: Write,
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
                process_stream(&stream, &data, io, settings, held)?;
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
    S: Read,
    W: Write,
    E: Write,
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
    S: Read,
    W: Write,
    E: Write,
{
    let mut reader = io::BufReader::new(connection);
    let mut held = HeldOutput::default();
    let outcome = read_messages(&mut reader, io, settings, &mut held);

    match (outcome, deliver(io, settings, &mut held)) {
        (Ok(exit_status), Ok(())) => exit_status.ok_or(AppError::MissingExit),
        (Err(error), _) => Err(error),
        (Ok(_), Err(error)) => Err(error),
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

/// Destination stream named by a daemon stream message.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StreamTarget {
    /// Standard output of the CLI process.
    Stdout,
    /// Standard error of the CLI process.
    Stderr,
}
