//! Accumulates neutralized text and packed piece metadata.
//!
//! Backs `SafeText` in `output/text/mod.rs`: as text is pushed it records one
//! packed metadata byte per logical piece so widths and slices stay cheap.
//!
//! The builder owns the line-local state neutralization depends on: the
//! current display column for tab expansion and the current zero-width run.
//! Every logical piece gets one metadata byte; expanded tabs and escaped
//! scalars mark their later pieces as sharing the first piece's source range.

use std::ops::Range;

use super::{
    TAB_STOP,
    classify::{measure_char, must_neutralize},
    safe::{PieceMeta, SafeText},
};

/// Accumulates text and piece metadata while tracking neutralization state.
#[derive(Default)]
struct Builder {
    /// Concatenated piece text built so far.
    text: String,
    /// Packed metadata for every logical piece built so far.
    meta: Vec<PieceMeta>,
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
        if must_neutralize(character, self.zero_run) {
            self.zero_run = 0;
            self.push_escaped(character, units);
            return;
        }
        let width = measure_char(character);
        self.zero_run = if width == 0 {
            self.zero_run.saturating_add(1)
        } else {
            0
        };
        let mut buffer = [0u8; 4];
        let encoded = character.encode_utf8(&mut buffer);
        self.meta
            .push(PieceMeta::new(encoded.len(), width, units.len(), false));
        self.text.push_str(encoded);
        self.column = self.column.saturating_add(width);
    }

    /// Expands a tab to the next tab stop as one-cell pieces.
    fn push_tab(&mut self, units: Range<usize>) {
        self.zero_run = 0;
        let offset = self.column.checked_rem(TAB_STOP).unwrap_or(0);
        let advance = TAB_STOP.saturating_sub(offset);
        if advance == 0 {
            return;
        }
        self.push_tab_pieces(units.len(), advance);
        for _ in 0..advance {
            self.text.push(' ');
        }
        self.column = self.column.saturating_add(advance);
    }

    /// Appends the `<U+XXXX>` spelling of `character` as shared-unit pieces.
    fn push_escaped(&mut self, character: char, units: Range<usize>) {
        let escaped = format!("<U+{:04X}>", u32::from(character));
        let (pairs, has_single) = escaped_chunk_counts(escaped.as_bytes());
        self.push_escaped_pieces(units.len(), pairs, has_single);
        self.text.push_str(&escaped);
        self.column = self.column.saturating_add(escaped.len());
    }

    /// Pushes pair pieces and an optional trailing single-byte piece.
    fn push_escaped_pieces(&mut self, units_len: usize, pairs: usize, has_single: bool) {
        for index in 0..pairs {
            self.meta.push(PieceMeta::new(2, 2, units_len, index > 0));
        }
        if has_single {
            self.meta.push(PieceMeta::new(1, 1, units_len, pairs > 0));
        }
    }

    /// Pushes `count` one-cell tab pieces sharing one source scalar.
    fn push_tab_pieces(&mut self, units_len: usize, count: usize) {
        for index in 0..count {
            self.meta.push(PieceMeta::new(1, 1, units_len, index > 0));
        }
    }

    /// Returns the accumulated safe text.
    fn finish(self) -> SafeText { SafeText::from_parts(self.text, self.meta) }
}

/// Returns the two-byte chunk count and whether a trailing byte remains.
fn escaped_chunk_counts(bytes: &[u8]) -> (usize, bool) {
    let pairs = bytes.chunks(2).filter(|chunk| chunk.len() == 2).count();
    let has_single = bytes.chunks(2).any(|chunk| chunk.len() == 1);
    (pairs, has_single)
}

/// Neutralizes one line of foreign text into terminal-safe pieces.
///
/// Line feeds and carriage-return line feeds are not handled here: callers
/// split lines first with [`neutralize_lines`](super::neutralize_lines). A tab
/// expands to the next multiple of four cells; every other unsafe scalar is
/// replaced by its `<U+XXXX>` spelling.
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
