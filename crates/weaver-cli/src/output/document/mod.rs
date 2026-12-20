//! A typed document builder and its styled and unstyled painting.
//!
//! The renderer appends role-tagged [`SafeText`] to a [`Document`] instead of
//! formatting strings. Keeping roles on the way in is what lets colour be
//! emitted for known roles and then erased to recover the plain output exactly,
//! which is the `INV-ERASE` obligation.
//!
//! A document paints each span into one buffer as it arrives, so wrapping a
//! near-limit plain line retains the output text rather than millions of line
//! and span records. [`Document::paint`] and [`Document::into_paint`] return
//! either the styled buffer or its SGR-erased copy.
//!
//! A document contains only [`SafeText`], so no path through this module can
//! place an unsafe scalar on a terminal.
//!
//! ```text
//! use weaver_cli::output::document::{Document, Role};
//! use weaver_cli::output::text::SafeText;
//!
//! let mut document = Document::default();
//! document.push_text(Role::Plain, SafeText::literal("hello"));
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

/// An append-only output document with role-tagged safe text.
///
/// Spans are painted into a single styled buffer as they are appended. Adjacent
/// spans of the same role share one opening and one reset, so a caret and its
/// label are one styled run and the visible text between them stays contiguous.
/// Unstyled painting erases the role sequences, so the plain text is recovered
/// without retaining per-line span records.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Document {
    /// Styled output accumulated so far, including line feeds.
    styled: String,
    /// Role currently open on the active line.
    open_role: Option<Role>,
    /// Whether any non-plain role has opened, so the styled buffer carries SGR.
    has_styling: bool,
    /// Whether the active line has received at least one span.
    #[cfg(test)]
    current_line_has_spans: bool,
    /// Number of completed lines, including empty ones.
    #[cfg(test)]
    line_count: usize,
    /// Number of completed lines that received at least one span.
    #[cfg(test)]
    non_empty_line_count: usize,
}

impl Document {
    /// Appends safe text with `role` to the current line.
    ///
    /// Accepts owned or borrowed safe text, so hot wrapping loops can reuse one
    /// continuation indent without allocating per line.
    pub(crate) fn push_text(&mut self, role: Role, text: impl AsRef<SafeText>) {
        if self.open_role != Some(role) {
            if let Some(previous) = self.open_role {
                self.styled.push_str(previous.closing());
            }
            self.styled.push_str(role.opening());
            self.open_role = Some(role);
        }
        self.styled.push_str(text.as_ref().as_str());
        self.has_styling |= role != Role::Plain;
        #[cfg(test)]
        {
            self.current_line_has_spans = true;
        }
    }

    /// Ends the current line, recording it even when it is empty.
    pub(crate) fn end_line(&mut self) {
        if let Some(role) = self.open_role.take() {
            self.styled.push_str(role.closing());
        }
        self.styled.push('\n');
        #[cfg(test)]
        {
            self.line_count += 1;
            if self.current_line_has_spans {
                self.non_empty_line_count += 1;
            }
            self.current_line_has_spans = false;
        }
    }

    /// Ends the current line only when it has content.
    ///
    /// Use this when a sequence of optional fragments must not leave a blank
    /// line behind, such as a summary that is omitted on a narrow terminal.
    #[cfg(test)]
    pub(crate) fn end_non_empty_line(&mut self) {
        if self.current_line_has_spans {
            self.end_line();
        }
    }

    /// Returns the number of completed lines, including empty ones.
    #[cfg(test)]
    pub(crate) const fn line_count(&self) -> usize { self.line_count }

    /// Reports whether the document has no completed non-empty lines.
    #[cfg(test)]
    pub(crate) const fn is_empty(&self) -> bool { self.non_empty_line_count == 0 }

    /// Returns the heap capacity retained by the document's internal buffers.
    ///
    /// Used by resource regressions to check that wrapped output is bounded by
    /// its painted text rather than per-line or per-span allocations.
    #[cfg(test)]
    pub(crate) const fn retained_heap_bytes(&self) -> usize { self.styled.capacity() }

    /// Paints the completed lines, styling them only when `styled` is set.
    ///
    /// A trailing line feed follows every line, including the last, so the
    /// caller's next write starts on a fresh line.
    pub(crate) fn paint(&self, styled: bool) -> String {
        if styled || !self.has_styling {
            self.styled.clone()
        } else {
            erase_sgr(&self.styled)
        }
    }

    /// Consumes the document and returns its paint without copying the buffer.
    ///
    /// Styled output moves the accumulated buffer; unstyled output removes the
    /// role SGR sequences when any were emitted.
    pub(crate) fn into_paint(self, styled: bool) -> String {
        if styled || !self.has_styling {
            self.styled
        } else {
            erase_sgr(&self.styled)
        }
    }
}

/// Removes every role SGR sequence from `styled`, returning the plain text.
///
/// Only this module emits escape sequences, and [`SafeText`] neutralizes any
/// scalar that could start one, so every ESC starts a well-formed SGR sequence.
fn erase_sgr(styled: &str) -> String {
    let mut plain = String::with_capacity(styled.len());
    let mut rest = styled;
    while let Some(start) = rest.find('\u{1b}') {
        if let Some(prefix) = rest.get(..start) {
            plain.push_str(prefix);
        }
        let Some(after) = rest.get(start..) else {
            break;
        };
        let Some(offset) = after.find('m') else {
            plain.push_str(after);
            return plain;
        };
        rest = after.get(offset.saturating_add(1)..).unwrap_or_default();
    }
    plain.push_str(rest);
    plain
}

#[cfg(test)]
mod tests;
