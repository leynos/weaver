//! Source resolution and bounded reads for human-readable output.
//!
//! Resolution maps a `file://` URI or a path string to a location. Reading is
//! bounded: [`read_bounded`] opens without blocking, refuses anything but a
//! regular file, and caps the read at 16 MiB, because a source path is foreign
//! input that may name a device, a FIFO, or a file that is still growing.

use std::{
    io::Read,
    path::{Path, PathBuf},
};

use cap_std::fs::{Dir, Metadata, OpenOptions};
use thiserror::Error;
use url::Url;

/// Largest source file the renderer reads.
///
/// The cap bounds memory and time on a path that may name a device or a file
/// that is still growing. It is applied to the open handle, because a reported
/// size can be zero or stale.
pub(crate) const MAX_SOURCE_BYTES: u64 = 16 * 1024 * 1024;

/// Why a bounded source read failed.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub(crate) enum SourceReadError {
    /// The file could not be opened, inspected, or read.
    #[error("the source file could not be read")]
    Unreadable,
    /// The path did not name a regular file.
    #[error("the source path is not a regular file")]
    NotRegular,
    /// The file exceeded [`MAX_SOURCE_BYTES`].
    #[error("the source file is too large")]
    TooLarge,
    /// The file contents were not valid UTF-8.
    #[error("the source file is not valid UTF-8")]
    NotUtf8,
}

/// Reads `path` as UTF-8 text within [`MAX_SOURCE_BYTES`].
///
/// # Errors
///
/// Returns the typed failure kind when the file cannot be opened or read, is
/// not a regular file, exceeds the cap, or is not valid UTF-8. Callers map the
/// kind without matching free-text phrases; the legacy renderer formats its
/// display text at its boundary after neutralization.
pub(crate) fn read_bounded(path: &Path) -> Result<String, SourceReadError> {
    let file = open_read_only(path).ok_or(SourceReadError::Unreadable)?;
    let metadata = file.metadata().map_err(|_| SourceReadError::Unreadable)?;
    if !is_regular(&metadata) {
        return Err(SourceReadError::NotRegular);
    }
    if metadata.len() > MAX_SOURCE_BYTES {
        return Err(SourceReadError::TooLarge);
    }

    let mut buffer = Vec::new();
    file.take(MAX_SOURCE_BYTES + 1)
        .read_to_end(&mut buffer)
        .map_err(|_| SourceReadError::Unreadable)?;
    if u64::try_from(buffer.len()).unwrap_or(u64::MAX) > MAX_SOURCE_BYTES {
        return Err(SourceReadError::TooLarge);
    }
    String::from_utf8(buffer).map_err(|_| SourceReadError::NotUtf8)
}

/// Reports whether `metadata` describes a regular file.
fn is_regular(metadata: &Metadata) -> bool { metadata.is_file() }

/// Opens `path` read-only, without blocking, through its parent capability.
///
/// The non-blocking flag keeps a FIFO from stalling the open; a regular file
/// ignores it. A path without a parent is opened relative to the working
/// directory, which matches how the daemon reports a relative location.
fn open_read_only(path: &Path) -> Option<cap_std::fs::File> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let file_name = path.file_name()?;
    let directory = Dir::open_ambient_dir(parent, cap_std::ambient_authority()).ok()?;

    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use cap_std::fs::OpenOptionsExt as _;
        options.custom_flags(libc::O_NONBLOCK);
    }
    directory.open_with(file_name, &options).ok()
}

/// A resolved or unresolved source location.
#[derive(Debug, Clone)]
pub(crate) struct SourceLocation {
    /// Resolved reference used to find the source, or the failure placeholder.
    pub(crate) source: SourceReference,
    /// 1-indexed position within the source, when known.
    pub(crate) position: SourcePosition,
    /// Short label describing the location, such as `definition`.
    pub(crate) label: String,
}

impl SourceLocation {
    /// Creates a location whose source could not be resolved.
    ///
    /// `reason` is retained and rendered so operators see why the source is
    /// unavailable.
    pub(crate) const fn unresolved(
        display: String,
        position: SourcePosition,
        label: String,
        reason: String,
    ) -> Self {
        Self {
            source: SourceReference::Unresolved { display, reason },
            position,
            label,
        }
    }
}

/// Describes how to locate source content on disk.
#[derive(Debug, Clone)]
pub(crate) enum SourceReference {
    /// A local filesystem path.
    Path(PathBuf),
    /// A location that could not be resolved.
    Unresolved {
        /// Original text shown in place of a resolved path.
        display: String,
        /// Explanation of why resolution failed.
        reason: String,
    },
}

impl SourceReference {
    /// Returns the text shown for this source in rendered output.
    pub(crate) fn display(&self) -> String {
        match self {
            Self::Path(path) => path.display().to_string(),
            Self::Unresolved { display, .. } => display.clone(),
        }
    }

    /// Returns the filesystem path when this reference resolved to one.
    pub(crate) fn as_path(&self) -> Option<&Path> {
        match self {
            Self::Path(path) => Some(path.as_path()),
            Self::Unresolved { .. } => None,
        }
    }

    /// Returns the resolution failure reason for unresolved sources.
    pub(crate) const fn reason(&self) -> Option<&str> {
        match self {
            Self::Path(_) => None,
            Self::Unresolved { reason, .. } => Some(reason.as_str()),
        }
    }
}

/// Span information for a source location.
#[derive(Debug, Clone, Copy)]
pub(crate) struct SourcePosition {
    /// 1-indexed line number, when the producer supplied one.
    pub(crate) line: Option<u32>,
    /// 1-indexed column number, when the producer supplied one.
    pub(crate) column: Option<u32>,
}

impl SourcePosition {
    /// Creates a position from optional line and column numbers.
    pub(crate) const fn new(line: Option<u32>, column: Option<u32>) -> Self {
        Self { line, column }
    }
}

/// Creates a source location from a URI string.
#[must_use]
pub(crate) fn from_uri(
    uri: &str,
    line: Option<u32>,
    column: Option<u32>,
    label: impl Into<String>,
) -> SourceLocation {
    match resolve_uri(uri) {
        Ok(path) => SourceLocation {
            source: SourceReference::Path(path),
            position: SourcePosition::new(line, column),
            label: label.into(),
        },
        Err(reason) => SourceLocation::unresolved(
            uri.to_owned(),
            SourcePosition::new(line, column),
            label.into(),
            reason,
        ),
    }
}

/// Creates a source location from a path or URI string.
#[must_use]
pub(crate) fn from_path_or_uri(
    value: &str,
    line: Option<u32>,
    column: Option<u32>,
    label: impl Into<String>,
) -> SourceLocation {
    if value.starts_with("file://") {
        return from_uri(value, line, column, label);
    }

    SourceLocation {
        source: SourceReference::Path(PathBuf::from(value)),
        position: SourcePosition::new(line, column),
        label: label.into(),
    }
}

/// Extracts a `--uri` argument from raw CLI arguments.
#[must_use]
pub(crate) fn extract_uri_argument(arguments: &[String]) -> Option<String> {
    let mut iter = arguments.iter();
    while let Some(arg) = iter.next() {
        if arg == "--uri" {
            if let Some(value) = iter.next() {
                return Some(value.clone());
            }
        } else if let Some(rest) = arg.strip_prefix("--uri=") {
            return Some(rest.to_owned());
        }
    }
    None
}

/// Converts a `file://` URI into a local filesystem path.
///
/// # Errors
///
/// Returns a human-readable reason when `uri` is malformed, uses a scheme other
/// than `file`, or cannot be mapped to a local path.
fn resolve_uri(uri: &str) -> Result<PathBuf, String> {
    let parsed = Url::parse(uri).map_err(|error| format!("invalid URI: {error}"))?;
    if parsed.scheme() != "file" {
        return Err(String::from("unsupported URI scheme"));
    }
    parsed
        .to_file_path()
        .map_err(|()| String::from("URI does not map to a local path"))
}

#[cfg(test)]
mod tests {
    //! Unit tests for source location extraction and URI handling.

    use super::*;

    #[test]
    fn extracts_uri_argument() {
        let args = vec![
            String::from("--position"),
            String::from("1:1"),
            String::from("--uri"),
            String::from("file:///tmp/test.rs"),
        ];
        assert_eq!(
            extract_uri_argument(&args).as_deref(),
            Some("file:///tmp/test.rs")
        );
    }

    #[test]
    fn handles_inline_uri_argument() {
        let args = vec![String::from("--uri=file:///tmp/test.rs")];
        assert_eq!(
            extract_uri_argument(&args).as_deref(),
            Some("file:///tmp/test.rs")
        );
    }
}
