//! Accumulates neutralized text and compact piece runs.
//!
//! The builder owns the line-local state neutralization depends on: the
//! current display column for tab expansion and the current zero-width run.
//! Ordinary scalars coalesce into sequential runs; tabs and escaped scalars
//! become shared-unit expansion runs matching their emitted chunks.

use std::ops::Range;

use super::{
    TAB_STOP,
    classify::{measure_char, must_neutralize},
    safe::{Run, RunShape, SafeText},
};

/// Accumulates runs while tracking the state neutralization depends on.
#[derive(Default)]
struct Builder {
    /// Concatenated piece text built so far.
    text: String,
    /// Compact runs built so far.
    runs: Vec<Run>,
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
        self.zero_run = if width == 0 { self.zero_run + 1 } else { 0 };
        let mut buffer = [0u8; 4];
        let encoded = character.encode_utf8(&mut buffer);
        let byte_len = compact_u8(encoded.len(), 1);
        let units_len = compact_u8(units.len(), 1);
        let stored_width = compact_u8(width, 0);
        let shape = RunShape::new(byte_len, stored_width, units_len);
        let extended = self
            .runs
            .last_mut()
            .is_some_and(|run| run.try_extend_regular(shape));
        if !extended {
            self.runs.push(Run::regular(shape));
        }
        self.text.push_str(encoded);
        self.column += usize::from(stored_width);
    }

    /// Expands a tab to the next tab stop as one-cell pieces.
    fn push_tab(&mut self, units: Range<usize>) {
        self.zero_run = 0;
        let offset = self.column.checked_rem(TAB_STOP).unwrap_or(0);
        let advance = TAB_STOP.saturating_sub(offset);
        if advance == 0 {
            return;
        }
        let units_len = compact_u8(units.len(), 1);
        let count = u32::try_from(advance).unwrap_or(u32::MAX);
        let shape = RunShape::new(1, 1, units_len);
        self.push_expansion(shape, units_len, count);
        for _ in 0..advance {
            self.text.push(' ');
        }
        self.column += advance;
    }

    /// Appends the `<U+XXXX>` spelling of `character` in shared-unit runs.
    fn push_escaped(&mut self, character: char, units: Range<usize>) {
        let escaped = format!("<U+{:04X}>", u32::from(character));
        let units_len = compact_u8(units.len(), 1);
        let (pairs, has_single) = escaped_chunk_counts(escaped.as_bytes());
        self.push_escaped_runs(units_len, pairs, has_single);
        self.text.push_str(&escaped);
        self.column += escaped.len();
    }

    /// Pushes the pair and single-byte runs of one escaped scalar.
    fn push_escaped_runs(&mut self, units_len: u8, pairs: u32, has_single: bool) {
        if pairs > 0 {
            let advance = if has_single { 0 } else { units_len };
            self.push_expansion(RunShape::new(2, 2, units_len), advance, pairs);
        }
        if has_single {
            self.push_expansion(RunShape::new(1, 1, units_len), units_len, 1);
        }
    }

    /// Pushes one shared-unit expansion run.
    fn push_expansion(&mut self, shape: RunShape, advance: u8, count: u32) {
        self.runs.push(Run::expansion(shape, advance, count));
    }

    /// Returns the accumulated safe text.
    fn finish(self) -> SafeText { SafeText::from_runs(self.text, self.runs) }
}

/// Returns the two-byte chunk count and whether a trailing byte remains.
fn escaped_chunk_counts(bytes: &[u8]) -> (u32, bool) {
    let pairs = bytes.chunks(2).filter(|chunk| chunk.len() == 2).count();
    let has_single = bytes.chunks(2).any(|chunk| chunk.len() == 1);
    (u32::try_from(pairs).unwrap_or(u32::MAX), has_single)
}

/// Converts a small invariant length to `u8`, falling back to `fallback`.
fn compact_u8(value: usize, fallback: u8) -> u8 { u8::try_from(value).unwrap_or(fallback) }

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
