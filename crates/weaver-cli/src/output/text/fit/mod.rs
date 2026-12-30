//! Greedy wrapping and windowing over piece widths.
//!
//! [`wrap`] partitions a slice of per-piece display widths into consecutive
//! ranges, each fitting its limit. [`window`] selects the visible range around
//! a focus piece, reserving a cell for the caret. Layout code computes widths
//! once from a [`SafeText`](super::SafeText) and reuses them for wrapping and
//! for the width bound, so nothing re-measures a string.
//!
//! ```text
//! assert!(wrap(&[], 10, 10).is_empty());
//! assert_eq!(wrap(&[1, 1, 1], 10, 10), vec![0..3]);
//! assert_eq!(wrap(&[2, 2, 2], 4, 4), vec![0..2, 2..3]);
//! assert_eq!(window(&[1, 1, 1], 3, 3), 1..3);
//! ```
//!
//! # Invariants
//!
//! - The ranges are consecutive and cover the input exactly once.
//! - Each range meets its limit, unless a single piece is wider than the limit, in which case that
//!   piece occupies a range alone.
//! - Each range is greedy-maximal: the next piece would not have fitted.
//! - No range after the first begins with a zero-width piece, because a detached combining mark
//!   belongs with the character it modifies.
//! - A window contains its focus, keeps the pieces before the focus plus one caret cell within the
//!   limit, totals at most the limit, clips away a detached combining mark at its start, and is
//!   inclusion-maximal among ranges satisfying those clauses.

use std::ops::Range;

/// Partitions `widths` into greedy ranges fitting `first` and then `rest`.
///
/// The first range may use `first` cells and every later range `rest`, because
/// a caller may indent only the first line under a label. Zero-width pieces
/// cost nothing, so they are absorbed by the range that precedes them.
///
/// # Examples
///
/// ```text
/// assert_eq!(wrap(&[1, 1, 0, 1], 2, 2), vec![0..3, 3..4]);
/// assert_eq!(wrap(&[2, 5, 1], 4, 4), vec![0..2, 2..3, 3..4]);
/// ```
pub(crate) fn wrap(widths: &[usize], first: usize, rest: usize) -> Vec<Range<usize>> {
    let mut ranges = Vec::new();
    let mut start = 0usize;

    while start < widths.len() {
        let limit = if ranges.is_empty() { first } else { rest };
        let end = next_range_end(widths, start, limit);
        ranges.push(start..end);
        start = end;
    }

    ranges
}

/// Returns the end of the greedy range beginning at `start`.
fn next_range_end(widths: &[usize], start: usize, limit: usize) -> usize {
    let mut used = 0usize;
    let mut end = start;
    while let Some(width) = widths.get(end).copied() {
        if used + width > limit && end > start {
            break;
        }
        used += width;
        end += 1;
        if used >= limit {
            break;
        }
    }
    // Zero-width pieces belong to this range rather than opening the next one
    // with a detached combining mark.
    while widths.get(end).copied() == Some(0) {
        end += 1;
    }
    // Always make progress so the caller's loop terminates.
    end.max(start + 1).min(widths.len())
}

/// Selects the visible piece range around `focus` within `limit` cells.
///
/// `focus` is a piece index in `0..=widths.len()`; the caret is drawn in the
/// cell immediately before the focus piece, or after the last piece when
/// `focus` is `widths.len()`. One cell of `limit` is reserved for that caret,
/// and a zero-width piece is never chosen as the start unless the range begins
/// at the first piece.
///
/// The whole input is returned when it fits with the caret. Otherwise the
/// result is inclusion-maximal: no wider range still satisfies the clauses.
///
/// # Examples
///
/// ```text
/// assert_eq!(window(&[1, 1, 1], 1, 5), 0..3);
/// assert_eq!(window(&[1, 1, 1], 3, 3), 1..3);
/// assert_eq!(window(&[2, 0, 2], 2, 3), 2..3);
/// ```
pub(crate) fn window(widths: &[usize], focus: usize, limit: usize) -> Range<usize> {
    let len = widths.len();
    let focus_index = focus.min(len);
    let total_all: usize = widths.iter().sum();
    let before_all: usize = widths
        .get(..focus_index)
        .map_or(0, |slice| slice.iter().sum());
    if total_all <= limit && before_all.saturating_add(1) <= limit {
        return 0..len;
    }

    let mut bounds = WindowBounds::around(widths, focus_index);
    expand_left(widths, &mut bounds, limit);
    expand_right(widths, &mut bounds, limit);
    bounds.start..bounds.end
}

/// Mutable bounds of the window while it grows around the focus.
struct WindowBounds {
    /// First visible piece.
    start: usize,
    /// One past the last visible piece.
    end: usize,
    /// Cells used by `start..end`.
    total: usize,
    /// Cells between the given start and the focus caret.
    before: usize,
}

impl WindowBounds {
    /// Starts at the focus piece, or after the last piece when focus is at end.
    fn around(widths: &[usize], focus_index: usize) -> Self {
        let (end, total) = if focus_index < widths.len() {
            (
                focus_index + 1,
                widths.get(focus_index).copied().unwrap_or(0),
            )
        } else {
            (focus_index, 0)
        };
        Self {
            start: focus_index,
            end,
            total,
            before: 0,
        }
    }
}

/// Moves `start` back over zero-width pieces preceding it.
fn zero_run_start(widths: &[usize], mut start: usize) -> usize {
    while start > 0 && widths.get(start - 1).copied().unwrap_or(1) == 0 {
        start -= 1;
    }
    start
}

/// Returns the piece index and width of the next unit left of `base`.
fn left_unit(widths: &[usize], base: usize) -> (usize, usize) {
    if base > 0 {
        let index = base - 1;
        (index, widths.get(index).copied().unwrap_or(0))
    } else {
        (0, 0)
    }
}

/// Expands the window left over whole units while the limit allows.
///
/// A unit is the nearest non-zero piece plus any zero-width pieces between it
/// and the current start. A lone zero-width piece never becomes the start
/// unless the range opens at piece zero.
fn expand_left(widths: &[usize], bounds: &mut WindowBounds, limit: usize) {
    while bounds.start > 0 {
        let base = zero_run_start(widths, bounds.start);
        let (next_start, cost) = left_unit(widths, base);
        if bounds.before.saturating_add(cost).saturating_add(1) > limit
            || bounds.total + cost > limit
        {
            break;
        }
        bounds.start = next_start;
        bounds.before += cost;
        bounds.total += cost;
    }
}

/// Expands the window right; zero-width pieces are free and always included.
fn expand_right(widths: &[usize], bounds: &mut WindowBounds, limit: usize) {
    while bounds.end < widths.len() {
        let width = widths.get(bounds.end).copied().unwrap_or(0);
        if width != 0 && bounds.total + width > limit {
            break;
        }
        bounds.total += width;
        bounds.end += 1;
    }
}

#[cfg(test)]
mod tests;
