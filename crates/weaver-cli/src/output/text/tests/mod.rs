//! Tests for safe-text construction and its structural invariants.

use std::ops::Range;

use proptest::prelude::*;
use rstest::rstest;

use super::*;

mod compact;

#[rstest]
#[case::plain("plain", "plain")]
#[case::escape("\u{1b}[31m", "<U+001B>[31m")]
#[case::carriage_return("a\rb", "a<U+000D>b")]
#[case::bidi_override("\u{202e}x", "<U+202E>x")]
#[case::byte_order_mark("\u{feff}x", "<U+FEFF>x")]
#[case::line_separator("a\u{2028}b", "a<U+2028>b")]
#[case::zero_width_space("\u{200b}x", "<U+200B>x")]
fn neutralizes_known_unsafe_scalars(#[case] input: &str, #[case] expected: &str) {
    assert_eq!(neutralize(input).as_str(), expected);
}

#[rstest]
#[case::cjk("日本語", 6)]
#[case::emoji("😀", 2)]
#[case::combining("a\u{0301}", 1)]
#[case::joiner("a\u{200d}b", 2)]
fn keeps_safe_scalars_with_their_width(#[case] input: &str, #[case] expected_width: usize) {
    assert_eq!(neutralize(input).width(), expected_width);
}

#[test]
fn tab_expands_to_the_next_multiple_of_four() {
    let safe = neutralize("\tx");
    assert_eq!(safe.as_str(), "    x");
    assert_eq!(safe.width(), 5);

    let aligned = neutralize("abc\tx");
    assert_eq!(aligned.as_str(), "abc x");
}

#[test]
fn escaped_scalars_become_two_cell_pieces() {
    let safe = neutralize("\u{1b}");
    assert_eq!(safe.as_str(), "<U+001B>");
    assert_eq!(safe.width(), 8);
    assert!(
        safe.pieces().all(|piece| piece.width() <= 2),
        "an escape spelling never exceeds two cells"
    );
}

#[test]
fn pieces_partition_the_source_utf16_units() {
    let input = "a\tb\u{1b}c";
    let safe = neutralize(input);
    let units: Vec<Range<usize>> = safe.pieces().map(|piece| piece.units()).collect();

    assert_eq!(units.first().map(|range| range.start), Some(0));
    assert_eq!(
        units.last().map(|range| range.end),
        Some(input.encode_utf16().count())
    );
    let source_units = input.encode_utf16().count();
    for range in &units {
        assert!(
            !range.is_empty(),
            "every piece represents a scalar: {range:?}"
        );
        assert!(
            range.end <= source_units,
            "a piece range stays inside the line: {range:?}"
        );
    }
    for pair in units.windows(2) {
        // The several pieces of one expanded character share its range, so a
        // boundary either repeats the previous range or advances past it; it
        // never moves backwards and never skips a scalar.
        let (Some(left), Some(right)) = (pair.first(), pair.get(1)) else {
            continue;
        };
        assert!(
            right.start >= left.start && right.start <= left.end,
            "piece ranges advance monotonically: {units:?}"
        );
    }
}

#[test]
fn neutralize_lines_splits_on_lf_and_crlf() {
    let lines = neutralize_lines("one\r\ntwo\nthree");
    assert_eq!(lines.len(), 3);
    assert_eq!(lines.first().map(SafeText::as_str), Some("one"));
    assert_eq!(lines.get(1).map(SafeText::as_str), Some("two"));
    assert_eq!(lines.get(2).map(SafeText::as_str), Some("three"));
    assert!(
        lines.iter().all(|line| !line.as_str().contains('\r')),
        "the carriage return of a CRLF separator is consumed with the line feed"
    );
}

#[test]
fn a_lone_carriage_return_is_neutralized() {
    let lines = neutralize_lines("one\rtwo");
    assert_eq!(lines.len(), 1, "a lone carriage return is not a separator");
    assert_eq!(lines.first().map(SafeText::as_str), Some("one<U+000D>two"));
}

#[test]
fn a_trailing_carriage_return_without_line_feed_is_neutralized() {
    let lines = neutralize_lines("one\r\ntwo\r");
    assert_eq!(lines.len(), 2);
    assert_eq!(lines.first().map(SafeText::as_str), Some("one"));
    assert_eq!(lines.get(1).map(SafeText::as_str), Some("two<U+000D>"));
}

#[test]
fn literal_text_measures_and_keeps_pieces() {
    let safe = SafeText::literal("abc");
    assert_eq!(safe.width(), 3);
    assert_eq!(safe.pieces().count(), 3, "one piece per scalar");
    assert!(!safe.is_empty());

    let empty = SafeText::literal("");
    assert_eq!(empty.piece_count(), 0, "an empty literal has no pieces");
}

/// A strategy over unsafe, zero-width, wide, and ordinary scalars.
fn scalar_strategy(include_line_breaks: bool) -> impl Strategy<Value = char> {
    prop_oneof![
        Just('\t'),
        Just('\u{1b}'),
        Just('\u{202e}'),
        Just('\u{2028}'),
        Just('\u{0301}'),
        Just('\u{200d}'),
        Just('a'),
        Just('é'),
        Just('日'),
        Just('😀'),
        Just('\r'),
        Just('\n'),
        any::<char>(),
    ]
    .prop_filter(
        "line breaks are excluded from single-line inputs",
        move |character| include_line_breaks || !matches!(character, '\r' | '\n'),
    )
}

/// A single-line strategy that also produces zero-width and wide scalars.
fn any_unsafe_text() -> impl Strategy<Value = String> {
    prop::collection::vec(scalar_strategy(false), 0..40)
        .prop_map(|characters| characters.into_iter().collect::<String>())
}

/// A stream strategy that includes line breaks as well as stream state inputs.
fn any_stream_text() -> impl Strategy<Value = String> {
    prop::collection::vec(scalar_strategy(true), 0..50)
        .prop_map(|characters| characters.into_iter().collect::<String>())
}

proptest! {
    /// Neutralized text contains no scalar the classifier still rejects.
    #[test]
    fn neutralized_text_holds_no_unsafe_scalar(input in any_unsafe_text()) {
        let safe = neutralize(&input);
        for character in safe.as_str().chars() {
            // Four zero-width scalars in a row are legal, so only the
            // definitely-unsafe predicate is asserted.
            prop_assert!(
                !is_definitely_unsafe(character),
                "U+{:04X} survived neutralization in {:?}",
                u32::from(character),
                safe.as_str()
            );
        }
    }

    /// Neutralization is idempotent, because formatted messages are
    /// neutralized again after interpolation.
    #[test]
    fn neutralization_is_idempotent(input in any_unsafe_text()) {
        let once = neutralize(&input);
        let twice = neutralize(once.as_str());
        // The text is stable; the piece ranges are not, because a tab expands
        // to spaces whose unit ranges follow the second pass's positions.
        prop_assert_eq!(once.as_str(), twice.as_str());
        prop_assert_eq!(once.width(), twice.width());
    }

    /// Every piece is at most two cells, and line feeds never appear inside a
    /// line.
    #[test]
    fn pieces_stay_within_two_cells(input in any_unsafe_text()) {
        let safe = neutralize(&input);
        for piece in safe.pieces() {
            prop_assert!(piece.width() <= 2);
            prop_assert!(!safe.piece_text(&piece).contains('\n'));
        }
    }

    /// The split point makes no difference when stream state is carried:
    /// `n(s, x·y) = n(s, x) · n(δ(s, x), y)`.
    #[test]
    fn concatenation_preserves_stream_state(input in any_stream_text(), split in 0usize..64) {
        let characters: Vec<char> = input.chars().collect();
        let at = split.min(characters.len());
        let left: String = characters.iter().take(at).collect();
        let right: String = characters.iter().skip(at).collect();

        let mut whole_state = StreamNeutralizer::new();
        let mut whole_output = String::new();
        whole_state.push_into(&input, &mut whole_output);

        let mut split_state = StreamNeutralizer::new();
        let mut split_output = super::stream::neutralize_from(&mut split_state, &left);
        split_output.push_str(&super::stream::neutralize_from(&mut split_state, &right));

        prop_assert_eq!(&split_output, &whole_output);
        prop_assert_eq!(&split_state, &whole_state);

        whole_state.finish_into(&mut whole_output);
        split_state.finish_into(&mut split_output);
        prop_assert_eq!(split_output, whole_output);
        prop_assert_eq!(split_state, whole_state);
    }
}

/// Reports whether `character` is unsafe regardless of the zero-width run.
fn is_definitely_unsafe(character: char) -> bool {
    if character.is_control() && character != '\u{200b}' {
        return true;
    }
    matches!(character, '\u{2028}' | '\u{2029}' | '\u{202e}')
}
