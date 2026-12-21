//! Bounded fitting, wrapping, and width queries for packed safe text.
//!
//! The child modules separate width scans, bounded window selection, and
//! streaming greedy wrapping so each algorithm stays small while operating on
//! packed piece metadata instead of a per-character width vector.

mod widths;
mod window;
mod wrap;

#[cfg(test)]
use std::ops::Range;

use super::SafeText;

impl SafeText {
    /// Partitions the text into greedy ranges fitting `first` and then `rest`.
    #[cfg(test)]
    pub(crate) fn wrap_ranges(
        &self,
        first: usize,
        rest: usize,
    ) -> impl Iterator<Item = Range<usize>> + '_ {
        wrap::Wrap::new(self, first, rest).map(wrap::Wrapped::into_range)
    }

    /// Partitions the text into owned segments fitting `first` and then `rest`.
    ///
    /// Segments are produced by a forward cursor, so wrapping a long mixed-shape
    /// line does not rescan the line for every segment.
    pub(crate) fn wrap_slices(&self, first: usize, rest: usize) -> impl Iterator<Item = Self> + '_ {
        wrap::WrapSlices::new(self, first, rest)
    }
}
