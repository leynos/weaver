//! Conservation checker for definition display values and locations.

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
    ensure_display_order(&joined, &expected.entries)?;
    check_location_tokens(rendered, &expected.entries)
}

/// Checks each entry's display text appears in order in the joined output.
fn ensure_display_order(joined: &JoinedOutput, entries: &[ExpectedEntry]) -> Verdict {
    let mut cursor = 0usize;
    for entry in entries {
        cursor = find_next_display(joined, entry, cursor)?;
    }
    Ok(())
}

/// Finds one entry's display text after `cursor` and check its line recovery.
fn find_next_display(
    joined: &JoinedOutput,
    entry: &ExpectedEntry,
    cursor: usize,
) -> Result<usize, String> {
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
    Ok(end)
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

/// Reports whether every entry's line and column token appears in output.
fn check_location_tokens(output: impl AsRef<str>, entries: &[ExpectedEntry]) -> Verdict {
    let rendered = output.as_ref();
    for entry in entries {
        let line_text = entry.line.to_string();
        if !contains_token(rendered, &line_text) {
            return Err(format!("line {line_text} missing from output"));
        }
        let column_text = entry.column.to_string();
        if !contains_token(rendered, &column_text) {
            return Err(format!("column {column_text} missing from output"));
        }
    }
    Ok(())
}

/// Reports whether `text` contains `token` bounded by non-digits.
fn contains_token(text: impl AsRef<str>, token: impl AsRef<str>) -> bool {
    let haystack = text.as_ref();
    let needle = token.as_ref();
    let mut rest = haystack;
    while let Some(index) = rest.find(needle) {
        let before = rest
            .get(..index)
            .and_then(|prefix| prefix.chars().next_back());
        let after = rest
            .get(index + needle.len()..)
            .and_then(|tail| tail.chars().next());
        let before_ok = before.is_none_or(|character| !character.is_ascii_digit());
        let after_ok = after.is_none_or(|character| !character.is_ascii_digit());
        if before_ok && after_ok {
            return true;
        }
        rest = rest.get(index + needle.len()..).unwrap_or_default();
    }
    false
}
