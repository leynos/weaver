//! Source-context checker for plain definitions output (`INV-CONTEXT`).
//!
//! Used by `properties/mod.rs` and the witness tests: it looks up each
//! expected context block in order and requires the spoken target marker on
//! that block's own target line, so a marker in an earlier block cannot
//! satisfy a later one.

use super::Verdict;

/// One readable definition's expected plain context block.
pub(crate) struct ContextBlock {
    /// The 1-indexed target line within the full source file.
    pub(crate) target: u32,
    /// The exact printed lines, with the spoken marker on the target line.
    pub(crate) lines: Vec<String>,
}

/// `INV-CONTEXT`: plain mode prints each readable definition's unclipped
/// context lines in order and marks the target in words.
///
/// `blocks` holds each readable definition's expected target line and printed
/// lines, in payload order; `notes` is the expected number of note entries.
/// Each block is searched only after the previous block ends, and the target
/// line inside that block's own region must carry the spoken marker.
pub(crate) fn check_context(
    output: impl AsRef<str>,
    blocks: &[ContextBlock],
    notes: usize,
) -> Verdict {
    let rendered = output.as_ref();
    check_context_blocks(rendered, blocks)?;
    check_note_count(rendered, notes)
}

/// Checks every context block in order, threading the search cursor.
fn check_context_blocks(output: &str, blocks: &[ContextBlock]) -> Verdict {
    let mut cursor = 0usize;
    for block in blocks {
        cursor = check_context_block(output, block, cursor)?;
    }
    Ok(())
}

/// Checks one context block and returns the cursor past its last line.
fn check_context_block(
    output: &str,
    block: &ContextBlock,
    mut cursor: usize,
) -> Result<usize, String> {
    let block_start = cursor;
    for line in &block.lines {
        cursor = find_context_line(output, line, cursor)?;
    }
    if block.lines.is_empty() {
        return Ok(cursor);
    }
    let region = output.get(block_start..cursor).unwrap_or_default();
    check_target_marker(region, block.target)?;
    Ok(cursor)
}

/// Requires the block's own region to show its target line with the marker.
fn check_target_marker(region: &str, target: u32) -> Verdict {
    let prefix = format!("Source line {target}");
    let printed = region.lines().find(|line| {
        line.starts_with(&prefix)
            && line.get(prefix.len()..).is_some_and(|rest| {
                rest.is_empty() || rest.starts_with(' ') || rest.starts_with(':')
            })
    });
    match printed {
        Some(line) if line.contains(" (definition): ") => Ok(()),
        Some(line) => Err(format!(
            "target context line {target} lacks the spoken marker: {line:?}"
        )),
        None => Err(format!("context region has no line {target}: {region:?}")),
    }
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
