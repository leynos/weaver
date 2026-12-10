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
/// Delimiter for a Markdown fenced code block.
const FENCE: &str = "```";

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
        trimmed: &str,
        lines: &mut impl Iterator<Item = (usize, &'a str)>,
    ) -> Result<(), TestedExampleError> {
        match fence_language(trimmed) {
            FenceLanguage::NotAFence => self.reject_dangling_marker(),
            FenceLanguage::Missing => self.reject_missing_language(line_number),
            FenceLanguage::WithLanguage(language) => {
                self.start_example(language, line_number, lines)
            }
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
        language: &str,
        line_number: usize,
        lines: &mut impl Iterator<Item = (usize, &'a str)>,
    ) -> Result<(), TestedExampleError> {
        let marker = self
            .pending
            .take()
            .ok_or(TestedExampleError::UnmarkedFence { line: line_number })?;
        let is_new = self.identifiers.insert(marker.identifier.clone());
        if !is_new {
            return Err(TestedExampleError::DuplicateIdentifier {
                identifier: marker.identifier,
                line: marker.line,
            });
        }
        let body = read_fence_body(lines, line_number)?;
        self.examples.push(TestedExample {
            identifier: marker.identifier,
            language: language.to_owned(),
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
mod tests {
    //! Unit tests for marker parsing.

    use super::parse_marker;
    use crate::tested_examples::TestedExampleError;

    #[test]
    fn ordinary_lines_are_not_markers() {
        assert!(parse_marker("ordinary prose", 1).is_ok());
    }

    #[test]
    fn malformed_markers_are_rejected() {
        let error = parse_marker("<!-- tested-example: broken", 3)
            .expect_err("malformed marker should fail");

        assert_eq!(error, TestedExampleError::MalformedMarker { line: 3 });
    }
}
