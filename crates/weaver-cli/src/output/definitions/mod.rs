//! Human layouts for `definitions get`.
//!
//! A definitions payload is a JSON array of `{uri, line, column}`. This module
//! turns it into either a labelled plain layout or the decorated context
//! layout, and reports why a definition's source could not be shown rather than
//! failing the whole render.
//!
//! The plain layout is the accessible one: every value is labelled in words and
//! every displayed source line carries a spoken prefix, so nothing depends on
//! colour, alignment, or a caret glyph. The decorated layout reuses the
//! existing location renderer, so both paths agree about which line is the
//! definition.
//!
//! ```text
//! 1 definition
//!
//! Definition 1 of 1
//! File: /work/src/main.rs
//! Line: 42
//! Column: 8
//! Source line 42 (definition): pub fn load() -> Settings {
//! ```

pub(crate) mod source;

use ortho_config::{LocalizationArgs, Localizer};

use crate::output::{
    document::{Document, Role},
    messages::{self, Message},
    models::DefinitionLocation,
    source::from_uri,
    text::{SafeText, neutralize},
};

/// Width of the indentation that continues a wrapped labelled value.
const CONTINUATION_INDENT: &str = "  ";

/// Column budget used before the presentation policy supplies one.
///
/// `EP-M4` replaces this with the resolved width. The fixed budget keeps a long
/// path from producing one unbounded line in the meantime.
const BUDGET: usize = 80;

/// How the definitions renderer presents its result.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Layout {
    /// Labelled text with no decoration, suitable for a screen reader.
    Plain,
    /// The decorated context-block layout.
    Decorated,
}

/// Everything the renderer needs besides the payload itself.
pub(crate) struct RenderRequest<'a> {
    /// The plain or decorated layout.
    pub(crate) layout: Layout,
    /// Resolves the renderer's prose.
    pub(crate) localizer: &'a dyn Localizer,
    /// Reads source files for context.
    pub(crate) sources: &'a dyn source::SourceProvider,
}

/// Renders `definitions` into finished text.
///
/// A definition whose source cannot be read still appears, with a localized
/// note saying why, so the operator can see that the definition exists.
pub(crate) fn render(definitions: &[DefinitionLocation], request: &RenderRequest<'_>) -> String {
    if definitions.is_empty() {
        let mut rendered = messages::render(request.localizer, Message::NoneFound)
            .as_str()
            .to_owned();
        rendered.push('\n');
        return rendered;
    }

    let mut document = Document::default();
    push_count(&mut document, definitions.len(), request.localizer);
    document.end_line();

    match request.layout {
        Layout::Plain => render_plain(&mut document, definitions, request),
        Layout::Decorated => render_decorated(&mut document, definitions, request),
    }

    document.paint(false)
}

/// Appends the definition count heading.
fn push_count(document: &mut Document, count: usize, localizer: &dyn Localizer) {
    let message = if count == 1 {
        messages::render(localizer, Message::CountOne)
    } else {
        let mut arguments = LocalizationArgs::new();
        let text = count.to_string();
        arguments.insert("count", text.as_str().into());
        messages::render_with(localizer, Message::CountMany, &arguments)
    };
    document.push_text(Role::Plain, message);
}

/// Renders the labelled plain layout.
fn render_plain(
    document: &mut Document,
    definitions: &[DefinitionLocation],
    request: &RenderRequest<'_>,
) {
    for (index, definition) in definitions.iter().enumerate() {
        document.end_line();
        push_ordinal(document, index, definitions.len(), request.localizer);
        document.end_line();
        push_labelled_value(
            document,
            messages::render(request.localizer, Message::FileLabel),
            &definition.uri,
        );
        push_labelled_value(
            document,
            messages::render(request.localizer, Message::LineLabel),
            &definition.line.to_string(),
        );
        push_labelled_value(
            document,
            messages::render(request.localizer, Message::ColumnLabel),
            &definition.column.to_string(),
        );
        push_plain_source(document, definition, request);
    }
}

/// Appends `label value`, wrapping the value under a continuation indent.
fn push_labelled_value(document: &mut Document, label: SafeText, value: &str) {
    document.push_text(Role::Plain, label);
    document.push_text(Role::Plain, SafeText::literal(" "));
    push_wrapped(document, &neutralize(value), CONTINUATION_INDENT);
    document.end_line();
}

/// Appends the definition's source lines in plain, spoken form.
///
/// Only the target line and a small window around it are shown, matching the
/// decorated layout's context, so plain output does not dump a whole file.
fn push_plain_source(
    document: &mut Document,
    definition: &DefinitionLocation,
    request: &RenderRequest<'_>,
) {
    let location = from_uri(
        &definition.uri,
        Some(definition.line),
        Some(definition.column),
        String::new(),
    );
    let Some(path) = location.source.as_path() else {
        return;
    };
    let text = match request.sources.read(path) {
        Ok(text) => text,
        Err(unavailable) => {
            document.push_text(Role::Note, SafeText::literal(" "));
            document.push_text(Role::Note, unavailable.describe(request.localizer));
            document.end_line();
            return;
        }
    };

    let prefix = messages::render(request.localizer, Message::SourceLine);
    let marker = messages::render(request.localizer, Message::TargetMarker);
    let window = context_window(&text, definition.line);
    for number in window {
        let index = usize::try_from(number.saturating_sub(1)).unwrap_or(usize::MAX);
        let Some(line) = text.lines().nth(index) else {
            continue;
        };
        let is_target = number == definition.line;
        let mut header = prefix.as_str().to_owned();
        header.push(' ');
        header.push_str(&number.to_string());
        if is_target {
            header.push(' ');
            header.push_str(marker.as_str());
        }
        header.push_str(": ");
        document.push_text(Role::Plain, SafeText::literal(header));
        document.push_text(Role::Plain, neutralize(line));
        document.end_line();
    }
}

/// Returns the 1-indexed lines to display around `target`.
///
/// The window is clamped to the file, so a definition on the first or last line
/// does not ask for a line that does not exist.
fn context_window(text: &str, target: u32) -> Vec<u32> {
    const CONTEXT: u32 = 2;
    let total = u32::try_from(text.lines().count()).unwrap_or(u32::MAX);
    if target == 0 || target > total {
        return Vec::new();
    }
    let start = target.saturating_sub(CONTEXT).max(1);
    let end = (target + CONTEXT).min(total);
    (start..=end).collect()
}

/// Renders the decorated context layout, one block per definition.
fn render_decorated(
    document: &mut Document,
    definitions: &[DefinitionLocation],
    request: &RenderRequest<'_>,
) {
    let locations: Vec<crate::output::source::SourceLocation> = definitions
        .iter()
        .map(|definition| {
            let caret = messages::render(request.localizer, Message::CaretLabel);
            from_uri(
                &definition.uri,
                Some(definition.line),
                Some(definition.column),
                caret.as_str(),
            )
        })
        .collect();
    // The decorated layout reuses the location renderer so both paths share one
    // caret implementation; its finished text is appended line by line.
    for line in crate::output::render_locations(&locations).lines() {
        document.push_text(Role::Plain, SafeText::literal(line));
        document.end_line();
    }
}

/// Appends a labelled block heading for `index`.
fn push_ordinal(document: &mut Document, index: usize, count: usize, localizer: &dyn Localizer) {
    let mut arguments = LocalizationArgs::new();
    let index_text = (index + 1).to_string();
    let count_text = count.to_string();
    arguments.insert("index", index_text.as_str().into());
    arguments.insert("count", count_text.as_str().into());
    document.push_text(
        Role::Plain,
        messages::render_with(localizer, Message::Ordinal, &arguments),
    );
}

/// Appends `text` to the current line, wrapping it under `indent`.
///
/// The wrap is measured in cells rather than bytes, so a value containing wide
/// or combining scalars still fits the budget.
fn push_wrapped(document: &mut Document, text: &SafeText, indent: &str) {
    let widths: Vec<usize> = text
        .pieces()
        .iter()
        .map(crate::output::text::Piece::width)
        .collect();
    let ranges = crate::output::text::wrap(&widths, BUDGET, BUDGET);
    for (index, range) in ranges.iter().enumerate() {
        if index > 0 {
            document.end_line();
            document.push_text(Role::Plain, SafeText::literal(indent));
        }
        let mut segment = String::new();
        for piece in text.pieces().get(range.clone()).unwrap_or_default() {
            segment.push_str(text.piece_text(piece));
        }
        document.push_text(Role::Plain, SafeText::literal(segment));
    }
}
