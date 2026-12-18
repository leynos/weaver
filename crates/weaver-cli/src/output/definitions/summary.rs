//! The summary above the context blocks: a headed table or labelled blocks.
//!
//! D10 selects between them by fit: the summary table is used when output is
//! not plain, the payload is non-empty, and the natural table fits the width;
//! an unbounded width always fits. Otherwise each definition is summarized as
//! a labelled block whose values wrap under the two-cell continuation indent,
//! which is what makes the table optional on narrow terminals while keeping
//! every path, line, and column recoverable.

use ortho_config::{LocalizationArgs, Localizer};

use super::{
    Entry,
    compose::{Labelled, Layout, decimal, push_labelled_line, push_wrapped_line},
};
use crate::output::{
    document::{Document, Role},
    messages::{self, Message},
    text::SafeText,
};

/// Cells between adjacent table columns.
const COLUMN_GAP: usize = 2;

/// Number of columns in the summary table.
const COLUMNS: usize = 4;

/// Pushes the count heading at the top of the render.
pub(super) fn push_count(document: &mut Document, count: usize, layout: &Layout<'_>) {
    let message = if count == 1 {
        messages::render(layout.localizer, Message::CountOne)
    } else {
        let mut arguments = LocalizationArgs::new();
        let text = count.to_string();
        arguments.insert("count", text.as_str().into());
        messages::render_with(layout.localizer, Message::CountMany, &arguments)
    };
    push_wrapped_line(document, Role::Heading, &message, layout);
}

/// Resolves the `Definition i of n` heading for a 1-indexed ordinal.
pub(super) fn ordinal_text(ordinal: usize, count: usize, localizer: &dyn Localizer) -> SafeText {
    let mut arguments = LocalizationArgs::new();
    let index = ordinal.to_string();
    arguments.insert("index", index.as_str().into());
    let total = count.to_string();
    arguments.insert("count", total.as_str().into());
    messages::render_with(localizer, Message::Ordinal, &arguments)
}

/// Resolves the four localized table headings.
pub(super) fn localized_headings(localizer: &dyn Localizer) -> [SafeText; COLUMNS] {
    [
        messages::render(localizer, Message::TableNumber),
        messages::render(localizer, Message::TableFile),
        messages::render(localizer, Message::TableLine),
        messages::render(localizer, Message::TableColumn),
    ]
}

/// Returns whether the summary table is selected (`INV-SELECT`).
///
/// The table is used exactly when `entries` is non-empty, output is not plain,
/// and the natural table fits the width; an unbounded width always fits.
pub(super) fn table_fits(
    entries: &[Entry],
    headings: &[SafeText; COLUMNS],
    plain: bool,
    width: Option<usize>,
) -> bool {
    if plain || entries.is_empty() {
        return false;
    }
    let shape = TableShape::measure(entries, headings);
    width.is_none_or(|limit| shape.natural_width() <= limit)
}

/// Pushes the summary rows as a headed table when it fits, else as blocks.
pub(super) fn push_summary(document: &mut Document, entries: &[Entry], layout: &Layout<'_>) {
    let headings = localized_headings(layout.localizer);
    if table_fits(entries, &headings, false, layout.width) {
        push_table(document, entries, &headings, layout.unicode);
    } else {
        push_labelled_blocks(document, entries, layout);
    }
}

/// Alignment of one table column.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Align {
    /// Flush left with trailing padding.
    Left,
    /// Flush right with leading padding.
    Right,
}

/// Widths and alignments of the summary table's columns.
struct TableShape {
    /// Width of each column in cells.
    widths: [usize; COLUMNS],
    /// Alignment of each column.
    aligns: [Align; COLUMNS],
}

impl TableShape {
    /// Measures column widths from the headings and every entry.
    fn measure(entries: &[Entry], headings: &[SafeText; COLUMNS]) -> Self {
        let mut widths = headings.each_ref().map(SafeText::width);
        for entry in entries {
            let cells = row_cells(entry);
            for (slot, cell) in widths.iter_mut().zip(&cells) {
                *slot = (*slot).max(cell.width());
            }
        }
        Self {
            widths,
            aligns: [Align::Right, Align::Left, Align::Right, Align::Right],
        }
    }

    /// Returns the total width of a row including the column gaps.
    fn natural_width(&self) -> usize {
        self.widths.iter().sum::<usize>() + COLUMN_GAP * (COLUMNS - 1)
    }

    /// Pushes one row of `cells` with this shape's widths and alignments.
    fn push_row(&self, document: &mut Document, cells: &[SafeText; COLUMNS], role: Role) {
        for (index, cell) in cells.iter().enumerate() {
            if index > 0 {
                document.push_text(Role::Plain, SafeText::literal(" ".repeat(COLUMN_GAP)));
            }
            let width = self.widths.get(index).copied().unwrap_or(0);
            let padding = width.saturating_sub(cell.width());
            let pad = SafeText::literal(" ".repeat(padding));
            if matches!(self.aligns.get(index), Some(Align::Right)) {
                document.push_text(Role::Plain, pad);
                document.push_text(role, cell.clone());
            } else {
                document.push_text(role, cell.clone());
                document.push_text(Role::Plain, pad);
            }
        }
        document.end_line();
    }

    /// Pushes the rule beneath the headings, one glyph per column width.
    fn push_rule(&self, document: &mut Document, unicode: bool) {
        let glyph = if unicode { "─" } else { "-" };
        for (index, width) in self.widths.iter().enumerate() {
            if index > 0 {
                document.push_text(Role::Plain, SafeText::literal(" ".repeat(COLUMN_GAP)));
            }
            document.push_text(Role::Heading, SafeText::literal(glyph.repeat(*width)));
        }
        document.end_line();
    }
}

/// Builds the four cells of one data row.
fn row_cells(entry: &Entry) -> [SafeText; COLUMNS] {
    [
        decimal(u32::try_from(entry.ordinal).unwrap_or(u32::MAX)),
        entry.display.clone(),
        decimal(entry.line),
        decimal(entry.column),
    ]
}

/// Pushes the headed table.
fn push_table(
    document: &mut Document,
    entries: &[Entry],
    headings: &[SafeText; COLUMNS],
    unicode: bool,
) {
    let shape = TableShape::measure(entries, headings);
    shape.push_row(document, headings, Role::Heading);
    shape.push_rule(document, unicode);
    for entry in entries {
        let cells = row_cells(entry);
        shape.push_row(document, &cells, Role::Plain);
    }
}

/// Pushes each entry as a labelled block.
fn push_labelled_blocks(document: &mut Document, entries: &[Entry], layout: &Layout<'_>) {
    for (index, entry) in entries.iter().enumerate() {
        if index > 0 {
            document.end_line();
        }
        push_block(document, entry, entries.len(), layout);
    }
}

/// Pushes one labelled block for `entry`.
pub(super) fn push_block(
    document: &mut Document,
    entry: &Entry,
    count: usize,
    layout: &Layout<'_>,
) {
    let heading = ordinal_text(entry.ordinal, count, layout.localizer);
    push_wrapped_line(document, Role::Heading, &heading, layout);
    push_labelled_row(document, Message::FileLabel, &entry.display, layout);
    let line = decimal(entry.line);
    push_labelled_row(document, Message::LineLabel, &line, layout);
    let column = decimal(entry.column);
    push_labelled_row(document, Message::ColumnLabel, &column, layout);
}

/// Pushes one `label value` row of a labelled block.
pub(super) fn push_labelled_row(
    document: &mut Document,
    message: Message,
    value: &SafeText,
    layout: &Layout<'_>,
) {
    let label = messages::render(layout.localizer, message);
    let labelled = Labelled::new(Role::Plain, label, value.clone());
    push_labelled_line(document, labelled, layout);
}
