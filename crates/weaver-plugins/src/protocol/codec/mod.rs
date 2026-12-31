//! One-shot JSONL exchange shared by the process host and actuator plugins.

mod decision;

use std::io::{BufRead, Write};

use thiserror::Error;
use weaver_framing::{BoundedWriter, EofPolicy, RecordError, read_record};

use super::{PluginRequest, PluginResponse};
use crate::error::PluginError;

/// Budget for encoded source, rename arguments and LF.
pub const REQUEST_LIMIT: usize = 8 * 1024 * 1024;
/// Budget for old and new text, expansion, markers and LF.
pub const RESPONSE_LIMIT: usize = 3 * REQUEST_LIMIT;

/// Errors raised while dispatching plugin requests.
#[derive(Debug, Error)]
pub enum PluginDispatchError {
    /// Writing the plugin response to stdout failed.
    #[error("failed to write plugin response: {source}")]
    Write {
        /// Underlying I/O error.
        #[source]
        source: std::io::Error,
    },
    /// Serializing the response payload failed.
    #[error("failed to serialize plugin response: {source}")]
    Serialize {
        /// Underlying serialization error.
        #[source]
        source: serde_json::Error,
    },
}

/// Report admission without retaining source text or unbounded error fields.
fn refusal(plugin: &str, direction: &str, size: usize, limit: usize) {
    tracing::warn!(
        target: "weaver_plugins::process",
        plugin, direction, reason = "record_limit",
        record_bytes = size, limit_bytes = limit,
        "plugin record refused"
    );
}

/// Stage the whole line before publishing even its first byte.
fn encode(
    value: &impl serde::Serialize,
    limit: usize,
    plugin: &str,
    direction: &str,
) -> Result<Vec<u8>, serde_json::Error> {
    let mut buffer = BoundedWriter::new(limit);
    let result = serde_json::to_writer(&mut buffer, value)
        .and_then(|()| buffer.write_all(b"\n").map_err(serde_json::Error::io));
    if let Some(size) = buffer.rejected_size() {
        refusal(plugin, direction, size, limit);
        return Err(serde::ser::Error::custom(format!(
            "plugin record of {size} bytes exceeds {limit} bytes"
        )));
    }
    result?;
    Ok(buffer.into_inner())
}

/// Encode before spawning a child so refused requests need no cleanup.
pub(crate) fn encode_request(name: &str, request: &PluginRequest) -> Result<Vec<u8>, PluginError> {
    let bytes =
        encode(request, REQUEST_LIMIT, name, "request").map_err(PluginError::SerializeRequest)?;
    tracing::debug!(target: "weaver_plugins::process", plugin = name, request_bytes = bytes.len(), "encoded plugin request");
    Ok(bytes)
}

/// Decode once, preserving the original distinction between EOF and blank lines.
fn read_request(reader: &mut impl BufRead) -> Result<PluginRequest, String> {
    let bytes = read_record(reader, REQUEST_LIMIT, EofPolicy::AllowPartial)
        .map_err(|error| {
            if let RecordError::TooLarge { size, limit } = &error {
                refusal("adapter", "request", *size, *limit);
            }
            format!("failed to read request: {error}")
        })?
        .ok_or_else(|| String::from("plugin request was empty"))?;
    let text =
        std::str::from_utf8(&bytes).map_err(|error| format!("failed to read request: {error}"))?;
    serde_json::from_str(text.trim())
        .map_err(|error| format!("invalid plugin request JSON: {error}"))
}

/// Decode only a complete admitted response, including validation of all UTF-8.
pub(crate) fn read_response(
    name: &str,
    reader: &mut impl BufRead,
) -> Result<PluginResponse, PluginError> {
    let start = std::time::Instant::now();
    let invalid = |message| PluginError::InvalidOutput {
        name: name.to_owned(),
        message,
    };
    let bytes = read_record(reader, RESPONSE_LIMIT, EofPolicy::AllowPartial)
        .map_err(|error| match error {
            RecordError::Io(source) => PluginError::Io {
                name: name.to_owned(),
                source: source.into(),
            },
            RecordError::TooLarge { size, limit } => {
                refusal(name, "response", size, limit);
                invalid(format!(
                    "record of at least {size} bytes exceeds {limit} bytes"
                ))
            }
            other => invalid(other.to_string()),
        })?
        .ok_or_else(|| invalid(String::from("plugin produced no output on stdout")))?;
    tracing::debug!(
        target: "weaver_plugins::process",
        plugin = name,
        bytes_read = bytes.len(),
        elapsed_ms = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX),
        "read response from plugin stdout"
    );
    let line = std::str::from_utf8(&bytes).map_err(|error| PluginError::Io {
        name: name.to_owned(),
        source: std::io::Error::new(std::io::ErrorKind::InvalidData, error).into(),
    })?;
    serde_json::from_str(line.trim()).map_err(|err| PluginError::DeserializeResponse {
        message: format!("plugin '{name}' produced invalid JSON: {err}"),
        source: Some(err),
    })
}

/// Read one request, run its handler only on acceptance and flush one response.
///
/// # Errors
///
/// Returns an error if encoding exceeds the response budget or output fails.
///
/// ```
/// use weaver_plugins::protocol::{PluginResponse, codec::dispatch};
/// let mut output = Vec::new();
/// dispatch(
///     &mut &b""[..],
///     &mut output,
///     |_| unreachable!(),
///     |_| PluginResponse::failure(vec![]),
/// )?;
/// assert!(output.ends_with(b"\n"));
/// # Ok::<(), weaver_plugins::protocol::codec::PluginDispatchError>(())
/// ```
pub fn dispatch(
    reader: &mut impl BufRead,
    writer: &mut impl Write,
    accepted: impl FnOnce(&PluginRequest) -> PluginResponse,
    refused: impl FnOnce(String) -> PluginResponse,
) -> Result<(), PluginDispatchError> {
    let response = decision::select(read_request(reader), |request| accepted(&request), refused);
    let bytes = encode(&response, RESPONSE_LIMIT, "adapter", "response")
        .map_err(|source| PluginDispatchError::Serialize { source })?;
    writer
        .write_all(&bytes)
        .and_then(|()| writer.flush())
        .map_err(|source| PluginDispatchError::Write { source })
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tracing_tests;
