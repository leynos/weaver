//! Terminal-safe text built from measured pieces.
//!
//! Every character Weaver writes to a human sink passes through [`SafeText`].
//! The type exists because terminal output is an attack surface: a source file
//! containing an escape byte can move the cursor, recolour the screen, or set
//! the window title, and a bidirectional control can reorder text so that what
//! the operator reads differs from what the program received.
//!
//! [`neutralize`] converts one line of foreign text into a [`SafeText`] whose
//! character set is limited to visible, safe scalars, and whose pieces record
//! both the display width and the source UTF-16 range each piece came from.
//! Layout code uses those pieces to place carets without re-measuring text.
//! Pieces are stored as one packed metadata byte each, so a long source line
//! costs one byte per logical piece rather than a descriptor struct per
//! character, and mixed source shapes remain bounded.
//!
//! ```text
//! let safe = neutralize("a\u{1b}[31mb");
//! assert_eq!(safe.as_str(), "a<U+001B>[31mb");
//! assert_eq!(safe.width(), 14);
//! ```
//!
//! # Invariants
//!
//! - Every piece is 0, 1, or 2 cells wide.
//! - The concatenation of the piece text is the whole safe text.
//! - Piece unit ranges partition the source line, except that the several pieces of one expanded
//!   character (a tab or a neutralized scalar) share that character's range.

mod builder;
mod classify;
#[cfg(test)]
mod fit;
mod safe;
mod stream;

#[cfg(test)]
pub(crate) use self::fit::window;
#[cfg(test)]
pub(crate) use self::safe::Piece;
pub(crate) use self::{builder::neutralize, safe::SafeText, stream::StreamNeutralizer};

/// Number of cells a tab advances to.
///
/// Four matches the convention of every editor that shows Weaver's own Rust
/// sources, so a caret placed from an expanded tab lands where the operator
/// expects.
pub(super) const TAB_STOP: usize = 4;

/// Splits `text` into lines and neutralizes each one.
///
/// Both `\n` and `\r\n` terminate a line. A lone carriage return is not a
/// separator; it is neutralized as an unsafe scalar, so a file cannot use it
/// to return the cursor to the start of a line.
///
/// # Examples
///
/// ```text
/// let lines = neutralize_lines("one\r\ntwo\n");
/// assert_eq!(lines.len(), 2);
/// assert_eq!(lines[1].as_str(), "two");
/// ```
pub(crate) fn neutralize_lines(text: &str) -> Vec<SafeText> {
    let mut lines = Vec::new();
    let mut remainder = text;
    loop {
        let (line, remainder_after) = match remainder.split_once('\n') {
            Some((line, rest)) => (line.strip_suffix('\r').unwrap_or(line), Some(rest)),
            None => (remainder, None),
        };
        lines.push(neutralize(line));
        match remainder_after {
            Some(rest) => remainder = rest,
            None => break,
        }
    }
    lines
}

#[cfg(test)]
mod tests;
