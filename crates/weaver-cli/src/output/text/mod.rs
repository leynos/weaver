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

mod classify;

use std::ops::Range;

/// Number of cells a tab advances to.
///
/// Four matches the convention of every editor that shows Weaver's own Rust
/// sources, so a caret placed from an expanded tab lands where the operator
/// expects.
const TAB_STOP: usize = 4;

/// One indivisible unit of layout.
///
/// A piece is the smallest run layout may move: at most two cells, a byte
/// range into the owning [`SafeText`], and the source UTF-16 range it
/// represents. Pieces are never empty, so a piece always corresponds to at
/// least one source scalar.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Piece {
    /// Byte range of the piece's text inside the owning `SafeText`.
    bytes: Range<usize>,
    /// Display width in terminal cells: zero, one, or two.
    width: usize,
    /// Source UTF-16 units this piece represents.
    units: Range<usize>,
}

impl Piece {
    /// Returns the display width of this piece in terminal cells.
    pub(crate) fn width(&self) -> usize { self.width }

    /// Returns the source UTF-16 range this piece represents.
    pub(crate) fn units(&self) -> Range<usize> { self.units.clone() }
}

/// A line of terminal-safe text with measured pieces.
///
/// Construction goes through [`neutralize`] or [`SafeText::literal`], and both
/// apply the same rules, so there is no path that skips a classification.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct SafeText {
    /// Concatenated piece text.
    text: String,
    /// Pieces in display order.
    pieces: Vec<Piece>,
}

impl SafeText {
    /// Builds safe text from program-authored text intended to be literal.
    ///
    /// This delegates to [`neutralize`] rather than trusting the caller: a
    /// rendered message can still carry a translated separator, so the same
    /// rules must apply. Keeping one construction path means there is no
    /// second constructor that could skip a rule.
    pub(crate) fn literal(text: impl AsRef<str>) -> Self { neutralize(text.as_ref()) }

    /// Returns the concatenated text of every piece.
    pub(crate) fn as_str(&self) -> &str { self.text.as_str() }

    /// Returns the pieces in display order.
    pub(crate) fn pieces(&self) -> &[Piece] { self.pieces.as_slice() }

    /// Returns the text of `piece`.
    ///
    /// The piece API is only read by the layout tests today; the layout itself
    /// arrives with the width-aware renderer, so the accessor is compiled only
    /// for tests until then.
    #[cfg(test)]
    pub(crate) fn piece_text(&self, piece: &Piece) -> &str {
        self.text.get(piece.bytes.clone()).unwrap_or_default()
    }

    /// Returns the display width of the whole line in terminal cells.
    ///
    /// The layout that consumes widths arrives with `EP-M4`, so the accessor
    /// is compiled only for the tests that measure pieces until then.
    #[cfg(test)]
    pub(crate) fn width(&self) -> usize { self.pieces.iter().map(Piece::width).sum() }

    /// Reports whether the line has no pieces.
    #[cfg(test)]
    pub(crate) fn is_empty(&self) -> bool { self.pieces.is_empty() }
}

/// Neutralizes one line of foreign text into terminal-safe pieces.
///
/// Line feeds and carriage-return line feeds are not handled here: callers
/// split lines first with [`neutralize_lines`]. A tab expands to the next
/// multiple of four cells; every other unsafe scalar is replaced by its
/// `<U+XXXX>` spelling.
///
/// The function is idempotent: neutralizing already-safe text changes nothing,
/// because every scalar it emits is itself safe.
///
/// # Examples
///
/// ```text
/// assert_eq!(neutralize("plain").as_str(), "plain");
/// assert_eq!(neutralize("a\tb").as_str(), "a   b");
/// assert_eq!(neutralize("\u{202e}x").as_str(), "<U+202E>x");
/// ```
pub(crate) fn neutralize(line: &str) -> SafeText {
    let mut builder = Builder::default();
    builder.push_line(line);
    builder.finish()
}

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
    text.split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
        .map(neutralize)
        .collect()
}

/// Accumulates pieces while tracking the state neutralization depends on.
///
/// The only state is the current column, which tab expansion needs, and the
/// length of the current zero-width run.
#[derive(Default)]
struct Builder {
    /// Concatenated piece text built so far.
    text: String,
    /// Pieces built so far.
    pieces: Vec<Piece>,
    /// Display column reached so far.
    column: usize,
    /// Consecutive zero-width characters kept so far.
    zero_run: usize,
}

impl Builder {
    /// Appends one source line.
    fn push_line(&mut self, line: &str) {
        let mut units = 0usize;
        for character in line.chars() {
            let start = units;
            units += character.len_utf16();
            self.push_character(character, start..units);
        }
    }

    /// Appends one character, expanding or neutralizing it as required.
    fn push_character(&mut self, character: char, units: Range<usize>) {
        if character == '\t' {
            self.push_tab(units);
            return;
        }
        if self::classify::must_neutralize(character, self.zero_run) {
            self.zero_run = 0;
            self.push_escaped(character, units);
            return;
        }
        let width = self::classify::measure_char(character);
        self.zero_run = if width == 0 { self.zero_run + 1 } else { 0 };
        let mut buffer = [0u8; 4];
        let encoded = character.encode_utf8(&mut buffer);
        self.push_piece(encoded, width, units);
    }

    /// Expands a tab to the next tab stop as one-cell pieces.
    ///
    /// The workspace denies the remainder operator, so the offset within the
    /// tab stop is computed with `checked_rem`; a tab stop is never zero, so
    /// the fallback is unreachable.
    fn push_tab(&mut self, units: Range<usize>) {
        self.zero_run = 0;
        let offset = self.column.checked_rem(TAB_STOP).unwrap_or(0);
        let advance = TAB_STOP.saturating_sub(offset);
        for _ in 0..advance {
            self.push_piece(" ", 1, units.clone());
        }
    }

    /// Appends the `<U+XXXX>` spelling of `character` in two-cell pieces.
    ///
    /// The spelling is ASCII, so its bytes are its cells and a two-byte chunk
    /// is always one complete piece. One trailing byte is padded by the
    /// general path: the loop takes each chunk and the last may be a single
    /// byte, which is still valid UTF-8 because every byte is ASCII.
    fn push_escaped(&mut self, character: char, units: Range<usize>) {
        let escaped = format!("<U+{:04X}>", u32::from(character));
        for chunk in escaped.as_bytes().chunks(2) {
            let text = std::str::from_utf8(chunk).unwrap_or_default();
            self.push_piece(text, text.len(), units.clone());
        }
    }

    /// Appends one piece of at most two cells and advances the column.
    fn push_piece(&mut self, text: &str, width: usize, units: Range<usize>) {
        debug_assert!(width <= 2, "a piece may not exceed two cells");
        let start = self.text.len();
        self.text.push_str(text);
        self.pieces.push(Piece {
            bytes: start..self.text.len(),
            width,
            units,
        });
        self.column += width;
    }

    /// Returns the accumulated safe text.
    fn finish(self) -> SafeText {
        SafeText {
            text: self.text,
            pieces: self.pieces,
        }
    }
}

#[cfg(test)]
mod tests;
