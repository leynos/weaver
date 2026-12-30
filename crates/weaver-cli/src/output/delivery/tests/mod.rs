//! Tests for `INV-DELIVER`: one sink, pager only on success, nothing dropped.

use std::io::{self, Read};

use ortho_config::{Localizer, NoOpLocalizer};
use rstest::rstest;

use crate::{
    HostFacts,
    IoStreams,
    OutputContext,
    ResolvedOutputFormat,
    daemon_output::{
        DefinitionsRenderer,
        MAX_RESPONSE_LINE_BYTES,
        OutputMode,
        OutputSettings,
        collected_document,
        forward_response_into_streams,
    },
    output::{
        definitions::source::FileSourceProvider,
        delivery::{CollectedDocument, Deliverer, MockPager},
        messages::{self, Message},
    },
    presentation::{RenderSettings, resolve},
    terminal::{StandardStream, StreamProbe},
};

/// The definitions payload used to produce multi-line output.
const PAYLOAD: &str = concat!(
    r#"[{"uri":"file:///nonexistent/a.rs","line":1,"column":1},"#,
    r#"{"uri":"file:///nonexistent/b.rs","line":1,"column":1},"#,
    r#"{"uri":"file:///nonexistent/c.rs","line":1,"column":1}]"#
);

/// Source provider shared by the tests.
static SOURCES: FileSourceProvider = FileSourceProvider;

/// Which way the scripted daemon response ends.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Ending {
    /// Exit status zero after the payload.
    Success,
    /// Non-zero exit status after the payload.
    Failure,
    /// End of stream without an exit message.
    MissingExit,
    /// An unparseable message after the payload.
    Malformed,
    /// A read error after the payload.
    ReadError,
    /// Enough empty lines to hit the empty-line limit.
    EmptyLineLimit,
}

/// A reader returning scripted bytes and then optionally a read error.
struct EndingReader {
    /// Bytes still to hand out.
    bytes: Vec<u8>,
    /// Offset of the next unread byte.
    cursor: usize,
    /// Whether the reader errors after exhausting its bytes.
    fails_at_end: bool,
}

impl EndingReader {
    /// Builds a reader for `ending`.
    fn new(ending: Ending) -> Self {
        let mut bytes = stream_line(PAYLOAD);
        let fails_at_end = match ending {
            Ending::Success => {
                bytes.extend_from_slice(&exit_line(0));
                false
            }
            Ending::Failure => {
                bytes.extend_from_slice(&exit_line(3));
                false
            }
            Ending::MissingExit => false,
            Ending::Malformed => {
                bytes.extend_from_slice(b"this is not json\n");
                false
            }
            Ending::ReadError => true,
            Ending::EmptyLineLimit => {
                bytes.extend(std::iter::repeat_n(b'\n', crate::EMPTY_LINE_LIMIT));
                false
            }
        };
        Self {
            bytes,
            cursor: 0,
            fails_at_end,
        }
    }
}

impl Read for EndingReader {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let remaining = self.bytes.len().saturating_sub(self.cursor);
        if remaining == 0 {
            if self.fails_at_end {
                return Err(io::Error::other("scripted read failure"));
            }
            return Ok(0);
        }
        let count = buffer.len().min(remaining);
        let Some(source) = self
            .bytes
            .get(self.cursor..self.cursor.saturating_add(count))
        else {
            return Err(io::Error::other("scripted cursor out of bounds"));
        };
        let Some(target) = buffer.get_mut(..count) else {
            return Err(io::Error::other("read buffer shorter than requested"));
        };
        target.copy_from_slice(source);
        self.cursor = self.cursor.saturating_add(count);
        Ok(count)
    }
}

/// Builds a JSON Lines stream message line.
fn stream_line(data: &str) -> Vec<u8> {
    let line = serde_json::json!({
        "kind": "stream",
        "stream": "stdout",
        "data": data,
    });
    format!("{line}\n").into_bytes()
}

/// Builds a JSON Lines exit message line.
fn exit_line(status: i32) -> Vec<u8> {
    format!("{{\"kind\":\"exit\",\"status\":{status}}}\n").into_bytes()
}

/// A probe reporting all three streams as a one-row terminal.
struct OneRowTerminal;

impl StreamProbe for OneRowTerminal {
    fn is_terminal(&self, _stream: StandardStream) -> bool { true }

    fn size(&self, _stream: StandardStream) -> Option<(u16, u16)> { Some((100, 1)) }
}

/// Builds host facts for a one-row terminal with paging available.
fn paging_facts() -> HostFacts {
    let mut environment = mockable::MockEnv::new();
    environment.expect_string().returning(|key| match key {
        "TERM" => Some(String::from("xterm-256color")),
        "LANG" => Some(String::from("en_GB.UTF-8")),
        _ => None,
    });
    HostFacts::probe(&environment, &OneRowTerminal)
}

/// Builds a definitions renderer whose policy permits paging.
fn renderer(localizer: &dyn Localizer) -> DefinitionsRenderer<'_> {
    let facts = paging_facts();
    let settings = RenderSettings::new(
        &weaver_config::PresentationConfig::default(),
        weaver_config::PresentationOverrides::default(),
    );
    DefinitionsRenderer {
        policy: resolve(settings, &facts, ResolvedOutputFormat::Human),
        localizer,
        sources: &SOURCES,
    }
}

/// Reads a response for `ending` and returns the response and both streams.
fn read_ending(ending: Ending, localizer: &dyn Localizer) -> ReadEnding {
    let renderer = renderer(localizer);
    let mut reader = EndingReader::new(ending);
    let mut stdin = io::empty();
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let facts = paging_facts();
    let mut io = IoStreams::new(&mut stdin, &mut stdout, &mut stderr, facts);
    let context = OutputContext::new("observe", "get-definition", Vec::new());
    let settings = OutputSettings {
        mode: OutputMode::Definitions(&renderer),
        context: &context,
    };
    let response = forward_response_into_streams(
        &mut reader,
        &mut io,
        settings,
        crate::daemon_output::ForwardControls {
            line_limit: MAX_RESPONSE_LINE_BYTES,
            progress: None::<crate::presentation::ProgressWriter<crate::presentation::SystemClock>>,
        },
    );
    let document = collected_document(settings, response.payload, response.rows);
    ReadEnding {
        status: response.status,
        document,
        stdout: String::from_utf8_lossy(&stdout).into_owned(),
        stderr: String::from_utf8_lossy(&stderr).into_owned(),
    }
}

/// Returns whether `ending` reports a successful daemon status.
const fn is_success(ending: Ending) -> bool { matches!(ending, Ending::Success) }

/// The response and streams read from an `EndingReader`.
struct ReadEnding {
    /// The daemon's exit status, or the error that ended the stream.
    status: Result<i32, crate::AppError>,
    /// The rendered definitions document awaiting delivery.
    document: Option<CollectedDocument>,
    /// Bytes written to standard output during reading.
    stdout: String,
    /// Bytes written to standard error during reading.
    stderr: String,
}

/// Returns whether `ending` produced an error status.
const fn is_error(ending: Ending) -> bool {
    matches!(
        ending,
        Ending::MissingExit | Ending::Malformed | Ending::ReadError | Ending::EmptyLineLimit
    )
}

#[rstest]
fn every_ending_collects_text_and_forwards_its_status(
    #[values(
        Ending::Success,
        Ending::Failure,
        Ending::MissingExit,
        Ending::Malformed,
        Ending::ReadError,
        Ending::EmptyLineLimit
    )]
    ending: Ending,
) {
    let localizer = NoOpLocalizer;
    let response = read_ending(ending, &localizer);
    assert_eq!(
        response.stdout, "",
        "definitions output is delivered by the caller"
    );
    let document = response
        .document
        .expect("collected text must survive every ending");
    assert!(
        document.text.lines().count() > 1,
        "the document must exceed one row: {:?}",
        document.text
    );
    assert!(document.may_page, "the policy permits paging");
    assert_eq!(document.rows, Some(1), "the terminal reports one row");
    if is_error(ending) {
        assert!(response.status.is_err(), "the ending must report an error");
    } else if ending == Ending::Failure {
        assert_eq!(response.status.ok(), Some(3));
    } else {
        assert_eq!(response.status.ok(), Some(0));
    }
    if ending != Ending::EmptyLineLimit {
        assert_eq!(
            response.stderr, "",
            "reading and rendering write no stderr for a structured payload"
        );
    }
}

#[test]
fn deliverer_writes_deferred_payload_notice_before_stdout() {
    let localizer = NoOpLocalizer;
    let document = CollectedDocument {
        text: String::from("delivered line\n"),
        may_page: false,
        rows: None,
        payload_notice: Some(Message::PayloadMalformed),
    };
    let mut pager = MockPager::new();
    let mut stdout: Vec<u8> = Vec::new();
    let mut stderr: Vec<u8> = Vec::new();
    let mut deliverer = Deliverer::new(&mut pager, &mut stdout, &mut stderr, &localizer);
    deliverer
        .deliver(&document, true)
        .expect("delivery succeeds");
    assert_eq!(
        String::from_utf8(stderr).expect("stderr is UTF-8"),
        format!(
            "{}\n",
            messages::render(&localizer, Message::PayloadMalformed).as_str()
        ),
        "the deferred notice is written once to standard error"
    );
    assert_eq!(
        String::from_utf8(stdout).expect("stdout is UTF-8"),
        "delivered line\n",
        "the document text is written to standard output"
    );
}

mod delivery_invariants;
mod notice_ordering;
