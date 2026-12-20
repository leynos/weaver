//! Compact safe-text storage and the logical piece view.
//!
//! A piece records one indivisible unit of layout, but storing a descriptor
//! for every scalar turns a near-limit source line into hundreds of megabytes
//! of metadata. [`SafeText`] therefore stores neutralized text once and groups
//! identical logical pieces into short runs. A long ASCII line is one run,
//! while [`SafeText::pieces`] still yields the same per-piece view callers and
//! invariants expect.

mod fit;
mod pieces;
mod run;
mod slice;

use std::ops::Range;

pub(crate) use self::pieces::Pieces;
use self::run::append_run;
pub(super) use self::run::{Run, RunShape};

/// One indivisible unit of layout.
///
/// A piece is the smallest run layout may move: at most two cells, a byte range
/// into the owning [`SafeText`], and the source UTF-16 range it represents.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Piece {
    /// Byte range of the piece's text inside the owning `SafeText`.
    bytes: Range<usize>,
    /// Display width in terminal cells: zero, one, or two.
    width: usize,
    /// Source UTF-16 units this piece represents.
    units: Range<usize>,
}

impl Piece {
    /// Returns the display width of this piece in terminal cells.
    pub(crate) const fn width(&self) -> usize { self.width }

    /// Returns the source UTF-16 range this piece represents.
    pub(crate) fn units(&self) -> Range<usize> { self.units.clone() }
}

/// A line of terminal-safe text with measured pieces.
///
/// Construction goes through [`neutralize`](super::neutralize) or
/// [`SafeText::literal`], and both apply the same rules, so there is no path
/// that skips a classification.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct SafeText {
    /// Concatenated piece text.
    text: String,
    /// Compact runs of pieces in display order.
    runs: Vec<Run>,
}

impl SafeText {
    /// Builds safe text from program-authored text intended to be literal.
    pub(crate) fn literal(text: impl AsRef<str>) -> Self { super::neutralize(text.as_ref()) }

    /// Wraps already-neutralized text and runs produced by the builder.
    pub(super) const fn from_runs(text: String, runs: Vec<Run>) -> Self { Self { text, runs } }

    /// Returns the concatenated text of every piece.
    pub(crate) const fn as_str(&self) -> &str { self.text.as_str() }

    /// Returns an iterator over the logical pieces in display order.
    pub(crate) const fn pieces(&self) -> Pieces<'_> { Pieces::new(self.runs.as_slice()) }

    /// Returns the number of logical pieces without expanding them.
    pub(crate) fn piece_count(&self) -> usize {
        self.runs.iter().map(|run| run.piece_count()).sum()
    }

    /// Returns the number of compact storage runs.
    #[cfg(test)]
    pub(crate) const fn storage_runs(&self) -> usize { self.runs.len() }

    /// Returns the text of `piece`.
    #[cfg(test)]
    pub(crate) fn piece_text(&self, piece: &Piece) -> &str {
        self.text.get(piece.bytes.clone()).unwrap_or_default()
    }

    /// Returns the display width of the whole line in terminal cells.
    pub(crate) fn width(&self) -> usize { self.runs.iter().map(|run| run.total_width()).sum() }

    /// Reports whether the line has no pieces.
    pub(crate) const fn is_empty(&self) -> bool { self.runs.is_empty() }

    /// Concatenates `parts` into one safe text.
    ///
    /// Adjacent sequential runs of the same shape merge, while shared-unit
    /// expansion runs stay separate so each scalar keeps its range.
    pub(crate) fn concat(parts: &[&Self]) -> Self {
        let capacity = parts.iter().map(|part| part.as_str().len()).sum();
        let mut text = String::with_capacity(capacity);
        let mut runs: Vec<Run> = Vec::new();
        for part in parts {
            text.push_str(part.as_str());
            for run in &part.runs {
                append_run(&mut runs, *run);
            }
        }
        Self { text, runs }
    }

    /// Returns the source UTF-16 units covered by this text.
    #[cfg(test)]
    pub(crate) fn units(&self) -> usize { self.runs.iter().map(|run| run.covered_units()).sum() }

    /// Returns the display column at which `column` (1-indexed UTF-16 units)
    /// lies, measured through this text's pieces.
    pub(crate) fn cell_offset(&self, column: u32) -> usize {
        let target = usize::try_from(column.saturating_sub(1)).unwrap_or(usize::MAX);
        self.locate(target).1
    }

    /// Returns the index of the first piece representing `column`'s target
    /// UTF-16 unit, or the piece count when the column is at or past the end.
    pub(crate) fn target_piece(&self, column: u32) -> usize {
        let target = usize::try_from(column.saturating_sub(1)).unwrap_or(usize::MAX);
        self.locate(target).0
    }

    /// Returns the piece index and display column for `target`, or the piece
    /// count and total width when no piece represents that unit.
    fn locate(&self, target: usize) -> (usize, usize) {
        let mut piece_index = 0usize;
        let mut width_before = 0usize;
        let mut unit_base = 0usize;
        for run in &self.runs {
            if let Some(offset) = run.piece_offset(target, unit_base) {
                let piece = piece_index.saturating_add(offset);
                let column = width_before.saturating_add(offset.saturating_mul(run.width()));
                return (piece, column);
            }
            piece_index = piece_index.saturating_add(run.piece_count());
            width_before = width_before.saturating_add(run.total_width());
            unit_base = unit_base.saturating_add(run.covered_units());
        }
        (piece_index, width_before)
    }
}
