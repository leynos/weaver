//! The plain, screen-reader-friendly layout.
//!
//! Replaces the summary table with labelled blocks and the decorated context
//! with spoken source lines. Every value is introduced by a word, nothing
//! depends on alignment or a caret glyph, and the target line is marked in
//! words by the localized target marker. Width is unbounded unless one was
//! given explicitly, so paths are never broken for speech or copying under the
//! default policy. `definitions/mod.rs` selects this layout in plain mode and
//! `summary.rs` supplies the labelled block helper.

use super::{
    Entry,
    Prepared,
    SourceView,
    compose::{Labelled, Layout, push_labelled_line, push_wrapped_line},
    summary,
    window_lines,
};
use crate::output::{
    document::{Document, Role},
    messages::{self, Message},
    text::{SafeText, neutralize},
};

/// Pushes the plain layout for every prepared entry.
pub(super) fn push_plain(document: &mut Document, prepared: &Prepared, layout: &Layout<'_>) {
    let count = prepared.entries.len();
    for (index, entry) in prepared.entries.iter().enumerate() {
        if index > 0 {
            document.end_line();
        }
        summary::push_block(document, entry, count, layout);
        push_source(document, prepared, entry, layout);
    }
}

/// Pushes the spoken source lines or note for `entry`.
fn push_source(document: &mut Document, prepared: &Prepared, entry: &Entry, layout: &Layout<'_>) {
    match prepared.view(entry, layout.localizer) {
        SourceView::Note(reason) => {
            let label = messages::render(layout.localizer, Message::NoteLabel);
            let labelled = Labelled::new(Role::Note, label, reason);
            push_labelled_line(document, labelled, layout);
        }
        SourceView::Text { text, start, end } => {
            for (number, source) in window_lines(text, start, end) {
                let prefix = source_prefix(layout, number, number == entry.line);
                let line = SafeText::concat(&[&prefix, &neutralize(source)]);
                push_wrapped_line(document, Role::Plain, &line, layout);
            }
        }
    }
}

/// Builds the spoken prefix, including the target marker for the target line.
fn source_prefix(layout: &Layout<'_>, number: u32, is_target: bool) -> SafeText {
    let mut parts = vec![
        messages::render(layout.localizer, Message::SourceLine),
        SafeText::literal(" "),
        SafeText::literal(number.to_string()),
    ];
    if is_target {
        parts.push(SafeText::literal(" "));
        parts.push(messages::render(layout.localizer, Message::TargetMarker));
    }
    parts.push(SafeText::literal(": "));
    let borrowed: Vec<&SafeText> = parts.iter().collect();
    SafeText::concat(&borrowed)
}
