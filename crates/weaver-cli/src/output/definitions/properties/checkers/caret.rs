//! Caret-placement checker for rendered definitions (`INV-CARET`).
//!
//! Used by `properties/mod.rs` and the witness tests: it measures the caret's
//! cell from the rendered line alone and checks that it matches the expected
//! UTF-16 target mapped through terminal widths.

use super::{Verdict, display_width};
use crate::output::text::SafeText;

/// `INV-CARET`: the caret sits in the target's cell under the policy.
///
/// `caret_width` is the zero-based cell offset within the content area; the
/// caller checks it against an independent computation. This function checks
/// that the rendered caret line places `^` at that offset after the gutter.
pub(crate) fn check_caret_line(
    caret_line: impl AsRef<str>,
    gutter_width: usize,
    column: usize,
) -> Verdict {
    let line = caret_line.as_ref();
    let Some(after_gutter) = line.chars().nth(gutter_width) else {
        return Err(format!("caret line shorter than gutter: {line:?}"));
    };
    if !matches!(after_gutter, ' ' | '^' | '‹' | '›' | '<' | '>') {
        return Err(format!(
            "caret line does not follow the gutter with content: {line:?}"
        ));
    }
    let content: String = line.chars().skip(gutter_width).collect();
    let caret_cell = caret_content_cell(&content, line)?;
    if caret_cell == column {
        Ok(())
    } else {
        Err(format!(
            "caret at cell {caret_cell}, expected {column}: {line:?}"
        ))
    }
}

/// Returns the caret's cell offset within one caret line's content area.
fn caret_content_cell(
    content: impl AsRef<str>,
    caret_line: impl AsRef<str>,
) -> Result<usize, String> {
    let content_text = content.as_ref();
    let line = caret_line.as_ref();
    let Some(caret_byte) = content_text.find('^') else {
        return Err(format!("caret line lacks '^': {line:?}"));
    };
    Ok(display_width(
        content_text.get(..caret_byte).unwrap_or_default(),
    ))
}

/// Returns the expected caret cell for `line` at `column`.
///
/// The caret belongs in the first piece representing the target UTF-16 unit,
/// or after the last piece when the target is at or beyond the end. This is
/// computed independently from the line's pieces.
pub(crate) fn expected_caret_cell(line: &SafeText, column: u32) -> usize {
    let target = usize::try_from(column.saturating_sub(1)).unwrap_or(usize::MAX);
    let mut cell = 0usize;
    for piece in line.pieces() {
        let units = piece.units();
        if units.start <= target && target < units.end {
            return cell;
        }
        cell += piece.width();
    }
    cell
}
