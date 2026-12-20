//! Run-aware fitting, wrapping, and width queries for safe text.
//!
//! The child modules separate width scans, bounded window selection, and
//! streaming greedy wrapping so each algorithm stays small while operating on
//! compact runs instead of a per-character width vector.

mod widths;
mod window;
mod wrap;

use std::ops::Range;

use super::SafeText;

impl SafeText {
    /// Partitions the text into greedy ranges fitting `first` and then `rest`.
    pub(crate) fn wrap_ranges(
        &self,
        first: usize,
        rest: usize,
    ) -> impl Iterator<Item = Range<usize>> + '_ {
        wrap::Wrap::new(self, first, rest)
    }
}
