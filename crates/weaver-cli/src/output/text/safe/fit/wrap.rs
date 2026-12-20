//! Streaming greedy wrapping over compact pieces.
//!
//! The wrapper consumes logical pieces one at a time, filling each range to
//! its cell limit and then absorbing following zero-width pieces so combining
//! marks stay attached to the character they modify.

use std::{iter::Peekable, ops::Range};

use crate::output::text::safe::{Pieces, SafeText};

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
}

impl Wrap<'_> {
    /// Returns the active limit and advances past the first range.
    const fn take_limit(&mut self) -> usize {
        let limit = if self.is_first { self.first } else { self.rest };
        self.is_first = false;
        limit
    }

    /// Fills the current range until adding the next piece would exceed `limit`.
    fn fill_until_limit(&mut self, used: &mut usize, end: &mut usize, limit: usize) {
        while *used < limit {
            let Some(next) = self.pieces.peek() else {
                break;
            };
            let width = next.width();
            if (*used).saturating_add(width) > limit {
                break;
            }
            if self.pieces.next().is_none() {
                break;
            }
            *used = (*used).saturating_add(width);
            *end = (*end).saturating_add(1);
            if *used >= limit {
                break;
            }
        }
    }

    /// Absorbs zero-width pieces following the filled range.
    fn absorb_zero_width(&mut self, end: &mut usize) {
        while self.pieces.peek().is_some_and(|piece| piece.width() == 0) {
            if self.pieces.next().is_none() {
                break;
            }
            *end = (*end).saturating_add(1);
        }
    }
}

impl Iterator for Wrap<'_> {
    type Item = Range<usize>;

    fn next(&mut self) -> Option<Range<usize>> {
        let start = self.index;
        let first_piece = self.pieces.next()?;
        let limit = self.take_limit();
        let mut used = first_piece.width();
        let mut end = start.saturating_add(1);
        self.fill_until_limit(&mut used, &mut end, limit);
        self.absorb_zero_width(&mut end);
        self.index = end;
        Some(start..end)
    }
}
