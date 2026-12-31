//! Response serialization helpers for the dispatch loop.
//!
//! This module provides the `DaemonMessage` type and `ResponseWriter` helper
//! for streaming JSONL responses back to clients. The message format matches
//! the protocol expected by `weaver-cli`.

use std::io::Write;

use serde::Serialize;
#[cfg(test)]
use serde::de::DeserializeOwned;
pub use weaver_daemon_types::DaemonMessage;
// Re-export the wire-protocol constant for internal and test use.
pub use weaver_daemon_types::UNKNOWN_OPERATION_TYPE;
use weaver_daemon_types::{ResponseBuffer, ResponseRecords};

use super::errors::DispatchError;

/// Writer that serializes daemon messages to a stream.
///
/// The writer handles JSONL framing (appending newlines) and provides
/// convenience methods for common message patterns.
pub struct ResponseWriter<W> {
    /// Destination stream that receives the framed JSONL payloads.
    writer: ResponseRecords<W>,
}

/// JSON payload describing an unrecognized operation to the client.
#[derive(Debug, Serialize)]
struct UnknownOperationPayload<'a> {
    /// Literal status marker rendered as `"error"` on the wire.
    status: &'static str,
    /// Wire discriminator identifying the payload kind.
    #[serde(rename = "type")]
    kind: &'static str,
    /// Structured detail naming the offending operation.
    details: UnknownOperationDetails<'a>,
}

/// Details of an unrecognized operation, including the operations that are known.
#[derive(Debug, Serialize)]
struct UnknownOperationDetails<'a> {
    /// Domain in which the operation was requested.
    domain: &'a str,
    /// Operation token supplied by the client.
    operation: &'a str,
    /// Operations the domain recognizes.
    known_operations: &'a [&'static str],
}

impl ResponseWriter<ResponseBuffer> {
    /// Collect validated records for publication outside the backend lock.
    pub(crate) const fn buffered() -> Self {
        Self {
            writer: ResponseRecords::buffered(),
        }
    }
}

impl<W: Write> ResponseWriter<W> {
    /// Creates a new response writer wrapping the given output stream.
    pub const fn new(writer: W) -> Self {
        Self {
            writer: ResponseRecords::new(writer),
        }
    }

    /// Writes a daemon message as a JSONL line.
    ///
    /// # Errors
    ///
    /// Returns an error if serialization or writing fails.
    pub fn write_message(&mut self, message: &DaemonMessage) -> Result<(), DispatchError> {
        self.writer.send(message)?;
        Ok(())
    }

    /// Writes a stream message to stdout.
    ///
    /// # Errors
    ///
    /// Returns an error if writing fails.
    pub fn write_stdout(&mut self, data: impl Into<String>) -> Result<(), DispatchError> {
        self.write_message(&DaemonMessage::stdout(data))
    }

    /// Writes a stream message to stderr.
    ///
    /// # Errors
    ///
    /// Returns an error if writing fails.
    pub fn write_stderr(&mut self, data: impl Into<String>) -> Result<(), DispatchError> {
        self.write_message(&DaemonMessage::stderr(data))
    }

    /// Writes an exit message and flushes the stream.
    ///
    /// # Errors
    ///
    /// Returns an error if writing or flushing fails.
    pub fn write_exit(&mut self, status: i32) -> Result<(), DispatchError> {
        self.write_message(&DaemonMessage::exit(status))?;
        Ok(())
    }

    /// Returns the refused record size for dispatch diagnostics.
    pub(crate) fn refused_size(&self) -> Option<usize> { self.writer.refused_size() }

    /// Writes pre-serialized daemon response bytes and flushes the stream.
    ///
    /// # Errors
    ///
    /// Returns an error if writing or flushing fails.
    pub(crate) fn write_buffered(
        &mut self,
        response: &ResponseWriter<ResponseBuffer>,
    ) -> Result<(), DispatchError> {
        self.writer.append(&response.writer)?;
        Ok(())
    }

    /// Writes an error message to stderr followed by an exit message.
    ///
    /// For `DispatchError::UnknownOperation`, this emits a structured JSON
    /// payload via `write_unknown_operation_error(...)` and `write_stderr(...)`
    /// so clients can render the canonical `known_operations` list. All other
    /// errors write the error's display representation to stderr. In every
    /// case, the method then sends an exit message using `error.exit_status()`
    /// via `write_exit(...)`.
    ///
    /// # Errors
    ///
    /// Returns an error if writing fails.
    pub fn write_error(&mut self, error: &DispatchError) -> Result<(), DispatchError> {
        match error {
            DispatchError::UnknownOperation {
                domain,
                operation,
                known_operations,
            } => self.write_unknown_operation_error(domain, operation, known_operations)?,
            _ => self.write_stderr(format!("error: {error}\n"))?,
        }
        self.write_exit(error.exit_status())
    }

    /// Writes the structured unknown-operation error payload to stderr.
    ///
    /// # Errors
    ///
    /// Returns an error if serializing the payload or writing it to the
    /// response stream fails.
    fn write_unknown_operation_error(
        &mut self,
        domain: &str,
        operation: &str,
        known_operations: &'static [&'static str],
    ) -> Result<(), DispatchError> {
        let payload = UnknownOperationPayload {
            status: "error",
            kind: UNKNOWN_OPERATION_TYPE,
            details: UnknownOperationDetails {
                domain,
                operation,
                known_operations,
            },
        };
        let data = serde_json::to_string(&payload)?;
        self.write_stderr(data)
    }
}

#[cfg(test)]
pub(crate) fn parse_stderr_json_payload<T>(line: &str) -> Option<T>
where
    T: DeserializeOwned,
{
    let envelope: serde_json::Value = serde_json::from_str(line).ok()?;
    let kind = envelope.get("kind").and_then(serde_json::Value::as_str);
    let stream = envelope.get("stream").and_then(serde_json::Value::as_str);
    if kind != Some("stream") || stream != Some("stderr") {
        return None;
    }
    envelope
        .get("data")
        .and_then(serde_json::Value::as_str)
        .and_then(|data| serde_json::from_str::<T>(data).ok())
}

#[cfg(test)]
mod tests {
    //! Unit tests for response writing and formatting.

    use super::*;

    #[test]
    fn writes_exit_message() {
        let mut output = Vec::new();
        let mut writer = ResponseWriter::new(&mut output);
        writer.write_exit(0).expect("write exit");

        let response = String::from_utf8(output).expect("valid utf8");
        assert!(response.contains(r#""kind":"exit""#));
        assert!(response.contains(r#""status":0"#));
        assert!(response.ends_with('\n'));
    }

    #[test]
    fn writes_stdout_stream() {
        let mut output = Vec::new();
        let mut writer = ResponseWriter::new(&mut output);
        writer.write_stdout("result data").expect("write stdout");

        let response = String::from_utf8(output).expect("valid utf8");
        assert!(response.contains(r#""stream":"stdout""#));
        assert!(response.contains(r#""data":"result data""#));
    }

    #[test]
    fn writes_stderr_stream() {
        let mut output = Vec::new();
        let mut writer = ResponseWriter::new(&mut output);
        writer.write_stderr("error text").expect("write stderr");

        let response = String::from_utf8(output).expect("valid utf8");
        assert!(response.contains(r#""stream":"stderr""#));
        assert!(response.contains(r#""data":"error text""#));
    }

    #[test]
    fn write_error_includes_status() {
        let mut output = Vec::new();
        let mut writer = ResponseWriter::new(&mut output);
        let error = DispatchError::unknown_domain("bogus");
        writer.write_error(&error).expect("write error");

        let response = String::from_utf8(output).expect("valid utf8");
        assert!(response.contains("unknown domain"));
        assert!(response.contains(r#""status":1"#));
    }

    #[test]
    fn write_error_serializes_unknown_operation_payload() {
        let mut output = Vec::new();
        let mut writer = ResponseWriter::new(&mut output);
        let error = DispatchError::unknown_operation(
            "observe",
            "bogus",
            &["get-definition", "find-references"],
        );
        writer.write_error(&error).expect("write error");

        let response = String::from_utf8(output).expect("valid utf8");
        let payload = response
            .lines()
            .find_map(parse_stderr_json_payload::<serde_json::Value>)
            .expect("unknown-operation payload");
        assert_eq!(
            payload.pointer("/type").and_then(serde_json::Value::as_str),
            Some(UNKNOWN_OPERATION_TYPE)
        );
        assert_eq!(
            payload
                .pointer("/details/domain")
                .and_then(serde_json::Value::as_str),
            Some("observe")
        );
        assert_eq!(
            payload
                .pointer("/details/operation")
                .and_then(serde_json::Value::as_str),
            Some("bogus")
        );
        assert_eq!(
            payload.pointer("/details/known_operations"),
            Some(&serde_json::json!(["get-definition", "find-references"]))
        );
        assert!(response.contains(r#""status":1"#));
    }
}

#[cfg(test)]
mod wire_properties {
    //! Verify field ordering and framing independently of response deserialization.
    use proptest::prelude::*;

    use super::ResponseWriter;

    proptest! {
        #[test]
        fn daemon_frames_match_the_legacy_contract(
            chunks in prop::collection::vec((any::<bool>(), any::<String>()), 0..8),
            status in any::<i32>(),
        ) {
            let mut bytes = Vec::new();
            let mut writer = ResponseWriter::new(&mut bytes);
            let mut expected = String::new();
            for (is_error, data) in chunks {
                let stream = if is_error {
                    writer.write_stderr(&data)?;
                    "stderr"
                } else {
                    writer.write_stdout(&data)?;
                    "stdout"
                };
                let record = format!(
                    "{{\"kind\":\"stream\",\"stream\":\"{stream}\",\"data\":{}}}\n",
                    serde_json::to_string(&data)?
                );
                expected.push_str(&record);
            }
            writer.write_exit(status)?;
            let exit = format!("{{\"kind\":\"exit\",\"status\":{status}}}\n");
            expected.push_str(&exit);
            prop_assert_eq!(bytes, expected.as_bytes());
        }
    }
}
