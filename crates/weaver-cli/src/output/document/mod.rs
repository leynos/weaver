//! A typed, layout-ready document and its unstyled painting.
//!
//! The renderer composes a [`Document`] instead of a string. Holding lines and
//! spans as data is what lets colour be applied last: [`paint`] walks the
//! document and emits either plain text or, when asked, styling sequences
//! around known roles. Erasing those sequences therefore recovers the plain
//! output exactly, which is the `INV-ERASE` obligation.
//!
//! A document contains only [`SafeText`], so no path through this module can
//! place an unsafe scalar on a terminal.
//!
//! ```text
//! use weaver_cli::output::document::{Document, Line, Span};
//! use weaver_cli::output::text::SafeText;
//!
//! let mut document = Document::default();
//! document.push(Span::new(Role::Plain, SafeText::literal("hello")));
//! document.end_line();
//!
//! assert_eq!(document.paint(false), "hello\n");
//! ```

use crate::output::text::SafeText;

/// What a span means, which decides its styling and nothing else.
///
/// Meaning never depends on a role: a caret is also marked by the `^` glyph and
/// a note by the word `note`. The roles exist so colour can be applied and
/// erased symmetrically.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Role {
    /// Unstyled body text.
    Plain,
    /// A heading: the count, the table headings, or a location header.
    Heading,
    /// A file header above a context block.
    FileHeader,
    /// A caret and its label.
    Caret,
    /// A note explaining why something could not be shown.
    Note,
}

impl Role {
    /// Returns the SGR sequence that opens this role's style.
    ///
    /// Column ordering matches Table 4 of the plan: heading bold, file header
    /// bold cyan, caret bold green, note yellow.
    const fn opening(self) -> &'static str {
        match self {
            Self::Plain => "",
            Self::Heading => "\u{1b}[1m",
            Self::FileHeader => "\u{1b}[1;36m",
            Self::Caret => "\u{1b}[1;32m",
            Self::Note => "\u{1b}[33m",
        }
    }

    /// Returns the SGR reset that closes a styled span.
    const fn closing(self) -> &'static str {
        if matches!(self, Self::Plain) {
            ""
        } else {
            "\u{1b}[0m"
        }
    }
}

/// One run of safe text with the role that gives it meaning.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Span {
    /// Meaning of the text.
    role: Role,
    /// Text and its measured pieces.
    text: SafeText,
}

impl Span {
    /// Pairs `text` with `role`.
    pub(crate) const fn new(role: Role, text: SafeText) -> Self { Self { role, text } }
}

/// Paints `span`, closing `open_role` and opening the span's role when they
/// differ, and returns the role left open.
fn paint_span(output: &mut String, open_role: Option<Role>, span: &Span) -> Option<Role> {
    if open_role == Some(span.role) {
        output.push_str(span.text.as_str());
        return open_role;
    }
    if let Some(previous) = open_role {
        output.push_str(previous.closing());
    }
    output.push_str(span.role.opening());
    output.push_str(span.text.as_str());
    Some(span.role)
}

/// One output line: the spans that compose it.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Line {
    /// Spans in display order.
    spans: Vec<Span>,
}

impl Line {
    /// Appends every span of this line to `output`.
    ///
    /// Adjacent spans of the same role share one opening and one reset, so a
    /// caret and its label are one styled run and the visible text between
    /// them stays contiguous.
    fn paint_into(&self, output: &mut String, styled: bool) {
        if !styled {
            for span in &self.spans {
                output.push_str(span.text.as_str());
            }
            return;
        }
        let mut open_role: Option<Role> = None;
        for span in &self.spans {
            open_role = paint_span(output, open_role, span);
        }
        if let Some(role) = open_role {
            output.push_str(role.closing());
        }
    }

    /// Reports whether the line has no spans.
    #[cfg(test)]
    const fn is_empty(&self) -> bool { self.spans.is_empty() }
}

/// An ordered list of lines ready to paint.
///
/// Building is append-only so a layout can be composed top to bottom without
/// revisiting earlier lines, and so the caret line can be inserted as soon as
/// its source line is known.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Document {
    /// Completed lines.
    lines: Vec<Line>,
    /// The line currently being built.
    current: Line,
}

impl Document {
    /// Appends a span to the current line.
    pub(crate) fn push(&mut self, span: Span) { self.current.spans.push(span); }

    /// Appends safe text with `role` to the current line.
    pub(crate) fn push_text(&mut self, role: Role, text: SafeText) {
        self.push(Span::new(role, text));
    }

    /// Ends the current line, recording it even when it is empty.
    pub(crate) fn end_line(&mut self) {
        let line = std::mem::take(&mut self.current);
        self.lines.push(line);
    }

    /// Ends the current line only when it has content.
    ///
    /// Use this when a sequence of optional fragments must not leave a blank
    /// line behind, such as a summary that is omitted on a narrow terminal.
    #[cfg(test)]
    pub(crate) fn end_non_empty_line(&mut self) {
        if !self.current.is_empty() {
            self.end_line();
        }
    }

    /// Returns the completed lines.
    #[cfg(test)]
    pub(crate) const fn lines(&self) -> &[Line] { self.lines.as_slice() }

    /// Reports whether the document has no completed lines.
    ///
    /// `missing_const_for_fn` suggests `const`, but the check needs
    /// `slice::get`, which is not yet a stable `const fn` on the pinned
    /// toolchain, so the suggestion cannot be taken.
    #[cfg(test)]
    pub(crate) fn is_empty(&self) -> bool {
        let mut index = 0;
        while let Some(line) = self.lines.get(index) {
            if !line.is_empty() {
                return false;
            }
            index += 1;
        }
        true
    }

    /// Paints the completed lines, styling them only when `styled` is set.
    ///
    /// A trailing line feed follows every line, including the last, so the
    /// caller's next write starts on a fresh line.
    pub(crate) fn paint(&self, styled: bool) -> String {
        let mut output = String::new();
        for line in &self.lines {
            line.paint_into(&mut output, styled);
            output.push('\n');
        }
        output
    }
}

#[cfg(test)]
mod tests;
