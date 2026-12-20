//! Logical piece iteration over packed metadata.
//!
//! [`Pieces`] decodes one metadata byte at a time and reconstructs the source
//! UTF-16 range each piece shares or starts, keeping the per-piece view
//! available without storing a descriptor struct per scalar.

use super::{Piece, meta::PieceMeta};

/// Iterator over the logical pieces of a [`SafeText`](super::SafeText).
pub(crate) struct Pieces<'a> {
    /// Packed metadata for every piece, in display order.
    meta: &'a [PieceMeta],
    /// Index of the next piece.
    index: usize,
    /// Byte offset of the next piece in the owning text.
    byte_offset: usize,
    /// Source UTF-16 offset at the start of the next new scalar.
    unit_cursor: usize,
    /// Source range shared by the current expansion's pieces.
    current_units: std::ops::Range<usize>,
}

impl<'a> Pieces<'a> {
    /// Builds an iterator over `meta`.
    pub(super) const fn new(meta: &'a [PieceMeta]) -> Self {
        Self {
            meta,
            index: 0,
            byte_offset: 0,
            unit_cursor: 0,
            current_units: 0..0,
        }
    }
}

impl Iterator for Pieces<'_> {
    type Item = Piece;

    fn next(&mut self) -> Option<Piece> {
        let meta = *self.meta.get(self.index)?;
        let byte_start = self.byte_offset;
        let byte_end = byte_start.saturating_add(meta.byte_len());
        self.byte_offset = byte_end;
        let units = if meta.shares_units() {
            self.current_units.clone()
        } else {
            let end = self.unit_cursor.saturating_add(meta.units_len());
            let range = self.unit_cursor..end;
            self.unit_cursor = end;
            self.current_units = range.clone();
            range
        };
        self.index = self.index.saturating_add(1);
        Some(Piece {
            bytes: byte_start..byte_end,
            width: meta.width(),
            units,
        })
    }
}
