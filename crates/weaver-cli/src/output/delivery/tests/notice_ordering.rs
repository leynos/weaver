//! Buffered ordering tests for deferred payload notices.
//!
//! A caller may supply buffered standard-error writers through `IoStreams`.
//! These tests prove that a deferred malformed-payload notice is flushed
//! before the document reaches standard output or a pager, so buffering can
//! never reorder the notice behind delivered text.

use std::{
    cell::RefCell,
    io::{self, Write},
    rc::Rc,
};

use ortho_config::{Localizer, NoOpLocalizer};
use rstest::rstest;

use crate::output::{
    delivery::{CollectedDocument, Deliverer, MockPager, Pager, PagerOutcome},
    messages::{self, Message},
};

/// Event log shared by the buffered test streams.
type EventLog = Rc<RefCell<Vec<String>>>;

/// A buffered writer that records each flushed payload into a shared log.
struct BufferedLogWriter {
    /// Label prefix for events recorded by this writer.
    label: &'static str,
    /// Bytes awaiting the next flush.
    buffer: Vec<u8>,
    /// Shared event log.
    log: EventLog,
}

impl BufferedLogWriter {
    /// Builds a writer labelled `label` that records flushes into `log`.
    fn new(label: &'static str, log: EventLog) -> Self {
        Self {
            label,
            buffer: Vec::new(),
            log,
        }
    }
}

impl Write for BufferedLogWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.buffer.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        if self.buffer.is_empty() {
            return Ok(());
        }
        let text = String::from_utf8(std::mem::take(&mut self.buffer))
            .map_err(|error| io::Error::other(error.to_string()))?;
        self.log
            .borrow_mut()
            .push(format!("{}:{}", self.label, text));
        Ok(())
    }
}

/// A pager that records each invocation into the shared event log.
struct RecordingPager {
    /// Shared event log.
    log: EventLog,
}

impl Pager for RecordingPager {
    fn page(&mut self, text: &str) -> PagerOutcome {
        self.log.borrow_mut().push(format!("pager:{text}"));
        PagerOutcome::Delivered
    }

    fn stays_silent_when_not_started(&self) -> bool { false }
}

/// Which sink receives the document after the deferred notice.
enum Sink {
    /// Deliver directly to standard output without paging.
    Stdout,
    /// Deliver through a pager because the document exceeds the rows.
    Pager,
}

impl Sink {
    /// Returns the document and paging facts that select this sink.
    fn document(&self) -> CollectedDocument {
        match self {
            Self::Stdout => CollectedDocument {
                text: String::from("delivered line\n"),
                may_page: false,
                rows: None,
                payload_notice: Some(Message::PayloadMalformed),
            },
            Self::Pager => CollectedDocument {
                text: String::from("line one\nline two\n"),
                may_page: true,
                rows: Some(1),
                payload_notice: Some(Message::PayloadMalformed),
            },
        }
    }

    /// Returns the log event emitted when the document reaches its sink.
    fn delivery_event(&self) -> String {
        match self {
            Self::Stdout => String::from("stdout:delivered line\n"),
            Self::Pager => String::from("pager:line one\nline two\n"),
        }
    }

    /// Returns the assertion message naming the required flush ordering.
    const fn ordering_message(&self) -> &'static str {
        match self {
            Self::Stdout => "the buffered notice must flush before the document is delivered",
            Self::Pager => "the buffered notice must flush before the pager is invoked",
        }
    }
}

/// Returns the rendered malformed-payload notice line.
fn malformed_notice(localizer: &dyn Localizer) -> String {
    format!(
        "{}\n",
        messages::render(localizer, Message::PayloadMalformed).as_str()
    )
}

#[rstest]
#[case::stdout(Sink::Stdout)]
#[case::pager(Sink::Pager)]
fn buffered_payload_notice_is_flushed_before_delivery(#[case] sink: Sink) {
    let localizer = NoOpLocalizer;
    let log: EventLog = Rc::new(RefCell::new(Vec::new()));
    let document = sink.document();
    let mut mock_pager = MockPager::new();
    let mut recording_pager = RecordingPager {
        log: Rc::clone(&log),
    };
    let mut stdout = BufferedLogWriter::new("stdout", Rc::clone(&log));
    let mut stderr = BufferedLogWriter::new("stderr", Rc::clone(&log));
    {
        let mut deliverer = match sink {
            Sink::Stdout => Deliverer::new(&mut mock_pager, &mut stdout, &mut stderr, &localizer),
            Sink::Pager => {
                Deliverer::new(&mut recording_pager, &mut stdout, &mut stderr, &localizer)
            }
        };
        deliverer
            .deliver(&document, true)
            .expect("delivery succeeds");
    }
    assert_eq!(
        *log.borrow(),
        vec![
            format!("stderr:{}", malformed_notice(&localizer)),
            sink.delivery_event(),
        ],
        "{}",
        sink.ordering_message()
    );
}
