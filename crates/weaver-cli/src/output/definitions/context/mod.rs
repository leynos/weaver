//! Decorated source-context blocks for the definitions renderer.
//!
//! Renders the `--> line:column` header, line gutter, and caret label for each
//! definition, deferring width fitting to `context/fit.rs` and drawing prose
//! from `output::messages`.
//!
//! Each file group gets one header, then one block per definition: a location
//! header, a separator line, and the target's unclipped context window. When
//! the width is bounded every line is fitted: the target line either fits with
//! its caret or is windowed with one-cell clip markers, context lines are
//! windowed at the target's cell offset, and a caret label that does not fit
//! moves to its own line. Glyphs come from the policy, so ASCII fallbacks are
//! used whenever Unicode decoration is not permitted.

use std::collections::HashMap;

mod fit;

use self::fit::{clip_context, fit_target_line};
use super::{
    Entry,
    Prepared,
    SourceView,
    compose::{Layout, Prefixed, digits, push_prefixed_line, push_wrapped_line, spaces},
    window_lines,
};
use crate::output::{
    document::{Document, Role},
    messages::{self, Message},
    text::{SafeText, neutralize},
};

/// Decorated glyph set for one policy.
#[derive(Clone, Copy)]
pub(super) struct Glyphs {
    /// Location-header corner glyph, three cells wide.
    pub(super) corner: &'static str,
    /// Vertical gutter bar.
    pub(super) vertical: &'static str,
    /// Left clip marker, one cell wide.
    pub(super) clip_left: &'static str,
    /// Right clip marker, one cell wide.
    pub(super) clip_right: &'static str,
}

/// Box-drawing glyphs used when the policy allows Unicode.
const UNICODE_GLYPHS: Glyphs = Glyphs {
    corner: "╭─▶",
    vertical: "│",
    clip_left: "‹",
    clip_right: "›",
};

/// ASCII fallback glyphs.
const ASCII_GLYPHS: Glyphs = Glyphs {
    corner: "-->",
    vertical: "|",
    clip_left: "<",
    clip_right: ">",
};

/// Selects the glyph set the policy permits.
const fn glyphs_for(layout: &Layout<'_>) -> Glyphs {
    if layout.unicode {
        UNICODE_GLYPHS
    } else {
        ASCII_GLYPHS
    }
}

/// Line-gutter widths for one context block.
#[derive(Clone, Copy)]
pub(super) struct Gutter {
    /// Width of the right-aligned line number.
    digits: usize,
    /// Total width of a source-line prefix, including number and bar.
    width: usize,
}

impl Gutter {
    /// Builds a gutter whose numbers need `digits` cells.
    const fn new(digits: usize) -> Self {
        Self {
            digits,
            width: digits + 3,
        }
    }
}

/// Facts shared by the line builders of one block.
#[derive(Clone, Copy)]
pub(super) struct Frame<'a, 'b> {
    /// Layout width and localizer for this block.
    pub(super) layout: &'a Layout<'b>,
    /// Gutter widths for this block.
    pub(super) gutter: Gutter,
    /// Glyph set selected by the policy.
    pub(super) glyphs: Glyphs,
}

impl<'a, 'b> Frame<'a, 'b> {
    /// Builds the frame for `layout` and `gutter`.
    pub(super) const fn new(layout: &'a Layout<'b>, gutter: Gutter) -> Self {
        Self {
            layout,
            gutter,
            glyphs: glyphs_for(layout),
        }
    }

    /// Returns the cells available to content after the gutter.
    pub(super) fn available(self) -> Option<usize> {
        self.layout
            .width
            .map(|limit| limit.saturating_sub(self.gutter.width))
    }

    /// Builds the prefix for a source line numbered `number`.
    fn source_prefix(self, number: u32) -> SafeText {
        let formatted = format!("{:>width$}", number, width = self.gutter.digits);
        SafeText::literal(format!("{formatted} {} ", self.glyphs.vertical))
    }

    /// Builds the prefix for a caret or note line under the gutter bar.
    fn bar_prefix(self) -> SafeText {
        let indent = self.gutter.width.saturating_sub(2);
        SafeText::literal(format!("{}{} ", " ".repeat(indent), self.glyphs.vertical))
    }
}

/// The source window of one readable entry.
#[derive(Clone, Copy)]
struct TextWindow<'a> {
    /// Whole source text.
    text: &'a str,
    /// First 1-indexed line of the context window.
    start: u32,
    /// Last 1-indexed line of the context window.
    end: u32,
}

/// Positions of one caret line.
struct Caret {
    /// Cell offset of the caret within the content area.
    column: usize,
    /// Localized label following the caret.
    label: SafeText,
}

/// Pushes the decorated context blocks for every entry.
pub(super) fn push_context(document: &mut Document, prepared: &Prepared, layout: &Layout<'_>) {
    let groups = group_entries(&prepared.entries);
    for (group_index, group) in groups.iter().enumerate() {
        if group_index > 0 {
            document.end_line();
        }
        push_group(document, prepared, group, layout);
    }
}

/// Pushes one file group after its group separator.
fn push_group(document: &mut Document, prepared: &Prepared, group: &[&Entry], layout: &Layout<'_>) {
    if let Some(first) = group.first() {
        push_wrapped_line(document, Role::FileHeader, &first.display, layout);
    }
    for (entry_index, entry) in group.iter().enumerate() {
        if entry_index > 0 {
            document.end_line();
        }
        push_entry_block(document, prepared, entry, layout);
    }
}

/// Groups entries by raw URI, preserving first-seen group order.
fn group_entries(entries: &[Entry]) -> Vec<Vec<&Entry>> {
    let mut groups: Vec<Vec<&Entry>> = Vec::new();
    let mut index_by_key: HashMap<&str, usize> = HashMap::new();
    for entry in entries {
        if let Some(index) = index_by_key.get(entry.raw_key.as_str()) {
            if let Some(group) = groups.get_mut(*index) {
                group.push(entry);
            }
        } else {
            let index = groups.len();
            index_by_key.insert(entry.raw_key.as_str(), index);
            groups.push(vec![entry]);
        }
    }
    groups
}

/// Pushes one entry's context block or unavailable-source note.
fn push_entry_block(
    document: &mut Document,
    prepared: &Prepared,
    entry: &Entry,
    layout: &Layout<'_>,
) {
    match prepared.view(entry, layout.localizer) {
        SourceView::Note(reason) => {
            let gutter = Gutter::new(digits(entry.line));
            let frame = Frame::new(layout, gutter);
            push_header(document, frame, entry);
            push_separator(document, frame);
            push_note(document, frame, &reason);
        }
        SourceView::Text { text, start, end } => {
            push_text_block(document, entry, TextWindow { text, start, end }, layout);
        }
    }
}

/// Pushes the context window of a readable source file.
fn push_text_block(
    document: &mut Document,
    entry: &Entry,
    window: TextWindow<'_>,
    layout: &Layout<'_>,
) {
    let gutter = Gutter::new(digits(window.end));
    let frame = Frame::new(layout, gutter);
    push_header(document, frame, entry);
    push_separator(document, frame);

    let lines: Vec<(u32, SafeText)> = window_lines(window.text, window.start, window.end)
        .into_iter()
        .map(|(number, text)| (number, neutralize(text)))
        .collect();
    let target_cell = lines
        .iter()
        .find(|(number, _)| *number == entry.line)
        .map_or(0, |(_, line)| line.cell_offset(entry.column));
    for (number, line) in &lines {
        if *number == entry.line {
            push_target_line(document, frame, entry, line);
        } else {
            let clipped = clip_context(line, target_cell, frame);
            push_source_line(document, frame, *number, &clipped);
        }
    }
}

/// Pushes the location header: corner glyph and `line:column`.
fn push_header(document: &mut Document, frame: Frame<'_, '_>, entry: &Entry) {
    let indent = frame.gutter.width.saturating_sub(3);
    let prefix = SafeText::literal(format!("{}{} ", " ".repeat(indent), frame.glyphs.corner));
    let parts = [
        SafeText::literal(entry.line.to_string()),
        SafeText::literal(":"),
        SafeText::literal(entry.column.to_string()),
    ];
    let refs: Vec<&SafeText> = parts.iter().collect();
    let content = SafeText::concat(&refs);
    let line = Prefixed {
        role: Role::Heading,
        prefix: &prefix,
        content: &content,
    };
    push_prefixed_line(document, line, frame.layout);
}

/// Pushes the separator line under the location header.
fn push_separator(document: &mut Document, frame: Frame<'_, '_>) {
    let indent = frame.gutter.width.saturating_sub(2);
    let separator = SafeText::literal(format!("{}{}", " ".repeat(indent), frame.glyphs.vertical));
    document.push_text(Role::Plain, separator);
    document.end_line();
}

/// Pushes one source line with its number prefix.
fn push_source_line(
    document: &mut Document,
    frame: Frame<'_, '_>,
    number: u32,
    content: &SafeText,
) {
    let prefix = frame.source_prefix(number);
    let line = Prefixed {
        role: Role::Plain,
        prefix: &prefix,
        content,
    };
    push_prefixed_line(document, line, frame.layout);
}

/// Pushes the target line and its caret.
fn push_target_line(document: &mut Document, frame: Frame<'_, '_>, entry: &Entry, line: &SafeText) {
    let (visible, column) = fit_target_line(line, entry.column, frame);
    push_source_line(document, frame, entry.line, &visible);
    let label = messages::render(frame.layout.localizer, Message::CaretLabel);
    push_caret(document, frame, Caret { column, label });
}

/// Pushes the caret line, moving the label to its own line when it overflows.
fn push_caret(document: &mut Document, frame: Frame<'_, '_>, caret: Caret) {
    let prefix = frame.bar_prefix();
    let fits_inline = frame.available().is_none_or(|available| {
        caret
            .column
            .saturating_add(2)
            .saturating_add(caret.label.width())
            <= available
    });
    document.push_text(Role::Plain, prefix.clone());
    document.push_text(Role::Plain, spaces(caret.column));
    document.push_text(Role::Caret, SafeText::literal("^"));
    if fits_inline {
        document.push_text(Role::Caret, SafeText::literal(" "));
        document.push_text(Role::Caret, caret.label);
        document.end_line();
        return;
    }
    document.end_line();
    let line = Prefixed {
        role: Role::Caret,
        prefix: &prefix,
        content: &caret.label,
    };
    push_prefixed_line(document, line, frame.layout);
}

/// Pushes the localized note explaining why source text is absent.
fn push_note(document: &mut Document, frame: Frame<'_, '_>, reason: &SafeText) {
    let prefix = frame.bar_prefix();
    let label = messages::render(frame.layout.localizer, Message::NoteLabel);
    let parts = [label, SafeText::literal(" "), reason.clone()];
    let refs: Vec<&SafeText> = parts.iter().collect();
    let content = SafeText::concat(&refs);
    let line = Prefixed {
        role: Role::Note,
        prefix: &prefix,
        content: &content,
    };
    push_prefixed_line(document, line, frame.layout);
}
