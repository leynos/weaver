//! One-based human coordinates shared by card extraction and refactoring.

/// The requested line or scalar column does not exist in this source.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PositionOutOfRange;

/// Resolve a one-based line and Unicode scalar column to a UTF-8 byte boundary.
///
/// LF terminates a line. A final CR on each line is hidden. The insertion
/// point immediately after visible text is valid, including on an empty line.
///
/// # Errors
///
/// Returns [`PositionOutOfRange`] for zero, absent lines or columns beyond
/// the insertion point. Empty input and a final LF supply no additional line.
///
/// # Examples
///
/// ```
/// use weaver_syntax::{PositionOutOfRange, scalar_position_offset};
/// assert_eq!(scalar_position_offset("é\r\n🦀x", 2, 2), Ok(8));
/// assert_eq!(scalar_position_offset("x\n", 2, 1), Err(PositionOutOfRange));
/// ```
pub fn scalar_position_offset(
    source: &str,
    line: u32,
    column: u32,
) -> Result<usize, PositionOutOfRange> {
    let row = line.checked_sub(1).ok_or(PositionOutOfRange)? as usize;
    let index = column.checked_sub(1).ok_or(PositionOutOfRange)? as usize;
    let mut start = 0usize;
    for (number, segment) in source.split_inclusive('\n').enumerate() {
        if number == row {
            let text = segment.strip_suffix('\n').unwrap_or(segment);
            let visible = text.strip_suffix('\r').unwrap_or(text);
            // Include the insertion point without counting all scalars first.
            let relative = visible
                .char_indices()
                .map(|(byte, _)| byte)
                .chain(std::iter::once(visible.len()))
                .nth(index)
                .ok_or(PositionOutOfRange)?;
            return start.checked_add(relative).ok_or(PositionOutOfRange);
        }
        start = start.checked_add(segment.len()).ok_or(PositionOutOfRange)?;
    }
    Err(PositionOutOfRange)
}
