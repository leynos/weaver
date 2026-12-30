//! Human-readable rendering of source locations.
//!
//! Renders the shared `FILE:LINE:COLUMN` context blocks for operations other
//! than `definitions get`, drawing on the terminal-safe text and document
//! primitives in `output::text` and `output::document`.
//!
//! The layout is the pre-13.2.1 fixed shape: a group header per file and a
//! caret block per location. What changed is where the text comes from. Every
//! foreign string — a path, a source line, a caret label, an unresolved reason
//! — passes through [`SafeText`], so a source file or a daemon payload
//! containing an escape byte cannot move the terminal's cursor.
//!
//! The document is painted unstyled here; colour arrives with the presentation
//! policy, and the caret is placed from measured piece widths rather than from
//! the text, so a tab no longer misplaces it.

use std::{
    collections::{HashMap, hash_map::Entry},
    fmt,
    path::Path,
};

use super::{
    document::{Document, Role},
    source::SourceLocation,
    text::{SafeText, neutralize},
};

/// Number of context lines rendered before and after the target line.
const CONTEXT_LINES: u32 = 2;

/// Renders a list of source locations into human-readable text.
pub(crate) fn render_locations(locations: &[SourceLocation]) -> String {
    if locations.is_empty() {
        return String::new();
    }

    let mut document = Document::default();
    let (order, grouped) = group_locations_by_source(locations);
    for (group_index, key) in order.iter().enumerate() {
        if group_index > 0 {
            document.end_line();
        }
        if let Some(group) = grouped.get(key) {
            render_group(&mut document, key, group);
        }
    }

    document.paint(false)
}

/// Groups locations by their display source, preserving first-seen order.
fn group_locations_by_source(
    locations: &[SourceLocation],
) -> (Vec<String>, HashMap<String, Vec<&SourceLocation>>) {
    let mut order = Vec::new();
    let mut grouped: HashMap<String, Vec<&SourceLocation>> = HashMap::new();

    for location in locations {
        match grouped.entry(location.source.display()) {
            Entry::Vacant(entry) => {
                order.push(entry.key().clone());
                entry.insert(vec![location]);
            }
            Entry::Occupied(mut entry) => entry.get_mut().push(location),
        }
    }

    (order, grouped)
}

/// Renders one source group with its surrounding context lines.
fn render_group(document: &mut Document, key: &str, group: &[&SourceLocation]) {
    document.push_text(Role::Plain, neutralize(key));
    document.end_line();

    let content = group
        .first()
        .and_then(|location| location.source.as_path())
        .map(read_source_content);

    for (index, location) in group.iter().enumerate() {
        if index > 0 {
            document.end_line();
        }
        render_single_location(document, location, content.as_ref());
    }
}

/// Source content resolved once per group.
enum SourceContent {
    /// The file's text.
    Text(String),
    /// Why the text is unavailable.
    Failed(String),
}

/// Renders one location using the shared source content result.
fn render_single_location(
    document: &mut Document,
    location: &SourceLocation,
    content: Option<&SourceContent>,
) {
    if let Some(reason) = location.source.reason() {
        render_unresolved(document, location, reason);
        return;
    }
    match content {
        Some(SourceContent::Text(text)) => {
            let Some(line) = location.position.line else {
                render_unresolved(document, location, "missing line information");
                return;
            };
            render_context(
                document,
                location,
                text,
                TargetPosition {
                    line,
                    column: location.position.column.unwrap_or(1),
                },
            );
        }
        Some(SourceContent::Failed(reason)) => render_unresolved(document, location, reason),
        None => render_unresolved(document, location, "source unavailable"),
    }
}

/// Renders a note explaining why a location could not be resolved.
fn render_unresolved(document: &mut Document, location: &SourceLocation, reason: &str) {
    let coordinate = match (location.position.line, location.position.column) {
        (Some(line), Some(column)) => format!("  --> {line}:{column}"),
        (Some(line), None) => format!("  --> {line}"),
        _ => String::from("  --> (location unavailable)"),
    };
    document.push_text(Role::Plain, SafeText::literal(coordinate));
    document.end_line();
    document.push_text(Role::Note, SafeText::literal("  note: "));
    document.push_text(Role::Note, neutralize(reason));
    document.end_line();
}

/// Renders the context window around the target line.
fn render_context(
    document: &mut Document,
    location: &SourceLocation,
    text: &str,
    target: TargetPosition,
) {
    let TargetPosition { line, column } = target;
    let lines: Vec<&str> = text.lines().collect();
    if lines.is_empty() {
        render_unresolved(document, location, "source is empty");
        return;
    }
    let total_lines = u32::try_from(lines.len()).unwrap_or(u32::MAX);
    if line == 0 || line > total_lines {
        render_unresolved(document, location, "line out of range");
        return;
    }

    let start_line = line.saturating_sub(CONTEXT_LINES).max(1);
    let end_line = (line + CONTEXT_LINES).min(total_lines);
    let gutter = num_digits(end_line);

    push_line(document, format_args!("  --> {line}:{column}"));
    push_line(document, format_args!("   |"));

    for current in start_line..=end_line {
        let index = usize::try_from(current - 1).unwrap_or(usize::MAX);
        let Some(source_line) = lines.get(index).copied() else {
            break;
        };
        document.push_text(
            Role::Plain,
            SafeText::literal(format!("{current:>gutter$} | ")),
        );
        document.push_text(Role::Plain, neutralize(source_line));
        document.end_line();

        if current == line {
            render_caret_line(
                document,
                &CaretInputs {
                    text: source_line,
                    column,
                    label: &location.label,
                    gutter,
                },
            );
        }
    }
}

/// Appends one program-authored line and ends it.
fn push_line(document: &mut Document, args: fmt::Arguments<'_>) {
    document.push_text(Role::Plain, SafeText::literal(format!("{args}")));
    document.end_line();
}

/// The 1-indexed position a context block focuses on.
#[derive(Clone, Copy)]
struct TargetPosition {
    /// Line the block centres on.
    line: u32,
    /// Column the caret marks.
    column: u32,
}

/// Inputs for rendering the caret line beneath a source line.
struct CaretInputs<'a> {
    /// The source line the caret sits under.
    text: &'a str,
    /// The 1-indexed column the caret marks.
    column: u32,
    /// The label appended after the caret; empty when none is wanted.
    label: &'a str,
    /// Width reserved for the line-number gutter.
    gutter: usize,
}

/// Renders the caret line beneath the target source line.
fn render_caret_line(document: &mut Document, inputs: &CaretInputs<'_>) {
    let CaretInputs {
        text,
        column,
        label,
        gutter,
    } = *inputs;
    let safe = neutralize(text);
    let offset = caret_offset(&safe, column);
    let prefix = format!("{:>gutter$} | ", "");
    document.push_text(Role::Plain, SafeText::literal(prefix));
    document.push_text(Role::Caret, SafeText::literal(" ".repeat(offset)));
    document.push_text(Role::Caret, SafeText::literal("^"));
    if !label.is_empty() {
        document.push_text(Role::Caret, SafeText::literal(" "));
        document.push_text(Role::Caret, neutralize(label));
    }
    document.end_line();
}

/// Returns the display column of the caret beneath `safe`.
///
/// `column` counts UTF-16 code units, matching the language server, while the
/// result counts terminal cells. A target at or past the end marks the cell
/// after the last piece, so an out-of-range column still points at the line's
/// end rather than at column zero.
fn caret_offset(safe: &SafeText, column: u32) -> usize {
    let target = column.saturating_sub(1);
    let mut offset = 0usize;
    for piece in safe.pieces() {
        let units = piece.units();
        let start = u32::try_from(units.start).unwrap_or(u32::MAX);
        let end = u32::try_from(units.end).unwrap_or(u32::MAX);
        if start >= target {
            return offset;
        }
        if start <= target && target < end {
            return offset;
        }
        offset += piece.width();
    }
    offset
}

/// Reads `path` through its parent directory capability.
///
/// The read is delegated to `source::read_bounded`, which opens without
/// blocking, refuses anything but a regular file, and caps the read, so a
/// hostile or accidental path cannot stall the CLI.
fn read_source_content(path: &Path) -> SourceContent {
    match super::source::read_bounded(path) {
        Ok(text) => SourceContent::Text(text),
        Err(error) => SourceContent::Failed(error.to_string()),
    }
}

/// Counts the decimal digits needed to print `value`.
fn num_digits(value: u32) -> usize { value.to_string().len() }

#[cfg(test)]
mod tests;
