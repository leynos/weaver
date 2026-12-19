//! Wrapping and line-composition helpers shared by the definitions layouts.
//!
//! Every line the renderer emits passes through one of these helpers, so a
//! bounded width is enforced in one place: a standalone paragraph wraps at the
//! width, a labelled line keeps its value on the label's line only when at
//! least [`MIN_VALUE_CELLS`] cells remain, and every continuation line starts
//! with the two-cell indent that `INV-CONSERVE` removes before joining a
//! value back together.

use ortho_config::Localizer;

use crate::{
    output::{
        document::{Document, Role},
        text::{Piece, SafeText, wrap},
    },
    presentation::Policy,
};

/// Indentation prepended to every continuation line.
pub(super) const CONTINUATION: &str = "  ";

/// Width of [`CONTINUATION`] in terminal cells.
pub(super) const CONTINUATION_CELLS: usize = 2;

/// Fewest cells a label must leave before its value shares the label's line.
pub(super) const MIN_VALUE_CELLS: usize = 7;

/// Cell budgets for the first and continuation segments of wrapped text.
#[derive(Clone, Copy)]
struct SegmentLimits {
    /// Cells available to the first segment.
    first: usize,
    /// Cells available to every later segment after its continuation indent.
    rest: usize,
}

impl SegmentLimits {
    /// Builds limits for wrapping at `limit` columns.
    const fn at_width(limit: usize) -> Self {
        Self {
            first: limit,
            rest: limit.saturating_sub(CONTINUATION_CELLS),
        }
    }
}

/// Layout facts shared by every part of one render.
///
/// Holding the localizer, width, and glyph choice together keeps helper
/// signatures short and ensures every line is measured against the same width.
pub(super) struct Layout<'a> {
    /// Resolves the renderer's prose.
    pub(super) localizer: &'a dyn Localizer,
    /// Column bound, or `None` when output is unbounded.
    pub(super) width: Option<usize>,
    /// Whether Unicode glyphs are used instead of ASCII fallbacks.
    pub(super) unicode: bool,
}

impl<'a> Layout<'a> {
    /// Builds the layout from the localizer and resolved policy.
    pub(super) fn new(localizer: &'a dyn Localizer, policy: Policy) -> Self {
        Self {
            localizer,
            width: policy.width.limit(),
            unicode: policy.unicode,
        }
    }
}

/// A label and the value that follows it on the same logical line.
pub(super) struct Labelled {
    /// Role applied to label and value.
    pub(super) role: Role,
    /// Localized label, including its separator punctuation.
    pub(super) label: SafeText,
    /// Value text, already neutralized.
    pub(super) value: SafeText,
}

impl Labelled {
    /// Pairs `label` and `value` under `role`.
    pub(super) const fn new(role: Role, label: SafeText, value: SafeText) -> Self {
        Self { role, label, value }
    }
}

/// A fixed prefix, such as a context gutter, followed by wrappable content.
#[derive(Clone, Copy)]
pub(super) struct Prefixed<'a> {
    /// Role applied to prefix and content.
    pub(super) role: Role,
    /// Fixed leading text whose width is charged against every width bound.
    pub(super) prefix: &'a SafeText,
    /// Content that may wrap onto continuation lines.
    pub(super) content: &'a SafeText,
}

/// Returns the per-piece display widths of `text`.
pub(super) fn widths_of(text: &SafeText) -> Vec<usize> {
    text.pieces().iter().map(Piece::width).collect()
}

/// Builds safe text of `count` spaces.
pub(super) fn spaces(count: usize) -> SafeText { SafeText::literal(" ".repeat(count)) }

/// Builds safe text for a decimal number.
pub(super) fn decimal(value: u32) -> SafeText { SafeText::literal(value.to_string()) }

/// Returns the number of decimal digits in `value`.
pub(super) fn digits(value: u32) -> usize { value.to_string().len() }

/// Appends `text` as one logical line, wrapping at the layout width.
pub(super) fn push_wrapped_line(
    document: &mut Document,
    role: Role,
    text: &SafeText,
    layout: &Layout<'_>,
) {
    let Some(limit) = layout.width else {
        document.push_text(role, text.clone());
        document.end_line();
        return;
    };
    push_value_segments(document, role, text, SegmentLimits::at_width(limit));
    document.end_line();
}

/// Appends `labelled` following the label-remainder rule.
///
/// When the label and its separating space leave at least [`MIN_VALUE_CELLS`]
/// cells, the first value segment shares the label's line. Otherwise the label
/// ends its line and the value starts on the next line, indented by
/// [`CONTINUATION`].
pub(super) fn push_labelled_line(document: &mut Document, labelled: Labelled, layout: &Layout<'_>) {
    let Labelled { role, label, value } = labelled;
    let Some(limit) = layout.width else {
        document.push_text(role, label);
        if !value.is_empty() {
            document.push_text(role, SafeText::literal(" "));
            document.push_text(role, value);
        }
        document.end_line();
        return;
    };
    let needed = label.width().saturating_add(1);
    if limit.saturating_sub(needed) < MIN_VALUE_CELLS {
        push_wrapped_line(document, role, &label, layout);
        push_indented_line(document, role, &value, limit);
        return;
    }
    document.push_text(role, label);
    document.push_text(role, SafeText::literal(" "));
    let limits = SegmentLimits {
        first: limit.saturating_sub(needed),
        rest: limit.saturating_sub(CONTINUATION_CELLS),
    };
    push_value_segments(document, role, &value, limits);
    document.end_line();
}

/// Appends a prefixed line whose content wraps after the prefix.
///
/// The prefix is never split: it carries the context gutter or indent, and its
/// width is subtracted from the first line's available cells.
pub(super) fn push_prefixed_line(document: &mut Document, line: Prefixed<'_>, layout: &Layout<'_>) {
    let Prefixed {
        role,
        prefix,
        content,
    } = line;
    let Some(limit) = layout.width else {
        document.push_text(role, prefix.clone());
        document.push_text(role, content.clone());
        document.end_line();
        return;
    };
    let Some(available) = limit.checked_sub(prefix.width()).filter(|cells| *cells > 0) else {
        push_wrapped_line(document, role, prefix, layout);
        push_wrapped_line(document, role, content, layout);
        return;
    };
    document.push_text(role, prefix.clone());
    let limits = SegmentLimits {
        first: available,
        rest: limit.saturating_sub(CONTINUATION_CELLS),
    };
    push_value_segments(document, role, content, limits);
    document.end_line();
}

/// Appends every line of `text`, each indented by [`CONTINUATION`].
fn push_indented_line(document: &mut Document, role: Role, text: &SafeText, limit: usize) {
    let rest = limit.saturating_sub(CONTINUATION_CELLS);
    let ranges = wrap(&widths_of(text), rest, rest);
    for (index, range) in ranges.into_iter().enumerate() {
        if index > 0 {
            document.end_line();
        }
        document.push_text(role, SafeText::literal(CONTINUATION));
        document.push_text(role, text.slice(range));
    }
    document.end_line();
}

/// Pushes the wrapped segments of `text` onto the current line, ending later
/// segments with a continuation indent.
///
/// The first segment uses `first` cells; every later segment uses `rest` cells
/// after its indent. The current line is not ended here, so a caller may place
/// a label or prefix before the first segment.
fn push_value_segments(
    document: &mut Document,
    role: Role,
    text: &SafeText,
    limits: SegmentLimits,
) {
    let ranges = wrap(&widths_of(text), limits.first, limits.rest);
    for (index, range) in ranges.into_iter().enumerate() {
        if index > 0 {
            document.end_line();
            document.push_text(role, SafeText::literal(CONTINUATION));
        }
        document.push_text(role, text.slice(range));
    }
}
