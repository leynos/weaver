//! Ports and boundary errors for the `observe graph-slice` handler.
//!
//! The handler owns the slice policy — which positions to probe, how the card
//! budget partitions, and when enrichment runs — while the adapters in this
//! directory perform the infrastructure work that policy depends on: resolving
//! and reading the requested file inside the workspace boundary, and reaching
//! the Tree-sitter extractor and LSP host through the daemon's backend registry.
//! Defining the ports beside the orchestration that consumes them keeps the
//! dependency direction pointing inward: the orchestration names neither
//! `std::io`, `url`, nor `FusionBackends` outside the adapter modules. The
//! composition root `handle` still accepts the response writer and the fused
//! backend registry, because that is where the production adapters are wired.
//!
//! **Ownership and reuse policy:** [`SourceAdapter`] and [`BackendAdapter`] are
//! private to `graph_slice`. They exist so the orchestration can be tested with
//! stub adapters and so infrastructure failures stop at one boundary. Sibling
//! handlers (`get-card`, `get-definition`) keep their direct backend access
//! until a second consumer justifies promoting these traits; do not move them
//! to a shared dispatch port in anticipation of one.

use std::path::PathBuf;

use thiserror::Error;
use weaver_cards::{SymbolCard, TreeSitterCardExtractor};

use crate::dispatch::{errors::DispatchError, observe::enrich::EnrichmentOutcome};

/// A source file resolved from a document URI, ready for card extraction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ResolvedSource {
    /// URI-derived file path kept for extraction and symbol identity.
    pub(super) path: PathBuf,
    /// Source text read through the workspace capability.
    pub(super) content: String,
}

/// Failure raised while resolving or reading a slice source.
///
/// These are domain errors: the handler converts them into a [`DispatchError`]
/// through the [`From`] implementation below. Client-attributable failures — a
/// malformed URI, a scheme other than `file`, a missing or unreadable file, or
/// a target outside the workspace — become `InvalidArguments` with messages
/// that name only the file's final path component, so absolute daemon paths
/// never reach the client. A stale workspace binding and a lost workspace
/// prefix are internal faults, because the client cannot fix them.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub(super) enum SourceError {
    /// The document URI could not be parsed.
    #[error("invalid URI: {0}")]
    InvalidUri(String),
    /// The URI does not use the `file` scheme.
    #[error("unsupported URI scheme '{0}': expected a file URI")]
    UnsupportedScheme(String),
    /// The URI cannot be represented as a local filesystem path.
    #[error("URI is not a valid file path")]
    InvalidPath,
    /// The target could not be canonicalized or read through the workspace.
    #[error("unable to read source file '{filename}': {reason}")]
    ReadFailure {
        /// Final path component of the requested file.
        filename: String,
        /// Operating-system explanation for the failure.
        reason: String,
    },
    /// The canonical target resolves outside the workspace boundary.
    #[error("unable to access '{filename}': path resolves outside workspace boundary")]
    OutsideWorkspace {
        /// Final path component of the requested file.
        filename: String,
    },
    /// The retained workspace root no longer names the opened capability.
    #[error("workspace root no longer names the retained directory: {reason}")]
    StaleWorkspace {
        /// Operating-system explanation for the mismatch.
        reason: String,
    },
    /// A validated canonical path lost its workspace prefix.
    #[error("validated source path lost its workspace prefix")]
    PrefixLoss,
}

/// Resolves a request URI into readable slice source text.
///
/// Implementations own URI parsing, scheme validation, workspace-boundary
/// validation, path conversion, and the capability-scoped read. The
/// orchestration sees only [`ResolvedSource`] or a [`SourceError`], which is
/// what keeps those infrastructure concerns out of the policy code.
pub(super) trait SourceAdapter {
    /// Resolves and reads the source identified by `uri`.
    ///
    /// # Errors
    ///
    /// Returns a [`SourceError`] describing why `uri` could not be resolved to
    /// readable source text inside the workspace.
    fn resolve_source(&self, uri: &str) -> Result<ResolvedSource, SourceError>;
}

/// Provides the extraction and enrichment facilities the slice policy needs.
///
/// Implementations adapt the daemon's fused backend registry. The handler asks
/// for an extractor and requests enrichment; it does not know how either is
/// provisioned or started.
pub(super) trait BackendAdapter {
    /// Returns a handle to the Tree-sitter card extractor.
    fn card_extractor(&self) -> TreeSitterCardExtractor;

    /// Attempts LSP enrichment of `card` using `source` for position mapping.
    ///
    /// The call is best-effort: an unavailable or unhelpful LSP host is
    /// reported as [`EnrichmentOutcome::Degraded`] and leaves `card` unchanged.
    fn try_enrich_card(&mut self, card: &mut SymbolCard, source: &str) -> EnrichmentOutcome;
}

impl From<SourceError> for DispatchError {
    fn from(error: SourceError) -> Self {
        let message = error.to_string();
        match error {
            SourceError::StaleWorkspace { .. } | SourceError::PrefixLoss => Self::internal(message),
            _ => Self::invalid_arguments(message),
        }
    }
}
