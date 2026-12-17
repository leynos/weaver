//! Classification of one scalar as safe or neutralized.
//!
//! The rules here are the whole definition of "unsafe scalar" for human
//! output. They are deliberately written against Unicode categories rather
//! than a hand-maintained deny list, so a newly assigned format character is
//! covered without an edit.
//!
//! Neutralized scalars:
//!
//! - `Cc` (control), which includes escape, carriage return, and the single-byte C1 range that some
//!   terminals still act on.
//! - `Cf` (format), except ZERO WIDTH NON-JOINER, ZERO WIDTH JOINER, and the
//!   `Prepended_Concatenation_Mark` scalars that some scripts need.
//! - `Zl` and `Zp`, the line and paragraph separators.
//! - Any scalar wider than two cells.
//! - A zero-width scalar once four in a row have been kept.
//!
//! Tabs are expanded before this classification runs, so they never reach it.

use unicode_width::UnicodeWidthChar;

/// Consecutive zero-width scalars kept before further ones are neutralized.
///
/// A combining sequence longer than this is almost always an invisible payload
/// rather than text, and neutralizing the tail keeps every piece visible.
pub(super) const MAX_ZERO_WIDTH_RUN: usize = 4;

/// Reports whether `character` must be replaced by its `<U+XXXX>` spelling.
///
/// `zero_run` is the number of zero-width scalars kept immediately before
/// `character`; the fifth in a row is neutralized so an invisible payload
/// cannot hide behind a plausible combining sequence.
pub(super) fn must_neutralize(character: char, zero_run: usize) -> bool {
    if character.is_control() || is_line_or_paragraph_separator(character) {
        return true;
    }
    if is_format(character) && !is_kept_format(character) {
        return true;
    }
    let width = measure_char(character);
    width > 2 || (width == 0 && zero_run >= MAX_ZERO_WIDTH_RUN)
}

/// Returns the display width of `character` in cells, treating a control the
/// crate cannot measure as zero.
pub(super) fn measure_char(character: char) -> usize {
    UnicodeWidthChar::width(character).unwrap_or(0)
}

/// Reports whether `character` is a line or paragraph separator.
const fn is_line_or_paragraph_separator(character: char) -> bool {
    matches!(character, '\u{2028}' | '\u{2029}')
}

/// Reports whether `character` is a format scalar kept by policy.
const fn is_kept_format(character: char) -> bool {
    matches!(character, '\u{200C}' | '\u{200D}') || is_prepended_concatenation_mark(character)
}

/// Reports whether `character` is a `Prepended_Concatenation_Mark`.
const fn is_prepended_concatenation_mark(character: char) -> bool {
    matches!(
        character,
        '\u{0600}'..='\u{0605}'
            | '\u{06DD}'
            | '\u{070F}'
            | '\u{0890}'..='\u{0891}'
            | '\u{08E2}'
            | '\u{110BD}'
            | '\u{110CD}'
    )
}

/// Reports whether `character` is a `Cf` scalar.
///
/// `char` has no stable "is format" predicate in `core`, so the check spells
/// out the ranges Unicode 15.0 assigns to `Cf`. The accompanying test
/// enumerates every scalar against a checked-in category list, so a range that
/// drifts fails there rather than silently admitting a control.
const fn is_format(character: char) -> bool {
    matches!(
        character,
        '\u{00AD}'
            | '\u{0600}'..='\u{0605}'
            | '\u{061C}'
            | '\u{06DD}'
            | '\u{070F}'
            | '\u{0890}'..='\u{0891}'
            | '\u{08E2}'
            | '\u{180E}'
            | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{206F}'
            | '\u{FEFF}'
            | '\u{FFF9}'..='\u{FFFB}'
            | '\u{110BD}'
            | '\u{110CD}'
            | '\u{13430}'..='\u{1343F}'
            | '\u{1BCA0}'..='\u{1BCA3}'
            | '\u{1D173}'..='\u{1D17A}'
            | '\u{E0001}'
            | '\u{E0020}'..='\u{E007F}'
    )
}

#[cfg(test)]
mod tests;
