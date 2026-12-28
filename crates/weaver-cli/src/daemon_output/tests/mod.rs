//! Scripted-reader tests for response reading and progress.
//!
//! Each scripted read returns either response bytes or a retryable timeout
//! tick, so the tests prove that a socket read timeout becomes a progress tick
//! without losing buffered bytes or ending the response early.

use std::{
    collections::VecDeque,
    fmt::Debug,
    io::{self, Read},
    time::Duration,
};

use ortho_config::Localizer;

use super::{
    DefinitionsRenderer,
    MAX_RESPONSE_LINE_BYTES,
    OutputMode,
    OutputSettings,
    collected_document,
    read_daemon_messages,
};
use crate::{
    AppError,
    HostFacts,
    IoStreams,
    OutputContext,
    output::{definitions::source::FileSourceProvider, delivery::CollectedDocument},
    presentation::{Policy, ProgressMode, Width},
};

/// Waiting message rendered from the en-US catalogue.
const WAITING_TEXT: &str = "Waiting for the daemon response...";

/// Source provider used by the definitions renderer in these tests.
static SOURCES: FileSourceProvider = FileSourceProvider;

/// One scripted answer from the reader.
enum Script {
    /// A retryable error after a delay, modelling a socket read timeout.
    Tick(io::ErrorKind, Duration),
    /// Bytes handed to the reader.
    Bytes(Vec<u8>),
}

/// A reader that replays a fixed sequence of ticks and byte chunks.
struct ScriptedReader {
    /// Remaining steps.
    steps: VecDeque<Script>,
    /// Bytes of the current chunk not yet returned.
    current: Vec<u8>,
    /// Offset of the next unread byte in `current`.
    offset: usize,
}

impl ScriptedReader {
    /// Builds a reader that replays `steps`.
    fn new(steps: impl IntoIterator<Item = Script>) -> Self {
        Self {
            steps: steps.into_iter().collect(),
            current: Vec::new(),
            offset: 0,
        }
    }

    /// Copies the next slice of the current chunk into `buf`.
    fn read_current(&mut self, buf: &mut [u8]) -> usize {
        let remaining = self.current.get(self.offset..).unwrap_or_default();
        let count = buf.len().min(remaining.len());
        if count == 0 {
            return 0;
        }
        let Some(target) = buf.get_mut(..count) else {
            return 0;
        };
        let Some(source) = remaining.get(..count) else {
            return 0;
        };
        target.copy_from_slice(source);
        self.offset += count;
        if self.offset == self.current.len() {
            self.current.clear();
            self.offset = 0;
        }
        count
    }
}

impl Read for ScriptedReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.offset < self.current.len() {
            return Ok(self.read_current(buf));
        }
        match self.steps.pop_front() {
            Some(Script::Tick(kind, delay)) => {
                std::thread::sleep(delay);
                Err(io::Error::new(kind, "scripted tick"))
            }
            Some(Script::Bytes(bytes)) if bytes.is_empty() => Ok(0),
            Some(Script::Bytes(bytes)) => {
                self.current = bytes;
                self.offset = 0;
                Ok(self.read_current(buf))
            }
            None => Ok(0),
        }
    }
}

/// A descriptor probe that reports standard output and error as a terminal.
struct TerminalStreams;

impl crate::terminal::StreamProbe for TerminalStreams {
    fn is_terminal(&self, stream: crate::terminal::StandardStream) -> bool {
        !matches!(stream, crate::terminal::StandardStream::Input)
    }

    fn size(&self, stream: crate::terminal::StandardStream) -> Option<(u16, u16)> {
        match stream {
            crate::terminal::StandardStream::Input => None,
            crate::terminal::StandardStream::Output | crate::terminal::StandardStream::Error => {
                Some((100, 30))
            }
        }
    }
}

/// Builds facts for a capable 100-column terminal on both output streams.
fn terminal_facts() -> HostFacts {
    let mut environment = mockable::MockEnv::new();
    environment.expect_string().returning(|key| match key {
        "TERM" => Some("xterm-256color".to_owned()),
        "LANG" => Some("en_GB.UTF-8".to_owned()),
        _ => None,
    });
    HostFacts::probe(&environment, &TerminalStreams)
}

/// Builds a definitions renderer with the requested progress mode.
fn renderer(localizer: &dyn Localizer, progress: ProgressMode) -> DefinitionsRenderer<'_> {
    DefinitionsRenderer {
        policy: Policy {
            plain: false,
            unicode: true,
            width: Width::Bounded(100),
            styled: false,
            progress,
            may_page: false,
        },
        localizer,
        sources: &SOURCES,
    }
}

/// Returns the response-line bound for `mode` in these tests.
pub(super) const fn line_limit(mode: OutputMode<'_>) -> usize {
    match mode {
        OutputMode::Definitions(_) => MAX_RESPONSE_LINE_BYTES,
        OutputMode::Json | OutputMode::Human => usize::MAX,
    }
}

/// A read response with its rendered document, if any.
pub(super) struct TestResponse {
    /// The daemon's exit status, or the error that ended the stream.
    pub(super) status: Result<i32, AppError>,
    /// The rendered definitions document awaiting delivery.
    pub(super) document: Option<CollectedDocument>,
}

/// Runs `read_daemon_messages` over `reader` and returns its response and text.
fn run<R: Read>(
    mut reader: R,
    mode: OutputMode<'_>,
    facts: HostFacts,
) -> (TestResponse, String, String) {
    let mut stdin = io::empty();
    let mut stdout: Vec<u8> = Vec::new();
    let mut stderr: Vec<u8> = Vec::new();
    let mut streams = IoStreams::new(&mut stdin, &mut stdout, &mut stderr, facts);
    let context = OutputContext::new("observe", "definitions-get", Vec::new());
    let settings = OutputSettings {
        mode,
        context: &context,
    };
    let response = read_daemon_messages(&mut reader, &mut streams, settings, line_limit(mode));
    let document = collected_document(settings, response.payload, response.rows);
    let stdout_text = String::from_utf8(stdout).expect("stdout is UTF-8");
    let stderr_text = String::from_utf8(stderr).expect("stderr is UTF-8");
    (
        TestResponse {
            status: response.status,
            document,
        },
        stdout_text,
        stderr_text,
    )
}

/// Returns the value of a successful result, panicking on failure.
fn assert_ok<T: Debug>(value: Result<T, AppError>) -> T {
    match value {
        Ok(actual) => actual,
        Err(error) => panic!("expected success, got {error:?}"),
    }
}

/// Returns the bytes of a stream message line for `data`.
fn stream_line(data: &str) -> Vec<u8> {
    let line = serde_json::json!({
        "kind": "stream",
        "stream": "stdout",
        "data": data,
    });
    format!("{line}\n").into_bytes()
}

/// Returns the bytes of an exit message line for `status`.
fn exit_line(status: i32) -> Vec<u8> {
    format!("{{\"kind\":\"exit\",\"status\":{status}}}\n").into_bytes()
}

#[test]
fn retryable_errors_are_ticks_throughout_the_response_and_lines_reassemble() {
    let mut first = stream_line("hi");
    let split = first.len().saturating_sub(2);
    let tail = first.split_off(split);
    let mut exit = exit_line(7);
    let exit_split = exit.len().saturating_sub(3);
    let exit_tail = exit.split_off(exit_split);
    let steps = vec![
        Script::Tick(io::ErrorKind::WouldBlock, Duration::ZERO),
        Script::Bytes(first),
        Script::Tick(io::ErrorKind::TimedOut, Duration::ZERO),
        Script::Bytes(tail),
        Script::Tick(io::ErrorKind::Interrupted, Duration::ZERO),
        Script::Bytes(exit),
        Script::Tick(io::ErrorKind::WouldBlock, Duration::ZERO),
        Script::Bytes(exit_tail),
    ];
    let reader = ScriptedReader::new(steps);
    let (response, stdout, stderr) = run(reader, OutputMode::Json, HostFacts::non_interactive());
    assert_eq!(assert_ok(response.status), 7);
    assert_eq!(stdout, "hi");
    assert_eq!(stderr, "");
}

#[test]
fn a_fast_response_shows_no_progress() {
    let localizer = crate::localizer::try_build_localizer().expect("embedded catalogue parses");
    let renderer = renderer(&localizer, ProgressMode::Animated);
    let mut payload = stream_line("[]");
    payload.extend_from_slice(&exit_line(0));
    let reader = ScriptedReader::new([Script::Bytes(payload)]);
    let (response, stdout, stderr) = run(
        reader,
        OutputMode::Definitions(&renderer),
        HostFacts::non_interactive(),
    );
    assert_eq!(assert_ok(response.status), 0);
    assert!(
        response
            .document
            .is_some_and(|document| !document.text.is_empty()),
        "the rendered result must be collected for delivery"
    );
    assert_eq!(stdout, "", "definitions text is delivered by the caller");
    assert_eq!(stderr, "", "nothing may appear before the 300ms delay");
}

#[test]
fn animated_progress_is_drawn_after_the_delay_and_erased_on_finish() {
    let localizer = crate::localizer::try_build_localizer().expect("embedded catalogue parses");
    let renderer = renderer(&localizer, ProgressMode::Animated);
    let mut payload = stream_line("[]");
    payload.extend_from_slice(&exit_line(0));
    let steps = vec![
        Script::Tick(io::ErrorKind::WouldBlock, Duration::from_millis(350)),
        Script::Bytes(payload),
    ];
    let (response, _stdout, stderr) = run(
        ScriptedReader::new(steps),
        OutputMode::Definitions(&renderer),
        terminal_facts(),
    );
    assert_eq!(assert_ok(response.status), 0);
    assert!(
        stderr.contains(WAITING_TEXT),
        "the localized waiting text must appear: {stderr:?}"
    );
    assert!(
        stderr.contains("\r\u{1b}[K"),
        "animated progress must erase before drawing: {stderr:?}"
    );
    assert!(
        stderr.ends_with("\r\u{1b}[K"),
        "finishing must clear the progress line: {stderr:?}"
    );
    assert!(
        !stderr.contains("\u{1b}[?"),
        "progress must never hide the cursor: {stderr:?}"
    );
    assert_eq!(
        stderr.matches('\u{1b}').count(),
        stderr.matches("\u{1b}[K").count(),
        "only the erase sequence may appear in progress output: {stderr:?}"
    );
}

#[test]
fn static_progress_is_one_line_without_control_sequences() {
    let localizer = crate::localizer::try_build_localizer().expect("embedded catalogue parses");
    let renderer = renderer(&localizer, ProgressMode::Static);
    let mut payload = stream_line("[]");
    payload.extend_from_slice(&exit_line(0));
    let steps = vec![
        Script::Tick(io::ErrorKind::WouldBlock, Duration::from_millis(320)),
        Script::Bytes(payload),
    ];
    let (response, _stdout, stderr) = run(
        ScriptedReader::new(steps),
        OutputMode::Definitions(&renderer),
        terminal_facts(),
    );
    assert_eq!(assert_ok(response.status), 0);
    assert_eq!(stderr, format!("{WAITING_TEXT}\n"));
    assert!(
        !stderr.contains('\u{1b}'),
        "static progress emits no escapes"
    );
}

#[test]
fn timeout_ticks_after_the_first_byte_do_not_show_progress() {
    let localizer = crate::localizer::try_build_localizer().expect("embedded catalogue parses");
    let renderer = renderer(&localizer, ProgressMode::Animated);
    let mut first = stream_line("[]");
    let split = first.len().saturating_sub(2);
    let tail = first.split_off(split);
    let steps = vec![
        Script::Bytes(first),
        Script::Tick(io::ErrorKind::WouldBlock, Duration::from_millis(320)),
        Script::Bytes(tail),
        Script::Bytes(exit_line(0)),
    ];
    let (response, _stdout, stderr) = run(
        ScriptedReader::new(steps),
        OutputMode::Definitions(&renderer),
        terminal_facts(),
    );
    assert_eq!(assert_ok(response.status), 0);
    assert_eq!(
        stderr, "",
        "progress is confined to waiting for the first response byte"
    );
}

mod edge_cases;
