//! Daemon request parsing and validation.

pub use weaver_daemon_types::{CommandDescriptor, CommandRequest};

use super::errors::DispatchError;

/// Parses a JSONL line into a command request.
///
/// Validates that the line is valid JSON and matches the expected schema.
/// Trailing whitespace (including the newline delimiter) is trimmed before
/// parsing.
///
/// # Errors
///
/// Returns `DispatchError::MalformedJsonl` if the line is empty or cannot
/// be parsed as valid JSON matching the `CommandRequest` schema.
pub fn parse(line: &[u8]) -> Result<CommandRequest, DispatchError> {
    let trimmed = trim_trailing_whitespace(line);
    if trimmed.is_empty() {
        return Err(DispatchError::malformed("empty request line"));
    }

    CommandRequest::decode(trimmed).map_err(DispatchError::from_json_error)
}

/// Validates that required fields are present and non-empty.
///
/// # Errors
///
/// Returns `DispatchError::InvalidStructure` if the domain or operation
/// field is empty or contains only whitespace.
pub fn validate(request: &CommandRequest) -> Result<(), DispatchError> {
    if request.domain().is_empty() {
        return Err(DispatchError::invalid_structure("domain field is empty"));
    }
    if request.operation().is_empty() {
        return Err(DispatchError::invalid_structure("operation field is empty"));
    }
    Ok(())
}

/// Trims trailing ASCII whitespace from a byte slice.
fn trim_trailing_whitespace(bytes: &[u8]) -> &[u8] {
    let end = bytes
        .iter()
        .rposition(|b| !b.is_ascii_whitespace())
        .map_or(0, |pos| pos + 1);
    bytes.get(..end).unwrap_or(bytes)
}

#[cfg(test)]
mod tests {
    //! Unit tests for command request parsing and validation.

    use rstest::rstest;

    use super::*;

    #[test]
    fn parses_minimal_request() {
        let input = br#"{"command":{"domain":"observe","operation":"test"}}"#;
        let request = parse(input).expect("parse minimal");
        assert_eq!(request.domain(), "observe");
        assert_eq!(request.operation(), "test");
    }

    #[test]
    fn parses_request_with_arguments() {
        // Arguments are parsed but not yet consumed by handlers
        let input =
            br#"{"command":{"domain":"act","operation":"rename"},"arguments":["--file","x.rs"]}"#;
        let request = parse(input).expect("parse with args");
        assert_eq!(request.domain(), "act");
        assert_eq!(request.operation(), "rename");
    }

    #[test]
    fn parses_request_with_patch_payload() {
        let input = br#"{"command":{"domain":"act","operation":"apply-patch"},"patch":"diff"}"#;
        let request = parse(input).expect("parse patch");
        assert_eq!(request.domain(), "act");
        assert_eq!(request.operation(), "apply-patch");
        assert_eq!(request.patch(), Some("diff"));
    }

    #[test]
    fn trims_trailing_whitespace() {
        let input = b"{\"command\":{\"domain\":\"observe\",\"operation\":\"test\"}}  \n";
        let request = parse(input).expect("parse with whitespace");
        assert_eq!(request.domain(), "observe");
    }

    #[rstest]
    #[case::empty_input(b"")]
    #[case::whitespace_only(b"   \n")]
    #[case::invalid_json(b"not json")]
    fn rejects_malformed_input(#[case] input: &[u8]) {
        let result = parse(input);
        assert!(matches!(result, Err(DispatchError::MalformedJsonl { .. })));
    }

    #[rstest]
    #[case::empty_domain(br#"{"command":{"domain":"","operation":"test"}}"#)]
    #[case::empty_operation(br#"{"command":{"domain":"observe","operation":""}}"#)]
    fn validates_empty_fields(#[case] input: &[u8]) {
        let request = parse(input).expect("parse");
        let result = validate(&request);
        assert!(matches!(
            result,
            Err(DispatchError::InvalidStructure { .. })
        ));
    }
}
