//! Safety, styling, and width checkers for rendered definitions output.
//!
//! Implements `INV-SAFE` (no unsafe scalar reaches the output, and escapes
//! are only the Table 4 sequences), `INV-ERASE` (removing SGR sequences
//! yields the unstyled output), and `INV-WIDTH` (every visible line fits the
//! bound). `properties/mod.rs` runs all three over generated cases, and the
//! witness tests use them as both positive checks and negative controls.

use unicode_width::UnicodeWidthChar;

use super::{TABLE_4_SEQUENCES, Verdict};

/// Returns the display width of `text` as the sum of per-scalar widths.
///
/// The plan defines a line's width this way rather than through a contextual
/// string-width algorithm, because every piece in a `SafeText` is measured
/// independently.
pub(crate) fn display_width(text: impl AsRef<str>) -> usize {
    text.as_ref()
        .chars()
        .map(|character| UnicodeWidthChar::width(character).unwrap_or(0))
        .sum()
}

/// Reports whether `text` contains an unsafe scalar for human output.
///
/// Line feed is permitted because it ends a line. Any escape scalar is
/// reported here; [`check_safe`] admits the Table 4 sequences separately.
pub(crate) fn unsafe_scalar(text: impl AsRef<str>) -> Option<char> {
    text.as_ref()
        .chars()
        .find(|character| is_unsafe_scalar(*character))
}

/// Reports whether `character` must be neutralized in human output.
const fn is_unsafe_scalar(character: char) -> bool {
    character != '\n'
        && (character.is_control()
            || is_bidi_control(character)
            || is_tag_character(character)
            || is_line_separator(character))
}

/// Reports whether `character` is a bidirectional control scalar.
const fn is_bidi_control(character: char) -> bool {
    matches!(character, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// Reports whether `character` is a Unicode tag scalar.
const fn is_tag_character(character: char) -> bool {
    matches!(character, '\u{e0000}'..='\u{e007f}')
}

/// Reports whether `character` is a Unicode line or paragraph separator.
const fn is_line_separator(character: char) -> bool { matches!(character, '\u{2028}' | '\u{2029}') }

/// Formats the verdict for one unsafe scalar found in output.
fn unsafe_scalar_verdict(character: char) -> Verdict {
    Err(format!("unsafe scalar U+{:04X}", u32::from(character)))
}

/// Fails when `text` carries any unsafe scalar.
fn check_unsafe_scalar(text: impl AsRef<str>) -> Verdict {
    unsafe_scalar(text).map_or(Ok(()), unsafe_scalar_verdict)
}

/// Returns the first Table 4 sequence prefixing `tail`, if any.
fn table_4_sequence(tail: impl AsRef<str>) -> Result<&'static str, String> {
    let text = tail.as_ref();
    TABLE_4_SEQUENCES
        .iter()
        .copied()
        .find(|sequence| text.starts_with(*sequence))
        .ok_or_else(|| format!("unexpected escape sequence in {text:?}"))
}

/// `INV-SAFE`: no unsafe scalar reaches the output, and escape sequences are
/// limited to Table 4 when the output is styled.
pub(crate) fn check_safe(output: impl AsRef<str>, styled: bool) -> Verdict {
    let mut remainder = output.as_ref();
    while let Some(index) = remainder.find('\u{1b}') {
        if !styled {
            return Err(String::from("unsafe scalar U+001B in unstyled output"));
        }
        let tail = remainder.get(index..).unwrap_or_default();
        let sequence = table_4_sequence(tail)?;
        check_unsafe_scalar(remainder.get(..index).unwrap_or_default())?;
        remainder = tail.get(sequence.len()..).unwrap_or_default();
    }
    check_unsafe_scalar(remainder)
}

/// Removes SGR sequences from `output` independently of the renderer.
pub(crate) fn strip_sgr(output: impl AsRef<str>) -> String {
    let text = output.as_ref();
    let mut result = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(character) = chars.next() {
        if character == '\u{1b}' && chars.peek() == Some(&'[') {
            chars.next();
            skip_sgr_parameters(&mut chars);
            continue;
        }
        result.push(character);
    }
    result
}

/// Consumes one SGR parameter run up to and including its final letter.
fn skip_sgr_parameters<I: Iterator<Item = char>>(chars: &mut std::iter::Peekable<I>) {
    for next in &mut *chars {
        if next.is_ascii_alphabetic() {
            break;
        }
    }
}

/// `INV-ERASE`: removing SGR sequences yields the unstyled output.
pub(crate) fn check_erase(styled: impl AsRef<str>, unstyled: impl AsRef<str>) -> Verdict {
    let expected = unstyled.as_ref();
    let stripped = strip_sgr(styled);
    if stripped.as_str() == expected {
        Ok(())
    } else {
        Err(format!(
            "styled output without SGR differs: {stripped:?} != {expected:?}"
        ))
    }
}

/// `INV-WIDTH`: under a bounded width every visible line fits that bound.
pub(crate) fn check_width(output: impl AsRef<str>, limit: Option<usize>) -> Verdict {
    let Some(bound) = limit else {
        return Ok(());
    };
    for line in strip_sgr(output).lines() {
        let width = display_width(line);
        if width > bound {
            return Err(format!("line width {width} exceeds {bound}: {line:?}"));
        }
    }
    Ok(())
}
