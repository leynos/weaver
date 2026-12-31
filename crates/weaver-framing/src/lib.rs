//! Share bounded LF record admission across synchronous byte-stream adapters.
//!
//! Callers own their buffered reader and select whether EOF may terminate a
//! partial record. Keep that reader across records to preserve buffered bytes.
//! The CLI stages writes with `BoundedWriter`; the daemon reads through
//! `read_record`. Wire schemas and process policy belong to their callers.

use std::io::{self, BufRead, Write};

/// Policy for a non-empty final record without LF.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EofPolicy {
    /// Accept the remaining bytes.
    AllowPartial,
    /// Report a truncated record.
    RequireLf,
}

/// Failure to obtain a record. Stop consuming this stream after a failure.
#[derive(Debug, thiserror::Error)]
pub enum RecordError {
    /// The underlying stream failed.
    #[error(transparent)]
    Io(#[from] io::Error),
    /// The observed prefix already exceeds the ceiling.
    #[error("record of at least {size} bytes exceeds {limit} bytes")]
    TooLarge {
        /// Observed size including the refused chunk, saturated on overflow.
        size: usize,
        /// Inclusive byte ceiling.
        limit: usize,
    },
    /// A final record lacked its required LF.
    #[error("missing LF at end of record")]
    Unterminated,
}

mod admission;
pub use admission::admitted_size;

/// Reads through the first LF, counting and retaining its byte. Clean EOF is
/// `None`. Retain the same buffered reader for subsequent records.
///
/// # Errors
///
/// Returns a stream, size or termination error without draining the remainder.
///
/// ```
/// use weaver_framing::{EofPolicy, read_record};
/// let mut input = &b"x\ny"[..];
/// assert_eq!(
///     read_record(&mut input, 2, EofPolicy::RequireLf)?,
///     Some(b"x\n".to_vec())
/// );
/// assert_eq!(input, b"y");
/// # Ok::<(), weaver_framing::RecordError>(())
/// ```
pub fn read_record(
    reader: &mut (impl BufRead + ?Sized),
    limit: usize,
    eof: EofPolicy,
) -> Result<Option<Vec<u8>>, RecordError> {
    let mut bytes = Vec::new();
    loop {
        let chunk = match reader.fill_buf() {
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            result => result?,
        };
        if chunk.is_empty() {
            break;
        }
        let newline = memchr::memchr(b'\n', chunk);
        let prefix = newline
            .and_then(|index| chunk.get(..=index))
            .unwrap_or(chunk);
        let count = prefix.len();
        if admitted_size(bytes.len(), count, limit).is_none() {
            return Err(RecordError::TooLarge {
                size: bytes.len().saturating_add(count),
                limit,
            });
        }
        bytes.extend_from_slice(prefix);
        reader.consume(count);
        if newline.is_some() {
            return Ok(Some(bytes));
        }
    }
    match (bytes.is_empty(), eof) {
        (true, _) => Ok(None),
        (false, EofPolicy::AllowPartial) => Ok(Some(bytes)),
        (false, EofPolicy::RequireLf) => Err(RecordError::Unterminated),
    }
}

/// Stages bytes up to a ceiling, then counts and discards to preserve exact
/// encoded size diagnostics. A refused record never exposes its prefix.
///
/// ```
/// use std::io::Write;
/// let mut writer = weaver_framing::BoundedWriter::new(1);
/// writer.write_all(b"ab")?;
/// assert_eq!(writer.rejected_size(), Some(2));
/// assert!(writer.into_inner().is_empty());
/// # Ok::<(), std::io::Error>(())
/// ```
#[derive(Debug)]
pub struct BoundedWriter {
    /// Bytes retained only while the whole record fits.
    bytes: Vec<u8>,
    /// Maximum staged bytes.
    limit: usize,
    /// Saturating total after the first refusal.
    rejected: Option<usize>,
}

impl BoundedWriter {
    /// Starts a new record with an inclusive byte ceiling.
    #[must_use]
    pub const fn new(limit: usize) -> Self {
        Self {
            bytes: Vec::new(),
            limit,
            rejected: None,
        }
    }

    /// Returns the discarded record size, or `None` on success.
    #[must_use]
    pub const fn rejected_size(&self) -> Option<usize> { self.rejected }

    /// Returns the staged record or an empty vector on rejection.
    #[must_use]
    pub fn into_inner(self) -> Vec<u8> { self.bytes }
}

impl Write for BoundedWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let current = self.rejected.unwrap_or(self.bytes.len());
        if admitted_size(current, buf.len(), self.limit).is_some() && self.rejected.is_none() {
            self.bytes.extend_from_slice(buf);
        } else {
            self.rejected = Some(current.saturating_add(buf.len()));
            self.bytes.clear();
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> { Ok(()) }
}
