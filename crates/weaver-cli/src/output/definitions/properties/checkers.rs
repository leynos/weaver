//! Independent checkers for the definitions renderer invariants.
//!
//! Each checker re-derives its verdict from the rendered text alone, using
//! only public text operations and `unicode-width`, so a renderer bug cannot
//! also fool its own oracle. Every checker returns `Err(reason)` describing the
//! first violated clause, and is exercised against a faulty double in the
//! non-vacuity tests.

use unicode_width::UnicodeWidthChar;

use crate::output::text::SafeText;

/// The independent expectations of one generated case.
#[derive(Debug)]
pub(super) struct Expected {
    /// Whether plain output was selected.
    pub(super) plain: bool,
    /// The column bound, or `None` for unbounded output.
    pub(super) width: Option<usize>,
    /// The neutralized display text and location of each definition.
    pub(super) entries: Vec<ExpectedEntry>,
}

/// Independent expectation for one definition.
#[derive(Debug)]
pub(super) struct ExpectedEntry {
    /// Neutralized path or unresolved URI text, as it must appear.
    pub(super) display: String,
    /// The line number.
    pub(super) line: u32,
    /// The column number.
    pub(super) column: u32,
}

/// The SGR sequences Table 4 permits in styled output.
pub(super) const TABLE_4_SEQUENCES: [&str; 5] = [
    "\u{1b}[1m",
    "\u{1b}[1;36m",
    "\u{1b}[1;32m",
    "\u{1b}[33m",
    "\u{1b}[0m",
];

/// What one invariant check saw, for tests and diagnostics.
pub(super) type Verdict = Result<(), String>;

/// Returns the display width of `text` as the sum of per-scalar widths.
///
/// The plan defines a line's width this way rather than through a contextual
/// string-width algorithm, because every piece in a `SafeText` is measured
/// independently.
pub(super) fn display_width(text: &str) -> usize {
    text.chars()
        .map(|character| UnicodeWidthChar::width(character).unwrap_or(0))
        .sum()
}

/// Reports whether `text` contains an unsafe scalar for human output.
///
/// Line feed is permitted because it ends a line. Any escape scalar is
/// reported here; [`check_safe`] admits the Table 4 sequences separately.
pub(super) fn unsafe_scalar(text: &str) -> Option<char> {
    text.chars().find(|character| {
        if *character == '\n' {
            return false;
        }
        let is_control = character.is_control();
        let is_bidi = matches!(
            character,
            '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
        );
        let is_tag = matches!(character, '\u{e0000}'..='\u{e007f}');
        let is_separator = matches!(character, '\u{2028}' | '\u{2029}');
        is_control || is_bidi || is_tag || is_separator
    })
}

/// `INV-SAFE`: no unsafe scalar reaches the output, and escape sequences are
/// limited to Table 4 when the output is styled.
pub(super) fn check_safe(output: &str, styled: bool) -> Verdict {
    let mut remainder = output;
    while let Some(index) = remainder.find('\u{1b}') {
        if !styled {
            return Err(String::from("unsafe scalar U+001B in unstyled output"));
        }
        let tail = remainder.get(index..).unwrap_or_default();
        let Some(sequence) = TABLE_4_SEQUENCES
            .iter()
            .find(|sequence| tail.starts_with(**sequence))
        else {
            return Err(format!("unexpected escape sequence in {tail:?}"));
        };
        if let Some(character) = unsafe_scalar(remainder.get(..index).unwrap_or_default()) {
            return Err(format!("unsafe scalar U+{:04X}", u32::from(character)));
        }
        remainder = tail.get(sequence.len()..).unwrap_or_default();
    }
    unsafe_scalar(remainder).map_or(Ok(()), |character| {
        Err(format!("unsafe scalar U+{:04X}", u32::from(character)))
    })
}

/// Removes SGR sequences from `output` independently of the renderer.
pub(super) fn strip_sgr(output: &str) -> String {
    let mut result = String::with_capacity(output.len());
    let mut chars = output.chars().peekable();
    while let Some(character) = chars.next() {
        if character == '\u{1b}' && chars.peek() == Some(&'[') {
            chars.next();
            skip_sgr_parameters(&mut chars);
            continue;
        }
        result.push(character);
    }
    result
}

/// Consumes one SGR parameter run up to and including its final letter.
fn skip_sgr_parameters<I: Iterator<Item = char>>(chars: &mut std::iter::Peekable<I>) {
    for next in &mut *chars {
        if next.is_ascii_alphabetic() {
            break;
        }
    }
}

/// `INV-ERASE`: removing SGR sequences yields the unstyled output.
pub(super) fn check_erase(styled: &str, unstyled: &str) -> Verdict {
    let stripped = strip_sgr(styled);
    if stripped == unstyled {
        Ok(())
    } else {
        Err(format!(
            "styled output without SGR differs: {stripped:?} != {unstyled:?}"
        ))
    }
}

/// `INV-WIDTH`: under a bounded width every visible line fits that bound.
pub(super) fn check_width(output: &str, limit: Option<usize>) -> Verdict {
    let Some(bound) = limit else {
        return Ok(());
    };
    for line in strip_sgr(output).lines() {
        let width = display_width(line);
        if width > bound {
            return Err(format!("line width {width} exceeds {bound}: {line:?}"));
        }
    }
    Ok(())
}

/// `INV-CONSERVE`: every definition's display text, line, and column appear
/// in order and can be recovered after removing the two-cell indent.
///
/// The check joins output lines with the continuation indent stripped, so a
/// value wrapped across lines is recovered as one run of text. Each entry's
/// display text must appear in order in that joined stream, and its line and
/// column must each appear. A byte-based or dropped indentation cannot pass.
pub(super) fn check_conserve(output: &str, expected: &Expected) -> Verdict {
    if expected.entries.is_empty() {
        return Ok(());
    }
    let mut joined = String::new();
    let mut boundaries: Vec<(usize, bool)> = Vec::new();
    for (index, line) in output.lines().enumerate() {
        if index > 0 {
            boundaries.push((joined.len(), line.starts_with("  ")));
        }
        let stripped = line.strip_prefix("  ").unwrap_or(line);
        joined.push_str(stripped);
    }
    let mut cursor = 0usize;
    for entry in &expected.entries {
        let Some(found) = joined
            .get(cursor..)
            .and_then(|tail| tail.find(&entry.display))
        else {
            return Err(format!(
                "display text {:?} not found in order after byte {cursor}: {joined:?}",
                entry.display
            ));
        };
        let start = cursor + found;
        let end = start + entry.display.len();
        for (boundary, indented) in &boundaries {
            if splits_unindented(*boundary, start, end, *indented) {
                return Err(format!(
                    "value {:?} continues on a line without the two-cell indent",
                    entry.display
                ));
            }
        }
        cursor = end;
    }
    for entry in &expected.entries {
        let line_text = entry.line.to_string();
        let column_text = entry.column.to_string();
        if !contains_token(output, &line_text) {
            return Err(format!("line {line_text} missing from output"));
        }
        if !contains_token(output, &column_text) {
            return Err(format!("column {column_text} missing from output"));
        }
    }
    Ok(())
}

/// Reports whether a line boundary splits a value on an unindented line.
fn splits_unindented(boundary: usize, start: usize, end: usize, indented: bool) -> bool {
    !indented && start < boundary && boundary < end
}

/// Reports whether `text` contains `token` bounded by non-digits.
fn contains_token(text: &str, token: &str) -> bool {
    let mut rest = text;
    while let Some(index) = rest.find(token) {
        let before = rest
            .get(..index)
            .and_then(|prefix| prefix.chars().next_back());
        let after = rest
            .get(index + token.len()..)
            .and_then(|tail| tail.chars().next());
        let before_ok = before.is_none_or(|character| !character.is_ascii_digit());
        let after_ok = after.is_none_or(|character| !character.is_ascii_digit());
        if before_ok && after_ok {
            return true;
        }
        rest = rest.get(index + token.len()..).unwrap_or_default();
    }
    false
}

/// `INV-CONTEXT`: plain mode prints each readable definition's unclipped
/// context lines in order and marks the target in words.
///
/// `blocks` holds the expected source lines for each readable definition, in
/// payload order; `notes` is the expected number of note entries.
pub(super) fn check_context(output: &str, blocks: &[Vec<String>], notes: usize) -> Verdict {
    let mut cursor = 0usize;
    for lines in blocks {
        for line in lines {
            let Some(found) = output.get(cursor..).and_then(|tail| tail.find(line)) else {
                return Err(format!(
                    "context line {line:?} not found in order after byte {cursor}"
                ));
            };
            cursor += found + line.len();
        }
        if !lines.is_empty() {
            let target_marked = output
                .get(..cursor)
                .is_some_and(|prefix| prefix.contains("(definition): "));
            if !target_marked {
                return Err(String::from("target context line lacks the spoken marker"));
            }
        }
    }
    let note_lines = output
        .lines()
        .filter(|line| line.trim_start().starts_with("note:"))
        .count();
    if note_lines != notes {
        return Err(format!(
            "expected {notes} note lines, found {note_lines}: {output:?}"
        ));
    }
    Ok(())
}

/// `INV-SELECT`: the summary table is used exactly when output is not plain,
/// the payload is non-empty, and the natural table fits.
///
/// The natural table width is recomputed from the expected entries and the
/// English heading widths, independent of the renderer's measurement.
pub(super) fn check_select(output: &str, expected: &Expected) -> Verdict {
    let count = expected.entries.len();
    if count == 0 {
        return Ok(());
    }
    let headings = ["No.", "File", "Line", "Column"];
    let mut widths = headings.map(str::len);
    for (index, entry) in expected.entries.iter().enumerate() {
        let cells = [
            (index + 1).to_string(),
            entry.display.clone(),
            entry.line.to_string(),
            entry.column.to_string(),
        ];
        for (slot, cell) in widths.iter_mut().zip(&cells) {
            *slot = (*slot).max(display_width(cell.as_str()));
        }
    }
    let natural: usize = widths.iter().sum::<usize>() + 2 * (headings.len() - 1);
    let fits = expected.width.is_none_or(|limit| limit >= natural);
    let should_table = !expected.plain && fits;
    let has_table = output
        .lines()
        .any(|line| line.contains("No.") && line.contains("File") && line.contains("Column"));
    if should_table && !has_table {
        return Err(format!(
            "expected the summary table (natural {natural}): {output:?}"
        ));
    }
    if !should_table && has_table {
        return Err(format!(
            "table shown when natural width {natural} does not permit it"
        ));
    }
    if should_table {
        let has_rule = output
            .lines()
            .any(|line| line.contains("───") || line.contains("---"));
        if !has_rule {
            return Err(String::from("table lacks its heading rule"));
        }
        let has_heading_row = output
            .lines()
            .any(|line| line.starts_with("No.") || line.starts_with("  1"));
        if !has_heading_row {
            return Err(String::from("table lacks its heading row"));
        }
    }
    Ok(())
}

/// `INV-CARET`: the caret sits in the target's cell under the policy.
///
/// `caret_width` is the zero-based cell offset within the content area; the
/// caller checks it against an independent computation. This function checks
/// that the rendered caret line places `^` at that offset after the gutter.
pub(super) fn check_caret_line(caret_line: &str, gutter_width: usize, column: usize) -> Verdict {
    let Some(after_gutter) = caret_line.chars().nth(gutter_width) else {
        return Err(format!("caret line shorter than gutter: {caret_line:?}"));
    };
    if after_gutter != ' ' && after_gutter != '^' {
        // A clip marker may occupy the first content cell.
        if !matches!(after_gutter, '‹' | '›' | '<' | '>') {
            return Err(format!(
                "caret line does not follow the gutter with content: {caret_line:?}"
            ));
        }
    }
    let content: String = caret_line.chars().skip(gutter_width).collect();
    let Some(caret_byte) = content.find('^') else {
        return Err(format!("caret line lacks '^': {caret_line:?}"));
    };
    let caret_cell = display_width(content.get(..caret_byte).unwrap_or_default());
    if caret_cell != column {
        return Err(format!(
            "caret at cell {caret_cell}, expected {column}: {caret_line:?}"
        ));
    }
    Ok(())
}

/// Returns the expected caret cell for `line` at `column`.
///
/// The caret belongs in the first piece representing the target UTF-16 unit,
/// or after the last piece when the target is at or beyond the end. This is
/// computed independently from the line's pieces.
pub(super) fn expected_caret_cell(line: &SafeText, column: u32) -> usize {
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
