//! Compact run shapes and arithmetic for logical pieces.
//!
//! A [`Run`] groups logical pieces that share byte length, display width, and
//! source UTF-16 span. Sequential runs advance one scalar per piece, while
//! expansion runs let the emitted pieces of a tab or escape share one scalar
//! range.

/// The invariant shape of every piece in a run.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct RunShape {
    /// Byte length of each piece's text.
    byte_len: u8,
    /// Display width of each piece in terminal cells.
    width: u8,
    /// Source UTF-16 units represented by each piece.
    units_len: u8,
}

impl RunShape {
    /// Builds a shape from compact lengths.
    pub(crate) const fn new(byte_len: u8, width: u8, units_len: u8) -> Self {
        Self {
            byte_len,
            width,
            units_len,
        }
    }
}

/// One compact group of logical pieces sharing the same shape.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Run {
    /// Number of logical pieces in this run.
    piece_count: u32,
    /// Shape shared by every piece in the run.
    shape: RunShape,
    /// Source-unit advance between consecutive pieces; zero shares one scalar.
    units_step: u8,
    /// Source units covered after a shared-unit run; ignored for sequential runs.
    units_advance: u8,
}

impl Run {
    /// Builds a one-piece run for an ordinary safe scalar.
    pub(crate) const fn regular(shape: RunShape) -> Self {
        Self {
            piece_count: 1,
            shape,
            units_step: shape.units_len,
            units_advance: 0,
        }
    }

    /// Builds a run whose pieces all share one source scalar's UTF-16 range.
    ///
    /// `units_advance` is zero when a later run of the same scalar follows, so
    /// that the shared range is not counted twice.
    pub(crate) const fn expansion(shape: RunShape, units_advance: u8, piece_count: u32) -> Self {
        Self {
            piece_count,
            shape,
            units_step: 0,
            units_advance,
        }
    }

    /// Returns the number of logical pieces in this run.
    pub(super) fn piece_count(self) -> usize {
        usize::try_from(self.piece_count).unwrap_or(usize::MAX)
    }

    /// Returns the display width of one piece in this run.
    pub(super) fn width(self) -> usize { usize::from(self.shape.width) }

    /// Returns the byte length of one piece in this run.
    pub(super) fn byte_len(self) -> usize { usize::from(self.shape.byte_len) }

    /// Returns the source UTF-16 units represented by one piece.
    pub(super) fn piece_units(self) -> usize { usize::from(self.shape.units_len) }

    /// Returns the source-unit advance between sequential pieces.
    pub(super) fn unit_step(self) -> usize { usize::from(self.units_step) }

    /// Reports whether every piece shares one source scalar's unit range.
    pub(super) const fn is_expansion(self) -> bool { self.units_step == 0 }

    /// Returns the total bytes occupied by this run's pieces.
    pub(super) fn bytes_total(self) -> usize { self.piece_count().saturating_mul(self.byte_len()) }

    /// Returns the total display width of this run's pieces.
    pub(super) fn total_width(self) -> usize { self.piece_count().saturating_mul(self.width()) }

    /// Returns the source UTF-16 units covered by this run.
    pub(super) fn covered_units(self) -> usize {
        if self.is_expansion() {
            usize::from(self.units_advance)
        } else {
            self.piece_count().saturating_mul(self.unit_step())
        }
    }

    /// Extends this run with one ordinary scalar of the same shape, if possible.
    pub(crate) fn try_extend_regular(&mut self, shape: RunShape) -> bool {
        let matches =
            self.units_step != 0 && self.shape == shape && self.units_step == shape.units_len;
        if !matches {
            return false;
        }
        let Some(next) = self.piece_count.checked_add(1) else {
            return false;
        };
        self.piece_count = next;
        true
    }

    /// Returns a copy of this run covering `piece_count` pieces.
    pub(super) const fn subset(self, piece_count: u32) -> Self {
        Self {
            piece_count,
            ..self
        }
    }

    /// Marks a shared-unit expansion run as covering its scalar's range.
    pub(super) const fn close_shared_units(&mut self) {
        if !self.is_expansion() || self.units_advance != 0 {
            return;
        }
        self.units_advance = self.shape.units_len;
    }

    /// Returns the piece offset within this run representing `target`, if any.
    pub(super) fn piece_offset(self, target: usize, unit_base: usize) -> Option<usize> {
        if self.is_expansion() {
            return self.expansion_offset(target, unit_base);
        }
        let step = self.unit_step();
        let count = self.piece_count();
        let end = unit_base.saturating_add(count.saturating_mul(step));
        if !(unit_base..end).contains(&target) {
            return None;
        }
        let offset = (target - unit_base).checked_div(step).unwrap_or(0);
        (offset < count).then_some(offset)
    }

    /// Returns zero when `target` lies in this shared-unit scalar's range.
    fn expansion_offset(self, target: usize, unit_base: usize) -> Option<usize> {
        if target < unit_base {
            return None;
        }
        let end = unit_base.saturating_add(self.piece_units());
        (target < end).then_some(0)
    }
}

/// Appends `run`, merging adjacent sequential runs of the same shape.
pub(super) fn append_run(runs: &mut Vec<Run>, run: Run) {
    if let Some(last) = runs.last_mut()
        && let Some(count) = merge_count(*last, run)
    {
        last.piece_count = count;
        return;
    }
    runs.push(run);
}

/// Returns the combined piece count when two runs can merge.
const fn merge_count(left: Run, right: Run) -> Option<u32> {
    if !can_merge(left, right) {
        return None;
    }
    left.piece_count.checked_add(right.piece_count)
}

/// Reports whether two sequential runs share a shape and can merge.
const fn can_merge(left: Run, right: Run) -> bool {
    left.units_step != 0
        && right.units_step != 0
        && left.shape.byte_len == right.shape.byte_len
        && left.shape.width == right.shape.width
        && left.shape.units_len == right.shape.units_len
        && left.units_step == right.units_step
}
