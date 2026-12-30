//! Source-context checker for plain definitions output.

use super::Verdict;

/// `INV-CONTEXT`: plain mode prints each readable definition's unclipped
/// context lines in order and marks the target in words.
///
/// `blocks` holds the expected source lines for each readable definition, in
/// payload order; `notes` is the expected number of note entries.
pub(crate) fn check_context(
    output: impl AsRef<str>,
    blocks: &[Vec<String>],
    notes: usize,
) -> Verdict {
    let rendered = output.as_ref();
    check_context_blocks(rendered, blocks)?;
    check_note_count(rendered, notes)
}

/// Checks every context block in order, threading the search cursor.
fn check_context_blocks(output: &str, blocks: &[Vec<String>]) -> Verdict {
    let mut cursor = 0usize;
    for lines in blocks {
        let block_start = cursor;
        cursor = check_context_block(output, lines, block_start)?;
    }
    Ok(())
}

/// Checks one context block and returns the cursor past its last line.
fn check_context_block(output: &str, lines: &[String], mut cursor: usize) -> Result<usize, String> {
    let block_start = cursor;
    for line in lines {
        cursor = find_context_line(output, line, cursor)?;
    }
    if !lines.is_empty() && !has_spoken_target(output, block_start, cursor) {
        return Err(String::from("target context line lacks the spoken marker"));
    }
    Ok(cursor)
}

/// Finds the next context line after `cursor`, returning the following cursor.
fn find_context_line(output: &str, line: &str, cursor: usize) -> Result<usize, String> {
    let Some(found) = output.get(cursor..).and_then(|tail| tail.find(line)) else {
        return Err(format!(
            "context line {line:?} not found in order after byte {cursor}"
        ));
    };
    Ok(cursor + found + line.len())
}

/// Reports whether this block's own printed text carries the spoken marker.
fn has_spoken_target(output: &str, start: usize, end: usize) -> bool {
    output
        .get(start..end)
        .is_some_and(|block| block.contains("(definition): "))
}

/// Checks the output contains exactly `notes` note lines.
fn check_note_count(output: &str, notes: usize) -> Verdict {
    let note_lines = output
        .lines()
        .filter(|line| line.trim_start().starts_with("note:"))
        .count();
    if note_lines == notes {
        Ok(())
    } else {
        Err(format!(
            "expected {notes} note lines, found {note_lines}: {output:?}"
        ))
    }
}
