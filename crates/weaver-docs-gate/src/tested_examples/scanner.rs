//! Line scanner and fence parsing for tested-example documents.
//!
//! The scanner accumulates accepted examples and rejects malformed marker and
//! fence sequences. Keeping it separate from the public loader leaves
//! `load_tested_examples` a small orchestration function and gives each
//! rejection path its own method.

use std::collections::BTreeSet;

use super::{TestedExample, TestedExampleError};

/// Prefix that introduces a tested-example marker comment.
const MARKER_PREFIX: &str = "<!-- tested-example:";
/// Suffix that closes a tested-example marker comment.
const MARKER_SUFFIX: &str = "-->";
/// Maximum leading spaces CommonMark allows before a fence.
const MAX_FENCE_INDENT: usize = 3;

/// Marker waiting for its opening fence.
#[derive(Debug)]
pub(super) struct PendingMarker {
    /// Identifier written in the marker comment.
    identifier: String,
    /// One-based line number of the marker.
    line: usize,
}

/// Accumulated state while scanning a document.
#[derive(Default)]
pub(super) struct Scanner {
    /// Examples accepted so far.
    examples: Vec<TestedExample>,
    /// Identifiers already seen, used to reject duplicates.
    identifiers: BTreeSet<String>,
    /// Marker awaiting its opening fence.
    pending: Option<PendingMarker>,
}

impl Scanner {
    /// Records a marker, rejecting a previous marker that never reached a fence.
    pub(super) fn record_marker(
        &mut self,
        marker: PendingMarker,
    ) -> Result<(), TestedExampleError> {
        if let Some(previous) = self.pending.replace(marker) {
            return Err(TestedExampleError::DanglingMarker {
                line: previous.line,
            });
        }
        Ok(())
    }

    /// Scans one line that is not a marker comment.
    pub(super) fn scan_line<'a>(
        &mut self,
        line_number: usize,
        line: &str,
        lines: &mut impl Iterator<Item = (usize, &'a str)>,
    ) -> Result<(), TestedExampleError> {
        match fence_language(line) {
            FenceLanguage::NotAFence => self.reject_dangling_marker(),
            FenceLanguage::Missing => self.reject_missing_language(line_number),
            FenceLanguage::Container => {
                Err(TestedExampleError::ContainerFence { line: line_number })
            }
            FenceLanguage::WithLanguage { marker, language } => self.start_example(
                FenceOpening {
                    marker,
                    language,
                    line_number,
                },
                lines,
            ),
        }
    }

    /// Finishes the scan, rejecting a trailing marker without a fence.
    pub(super) fn finish(self) -> Result<Vec<TestedExample>, TestedExampleError> {
        match self.pending {
            Some(marker) => Err(TestedExampleError::DanglingMarker { line: marker.line }),
            None => Ok(self.examples),
        }
    }

    /// Starts an example, validating its marker and identifier uniqueness.
    fn start_example<'a>(
        &mut self,
        opening: FenceOpening<'_>,
        lines: &mut impl Iterator<Item = (usize, &'a str)>,
    ) -> Result<(), TestedExampleError> {
        let marker = self
            .pending
            .take()
            .ok_or(TestedExampleError::UnmarkedFence {
                line: opening.line_number,
            })?;
        let is_new = self.identifiers.insert(marker.identifier.clone());
        if !is_new {
            return Err(TestedExampleError::DuplicateIdentifier {
                identifier: marker.identifier,
                line: marker.line,
            });
        }
        let body = read_fence_body(lines, opening.line_number, opening.marker)?;
        self.examples.push(TestedExample {
            identifier: marker.identifier,
            language: opening.language.to_owned(),
            body,
        });
        Ok(())
    }

    /// Rejects a pending marker that is not followed by a fence.
    fn reject_dangling_marker(&mut self) -> Result<(), TestedExampleError> {
        match self.pending.take() {
            Some(marker) => Err(TestedExampleError::DanglingMarker { line: marker.line }),
            None => Ok(()),
        }
    }

    /// Rejects a fence without a language identifier.
    fn reject_missing_language(&mut self, line_number: usize) -> Result<(), TestedExampleError> {
        if self.pending.take().is_none() {
            return Err(TestedExampleError::UnmarkedFence { line: line_number });
        }
        Err(TestedExampleError::MissingLanguage { line: line_number })
    }
}

/// Parses a marker comment, returning `None` for ordinary lines.
pub(super) fn parse_marker(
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

/// Opening fence details needed to start an example.
#[derive(Clone, Copy)]
struct FenceOpening<'a> {
    /// Fence delimiter.
    marker: FenceMarker,
    /// Language identifier written after the delimiter.
    language: &'a str,
    /// One-based line number of the opening fence.
    line_number: usize,
}

/// Opening fence delimiter: its character and run length.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FenceMarker {
    /// Character repeated by the fence, either a backtick or a tilde.
    character: char,
    /// Number of characters in the opening run.
    length: usize,
}

/// Classification of a line that may open a Markdown fence.
enum FenceLanguage<'a> {
    /// The line is not a fence opener.
    NotAFence,
    /// The line opens a fence without a language identifier.
    Missing,
    /// The line opens a fence with the given language identifier.
    WithLanguage {
        /// Opening fence delimiter.
        marker: FenceMarker,
        /// Language identifier written after the delimiter.
        language: &'a str,
    },
    /// The line opens a fence inside a block quote.
    Container,
}

/// Classifies a line that may open a Markdown fence.
///
/// CommonMark opens a fence with at least three backticks or tildes. The
/// opening run's character and length decide which later line may close it.
fn fence_language(line: &str) -> FenceLanguage<'_> {
    let Some(unindented) = strip_fence_indent(line) else {
        return FenceLanguage::NotAFence;
    };
    if unindented.starts_with('>') {
        let inner = strip_block_quote(unindented);
        return if matches!(
            plain_fence_language(inner),
            FenceLanguage::Missing | FenceLanguage::WithLanguage { .. }
        ) {
            FenceLanguage::Container
        } else {
            FenceLanguage::NotAFence
        };
    }
    plain_fence_language(unindented)
}

/// Classifies a fence opener that is not inside a container.
fn plain_fence_language(line: &str) -> FenceLanguage<'_> {
    let Some(character) = line
        .chars()
        .next()
        .filter(|candidate| *candidate == '`' || *candidate == '~')
    else {
        return FenceLanguage::NotAFence;
    };
    let remainder = line.trim_start_matches(character);
    let marker_length = line.len().saturating_sub(remainder.len());
    if marker_length < 3 {
        return FenceLanguage::NotAFence;
    }
    let marker = FenceMarker {
        character,
        length: marker_length,
    };
    let language = remainder.trim();
    if language.is_empty() {
        FenceLanguage::Missing
    } else {
        FenceLanguage::WithLanguage { marker, language }
    }
}

/// Collects body lines until a fence of at least the opening length closes it.
fn read_fence_body<'a>(
    lines: &mut impl Iterator<Item = (usize, &'a str)>,
    opening_line: usize,
    marker: FenceMarker,
) -> Result<String, TestedExampleError> {
    let mut body_lines = Vec::new();
    for (_index, line) in lines {
        if is_closing_fence(line, marker) {
            return Ok(body_lines.join("\n"));
        }
        body_lines.push(line);
    }
    Err(TestedExampleError::UnterminatedFence { line: opening_line })
}

/// Reports whether `line` closes a fence opened with `marker`.
///
/// A closer repeats the opening character and is at least as long as the
/// opener. CommonMark allows at most three leading spaces and trailing
/// whitespace; no other character may appear.
fn is_closing_fence(line: &str, marker: FenceMarker) -> bool {
    let Some(unindented) = strip_fence_indent(line) else {
        return false;
    };
    let trimmed = unindented.trim_end();
    let remainder = trimmed.trim_start_matches(marker.character);
    let run_length = trimmed.len().saturating_sub(remainder.len());
    run_length >= marker.length && remainder.trim().is_empty()
}

/// Strips up to the CommonMark fence indentation from `line`.
///
/// Returns `None` when the line is indented by more than three spaces, which
/// makes it an indented code block rather than a fence.
fn strip_fence_indent(line: &str) -> Option<&str> {
    let unindented = line.trim_start_matches(' ');
    let indentation = line.len().saturating_sub(unindented.len());
    (indentation <= MAX_FENCE_INDENT).then_some(unindented)
}

/// Strips block-quote markers and their optional following space.
fn strip_block_quote(line: &str) -> &str {
    let mut remainder = line;
    while let Some(after_marker) = remainder.strip_prefix('>') {
        remainder = after_marker.strip_prefix(' ').unwrap_or(after_marker);
        let trimmed = remainder.trim_start_matches(' ');
        if trimmed.len() < remainder.len() && trimmed.starts_with('>') {
            remainder = trimmed;
        }
    }
    remainder
}

#[cfg(test)]
mod tests {
    //! Unit tests for marker parsing.

    use super::parse_marker;
    use crate::tested_examples::TestedExampleError;

    #[test]
    fn ordinary_lines_are_not_markers() {
        let parsed = parse_marker("ordinary prose", 1).expect("ordinary prose should parse");

        assert!(parsed.is_none(), "ordinary prose should not open a marker");
    }

    #[test]
    fn malformed_markers_are_rejected() {
        let error = parse_marker("<!-- tested-example: broken", 3)
            .expect_err("malformed marker should fail");

        assert_eq!(error, TestedExampleError::MalformedMarker { line: 3 });
    }
}
