//! Width scans over compact runs.
//!
//! These helpers answer range-width and cell-to-piece queries without
//! materializing per-piece width vectors.

use std::ops::Range;

use crate::output::text::safe::{SafeText, run::Run};

/// Yields the widths of pieces from `start` to the end of the text.
pub(super) struct Forward<'a> {
    /// Runs backing the text.
    runs: &'a [Run],
    /// Current run index.
    run_index: usize,
    /// Offset of the next piece within the current run.
    offset: usize,
}

impl<'a> Forward<'a> {
    /// Builds an iterator starting at piece `start`.
    pub(super) fn new(text: &'a SafeText, mut start: usize) -> Self {
        for (run_index, run) in text.runs.iter().enumerate() {
            let count = run.piece_count();
            if start < count {
                return Self {
                    runs: &text.runs,
                    run_index,
                    offset: start,
                };
            }
            start = start.saturating_sub(count);
        }
        Self {
            runs: &text.runs,
            run_index: text.runs.len(),
            offset: 0,
        }
    }
}

impl Iterator for Forward<'_> {
    type Item = usize;

    fn next(&mut self) -> Option<usize> {
        loop {
            let run = self.runs.get(self.run_index)?;
            let count = run.piece_count();
            if self.offset >= count {
                self.run_index += 1;
                self.offset = 0;
                continue;
            }
            let width = run.width();
            self.offset += 1;
            if self.offset == count {
                self.run_index += 1;
                self.offset = 0;
            }
            return Some(width);
        }
    }
}

/// Yields the widths of pieces immediately before `start`, moving leftwards.
pub(super) struct Backward<'a> {
    /// Runs backing the text.
    runs: &'a [Run],
    /// Current run index.
    run_index: usize,
    /// Pieces left to yield from the current run.
    remaining: usize,
}

impl<'a> Backward<'a> {
    /// Builds an iterator yielding pieces `start - 1` down to zero.
    pub(super) fn new(text: &'a SafeText, start: usize) -> Self {
        if start == 0 {
            return Self {
                runs: &text.runs,
                run_index: 0,
                remaining: 0,
            };
        }
        let mut remaining = start;
        for (run_index, run) in text.runs.iter().enumerate() {
            let count = run.piece_count();
            if remaining <= count {
                return Self {
                    runs: &text.runs,
                    run_index,
                    remaining,
                };
            }
            remaining = remaining.saturating_sub(count);
        }
        Self {
            runs: &text.runs,
            run_index: 0,
            remaining: 0,
        }
    }
}

impl Backward<'_> {
    /// Moves to the preceding run and loads its piece count.
    fn refill(&mut self) -> Option<()> {
        if self.run_index == 0 {
            return None;
        }
        self.run_index -= 1;
        let run = self.runs.get(self.run_index)?;
        self.remaining = run.piece_count();
        Some(())
    }
}

impl Iterator for Backward<'_> {
    type Item = usize;

    fn next(&mut self) -> Option<usize> {
        while self.remaining == 0 {
            self.refill()?;
        }
        let run = self.runs.get(self.run_index)?;
        self.remaining -= 1;
        Some(run.width())
    }
}

impl SafeText {
    /// Returns the display width of pieces in `range`.
    pub(crate) fn width_between(&self, range: Range<usize>) -> usize {
        let len = self.piece_count();
        let start = range.start.min(len);
        let end = range.end.min(len).max(start);
        if start == end {
            return 0;
        }
        let mut width = 0usize;
        let mut piece_index = 0usize;
        for run in &self.runs {
            let count = run.piece_count();
            let run_end = piece_index.saturating_add(count);
            let lo = start.max(piece_index);
            let hi = end.min(run_end);
            if lo < hi {
                width = width.saturating_add((hi - lo).saturating_mul(run.width()));
            }
            piece_index = run_end;
            if piece_index >= end {
                break;
            }
        }
        width
    }

    /// Returns the index of the piece covering `cell`, or the piece count.
    pub(crate) fn piece_at_cell(&self, cell: usize) -> usize {
        let mut offset = 0usize;
        let mut piece_index = 0usize;
        for run in &self.runs {
            let count = run.piece_count();
            let width = run.width();
            if width == 0 {
                piece_index = piece_index.saturating_add(count);
                continue;
            }
            let cells = count.saturating_mul(width);
            if offset <= cell && cell < offset.saturating_add(cells) {
                let local = (cell - offset).checked_div(width).unwrap_or(0);
                return piece_index.saturating_add(local);
            }
            offset = offset.saturating_add(cells);
            piece_index = piece_index.saturating_add(count);
        }
        piece_index
    }
}
