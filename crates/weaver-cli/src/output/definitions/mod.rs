//! Human layouts for `definitions get`.
//!
//! A definitions payload is a JSON array of `{uri, line, column}`. This module
//! turns it into a summary (a headed table when it fits, labelled blocks when
//! it does not) followed by source-context or spoken source lines, and reports
//! why a definition's source could not be shown rather than failing the whole
//! render. Layouts are composed in `compose.rs`, `summary.rs`, `plain.rs`, and
//! `context/`, read sources through `source.rs`, and draw prose from
//! `output::messages`.
//!
//! Plain output is the accessible form: every value is labelled in words and
//! every displayed source line carries a spoken prefix, so nothing depends on
//! colour, alignment, or a caret glyph. The decorated layout fits every line to
//! the resolved width and uses box-drawing glyphs only when the policy permits
//! them, falling back to ASCII otherwise.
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

mod compose;
mod context;
mod plain;
pub(crate) mod source;
mod summary;

use std::{collections::HashMap, path::PathBuf};

use ortho_config::Localizer;

use self::{
    compose::{Layout, push_wrapped_line},
    source::{SourceProvider, Unavailable},
    summary::push_count,
};
use crate::{
    output::{
        document::{Document, Role},
        messages::{self, Message},
        models::DefinitionLocation,
        source::{SourceReference, from_uri},
        text::{SafeText, neutralize},
    },
    presentation::Policy,
};

/// Everything the renderer needs besides the payload itself.
pub(crate) struct RenderRequest<'a> {
    /// The resolved presentation policy.
    pub(crate) policy: Policy,
    /// Resolves the renderer's prose.
    pub(crate) localizer: &'a dyn Localizer,
    /// Reads source files for context.
    pub(crate) sources: &'a dyn SourceProvider,
}

/// One definition with its resolved display path.
pub(super) struct Entry {
    /// 1-indexed position of the definition in the payload.
    pub(super) ordinal: usize,
    /// Raw URI string, used as the grouping key.
    pub(super) raw_key: String,
    /// Neutralized path or unresolved URI shown to the operator.
    pub(super) display: SafeText,
    /// Resolved source path, when the URI mapped to one.
    pub(super) path: Option<PathBuf>,
    /// The resolution failure reason, when the URI did not map to a path.
    pub(super) unresolved: Option<String>,
    /// 1-indexed line number.
    pub(super) line: u32,
    /// 1-indexed column number.
    pub(super) column: u32,
}

impl Entry {
    /// Resolves one definition's URI into a display path and optional path.
    fn resolve(ordinal: usize, definition: &DefinitionLocation) -> Self {
        let location = from_uri(
            &definition.uri,
            Some(definition.line),
            Some(definition.column),
            "",
        );

        let (display, path, unresolved) = match &location.source {
            SourceReference::Path(path) => {
                let text = path.display().to_string();
                (neutralize(text.as_str()), Some(path.clone()), None)
            }
            SourceReference::Unresolved { display, reason } => {
                (neutralize(display.as_str()), None, Some(reason.clone()))
            }
        };
        Self {
            ordinal,
            raw_key: definition.uri.clone(),
            display,
            path,
            unresolved,
            line: definition.line,
            column: definition.column,
        }
    }
}

/// What a layout may display for one entry.
pub(super) enum SourceView<'a> {
    /// Readable source text, retained unneutralized until display, with the
    /// 1-indexed context window to show.
    Text {
        /// Whole source text.
        text: &'a str,
        /// First 1-indexed line of the context window.
        start: u32,
        /// Last 1-indexed line of the context window.
        end: u32,
    },
    /// A localized or neutralized note explaining why text is absent.
    Note(SafeText),
}

/// The payload after URI resolution and one read per distinct path (D20).
pub(super) struct Prepared {
    /// Definitions in payload order.
    pub(super) entries: Vec<Entry>,
    /// Source text per distinct resolved path, read at most once.
    pub(super) sources: HashMap<PathBuf, Result<String, Unavailable>>,
}

impl Prepared {
    /// Resolves each definition and reads every distinct source path once.
    fn build(definitions: &[DefinitionLocation], provider: &dyn SourceProvider) -> Self {
        let mut cache: HashMap<PathBuf, Result<String, Unavailable>> = HashMap::new();
        let entries = definitions
            .iter()
            .enumerate()
            .map(|(index, definition)| {
                let entry = Entry::resolve(index.saturating_add(1), definition);
                if let Some(path) = &entry.path
                    && !cache.contains_key(path)
                {
                    cache.insert(path.clone(), provider.read(path));
                }
                entry
            })
            .collect();
        Self {
            entries,
            sources: cache,
        }
    }

    /// Returns what a layout may show for `entry`.
    pub(super) fn view<'a>(
        &'a self,
        entry: &'a Entry,
        localizer: &dyn Localizer,
    ) -> SourceView<'a> {
        let Some(path) = &entry.path else {
            let reason = entry.unresolved.as_deref().unwrap_or("source unavailable");
            return SourceView::Note(neutralize(reason));
        };
        match self.sources.get(path) {
            Some(Ok(text)) => text_view(text, entry.line, localizer),
            Some(Err(unavailable)) => SourceView::Note(unavailable.describe(localizer)),
            None => SourceView::Note(Unavailable::Unreadable.describe(localizer)),
        }
    }
}

/// Number of context lines shown on each side of the target line.
const CONTEXT_SIDES: u32 = 2;

/// Builds a view for readable text, or the matching note.
fn text_view<'a>(text: &'a str, line: u32, localizer: &dyn Localizer) -> SourceView<'a> {
    let total = u32::try_from(text.lines().count()).unwrap_or(u32::MAX);
    if total == 0 {
        return SourceView::Note(messages::render(localizer, Message::SourceEmpty));
    }
    if line == 0 || line > total {
        return SourceView::Note(messages::render(localizer, Message::SourceLineOutOfRange));
    }
    let start = line.saturating_sub(CONTEXT_SIDES).max(1);
    let end = line.saturating_add(CONTEXT_SIDES).min(total);
    SourceView::Text { text, start, end }
}

/// Returns the 1-indexed `(number, text)` pairs of `text` in `start..=end`.
///
/// The caller's window is clamped to the file, so a target on the first or
/// last line never asks for a line that does not exist. Text is returned
/// unneutralized; each layout neutralizes only the lines it displays (D20).
pub(super) fn window_lines(text: &str, start: u32, end: u32) -> Vec<(u32, &str)> {
    let mut lines = Vec::new();
    let first = usize::try_from(start.saturating_sub(1)).unwrap_or(usize::MAX);
    let count = usize::try_from(end.saturating_sub(start).saturating_add(1)).unwrap_or(0);
    for (offset, line) in text.lines().skip(first).take(count).enumerate() {
        let number = start.saturating_add(u32::try_from(offset).unwrap_or(u32::MAX));
        lines.push((number, line));
    }
    lines
}

/// Renders `definitions` into finished text.
///
/// A definition whose source cannot be read still appears, with a localized
/// note saying why, so the operator can see that the definition exists.
pub(crate) fn render(definitions: &[DefinitionLocation], request: &RenderRequest<'_>) -> String {
    compose(definitions, request).into_paint(request.policy.styled)
}

/// Composes `definitions` into a document before painting.
fn compose(definitions: &[DefinitionLocation], request: &RenderRequest<'_>) -> Document {
    let layout = Layout::new(request.localizer, request.policy);
    let mut document = Document::default();
    if definitions.is_empty() {
        let message = messages::render(layout.localizer, Message::NoneFound);
        push_wrapped_line(&mut document, Role::Plain, &message, &layout);
        return document;
    }
    let prepared = Prepared::build(definitions, request.sources);
    push_count(&mut document, prepared.entries.len(), &layout);
    document.end_line();
    if request.policy.plain {
        plain::push_plain(&mut document, &prepared, &layout);
    } else {
        summary::push_summary(&mut document, &prepared.entries, &layout);
        document.end_line();
        context::push_context(&mut document, &prepared, &layout);
    }
    document
}

#[cfg(test)]
mod properties;
#[cfg(test)]
mod snapshots;
#[cfg(test)]
mod tests;
