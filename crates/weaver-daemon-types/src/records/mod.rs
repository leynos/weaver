//! Single admission point for daemon response records and their buffered transfer.

use std::io::{self, BufRead, Write};

use weaver_framing::{BoundedWriter, EofPolicy, RecordError, read_record};

use crate::DaemonMessage;
mod decision;
use decision::{Decision, decide};

/// Maximum encoded response bytes per record, including LF.
pub const JSONL_RESPONSE_MAX_LINE_BYTES: usize = 8 * 1024 * 1024;

/// Read one bounded response, accepting a final unterminated line from legacy peers.
///
/// # Errors
///
/// Returns the transport error or invalid data for an oversized record.
///
/// ```
/// use weaver_daemon_types::read_response;
/// assert_eq!(read_response(&mut &b"\n"[..])?, Some(vec![b'\n']));
/// # Ok::<(), std::io::Error>(())
/// ```
pub fn read_response(reader: &mut impl BufRead) -> io::Result<Option<Vec<u8>>> {
    read_record(
        reader,
        JSONL_RESPONSE_MAX_LINE_BYTES,
        EofPolicy::AllowPartial,
    )
    .map_err(|error| match error {
        RecordError::Io(source) => source,
        other => io::Error::new(io::ErrorKind::InvalidData, other),
    })
}

/// Writes whole response records until an exit or a size refusal.
///
/// ```
/// use weaver_daemon_types::{DaemonMessage, ResponseRecords};
/// let mut bytes = Vec::new();
/// let mut output = ResponseRecords::new(&mut bytes);
/// output.send(&DaemonMessage::exit(0))?;
/// assert!(bytes.ends_with(b"\n"));
/// # Ok::<(), std::io::Error>(())
/// ```
pub struct ResponseRecords<W> {
    /// The only path to this sink is through checked records.
    sink: W,
    /// Suppress any subsequent writes, including the route's nominal status.
    finished: bool,
    /// Encoded bytes observed when a record was refused.
    refused_size: Option<usize>,
}

impl<W: Write> ResponseRecords<W> {
    /// Start a response, for example `ResponseRecords::new(Vec::new())`.
    #[must_use]
    pub const fn new(sink: W) -> Self {
        Self {
            sink,
            finished: false,
            refused_size: None,
        }
    }

    /// Returns the encoded size of a refused record for payload-free logging.
    ///
    /// For example, a fresh writer has `records.refused_size() == None`.
    #[must_use]
    pub const fn refused_size(&self) -> Option<usize> { self.refused_size }

    /// Send a message, for example `records.send(&DaemonMessage::exit(0))?`.
    /// An oversized value becomes a diagnostic followed by a failing exit.
    ///
    /// # Errors
    ///
    /// Returns encoding, transport or flush errors.
    pub fn send(&mut self, message: &DaemonMessage) -> io::Result<()> {
        let status = match message {
            DaemonMessage::Exit { status } => Some(*status),
            DaemonMessage::Stream { .. } => None,
        };
        let record = if self.finished {
            None
        } else {
            let (record, refused_size) = encode(message)?;
            self.refused_size = refused_size;
            record
        };
        match decide(self.finished, record.is_some(), status) {
            Decision::Ignore => return Ok(()),
            Decision::Refuse => self.refuse()?,
            action @ (Decision::Continue | Decision::Exit(_)) => {
                let bytes = record.ok_or_else(|| io::Error::other("missing staged record"))?;
                self.sink.write_all(&bytes)?;
                self.finished = matches!(action, Decision::Exit(_));
            }
        }
        if self.finished {
            self.sink.flush()?;
        }
        Ok(())
    }

    /// Publish an already checked buffer, for example `socket.append(&routed)?`.
    ///
    /// # Errors
    ///
    /// Returns any write or flush error.
    pub fn append(&mut self, buffer: &ResponseRecords<ResponseBuffer>) -> io::Result<()> {
        if !self.finished {
            self.sink.write_all(&buffer.sink.0)?;
            self.finished = buffer.finished;
            self.refused_size = buffer.refused_size;
            self.sink.flush()?;
        }
        Ok(())
    }

    /// Check both fixed records before sending either to avoid recursive refusal.
    fn refuse(&mut self) -> io::Result<()> {
        let diagnostic = DaemonMessage::stderr("Daemon response record exceeds the byte limit.\n");
        let ((Some(error), _), (Some(exit), _)) =
            (encode(&diagnostic)?, encode(&DaemonMessage::exit(1))?)
        else {
            return Err(io::Error::other("response limit cannot fit refusal"));
        };
        self.finished = true;
        self.sink.write_all(&error)?;
        self.sink.write_all(&exit)
    }
}

/// Stage a single record so no prefix of a rejected value reaches the client.
fn encode(message: &DaemonMessage) -> io::Result<(Option<Vec<u8>>, Option<usize>)> {
    let mut buffer = BoundedWriter::new(JSONL_RESPONSE_MAX_LINE_BYTES);
    serde_json::to_writer(&mut buffer, message)?;
    buffer.write_all(b"\n")?;
    let refused = buffer.rejected_size();
    Ok((refused.is_none().then(|| buffer.into_inner()), refused))
}

/// A buffer that can only be constructed inside a checked response writer.
pub struct ResponseBuffer(Vec<u8>);

impl Write for ResponseBuffer {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> { self.0.write(data) }
    fn flush(&mut self) -> io::Result<()> { self.0.flush() }
}

impl ResponseRecords<ResponseBuffer> {
    /// Stage a routed response with `let routed = ResponseRecords::buffered();`.
    #[must_use]
    pub const fn buffered() -> Self { Self::new(ResponseBuffer(Vec::new())) }
}

#[cfg(test)]
mod tests;
