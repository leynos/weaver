//! Greedy wrapping over piece widths.
//!
//! [`wrap`] partitions a slice of per-piece display widths into consecutive
//! ranges, each fitting its limit. Layout code computes widths once from a
//! [`SafeText`](super::SafeText) and reuses them for wrapping and for the width
//! bound, so nothing re-measures a string.
//!
//! ```text
//! assert!(wrap(&[], 10, 10).is_empty());
//! assert_eq!(wrap(&[1, 1, 1], 10, 10), vec![0..3]);
//! assert_eq!(wrap(&[2, 2, 2], 4, 4), vec![0..2, 2..3]);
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

#[cfg(test)]
mod tests;
