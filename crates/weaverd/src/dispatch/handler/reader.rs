//! Bounded request-line readers used by the dispatch handler.
//!
//! The handler uses this module to read one JSONL request line at a time while
//! enforcing `JSONL_REQUEST_MAX_LINE_BYTES`. Oversized requests are mapped to
//! `DispatchError::RequestTooLarge` so the caller can emit the size-specific
//! log message and response path.

use std::io::{self, BufReader};

use weaver_daemon_types::JSONL_REQUEST_MAX_LINE_BYTES;
use weaver_framing::{EofPolicy, RecordError, read_record};

use crate::{dispatch::errors::DispatchError, transport::ConnectionStream};

/// Reads a bounded JSONL request line from the stream.
///
/// Returns `Ok(None)` if the client disconnects without sending data.
/// Returns `Ok(Some(bytes))` when a complete line is received, or when EOF
/// arrives after partial data has already been buffered. Returns
/// `DispatchError::RequestTooLarge` once the buffered request body crosses
/// `JSONL_REQUEST_MAX_LINE_BYTES`, before a newline is seen.
pub(super) fn read_request_line(
    stream: &mut ConnectionStream,
) -> Result<Option<Vec<u8>>, DispatchError> {
    // A connection owns exactly one request. Preserve the previous read
    // granularity for the observed size on rejection.
    let mut reader = BufReader::with_capacity(1024, stream);
    read_record(
        &mut reader,
        JSONL_REQUEST_MAX_LINE_BYTES,
        EofPolicy::AllowPartial,
    )
    .map_err(|error| match error {
        RecordError::Io(source) => DispatchError::Io(source),
        RecordError::TooLarge { size, limit } => DispatchError::request_too_large(size, limit),
        RecordError::Unterminated => DispatchError::Io(io::ErrorKind::UnexpectedEof.into()),
    })
}

/// Selects the log message associated with a request-read failure.
///
/// `DispatchError::RequestTooLarge` uses the size-specific rejection text so
/// handler logs distinguish over-limit requests from generic I/O failures.
pub(super) const fn read_error_message(error: &DispatchError) -> &'static str {
    if matches!(error, DispatchError::RequestTooLarge { .. }) {
        "request rejected: size exceeded"
    } else {
        "failed to read request"
    }
}
