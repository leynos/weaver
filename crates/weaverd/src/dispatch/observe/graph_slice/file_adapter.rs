//! Filesystem-backed source adapter for `observe graph-slice`.
//!
//! This module is the handler's only doorway to the filesystem. It resolves a
//! client URI to a canonical target inside the workspace boundary, reads the
//! target through the boundary's retained directory capability, and converts
//! `url` and I/O failures into [`SourceError`] at the boundary.
//!
//! Resolution canonicalizes the requested path before checking it with
//! `starts_with` against the canonical workspace root, so symlinks and `..`
//! components cannot reach a file outside. The URI-derived path is retained for
//! extraction and symbol identity, matching `observe get-card`, while the
//! canonical relative target is used for the boundary check and the scoped
//! read. Client-facing errors name only the final path component.

use std::path::PathBuf;

use url::Url;

use super::{
    adapter::{ResolvedSource, SourceAdapter, SourceError},
    display_filename,
};
use crate::dispatch::{filesystem, workspace::WorkspaceBoundary};

/// A source that has passed workspace-boundary validation.
///
/// `path` stays in the form the client named so a file reached through an alias
/// yields the same `symbol_id` as `observe get-card`. The canonical relative
/// path travels with it so the read can be scoped to the retained workspace
/// capability without re-deriving either.
pub(super) struct ResolvedPath {
    /// Absolute path derived from the client URI, used for symbol identity.
    pub(super) path: PathBuf,
    /// Canonical target relative to the workspace root, for the scoped read.
    relative_path: PathBuf,
}

/// Reads slice sources from `file://` URIs inside the daemon workspace.
pub(super) struct FileSourceAdapter<'a> {
    /// Workspace boundary captured when the daemon started.
    workspace: &'a WorkspaceBoundary,
}

impl<'a> FileSourceAdapter<'a> {
    /// Adapts the retained workspace boundary for one handler invocation.
    #[must_use]
    pub(super) const fn new(workspace: &'a WorkspaceBoundary) -> Self { Self { workspace } }

    /// Validates that `uri` names a readable target inside the workspace.
    ///
    /// The boundary check and the later capability-scoped read use the
    /// canonical target, while the URI-derived path is kept for extraction and
    /// symbol identity.
    ///
    /// # Errors
    ///
    /// Returns a [`SourceError`] when the URI is not a `file` URI, the target
    /// cannot be canonicalized, the canonical target escapes the workspace, or
    /// the retained workspace binding is stale.
    pub(super) fn resolve(&self, uri: &Url) -> Result<ResolvedPath, SourceError> {
        if uri.scheme() != "file" {
            return Err(SourceError::UnsupportedScheme(uri.scheme().to_owned()));
        }
        let path = uri.to_file_path().map_err(|()| SourceError::InvalidPath)?;
        self.workspace
            .verify_binding()
            .map_err(|error| stale_binding(&error))?;
        let canonical_root = self.workspace.root();
        let canonical_path = path
            .canonicalize()
            .map_err(|error| SourceError::ReadFailure {
                filename: display_filename(&path).to_owned(),
                reason: error.to_string(),
            })?;
        if !canonical_path.starts_with(canonical_root) {
            return Err(SourceError::OutsideWorkspace {
                filename: display_filename(&path).to_owned(),
            });
        }
        let relative_path = canonical_path
            .strip_prefix(canonical_root)
            .map_err(|_| SourceError::PrefixLoss)?
            .to_path_buf();
        Ok(ResolvedPath {
            path,
            relative_path,
        })
    }

    /// Reads `source` through the retained workspace capability.
    ///
    /// Reading relative to the capability, rather than reopening the canonical
    /// pathname, keeps the read inside the workspace the daemon started in even
    /// if the root pathname is replaced after validation. The binding is
    /// rechecked immediately before the read, so a root replacement present at
    /// that check fails the request.
    ///
    /// # Errors
    ///
    /// Returns a [`SourceError`] when the retained binding is stale or the file
    /// cannot be read through the capability.
    pub(super) fn read(&self, source: &ResolvedPath) -> Result<String, SourceError> {
        self.workspace
            .verify_binding()
            .map_err(|error| stale_binding(&error))?;
        filesystem::read_to_string_beneath(self.workspace.dir(), &source.relative_path).map_err(
            |error| SourceError::ReadFailure {
                filename: display_filename(&source.path).to_owned(),
                reason: error.to_string(),
            },
        )
    }
}

impl SourceAdapter for FileSourceAdapter<'_> {
    fn resolve_source(&self, uri: &str) -> Result<ResolvedSource, SourceError> {
        let url = Url::parse(uri).map_err(|error| SourceError::InvalidUri(error.to_string()))?;
        let resolved = self.resolve(&url)?;
        let content = self.read(&resolved)?;
        Ok(ResolvedSource {
            path: resolved.path,
            content,
        })
    }
}

/// Converts a workspace-binding failure into a stale-binding source error.
fn stale_binding(error: &std::io::Error) -> SourceError {
    SourceError::StaleWorkspace {
        reason: error.to_string(),
    }
}
