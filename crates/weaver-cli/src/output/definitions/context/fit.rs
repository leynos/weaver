//! Width fitting for the decorated source-context blocks.
//!
//! [`fit_target_line`] either shows the whole target line or windows it around
//! the caret's focus piece with one-cell clip markers on clipped sides.
//! [`clip_context`] applies the same windowing to surrounding lines around the
//! target line's cell offset. Counting the markers before windowing is what
//! keeps every fitted source line within the width bound.

use super::{Frame, Glyphs};
use crate::output::text::{SafeText, window};

/// Fits the target line to the width and returns the caret's cell offset.
pub(super) fn fit_target_line(
    line: &SafeText,
    column: u32,
    frame: Frame<'_, '_>,
) -> (SafeText, usize) {
    let widths = crate::output::definitions::compose::widths_of(line);
    let focus = line.target_piece(column);
    let caret_cell = line.cell_offset(column);
    let Some(available) = frame.available() else {
        return (line.clone(), caret_cell);
    };
    if line.width() <= available && caret_cell.saturating_add(1) <= available {
        return (line.clone(), caret_cell);
    }
    let range = window(&widths, focus, available.saturating_sub(2));
    let clip = Clip {
        left: range.start > 0,
        right: range.end < widths.len(),
    };
    let before = widths
        .get(range.start..focus)
        .map_or(0, |pieces| pieces.iter().sum::<usize>());
    let caret_column = usize::from(clip.left).saturating_add(before);
    let visible = assemble_window(line, range, clip, frame.glyphs);
    (visible, caret_column)
}

/// Clips a context line around the target line's cell offset when needed.
pub(super) fn clip_context(line: &SafeText, target_cell: usize, frame: Frame<'_, '_>) -> SafeText {
    let Some(available) = frame.available() else {
        return line.clone();
    };
    if line.width() <= available {
        return line.clone();
    }
    let widths = crate::output::definitions::compose::widths_of(line);
    let focus = focus_for_cell(&widths, target_cell);
    let range = window(&widths, focus, available.saturating_sub(2));
    let clip = Clip {
        left: range.start > 0,
        right: range.end < widths.len(),
    };
    assemble_window(line, range, clip, frame.glyphs)
}

/// Returns the piece index covering `cell` in `widths`.
fn focus_for_cell(widths: &[usize], cell: usize) -> usize {
    let mut offset = 0usize;
    for (index, width) in widths.iter().enumerate() {
        if offset.saturating_add(*width) > cell {
            return index;
        }
        offset = offset.saturating_add(*width);
    }
    widths.len()
}

/// Which sides of a windowed line are clipped.
#[derive(Clone, Copy)]
struct Clip {
    /// The window drops pieces before its start.
    left: bool,
    /// The window drops pieces after its end.
    right: bool,
}

/// Builds a visible slice with clip markers on clipped sides.
fn assemble_window(
    line: &SafeText,
    range: std::ops::Range<usize>,
    clip: Clip,
    glyphs: Glyphs,
) -> SafeText {
    let mut parts: Vec<SafeText> = Vec::new();
    if clip.left {
        parts.push(SafeText::literal(glyphs.clip_left));
    }
    parts.push(line.slice(range));
    if clip.right {
        parts.push(SafeText::literal(glyphs.clip_right));
    }
    let refs: Vec<&SafeText> = parts.iter().collect();
    SafeText::concat(&refs)
}
