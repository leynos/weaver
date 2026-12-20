//! Compact safe-text storage and the logical piece view.
//!
//! A piece records one indivisible unit of layout, but storing a descriptor
//! struct for every scalar turns a near-limit source line into hundreds of
//! megabytes of metadata. [`SafeText`] stores neutralized text once and keeps
//! one packed metadata byte per logical piece, so mixed source shapes stay
//! bounded while [`SafeText::pieces`] yields the per-piece view callers and
//! invariants expect.

mod fit;
mod meta;
mod pieces;
mod slice;

use std::ops::Range;

pub(super) use self::meta::PieceMeta;
use self::meta::summarize;
pub(crate) use self::pieces::Pieces;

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
    /// One packed metadata byte per logical piece, in display order.
    meta: Vec<PieceMeta>,
    /// Total display width in terminal cells.
    width: usize,
    /// Total source UTF-16 units covered by the pieces.
    units: usize,
}

impl SafeText {
    /// Builds safe text from program-authored text intended to be literal.
    pub(crate) fn literal(text: impl AsRef<str>) -> Self { super::neutralize(text.as_ref()) }

    /// Wraps neutralized text and metadata produced by the builder.
    pub(super) fn from_parts(text: String, meta: Vec<PieceMeta>) -> Self {
        let (width, units) = summarize(meta.as_slice());
        Self {
            text,
            meta,
            width,
            units,
        }
    }

    /// Builds safe text from already-summarized metadata.
    pub(super) const fn from_summary(
        text: String,
        meta: Vec<PieceMeta>,
        width: usize,
        units: usize,
    ) -> Self {
        Self {
            text,
            meta,
            width,
            units,
        }
    }

    /// Returns the concatenated text of every piece.
    pub(crate) const fn as_str(&self) -> &str { self.text.as_str() }

    /// Returns an iterator over the logical pieces in display order.
    pub(crate) const fn pieces(&self) -> Pieces<'_> { Pieces::new(self.meta.as_slice()) }

    /// Returns the number of logical pieces.
    pub(crate) const fn piece_count(&self) -> usize { self.meta.len() }

    /// Returns the number of metadata bytes stored for the pieces.
    #[cfg(test)]
    pub(crate) const fn metadata_bytes(&self) -> usize { self.meta.len() }

    /// Returns the text of `piece`.
    #[cfg(test)]
    pub(crate) fn piece_text(&self, piece: &Piece) -> &str {
        self.text.get(piece.bytes.clone()).unwrap_or_default()
    }

    /// Returns the display width of the whole line in terminal cells.
    pub(crate) const fn width(&self) -> usize { self.width }

    /// Reports whether the line has no pieces.
    pub(crate) const fn is_empty(&self) -> bool { self.meta.is_empty() }

    /// Concatenates `parts` into one safe text.
    pub(crate) fn concat(parts: &[&Self]) -> Self {
        let text_capacity = parts.iter().map(|part| part.text.len()).sum();
        let meta_capacity = parts.iter().map(|part| part.meta.len()).sum();
        let mut text = String::with_capacity(text_capacity);
        let mut meta: Vec<PieceMeta> = Vec::with_capacity(meta_capacity);
        let mut width = 0usize;
        let mut units = 0usize;
        for part in parts {
            text.push_str(part.text.as_str());
            meta.extend_from_slice(part.meta.as_slice());
            width = width.saturating_add(part.width);
            units = units.saturating_add(part.units);
        }
        Self {
            text,
            meta,
            width,
            units,
        }
    }

    /// Returns the source UTF-16 units covered by this text.
    #[cfg(test)]
    pub(crate) const fn units(&self) -> usize { self.units }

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
        let mut unit_cursor = 0usize;
        for piece in &self.meta {
            let is_start = !piece.shares_units();
            let end = unit_cursor.saturating_add(if is_start { piece.units_len() } else { 0 });
            if is_start && (unit_cursor..end).contains(&target) {
                return (piece_index, width_before);
            }
            unit_cursor = end;
            piece_index = piece_index.saturating_add(1);
            width_before = width_before.saturating_add(piece.width());
        }
        (piece_index, width_before)
    }
}

impl AsRef<Self> for SafeText {
    fn as_ref(&self) -> &Self { self }
}
