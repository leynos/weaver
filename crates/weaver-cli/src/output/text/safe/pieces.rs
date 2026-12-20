//! Logical piece iteration over compact runs.
//!
//! [`Pieces`] expands a safe text's runs only as callers consume them, keeping
//! the per-piece view available without storing a descriptor for every scalar.

use super::{Piece, run::Run};

/// Iterator over the logical pieces of a [`SafeText`](super::SafeText).
pub(crate) struct Pieces<'a> {
    /// Runs backing the text.
    runs: &'a [Run],
    /// Current run index.
    run_index: usize,
    /// Offset of the next piece within the current run.
    offset: usize,
    /// Byte offset at which the current run starts.
    run_byte: usize,
    /// Source UTF-16 offset at which the current run starts.
    run_units: usize,
}

impl<'a> Pieces<'a> {
    /// Builds an iterator over `runs`.
    pub(super) const fn new(runs: &'a [Run]) -> Self {
        Self {
            runs,
            run_index: 0,
            offset: 0,
            run_byte: 0,
            run_units: 0,
        }
    }
}

impl Iterator for Pieces<'_> {
    type Item = Piece;

    fn next(&mut self) -> Option<Piece> {
        loop {
            let run = self.runs.get(self.run_index)?;
            if self.offset >= run.piece_count() {
                self.run_byte += run.bytes_total();
                self.run_units += run.covered_units();
                self.run_index += 1;
                self.offset = 0;
                continue;
            }
            let byte_start = self.run_byte + self.offset.saturating_mul(run.byte_len());
            let byte_end = byte_start + run.byte_len();
            let unit_len = run.piece_units();
            let units = if run.is_expansion() {
                self.run_units..self.run_units.saturating_add(unit_len)
            } else {
                let step = run.unit_step();
                let start = self
                    .run_units
                    .saturating_add(self.offset.saturating_mul(step));
                start..start.saturating_add(unit_len)
            };
            self.offset += 1;
            return Some(Piece {
                bytes: byte_start..byte_end,
                width: run.width(),
                units,
            });
        }
    }
}
