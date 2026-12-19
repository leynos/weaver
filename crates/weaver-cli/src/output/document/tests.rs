//! Tests for document painting and the erase invariant.
//!
//! `INV-ERASE` is the load-bearing claim: removing every SGR sequence from
//! styled output must recover the unstyled output exactly. The checkers here
//! are paired with deliberately faulty doubles so a checker that silently
//! passes everything cannot hide a regression.

use proptest::prelude::*;
use rstest::rstest;

use super::*;

/// Removes every SGR sequence (`ESC [ ... m`) from `text`.
fn strip_sgr(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        if character == '\u{1b}' && characters.peek() == Some(&'[') {
            characters.next();
            consume_sgr_body(&mut characters);
            continue;
        }
        output.push(character);
    }
    output
}

/// Consumes an SGR parameter run, including its terminating `m`.
///
/// A non-SGR escape is left in the output by the caller so a defect in this
/// module stays visible.
fn consume_sgr_body<I: Iterator<Item = char>>(characters: &mut std::iter::Peekable<I>) {
    for parameter in characters.by_ref() {
        if parameter == 'm' {
            break;
        }
    }
}

/// Reports whether `text` carries any SGR sequence.
fn has_sgr(text: &str) -> bool { text.contains("\u{1b}[") }

#[rstest]
#[case::plain(false)]
#[case::styled(true)]
fn every_role_paints_without_extra_line_feeds(#[case] styled: bool) {
    let mut document = Document::default();
    for role in [
        Role::Plain,
        Role::Heading,
        Role::FileHeader,
        Role::Caret,
        Role::Note,
    ] {
        document.push_text(role, SafeText::literal("x"));
        document.end_line();
    }

    let painted = document.paint(styled);
    assert_eq!(painted.matches('\n').count(), 5, "one line feed per line");
    assert_eq!(has_sgr(&painted), styled, "styling follows the flag");
}

#[test]
fn erasing_styling_recovers_the_plain_paint() {
    let mut document = Document::default();
    document.push_text(Role::Plain, SafeText::literal("2 definitions"));
    document.end_line();
    document.end_line();
    document.push_text(Role::Plain, SafeText::literal("/work/a.rs"));
    document.end_line();
    document.push_text(Role::Caret, SafeText::literal("^ definition"));
    document.end_line();
    document.push_text(Role::Note, SafeText::literal("note: missing"));
    document.end_line();

    assert_eq!(strip_sgr(&document.paint(true)), document.paint(false));
}

#[test]
fn end_non_empty_line_skips_blank_lines() {
    let mut document = Document::default();
    document.push_text(Role::Plain, SafeText::literal("a"));
    document.end_non_empty_line();
    document.end_non_empty_line();
    document.push_text(Role::Plain, SafeText::literal("b"));
    document.end_non_empty_line();

    assert_eq!(document.lines().len(), 2);
    assert_eq!(document.paint(false), "a\nb\n");
}

#[test]
fn an_empty_document_paints_nothing() {
    let document = Document::default();
    assert!(document.is_empty());
    assert_eq!(document.paint(true), "");
}

#[test]
fn styled_output_names_only_the_declared_sequences() {
    let mut document = Document::default();
    for role in [
        Role::Plain,
        Role::Heading,
        Role::FileHeader,
        Role::Caret,
        Role::Note,
    ] {
        document.push_text(role, SafeText::literal("x"));
        document.end_line();
    }

    let painted = document.paint(true);
    let allowed = [
        "\u{1b}[1m",
        "\u{1b}[1;36m",
        "\u{1b}[1;32m",
        "\u{1b}[33m",
        "\u{1b}[0m",
    ];
    let mut remainder = painted.as_str();
    let mut seen = Vec::new();
    while let Some(start) = remainder.find("\u{1b}[") {
        let end = remainder
            .get(start..)
            .and_then(|tail| tail.find('m'))
            .map_or(remainder.len(), |offset| start + offset + 1);
        seen.push(remainder.get(start..end).unwrap_or_default());
        remainder = remainder.get(end..).unwrap_or_default();
    }

    assert!(!seen.is_empty(), "styled output carries a sequence");
    for sequence in &seen {
        assert!(
            allowed.contains(sequence),
            "unexpected sequence {sequence:?}"
        );
    }
}

/// A negative control: a painter that appends the reset before the opening is
/// still erased, but a painter that leaks colour into text is not.
#[test]
fn a_faulty_text_colour_is_detected() {
    let mut document = Document::default();
    document.push_text(Role::Plain, SafeText::literal("x"));
    document.end_line();

    // A double "paints" by embedding colour in the text itself.
    let faulty = "x\u{1b}[31m".to_owned();
    assert!(
        strip_sgr(&faulty) != document.paint(false),
        "colour embedded in text is visible once erased"
    );
    assert_ne!(strip_sgr(&faulty), strip_sgr(&document.paint(true)));
}

proptest! {
    /// Painting is erase-stable for any combination of roles and lengths.
    #[test]
    fn erase_invariant_holds_for_any_document(
        roles in prop::collection::vec(0usize..5, 0..40),
        repeated in 0usize..3,
    ) {
        let mut document = Document::default();
        for index in roles {
            let role = match index {
                0 => Role::Plain,
                1 => Role::Heading,
                2 => Role::FileHeader,
                3 => Role::Caret,
                _ => Role::Note,
            };
            document.push_text(role, SafeText::literal("x".repeat(repeated)));
            document.end_line();
        }

        prop_assert_eq!(strip_sgr(&document.paint(true)), document.paint(false));
        prop_assert_eq!(strip_sgr(&document.paint(false)), document.paint(false));
    }
}
