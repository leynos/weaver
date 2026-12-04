//! Source-file resolution helpers for `observe graph-slice`.
//!
//! The handler receives a document URI from the client and must turn it into a
//! readable source path before it can slice the file. Both steps can fail for
//! reasons the operator can act on, so each maps its failure onto an
//! invalid-arguments dispatch error rather than a generic IO error.
//!
//! Resolution canonicalises the requested path and validates it against the
//! daemon's workspace root. Canonicalisation resolves symlinks and `..`
//! components, so the boundary check inspects the real target rather than the
//! URI spelling. The read then goes through a capability opened at the
//! canonical workspace root, so a directory swapped for a symlink after
//! validation cannot redirect it outside. Error messages name only the final
//! path component, keeping absolute filesystem paths out of client-facing
//! output.

use std::path::{Path, PathBuf};

use url::Url;

use super::display_filename;
use crate::dispatch::{errors::DispatchError, filesystem};

/// A source file that has passed workspace-boundary validation.
///
/// The canonical path is what extraction and symbol identity use. The
/// relative path and canonical root travel with it so the read can be scoped
/// to a capability without re-deriving either.
pub(super) struct ResolvedSource {
    /// Canonical path of the validated source file.
    pub(super) path: PathBuf,
    /// Canonical workspace root against which `path` was validated.
    workspace_root: PathBuf,
    /// `path` relative to `workspace_root`, for capability-scoped reads.
    relative_path: PathBuf,
}

/// Validates that `uri` uses the `file` scheme, converts it to a canonical
/// path, and rejects targets outside `workspace_root`.
///
/// The returned path is the canonical path, so callers may read it and use it
/// for symbol identity without re-resolving symlinks.
///
/// # Errors
///
/// Returns an invalid-arguments error when the URI is not a `file` URI, the
/// path cannot be resolved, or the canonical target escapes the workspace
/// boundary. Returns an internal error when the workspace root itself cannot
/// be resolved.
pub(super) fn resolve_file_path(
    uri: &Url,
    workspace_root: &Path,
) -> Result<ResolvedSource, DispatchError> {
    if uri.scheme() != "file" {
        return Err(DispatchError::invalid_arguments(format!(
            "unsupported URI scheme '{}': expected a file URI",
            uri.scheme()
        )));
    }
    let path = uri
        .to_file_path()
        .map_err(|()| DispatchError::invalid_arguments("URI is not a valid file path"))?;
    let canonical_root = canonical_workspace_root(workspace_root)?;
    let canonical_path = path.canonicalize().map_err(|error| {
        DispatchError::invalid_arguments(format!(
            "unable to read source file '{}': {error}",
            display_filename(&path)
        ))
    })?;
    if !canonical_path.starts_with(&canonical_root) {
        return Err(DispatchError::invalid_arguments(format!(
            "unable to access '{}': path resolves outside workspace boundary",
            display_filename(&path)
        )));
    }
    let relative_path = canonical_path
        .strip_prefix(&canonical_root)
        .map_err(|_| DispatchError::internal("validated source path lost its workspace prefix"))?
        .to_path_buf();
    Ok(ResolvedSource {
        path: canonical_path,
        workspace_root: canonical_root,
        relative_path,
    })
}

/// Resolves the workspace root used for boundary checks.
///
/// Canonicalising the root as well as the target keeps the comparison honest
/// when the workspace itself sits behind a symlink, and it stops a target from
/// matching a root spelling that only looks like a prefix.
fn canonical_workspace_root(workspace_root: &Path) -> Result<PathBuf, DispatchError> {
    workspace_root
        .canonicalize()
        .map_err(|error| DispatchError::internal(format!("cannot resolve workspace root: {error}")))
}

/// Reads `source` through a capability rooted at the validated workspace.
///
/// Reading relative to the root, rather than reopening the canonical pathname,
/// keeps the read inside the workspace even if a directory is replaced by a
/// symlink after validation. Mapping failures to invalid-arguments keeps the
/// caller's agreement with the boundary contract.
pub(super) fn read_slice_source(source: &ResolvedSource) -> Result<String, DispatchError> {
    filesystem::read_to_string_beneath(&source.workspace_root, &source.relative_path).map_err(
        |error| {
            DispatchError::invalid_arguments(format!(
                "unable to read source file '{}': {error}",
                display_filename(&source.path)
            ))
        },
    )
}
