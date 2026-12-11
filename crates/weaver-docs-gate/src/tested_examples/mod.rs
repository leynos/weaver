//! Loader for fenced documentation examples exercised by the test suite.
//!
//! User-facing documents mark each fenced example with
//! `<!-- tested-example: <identifier> -->` on the line immediately before the
//! opening fence. Tests load those examples through this module so the shipped
//! prose, rather than a copied fixture, is the input to the test. The loader
//! fails closed on an unmarked fence, an unterminated fence, a fence without a
//! language identifier, a fenced example inside a block quote, an empty or
//! malformed marker, a marker that is not followed immediately by a fence, and
//! a duplicate identifier.

use thiserror::Error;

mod scanner;

use scanner::{Scanner, parse_marker};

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
    /// The loader never appends a newline after the final line, so callers can
    /// compare a single-line example with a parsed command or diagnostic. A
    /// deliberately blank final line inside the fence is content and therefore
    /// appears as a trailing newline.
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

    /// A fenced example appears inside a block quote.
    #[error("fenced example at line {line} is inside a block quote, which is not supported")]
    ContainerFence {
        /// One-based line number of the block-quoted fence.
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

/// Loads every tested example from a Markdown document.
///
/// Scanning stops at the first defect so a broken document fails with one
/// actionable diagnostic instead of a partial example list.
///
/// # Errors
///
/// Returns [`TestedExampleError`] when a fence is unmarked, unterminated, or
/// lacks a language, when a fenced example is inside a block quote, when a
/// marker is empty or malformed, when a marker is not followed immediately by a
/// fence, or when an identifier is duplicated.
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
    let mut scanner = Scanner::default();
    let mut lines = document.lines().enumerate();

    while let Some((index, line)) = lines.next() {
        let line_number = index.saturating_add(1);
        let trimmed = line.trim();

        if let Some(marker) = parse_marker(trimmed, line_number)? {
            scanner.record_marker(marker)?;
            continue;
        }
        scanner.scan_line(line_number, line, &mut lines)?;
    }

    scanner.finish()
}

#[cfg(test)]
mod tests;
