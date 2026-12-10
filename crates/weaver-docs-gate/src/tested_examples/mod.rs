//! Loader for fenced documentation examples exercised by the test suite.
//!
//! User-facing documents mark each fenced example with
//! `<!-- tested-example: <identifier> -->` on the line immediately before the
//! opening fence. Tests load those examples through this module so the shipped
//! prose, rather than a copied fixture, is the input to the test. The loader
//! fails closed on an unmarked fence, an unterminated fence, a fence without a
//! language identifier, an empty or malformed marker, a marker that is not
//! followed immediately by a fence, and a duplicate identifier.

use std::collections::BTreeSet;

use thiserror::Error;

/// Prefix that introduces a tested-example marker comment.
const MARKER_PREFIX: &str = "<!-- tested-example:";
/// Suffix that closes a tested-example marker comment.
const MARKER_SUFFIX: &str = "-->";
/// Delimiter for a Markdown fenced code block.
const FENCE: &str = "```";

/// One fenced example carrying a stable `tested-example` identifier.
///
/// # Examples
///
/// ```rust
/// use weaver_docs_gate::load_tested_examples;
///
/// let document = concat!(
///     "<!-- tested-example: sample -->\n",
///     "```sh\n",
///     "weaver --version\n",
///     "```\n",
/// );
/// let examples = load_tested_examples(document).expect("document should parse");
/// assert_eq!(examples.len(), 1);
/// assert_eq!(examples.first().expect("example").identifier(), "sample");
/// assert_eq!(examples[0].language(), "sh");
/// assert_eq!(examples[0].body(), "weaver --version");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestedExample {
    /// Stable identifier written in the marker comment.
    identifier: String,
    /// Language identifier written after the opening fence.
    language: String,
    /// Body lines joined with newlines, without a trailing newline.
    body: String,
}

impl TestedExample {
    /// Returns the stable identifier from the marker comment.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use weaver_docs_gate::{TestedExample, load_tested_examples};
    ///
    /// let document = concat!(
    ///     "<!-- tested-example: sample -->\n",
    ///     "```text\n",
    ///     "hello\n",
    ///     "```\n",
    /// );
    /// let example = load_tested_examples(document).expect("document should parse");
    /// assert_eq!(example.first().expect("example").identifier(), "sample");
    /// ```
    #[must_use]
    pub fn identifier(&self) -> &str { &self.identifier }

    /// Returns the language identifier written after the opening fence.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use weaver_docs_gate::load_tested_examples;
    ///
    /// let document = concat!(
    ///     "<!-- tested-example: sample -->\n",
    ///     "```text\n",
    ///     "hello\n",
    ///     "```\n",
    /// );
    /// let examples = load_tested_examples(document).expect("document should parse");
    /// assert_eq!(examples.first().expect("example").language(), "text");
    /// ```
    #[must_use]
    pub fn language(&self) -> &str { &self.language }

    /// Returns the example body with lines joined by newlines.
    ///
    /// The returned text has no trailing newline, so callers can compare it
    /// with a parsed command or with a single-line diagnostic.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use weaver_docs_gate::load_tested_examples;
    ///
    /// let document = concat!(
    ///     "<!-- tested-example: sample -->\n",
    ///     "```text\n",
    ///     "first line\n",
    ///     "second line\n",
    ///     "```\n",
    /// );
    /// let examples = load_tested_examples(document).expect("document should parse");
    /// assert_eq!(
    ///     examples.first().expect("example").body(),
    ///     "first line\nsecond line"
    /// );
    /// ```
    #[must_use]
    pub fn body(&self) -> &str { &self.body }
}

/// Failure modes reported while loading tested examples.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TestedExampleError {
    /// A fenced example has no `tested-example` marker.
    #[error("fenced example at line {line} has no `tested-example` marker")]
    UnmarkedFence {
        /// One-based line number of the opening fence.
        line: usize,
    },

    /// A fenced example is not closed before the end of the document.
    #[error("fenced example starting at line {line} is not terminated")]
    UnterminatedFence {
        /// One-based line number of the opening fence.
        line: usize,
    },

    /// A fenced example has no language identifier.
    #[error("fenced example at line {line} has no language identifier")]
    MissingLanguage {
        /// One-based line number of the opening fence.
        line: usize,
    },

    /// A marker comment contains no identifier.
    #[error("`tested-example` marker at line {line} has no identifier")]
    MissingIdentifier {
        /// One-based line number of the marker.
        line: usize,
    },

    /// A marker comment is not closed with `-->`.
    #[error("`tested-example` marker at line {line} is malformed")]
    MalformedMarker {
        /// One-based line number of the marker.
        line: usize,
    },

    /// A marker comment is not immediately followed by a fenced example.
    #[error(
        "`tested-example` marker at line {line} is not immediately followed by a fenced example"
    )]
    DanglingMarker {
        /// One-based line number of the marker.
        line: usize,
    },

    /// Two examples carry the same identifier.
    #[error("duplicate `tested-example` identifier '{identifier}' at line {line}")]
    DuplicateIdentifier {
        /// Identifier repeated by a later example.
        identifier: String,
        /// One-based line number of the duplicate marker.
        line: usize,
    },
}

/// Marker waiting for its opening fence.
struct PendingMarker {
    /// Identifier written in the marker comment.
    identifier: String,
    /// One-based line number of the marker.
    line: usize,
}

/// Loads every tested example from a Markdown document.
///
/// Scanning stops at the first defect so a broken document fails with one
/// actionable diagnostic instead of a partial example list.
///
/// # Errors
///
/// Returns [`TestedExampleError`] when a fence is unmarked, unterminated, or
/// lacks a language, when a marker is empty or malformed, when a marker is not
/// followed immediately by a fence, or when an identifier is duplicated.
///
/// # Examples
///
/// ```rust
/// use weaver_docs_gate::load_tested_examples;
///
/// let document = concat!(
///     "# Guide\n",
///     "\n",
///     "<!-- tested-example: first -->\n",
///     "```sh\n",
///     "weaver --version\n",
///     "```\n",
///     "\n",
///     "<!-- tested-example: second -->\n",
///     "```text\n",
///     "output\n",
///     "```\n",
/// );
/// let examples = load_tested_examples(document).expect("document should parse");
/// assert_eq!(examples.len(), 2);
/// assert_eq!(
///     examples.get(1).expect("second example").identifier(),
///     "second"
/// );
/// ```
pub fn load_tested_examples(document: &str) -> Result<Vec<TestedExample>, TestedExampleError> {
    let mut examples = Vec::new();
    let mut identifiers = BTreeSet::new();
    let mut pending: Option<PendingMarker> = None;
    let mut lines = document.lines().enumerate();

    while let Some((index, line)) = lines.next() {
        let trimmed = line.trim();
        let line_number = index.saturating_add(1);

        if let Some(marker) = parse_marker(trimmed, line_number)? {
            if let Some(previous) = pending.replace(marker) {
                return Err(TestedExampleError::DanglingMarker {
                    line: previous.line,
                });
            }
            continue;
        }

        match fence_language(trimmed) {
            FenceLanguage::NotAFence => {
                if let Some(marker) = pending.take() {
                    return Err(TestedExampleError::DanglingMarker { line: marker.line });
                }
            }
            FenceLanguage::Missing => {
                if pending.take().is_none() {
                    return Err(TestedExampleError::UnmarkedFence { line: line_number });
                }
                return Err(TestedExampleError::MissingLanguage { line: line_number });
            }
            FenceLanguage::WithLanguage(language) => {
                let marker = pending
                    .take()
                    .ok_or(TestedExampleError::UnmarkedFence { line: line_number })?;
                let is_new = identifiers.insert(marker.identifier.clone());
                if !is_new {
                    return Err(TestedExampleError::DuplicateIdentifier {
                        identifier: marker.identifier,
                        line: marker.line,
                    });
                }
                let body = read_fence_body(&mut lines, line_number)?;
                examples.push(TestedExample {
                    identifier: marker.identifier,
                    language: language.to_owned(),
                    body,
                });
            }
        }
    }

    match pending {
        Some(marker) => Err(TestedExampleError::DanglingMarker { line: marker.line }),
        None => Ok(examples),
    }
}

/// Parses a marker comment, returning `None` for ordinary lines.
fn parse_marker(
    line: &str,
    line_number: usize,
) -> Result<Option<PendingMarker>, TestedExampleError> {
    let Some(remainder) = line.strip_prefix(MARKER_PREFIX) else {
        return Ok(None);
    };
    let Some(raw_identifier) = remainder.strip_suffix(MARKER_SUFFIX) else {
        return Err(TestedExampleError::MalformedMarker { line: line_number });
    };
    let identifier = raw_identifier.trim();
    if identifier.is_empty() {
        return Err(TestedExampleError::MissingIdentifier { line: line_number });
    }
    Ok(Some(PendingMarker {
        identifier: identifier.to_owned(),
        line: line_number,
    }))
}

/// Classification of a line that may open a Markdown fence.
enum FenceLanguage<'a> {
    /// The line is not a fence opener.
    NotAFence,
    /// The line opens a fence without a language identifier.
    Missing,
    /// The line opens a fence with the given language identifier.
    WithLanguage(&'a str),
}

/// Classifies a line that may open a Markdown fence.
fn fence_language(line: &str) -> FenceLanguage<'_> {
    let Some(remainder) = line.strip_prefix(FENCE) else {
        return FenceLanguage::NotAFence;
    };
    if remainder.starts_with('`') {
        return FenceLanguage::Missing;
    }
    let language = remainder.trim();
    if language.is_empty() {
        FenceLanguage::Missing
    } else {
        FenceLanguage::WithLanguage(language)
    }
}

/// Collects body lines until the closing fence.
fn read_fence_body<'a>(
    lines: &mut impl Iterator<Item = (usize, &'a str)>,
    opening_line: usize,
) -> Result<String, TestedExampleError> {
    let mut body_lines = Vec::new();
    for (_index, line) in lines {
        if line.trim() == FENCE {
            return Ok(body_lines.join("\n"));
        }
        body_lines.push(line);
    }
    Err(TestedExampleError::UnterminatedFence { line: opening_line })
}

#[cfg(test)]
mod tests;
