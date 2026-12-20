//! Width scans over packed piece metadata.
//!
//! These helpers answer range-width and cell-to-piece queries without
//! materializing per-piece width vectors.

use std::ops::Range;

use crate::output::text::safe::{SafeText, meta::PieceMeta};

/// Yields the widths of pieces from `start` to the end of the text.
pub(super) struct Forward<'a> {
    /// Packed metadata backing the text.
    meta: &'a [PieceMeta],
    /// Index of the next piece.
    index: usize,
}

impl<'a> Forward<'a> {
    /// Builds an iterator starting at piece `start`.
    pub(super) fn new(text: &'a SafeText, start: usize) -> Self {
        Self {
            meta: text.meta.as_slice(),
            index: start.min(text.meta.len()),
        }
    }
}

impl Iterator for Forward<'_> {
    type Item = usize;

    fn next(&mut self) -> Option<usize> {
        let width = self.meta.get(self.index)?.width();
        self.index = self.index.saturating_add(1);
        Some(width)
    }
}

/// Yields the widths of pieces immediately before `start`, moving leftwards.
pub(super) struct Backward<'a> {
    /// Packed metadata backing the text.
    meta: &'a [PieceMeta],
    /// Index one past the next piece to yield.
    index: usize,
}

impl<'a> Backward<'a> {
    /// Builds an iterator yielding pieces `start - 1` down to zero.
    pub(super) fn new(text: &'a SafeText, start: usize) -> Self {
        Self {
            meta: text.meta.as_slice(),
            index: start.min(text.meta.len()),
        }
    }
}

impl Iterator for Backward<'_> {
    type Item = usize;

    fn next(&mut self) -> Option<usize> {
        self.index = self.index.checked_sub(1)?;
        self.meta.get(self.index).copied().map(PieceMeta::width)
    }
}

impl SafeText {
    /// Returns the display width of pieces in `range`.
    pub(crate) fn width_between(&self, range: Range<usize>) -> usize {
        let len = self.piece_count();
        let start = range.start.min(len);
        let end = range.end.min(len).max(start);
        self.meta
            .get(start..end)
            .unwrap_or_default()
            .iter()
            .copied()
            .map(PieceMeta::width)
            .sum()
    }

    /// Returns the index of the piece covering `cell`, or the piece count.
    pub(crate) fn piece_at_cell(&self, cell: usize) -> usize {
        let mut offset = 0usize;
        for (index, meta) in self.meta.iter().enumerate() {
            let width = meta.width();
            if width == 0 {
                continue;
            }
            if offset <= cell && cell < offset.saturating_add(width) {
                return index;
            }
            offset = offset.saturating_add(width);
        }
        self.piece_count()
    }
}
