//! Position and coordinate helpers for source text.

use super::CardExtractionError;

/// Converts a `usize` to `u32`, saturating at [`u32::MAX`] for files larger
/// than 4 GiB, an edge case that is unreachable in normal operation.
pub(super) fn usize_to_u32(value: usize) -> u32 { u32::try_from(value).unwrap_or(u32::MAX) }

/// Converts a one-based line/column request into a byte offset into `source`.
///
/// Columns are counted in `char`s, not bytes, so multi-byte characters before
/// the target column are accounted for correctly. A column one past the last
/// character on a line is accepted, since that is where an inserted symbol
/// would begin.
///
/// # Errors
///
/// Returns [`CardExtractionError::PositionOutOfRange`] when `line` or
/// `column` is zero, when `line` exceeds the number of lines in `source`, or
/// when `column` is beyond the end of the requested line.
pub(super) fn position_to_byte(
    source: &str,
    line: u32,
    column: u32,
) -> Result<usize, CardExtractionError> {
    weaver_syntax::scalar_position_offset(source, line, column)
        .map_err(|_| CardExtractionError::PositionOutOfRange { line, column })
}

#[cfg(test)]
mod tests {
    //! Check the card adapter's error context and insertion points.

    use rstest::rstest;

    use super::{CardExtractionError, position_to_byte};

    #[rstest]
    #[case("é\r\n🦀x", 2, 2, Some(8))]
    #[case("\n", 1, 1, Some(0))]
    #[case("a\rb\r", 1, 4, Some(3))]
    #[case("a\r", 1, 3, None)]
    #[case("", 1, 1, None)]
    #[case("\n", 2, 1, None)]
    #[case("x", 0, 1, None)]
    #[case("x", 1, 0, None)]
    #[case("x", u32::MAX, u32::MAX, None)]
    fn card_position_preserves_coordinates(
        #[case] source: &str,
        #[case] line: u32,
        #[case] column: u32,
        #[case] offset: Option<usize>,
    ) {
        assert_eq!(
            position_to_byte(source, line, column),
            offset.ok_or(CardExtractionError::PositionOutOfRange { line, column }),
            "card position {line}:{column} in {source:?}"
        );
    }
}
