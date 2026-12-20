//! Sub-range selection over compact runs.
//!
//! Selection walks runs once, carrying the piece and byte offsets needed to
//! slice both the text and the compact metadata without expanding pieces.

use std::ops::Range;

use super::{
    SafeText,
    run::{Run, append_run},
};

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
        let mut selection = Selection::new(start, end);
        for run in &self.runs {
            selection.visit(*run);
            if selection.reached_end() {
                break;
            }
        }
        selection.finish(self)
    }
}

/// Piece-index bounds requested from a safe text.
#[derive(Clone, Copy)]
struct Bounds {
    /// First requested piece index.
    start: usize,
    /// Exclusive end piece index.
    end: usize,
}

/// Running offsets while visiting runs in display order.
#[derive(Default)]
struct Cursor {
    /// Piece index at the start of the next run.
    piece_index: usize,
    /// Byte index at the start of the next run.
    byte_index: usize,
}

/// Accumulates the selected runs and their contiguous byte range.
struct Selection {
    /// Requested piece bounds.
    bounds: Bounds,
    /// Current position in the source runs.
    cursor: Cursor,
    /// Byte range covered by selected pieces, once any piece is selected.
    bytes: Option<Range<usize>>,
    /// Selected runs in display order.
    runs: Vec<Run>,
}

impl Selection {
    /// Builds an empty selection for non-empty piece bounds.
    fn new(start: usize, end: usize) -> Self {
        Self {
            bounds: Bounds { start, end },
            cursor: Cursor::default(),
            bytes: None,
            runs: Vec::new(),
        }
    }

    /// Records the part of `run` that overlaps the requested bounds.
    fn visit(&mut self, run: Run) {
        let count = run.piece_count();
        let run_start = self.cursor.piece_index;
        let run_end = run_start.saturating_add(count);
        let lo = self.bounds.start.max(run_start);
        let hi = self.bounds.end.min(run_end);
        if lo < hi {
            self.select(run, lo, hi);
        }
        self.cursor.byte_index = self.cursor.byte_index.saturating_add(run.bytes_total());
        self.cursor.piece_index = run_end;
    }

    /// Appends the overlapping portion of `run` selected from `lo` to `hi`.
    fn select(&mut self, run: Run, lo: usize, hi: usize) {
        let run_start = self.cursor.piece_index;
        let local_start = lo.saturating_sub(run_start);
        let local_end = hi.saturating_sub(run_start);
        let bytes_per = run.byte_len();
        let bytes_start = self
            .cursor
            .byte_index
            .saturating_add(local_start.saturating_mul(bytes_per));
        let bytes_end = self
            .cursor
            .byte_index
            .saturating_add(local_end.saturating_mul(bytes_per));
        self.record_bytes(bytes_start..bytes_end);
        let selected_count = u32::try_from(local_end - local_start).unwrap_or(u32::MAX);
        append_run(&mut self.runs, run.subset(selected_count));
    }

    /// Extends the selected byte range to cover `next`.
    fn record_bytes(&mut self, next: Range<usize>) {
        let start = self
            .bytes
            .as_ref()
            .map_or(next.start, |current| current.start);
        self.bytes = Some(start..next.end);
    }

    /// Reports whether the requested end has been passed.
    const fn reached_end(&self) -> bool { self.cursor.piece_index >= self.bounds.end }

    /// Builds the sliced text and closes any trailing shared-unit run.
    fn finish(mut self, source: &SafeText) -> SafeText {
        if let Some(last) = self.runs.last_mut() {
            // A scalar's earlier expansion run may have been followed by an
            // unselected run; the slice still represents the scalar's range.
            last.close_shared_units();
        }
        let text = self
            .bytes
            .and_then(|bytes| source.text.get(bytes))
            .unwrap_or_default()
            .to_owned();
        SafeText {
            text,
            runs: self.runs,
        }
    }
}
