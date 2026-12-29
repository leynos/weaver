//! Framing and decoding of inbound LSP responses for the E2E client.

use std::io::BufRead;

use super::LspClientError;
use crate::jsonrpc::Response;

/// Reads one framed LSP response per its `Content-Length` header.
pub(super) fn read_response(reader: &mut impl BufRead) -> Result<Response, LspClientError> {
    let buffer = weaver_framing::lsp::read_frame(reader).map_err(|error| {
        LspClientError::Io(match error {
            weaver_framing::lsp::FrameError::Io(source) => source,
            other => std::io::Error::new(std::io::ErrorKind::InvalidData, other),
        })
    })?;
    let content = String::from_utf8(buffer).map_err(|error| {
        LspClientError::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("invalid UTF-8 in response: {error}"),
        ))
    })?;
    serde_json::from_str(&content).map_err(LspClientError::Json)
}
