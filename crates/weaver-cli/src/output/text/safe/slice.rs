//! Sub-range selection over packed pieces.
//!
//! Selection copies the selected metadata bytes and text range directly, so a
//! bounded-width wrapper can emit consecutive segments without rescanning the
//! whole line.

use std::ops::Range;

use super::{SafeText, meta::summarize};

impl SafeText {
    /// Returns the sub-range of pieces selected by `range`.
    ///
    /// Out-of-range indices are clamped, matching slice semantics elsewhere in
    /// the renderer, so a window computed against one list cannot panic when
    /// applied to a shorter one.
    pub(crate) fn slice(&self, range: Range<usize>) -> Self {
        let len = self.piece_count();
        let start = range.start.min(len);
        let end = range.end.min(len).max(start);
        if start == end {
            return Self::default();
        }
        let bytes = self.byte_range(start, end);
        self.segment(start..end, bytes)
    }

    /// Builds a slice from known piece and byte ranges.
    ///
    /// The first selected piece starts a new source range so a slice beginning
    /// inside an expanded scalar still covers that scalar's full unit span.
    pub(super) fn segment(&self, pieces: Range<usize>, bytes: Range<usize>) -> Self {
        let mut meta = self.meta.get(pieces).unwrap_or_default().to_vec();
        if let Some(first) = meta.first_mut() {
            *first = first.without_shared_units();
        }
        let (width, units) = summarize(meta.as_slice());
        let text = self.text.get(bytes).unwrap_or_default().to_owned();
        Self::from_summary(text, meta, width, units)
    }

    /// Returns the byte range occupied by pieces `start..end`.
    fn byte_range(&self, start: usize, end: usize) -> Range<usize> {
        let mut offset = 0usize;
        let mut start_byte = 0usize;
        for (index, meta) in self.meta.iter().enumerate() {
            if index == start {
                start_byte = offset;
            }
            if index >= end {
                break;
            }
            offset = offset.saturating_add(meta.byte_len());
        }
        start_byte..offset
    }
}
