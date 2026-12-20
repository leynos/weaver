//! Compact per-piece metadata.
//!
//! One byte records the byte length, display width, source UTF-16 length, and
//! whether a piece shares its source scalar with the preceding piece. Storing
//! one byte per logical piece bounds metadata for mixed source shapes without
//! a descriptor struct per character.

/// Packed metadata for one logical piece.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PieceMeta(u8);

impl PieceMeta {
    /// Bit marking a piece that shares the preceding piece's source range.
    const SHARE_UNITS: u8 = 0x80;
    /// Bit marking a two-unit source scalar.
    const UNITS_TWO: u8 = 0x10;
    /// Shift of the two-bit display width.
    const WIDTH_SHIFT: u8 = 5;
    /// Mask of the encoded byte length minus one.
    const BYTE_LEN_MASK: u8 = 0x03;

    /// Builds metadata for one piece.
    pub(crate) fn new(byte_len: usize, width: usize, units_len: usize, shares_units: bool) -> Self {
        let bytes = u8::try_from(byte_len.saturating_sub(1)).unwrap_or(0) & Self::BYTE_LEN_MASK;
        let width_bits = u8::try_from(width).unwrap_or(0) & 0x03;
        let units = if units_len >= 2 { Self::UNITS_TWO } else { 0 };
        let share = if shares_units { Self::SHARE_UNITS } else { 0 };
        Self(bytes | (width_bits << Self::WIDTH_SHIFT) | units | share)
    }

    /// Returns the byte length of this piece's text.
    pub(super) fn byte_len(self) -> usize { usize::from(self.0 & Self::BYTE_LEN_MASK) + 1 }

    /// Returns the display width of this piece in terminal cells.
    pub(super) fn width(self) -> usize { usize::from((self.0 >> Self::WIDTH_SHIFT) & 0x03) }

    /// Returns the source UTF-16 units represented by this piece.
    pub(super) const fn units_len(self) -> usize {
        if self.0 & Self::UNITS_TWO == 0 { 1 } else { 2 }
    }

    /// Reports whether this piece shares the previous piece's source range.
    pub(super) const fn shares_units(self) -> bool { self.0 & Self::SHARE_UNITS != 0 }

    /// Returns a copy that starts a new source range.
    pub(super) const fn without_shared_units(self) -> Self { Self(self.0 & !Self::SHARE_UNITS) }
}

/// Sums display width and source units over `meta`.
pub(super) fn summarize(meta: &[PieceMeta]) -> (usize, usize) {
    meta.iter()
        .copied()
        .fold((0usize, 0usize), |(width, units), piece| {
            let next_width = width.saturating_add(piece.width());
            let next_units = if piece.shares_units() {
                units
            } else {
                units.saturating_add(piece.units_len())
            };
            (next_width, next_units)
        })
}
