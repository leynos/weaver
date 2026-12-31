//! Own the shared JSONL request and response envelopes for CLI and daemon adapters.
//!
//! Serde encodes the envelopes, while complete-record decoding rejects trailing
//! input and reports bounded field paths without exposing payload values. This
//! keeps both endpoints compatible and their malformed-input diagnostics private.
//!
//! `lib.rs` re-exports these types for the CLI command and output adapters and
//! the daemon dispatch request and response adapters.

use serde::{
    Deserialize,
    Serialize,
    de::{DeserializeOwned, Error as _},
};

/// Parsed command request from a client.
///
/// The request envelope contains a command descriptor identifying the domain
/// and operation, plus an optional list of arguments forwarded verbatim from
/// the CLI.
#[derive(Debug, Serialize, Deserialize)]
pub struct CommandRequest {
    /// Command identification (domain and operation).
    pub command: CommandDescriptor,
    /// Additional arguments passed to the operation handler.
    #[serde(default)]
    pub arguments: Vec<String>,
    /// Optional patch payload for `act apply-patch`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub patch: Option<String>,
}

/// Command identification within a request.
#[derive(Debug, Serialize, Deserialize)]
pub struct CommandDescriptor {
    /// The command domain (for example `observe`, `act`, `verify`).
    pub domain: String,
    /// The specific operation within the domain.
    pub operation: String,
}

impl CommandRequest {
    /// Returns the normalized domain (trimmed).
    #[must_use]
    pub fn domain(&self) -> &str { self.command.domain.trim() }

    /// Returns the normalized operation (trimmed).
    #[must_use]
    pub fn operation(&self) -> &str { self.command.operation.trim() }

    /// Returns the patch payload, if provided.
    #[must_use]
    pub fn patch(&self) -> Option<&str> { self.patch.as_deref() }

    /// Decodes one complete request, accepting legacy missing arguments.
    ///
    /// # Errors
    ///
    /// Returns a redacted diagnostic on malformed or trailing input.
    ///
    /// ```
    /// use weaver_daemon_types::CommandRequest;
    /// let request = CommandRequest::decode(br#"{"command":{"domain":"act","operation":"edit"}}"#)?;
    /// assert!(request.arguments.is_empty());
    /// # Ok::<(), serde_json::Error>(())
    /// ```
    pub fn decode(bytes: &[u8]) -> serde_json::Result<Self> { decode_record(bytes) }
}

/// Target stream for output messages.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StreamTarget {
    /// Standard output stream.
    Stdout,
    /// Standard error stream.
    Stderr,
}

/// Response messages sent to clients.
///
/// Each message is serialized as a single JSONL line. The client reads these
/// lines until it receives an `Exit` message, which signals the end of the
/// response stream.
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DaemonMessage {
    /// Streamed output data directed to stdout or stderr.
    Stream {
        /// Target stream on the client side.
        stream: StreamTarget,
        /// Text payload to write.
        data: String,
    },
    /// Terminal message signalling completion with an exit status.
    Exit {
        /// Exit status code (0 for success, non-zero for failure).
        status: i32,
    },
}

impl DaemonMessage {
    /// Creates a stdout stream message.
    #[must_use]
    pub fn stdout(data: impl Into<String>) -> Self {
        Self::Stream {
            stream: StreamTarget::Stdout,
            data: data.into(),
        }
    }

    /// Creates a stderr stream message.
    #[must_use]
    pub fn stderr(data: impl Into<String>) -> Self {
        Self::Stream {
            stream: StreamTarget::Stderr,
            data: data.into(),
        }
    }

    /// Creates an exit message with the given status code.
    #[must_use]
    pub const fn exit(status: i32) -> Self { Self::Exit { status } }

    /// Decodes one complete response, preserving signed exit statuses.
    ///
    /// # Errors
    ///
    /// Returns a redacted diagnostic on malformed or trailing input.
    ///
    /// ```
    /// use weaver_daemon_types::DaemonMessage;
    /// let message = DaemonMessage::decode(br#"{"kind":"exit","status":-1}"#)?;
    /// assert!(matches!(message, DaemonMessage::Exit { status: -1 }));
    /// # Ok::<(), serde_json::Error>(())
    /// ```
    pub fn decode(bytes: &[u8]) -> serde_json::Result<Self> { decode_record(bytes) }
}

/// Keep value-bearing Serde diagnostics out of client messages and logs.
fn decode_record<T: DeserializeOwned>(bytes: &[u8]) -> serde_json::Result<T> {
    let mut decoder = serde_json::Deserializer::from_slice(bytes);
    let value = serde_path_to_error::deserialize(&mut decoder).map_err(|error| {
        let path: String = error.path().to_string().chars().take(80).collect();
        let cause = error.inner();
        serde_json::Error::custom(format!(
            "invalid daemon record at {path} at line {} column {}",
            cause.line(),
            cause.column()
        ))
    })?;
    decoder.end()?;
    Ok(value)
}

#[cfg(test)]
mod tests {
    //! Compatibility and refusal cases independent of the encoder.
    use super::*;

    #[test]
    fn legacy_defaults_and_future_fields_are_accepted() {
        let bytes = br#"{"command":{"domain":"act","operation":"edit"},"patch":null,"future":1}"#;
        let request = CommandRequest::decode(bytes).expect("legacy request");
        assert!(request.arguments.is_empty(), "arguments default to empty");
        assert_eq!(request.patch, None, "null means absent");
        let reply = DaemonMessage::decode(br#"{"kind":"exit","status":-1,"future":true}"#);
        assert!(
            matches!(reply, Ok(DaemonMessage::Exit { status: -1 })),
            "future field"
        );
    }

    #[test]
    fn complete_input_is_required_in_both_directions() {
        let request = br#"{"command":{"domain":"act","operation":"edit"}} {}"#;
        let reply = br#"{"kind":"exit","status":0} junk"#;
        assert!(CommandRequest::decode(request).is_err(), "second record");
        assert!(DaemonMessage::decode(reply).is_err(), "trailing junk");
    }

    #[test]
    fn diagnostics_identify_the_argument_without_exposing_values() {
        let bytes = br#"{"command":{"domain":"act","operation":"edit"},
            "patch":"secret","arguments":["ok",123456]}"#;
        let error = CommandRequest::decode(bytes).expect_err("numeric argument");
        assert_eq!(error.line(), 2, "line of invalid argument");
        assert!(error.column() > 0, "column available");
        let text = error.to_string();
        assert!(text.contains("arguments[1]"), "argument index in {text}");
        assert!(!text.contains("secret"), "patch is private");
        assert!(!text.contains("123456"), "invalid value is private");
    }
}

#[cfg(test)]
#[path = "wire_properties.rs"]
mod properties;
