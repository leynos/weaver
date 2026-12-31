//! Synchronous LSP framing. Retain the reader across frames and discard it
//! after an error, since the next frame boundary may then be unknown.

use std::io::{self, BufRead, Write};

use crate::{EofPolicy, RecordError, admitted_size, read_record};

mod limits;
use limits::{BODY, HEADERS, LINE, line_budget, parse_length};

/// Failure to receive one LSP frame.
#[derive(Debug, thiserror::Error)]
pub enum FrameError {
    /// Stream failure or premature EOF.
    #[error(transparent)]
    Io(#[from] io::Error),
    /// No recognized length before the separator.
    #[error("LSP message missing Content-Length header")]
    MissingLength,
    /// Malformed length or exceeded byte budget.
    #[error("invalid Content-Length or LSP frame exceeds byte limit")]
    InvalidHeader,
}

/// Writes a complete frame and flushes once.
///
/// # Errors
///
/// Refuses oversized bodies before writing. Otherwise propagates I/O errors.
///
/// ```
/// let mut bytes = Vec::new();
/// weaver_framing::lsp::write_frame(&mut bytes, b"{}")?;
/// assert_eq!(bytes, b"Content-Length: 2\r\n\r\n{}");
/// # Ok::<(), std::io::Error>(())
/// ```
pub fn write_frame(writer: &mut impl Write, body: &[u8]) -> io::Result<()> {
    if body.len() > BODY {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "oversized LSP body",
        ));
    }
    let header = format!("Content-Length: {}\r\n\r\n", body.len());
    writer.write_all(header.as_bytes())?;
    writer.write_all(body)?;
    writer.flush()
}

/// Reads exactly one bounded frame without decoding the body.
///
/// # Errors
///
/// Returns a framing or I/O error for invalid or truncated input.
///
/// ```
/// let mut input = &b"Content-Length: 2\r\n\r\n{}more"[..];
/// assert_eq!(weaver_framing::lsp::read_frame(&mut input)?, b"{}");
/// assert_eq!(input, b"more");
/// # Ok::<(), weaver_framing::lsp::FrameError>(())
/// ```
pub fn read_frame(reader: &mut impl BufRead) -> Result<Vec<u8>, FrameError> {
    read_frame_with_diagnostics(reader, |_, _| {})
}

/// Read one frame and report a static refusal category and configured byte limit.
///
/// The callback runs once on admission failure, before body allocation or I/O.
/// Adapters own logging and error presentation. No untrusted header is exposed.
///
/// # Errors
///
/// Returns the same errors as [`read_frame`].
///
/// ```
/// let mut input = &b"\r\n"[..];
/// let mut category = None;
/// assert!(
///     weaver_framing::lsp::read_frame_with_diagnostics(&mut input, |name, _| category =
///         Some(name))
///     .is_err()
/// );
/// assert_eq!(category, Some("missing_length"));
/// ```
pub fn read_frame_with_diagnostics(
    reader: &mut impl BufRead,
    mut refused: impl FnMut(&'static str, usize),
) -> Result<Vec<u8>, FrameError> {
    let length = read_length(reader, &mut refused)?;
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    Ok(body)
}

/// Translate record errors at the LSP boundary. For example, an empty
/// stream while waiting for the blank separator is a premature EOF.
fn read_header_line(reader: &mut impl BufRead, budget: usize) -> Result<Vec<u8>, FrameError> {
    match read_record(reader, budget, EofPolicy::RequireLf) {
        Ok(Some(bytes)) => Ok(bytes),
        Err(RecordError::Io(error)) => Err(error.into()),
        Err(RecordError::TooLarge { .. }) => Err(FrameError::InvalidHeader),
        Ok(None) | Err(RecordError::Unterminated) => {
            Err(io::Error::from(io::ErrorKind::UnexpectedEof).into())
        }
    }
}

/// Charge the separator and every ignored field against the same budget.
fn read_length(
    reader: &mut impl BufRead,
    refused: &mut impl FnMut(&'static str, usize),
) -> Result<usize, FrameError> {
    let mut length = None;
    let mut used = 0;
    loop {
        let budget = line_budget(used).ok_or_else(|| {
            refused("header_limit", HEADERS);
            FrameError::InvalidHeader
        })?;
        let bytes = read_header_line(reader, budget).inspect_err(|error| {
            if matches!(error, FrameError::InvalidHeader) {
                refused(
                    if budget == LINE {
                        "line_limit"
                    } else {
                        "header_limit"
                    },
                    if budget == LINE { LINE } else { HEADERS },
                );
            }
        })?;
        used = admitted_size(used, bytes.len(), HEADERS).ok_or(FrameError::InvalidHeader)?;
        let line = std::str::from_utf8(&bytes)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?
            .trim();
        if line.is_empty() {
            return length.ok_or_else(|| {
                refused("missing_length", HEADERS);
                FrameError::MissingLength
            });
        }
        if let Some(value) = line.strip_prefix("Content-Length: ") {
            length = Some(parse_length(value.as_bytes()).ok_or_else(|| {
                let numeric = !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit());
                refused(
                    if numeric {
                        "body_limit"
                    } else {
                        "malformed_length"
                    },
                    BODY,
                );
                FrameError::InvalidHeader
            })?);
        }
    }
}

#[cfg(test)]
mod tests;
