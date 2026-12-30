//! Conservation checker for definition display values and locations.
//!
//! Used by `properties/mod.rs` and the witness tests: it recomputes each
//! rendered entry's display path, line, and column from the output text so
//! `INV-CONSERVE` fails on dropped or exchanged values and on broken wraps.

use super::{Expected, ExpectedEntry, Verdict};

/// Output lines joined without their continuation indent, plus line boundaries.
struct JoinedOutput {
    /// The concatenated visible text.
    text: String,
    /// Each later line's byte boundary and whether it carried the indent.
    boundaries: Vec<(usize, bool)>,
}

/// Joins output lines after stripping their two-cell continuation indent.
fn join_indented_lines(output: impl AsRef<str>) -> JoinedOutput {
    let mut joined = JoinedOutput {
        text: String::new(),
        boundaries: Vec::new(),
    };
    for (index, line) in output.as_ref().lines().enumerate() {
        if index > 0 {
            let boundary = joined.text.len();
            joined.boundaries.push((boundary, line.starts_with("  ")));
        }
        let stripped = line.strip_prefix("  ").unwrap_or(line);
        joined.text.push_str(stripped);
    }
    joined
}

/// `INV-CONSERVE`: every definition's display text, line, and column appear
/// in order and can be recovered after removing the two-cell indent.
///
/// The check joins output lines with the continuation indent stripped, so a
/// value wrapped across lines is recovered as one run of text. Each entry's
/// display text must appear in order in that joined stream, and its line and
/// column must each appear. A byte-based or dropped indentation cannot pass.
pub(crate) fn check_conserve(output: impl AsRef<str>, expected: &Expected) -> Verdict {
    if expected.entries.is_empty() {
        return Ok(());
    }
    let rendered = output.as_ref();
    let joined = join_indented_lines(rendered);
    let spans = display_spans(&joined, &expected.entries)?;
    check_entry_locations(&joined, &spans, &expected.entries)
}

/// Checks each entry's display text appears in order and returns its span.
fn display_spans(
    joined: &JoinedOutput,
    entries: &[ExpectedEntry],
) -> Result<Vec<(usize, usize)>, String> {
    let mut cursor = 0usize;
    let mut spans = Vec::with_capacity(entries.len());
    for entry in entries {
        let (start, end) = find_next_display(joined, entry, cursor)?;
        spans.push((start, end));
        cursor = end;
    }
    Ok(spans)
}

/// Finds one entry's display text after `cursor` and check its line recovery.
fn find_next_display(
    joined: &JoinedOutput,
    entry: &ExpectedEntry,
    cursor: usize,
) -> Result<(usize, usize), String> {
    let Some(found) = joined
        .text
        .get(cursor..)
        .and_then(|tail| tail.find(&entry.display))
    else {
        return Err(format!(
            "display text {:?} not found in order after byte {cursor}: {:?}",
            entry.display, joined.text
        ));
    };
    let start = cursor + found;
    let end = start + entry.display.len();
    check_recovery_indent(joined, entry, start, end)?;
    Ok((start, end))
}

/// Rejects a value that spans a line boundary lacking the continuation indent.
fn check_recovery_indent(
    joined: &JoinedOutput,
    entry: &ExpectedEntry,
    start: usize,
    end: usize,
) -> Verdict {
    for (boundary, indented) in &joined.boundaries {
        if splits_unindented(*boundary, start, end, *indented) {
            return Err(format!(
                "value {:?} continues on a line without the two-cell indent",
                entry.display
            ));
        }
    }
    Ok(())
}

/// Reports whether a line boundary splits a value on an unindented line.
const fn splits_unindented(boundary: usize, start: usize, end: usize, indented: bool) -> bool {
    !indented && start < boundary && boundary < end
}

/// Returns the byte offset where the line containing `position` begins.
fn line_start_at(joined: &JoinedOutput, position: usize) -> usize {
    joined
        .boundaries
        .iter()
        .map(|(boundary, _)| *boundary)
        .filter(|boundary| *boundary <= position)
        .max()
        .unwrap_or(0)
}

/// Checks each definition's own rendered entry carries its line and column.
///
/// Each entry's region runs from the end of its display to the start of the
/// line holding the next entry's display, so locations cannot be exchanged
/// between entries and adjacent rows never concatenate their numbers.
fn check_entry_locations(
    joined: &JoinedOutput,
    spans: &[(usize, usize)],
    entries: &[ExpectedEntry],
) -> Verdict {
    for (index, entry) in entries.iter().enumerate() {
        let start = spans.get(index).map_or(0, |span| span.1);
        let end = spans
            .get(index + 1)
            .map_or(joined.text.len(), |span| line_start_at(joined, span.0));
        let region = joined.text.get(start..end).unwrap_or_default();
        let Some((line, column)) = entry_location(region) else {
            return Err(format!(
                "location for {:?} is not recoverable from its entry: {region:?}",
                entry.display
            ));
        };
        if (line, column) != (entry.line, entry.column) {
            return Err(format!(
                "entry {:?} rendered at {line}:{column}, expected {}:{}",
                entry.display, entry.line, entry.column
            ));
        }
    }
    Ok(())
}

/// Recovers the `(line, column)` printed for the entry whose region is `region`.
///
/// Labelled blocks carry `Line: N` then `Column: M`; a table row carries two
/// decimal cells after the display. Returns `None` when neither shape parses.
fn entry_location(region: &str) -> Option<(u32, u32)> {
    let trimmed = region.trim_start();
    if let Some(after_label) = trimmed.strip_prefix("Line: ") {
        let (line, after_line) = leading_number(after_label)?;
        let after_column_label = after_line.trim_start().strip_prefix("Column: ")?;
        let (column, _) = leading_number(after_column_label)?;
        return Some((line, column));
    }
    let (line, after_line) = leading_number(trimmed)?;
    let (column, _) = leading_number(after_line.trim_start())?;
    Some((line, column))
}

/// Splits a leading decimal integer from `text`.
fn leading_number(text: &str) -> Option<(u32, &str)> {
    let end = text
        .char_indices()
        .find(|&(_, character)| !character.is_ascii_digit())
        .map_or(text.len(), |(index, _)| index);
    if end == 0 {
        return None;
    }
    let value = text.get(..end)?.parse::<u32>().ok()?;
    Some((value, text.get(end..)?))
}
