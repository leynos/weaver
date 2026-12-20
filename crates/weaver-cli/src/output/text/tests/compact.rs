//! Packed-metadata behaviour tests for safe-text slicing, wrapping, and fitting.
//!
//! These properties compare packed-piece production helpers with independent
//! slice algorithms over per-piece widths, and pin the near-limit storage cost.

use std::ops::Range;

use proptest::prelude::*;

use super::{
    super::{
        Piece,
        SafeText,
        fit::{window, wrap},
        neutralize,
    },
    any_unsafe_text,
};

/// Returns the piece index covering `cell`, or the piece count.
fn reference_piece_at_cell(widths: &[usize], cell: usize) -> usize {
    let mut offset = 0usize;
    for (index, width) in widths.iter().enumerate() {
        if offset.saturating_add(*width) > cell {
            return index;
        }
        offset = offset.saturating_add(*width);
    }
    widths.len()
}

/// A near-limit ASCII line stores one metadata byte per piece.
#[test]
fn near_limit_ascii_line_metadata_is_compact() {
    let len = usize::try_from(crate::output::source::MAX_SOURCE_BYTES)
        .expect("the source cap fits in usize")
        - 1;
    let line = "x".repeat(len);
    let safe = neutralize(&line);

    assert_eq!(safe.as_str().len(), len, "safe text keeps every byte");
    assert_eq!(safe.width(), len, "ASCII width matches its length");
    assert_eq!(safe.piece_count(), len, "one piece per ASCII scalar");
    assert_eq!(
        safe.metadata_bytes(),
        len,
        "one metadata byte covers each ASCII piece"
    );
    let last_column = u32::try_from(len).expect("the line length fits in u32");
    assert_eq!(
        safe.target_piece(last_column),
        len - 1,
        "last column maps to the last piece"
    );
    assert_eq!(
        safe.cell_offset(last_column),
        len - 1,
        "last column maps to the last cell"
    );
    let end_column = last_column.saturating_add(1);
    assert_eq!(
        safe.target_piece(end_column),
        len,
        "past-end column maps to the piece count"
    );
    assert_eq!(
        safe.cell_offset(end_column),
        len,
        "past-end column maps to the total width"
    );
    let tail = safe.slice(len - 2..len);
    assert_eq!(tail.as_str(), "xx", "tail slice keeps its text");
    assert_eq!(tail.units(), 2, "tail slice covers two source units");
}

/// A near-limit mixed line keeps metadata bounded by its pieces.
#[test]
fn near_limit_mixed_line_metadata_is_bounded() {
    let length = usize::try_from(crate::output::source::MAX_SOURCE_BYTES)
        .expect("the source cap fits in usize")
        .saturating_sub(1);
    let pairs = length
        .checked_div(2)
        .expect("a near-limit length is non-zero");
    let line = "a\t".repeat(pairs);
    let safe = neutralize(&line);
    let expected_pieces = pairs
        .checked_mul(4)
        .expect("the mixed piece count fits in usize");

    assert_eq!(
        safe.piece_count(),
        expected_pieces,
        "each pair expands to four pieces"
    );
    assert_eq!(
        safe.metadata_bytes(),
        expected_pieces,
        "one metadata byte covers each mixed piece"
    );
    assert!(
        safe.metadata_bytes() <= line.len().saturating_mul(2),
        "mixed metadata stays bounded by twice the source length"
    );
    assert_eq!(
        safe.as_str().len(),
        expected_pieces,
        "every expanded space is retained in the text"
    );
    assert_eq!(
        safe.width(),
        expected_pieces,
        "the expanded text width matches its pieces"
    );
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, ..ProptestConfig::default() })]

    /// Slicing preserves the selected pieces, text, width, and units.
    #[test]
    fn slices_match_the_selected_pieces(
        input in any_unsafe_text(),
        start in 0usize..64,
        len in 0usize..32,
    ) {
        let safe = neutralize(&input);
        let pieces: Vec<Piece> = safe.pieces().collect();
        let selected_start = start.min(pieces.len());
        let selected_end = selected_start.saturating_add(len).min(pieces.len());
        let sliced = safe.slice(selected_start..selected_end);

        let expected_text: String = pieces
            .get(selected_start..selected_end)
            .unwrap_or_default()
            .iter()
            .map(|piece| safe.piece_text(piece))
            .collect();
        prop_assert_eq!(sliced.as_str(), expected_text);

        let base = pieces
            .get(selected_start)
            .map_or(0, |piece| piece.units().start);
        let expected_pieces: Vec<(usize, Range<usize>)> = pieces
            .get(selected_start..selected_end)
            .unwrap_or_default()
            .iter()
            .map(|piece| {
                let units = piece.units();
                (
                    piece.width(),
                    units.start.saturating_sub(base)..units.end.saturating_sub(base),
                )
            })
            .collect();
        let actual_pieces: Vec<(usize, Range<usize>)> = sliced
            .pieces()
            .map(|piece| (piece.width(), piece.units()))
            .collect();
        prop_assert_eq!(actual_pieces, expected_pieces);

        let expected_units = if selected_start < selected_end {
            pieces
                .get(selected_end - 1)
                .map_or(0, |piece| piece.units().end.saturating_sub(base))
        } else {
            0
        };
        prop_assert_eq!(sliced.units(), expected_units);
        let expected_width: usize = pieces
            .get(selected_start..selected_end)
            .unwrap_or_default()
            .iter()
            .map(Piece::width)
            .sum();
        prop_assert_eq!(sliced.width(), expected_width);
    }

    /// Streaming wrap agrees with the width algorithm and forward segments.
    #[test]
    fn wrapped_ranges_match_the_width_wrap(
        input in any_unsafe_text(),
        first in 0usize..12,
        rest in 0usize..12,
    ) {
        let safe = neutralize(&input);
        let widths: Vec<usize> = safe.pieces().map(|piece| piece.width()).collect();
        let expected = wrap(&widths, first, rest);
        let actual: Vec<Range<usize>> = safe.wrap_ranges(first, rest).collect();
        prop_assert_eq!(&actual, &expected);
        let slices: Vec<SafeText> = safe.wrap_slices(first, rest).collect();
        let expected_slices: Vec<SafeText> = expected
            .iter()
            .map(|range| safe.slice(range.clone()))
            .collect();
        prop_assert_eq!(slices, expected_slices);
        let joined = safe.wrap_slices(first, rest).fold(String::new(), |mut text, slice| {
            text.push_str(slice.as_str());
            text
        });
        prop_assert_eq!(joined, safe.as_str());
    }

    /// Packed-piece windowing and measurement agree with slice algorithms.
    #[test]
    fn window_and_cell_queries_match_the_width_algorithms(
        input in any_unsafe_text(),
        focus in 0usize..64,
        limit in 0usize..16,
        cell in 0usize..64,
        start in 0usize..64,
        end in 0usize..64,
    ) {
        let safe = neutralize(&input);
        let widths: Vec<usize> = safe.pieces().map(|piece| piece.width()).collect();
        let bounded_focus = focus.checked_rem(widths.len() + 1).unwrap_or(0);
        prop_assert_eq!(
            safe.window_around(bounded_focus, limit),
            window(&widths, bounded_focus, limit)
        );

        let total: usize = widths.iter().sum();
        let bounded_cell = cell.checked_rem(total + 2).unwrap_or(0);
        prop_assert_eq!(
            safe.piece_at_cell(bounded_cell),
            reference_piece_at_cell(&widths, bounded_cell)
        );

        let len = widths.len();
        let range_start = start.checked_rem(len + 1).unwrap_or(0);
        let range_end = end.checked_rem(len + 1).unwrap_or(0);
        let (from, to) = if range_start <= range_end {
            (range_start, range_end)
        } else {
            (range_end, range_start)
        };
        let expected_width: usize = widths
            .get(from..to)
            .map_or(0, |slice| slice.iter().sum());
        prop_assert_eq!(safe.width_between(from..to), expected_width);
    }
}
