//! Streaming greedy wrapping and forward-cursor segments over packed pieces.
//!
//! The wrapper consumes logical pieces one at a time, filling each range to
//! its cell limit and then absorbing following zero-width pieces so combining
//! marks stay attached to the character they modify. [`WrapSlices`] reuses
//! that stream to build each segment without rescanning the whole line.

use std::{iter::Peekable, ops::Range};

use crate::output::text::safe::{Pieces, SafeText};

/// One wrapped range and the byte span of its pieces.
pub(super) struct Wrapped {
    /// Piece-index range of the segment.
    pub(super) piece_range: Range<usize>,
    /// Text byte range occupied by the segment's pieces.
    pub(super) byte_range: Range<usize>,
}

impl Wrapped {
    /// Returns the segment's piece-index range.
    #[cfg(test)]
    pub(super) const fn into_range(self) -> Range<usize> { self.piece_range }
}

/// Streaming greedy wrap over a safe text's logical pieces.
pub(super) struct Wrap<'a> {
    /// Pieces remaining to partition.
    pieces: Peekable<Pieces<'a>>,
    /// Index of the next range's first piece.
    index: usize,
    /// Cell limit for the first range.
    first: usize,
    /// Cell limit for every later range.
    rest: usize,
    /// Whether the next range is the first.
    is_first: bool,
}

impl<'a> Wrap<'a> {
    /// Builds a wrapper over `text` with separate first and later limits.
    pub(super) fn new(text: &'a SafeText, first: usize, rest: usize) -> Self {
        Self {
            pieces: text.pieces().peekable(),
            index: 0,
            first,
            rest,
            is_first: true,
        }
    }

    /// Returns the active limit and advances past the first range.
    const fn take_limit(&mut self) -> usize {
        let limit = if self.is_first { self.first } else { self.rest };
        self.is_first = false;
        limit
    }

    /// Fills `part` until adding the next piece would exceed `limit`.
    fn fill_until_limit(&mut self, part: &mut Wrapped, used: &mut usize, limit: usize) {
        while *used < limit {
            let Some(next) = self.pieces.peek() else {
                break;
            };
            let width = next.width();
            if (*used).saturating_add(width) > limit {
                break;
            }
            let Some(piece) = self.pieces.next() else {
                break;
            };
            *used = (*used).saturating_add(width);
            part.byte_range.end = piece.bytes.end;
            part.piece_range.end = part.piece_range.end.saturating_add(1);
            if *used >= limit {
                break;
            }
        }
    }

    /// Absorbs zero-width pieces following the filled range.
    fn absorb_zero_width(&mut self, part: &mut Wrapped) {
        while self.pieces.peek().is_some_and(|piece| piece.width() == 0) {
            let Some(piece) = self.pieces.next() else {
                break;
            };
            part.byte_range.end = piece.bytes.end;
            part.piece_range.end = part.piece_range.end.saturating_add(1);
        }
    }
}

impl Iterator for Wrap<'_> {
    type Item = Wrapped;

    fn next(&mut self) -> Option<Wrapped> {
        let start = self.index;
        let first_piece = self.pieces.next()?;
        let mut part = Wrapped {
            piece_range: start..start.saturating_add(1),
            byte_range: first_piece.bytes.clone(),
        };
        let limit = self.take_limit();
        let mut used = first_piece.width();
        self.fill_until_limit(&mut part, &mut used, limit);
        self.absorb_zero_width(&mut part);
        self.index = part.piece_range.end;
        Some(part)
    }
}

/// Forward-cursor iterator yielding wrapped segments as owned safe text.
pub(super) struct WrapSlices<'a> {
    /// Source text for each segment.
    source: &'a SafeText,
    /// Underlying range stream.
    wrap: Wrap<'a>,
}

impl<'a> WrapSlices<'a> {
    /// Builds a segment iterator over `source`.
    pub(super) fn new(source: &'a SafeText, first: usize, rest: usize) -> Self {
        Self {
            source,
            wrap: Wrap::new(source, first, rest),
        }
    }
}

impl Iterator for WrapSlices<'_> {
    type Item = SafeText;

    fn next(&mut self) -> Option<SafeText> {
        let wrapped = self.wrap.next()?;
        Some(self.source.segment(wrapped.piece_range, wrapped.byte_range))
    }
}
