//! Tests for stateful streaming neutralization.

use proptest::prelude::*;

use super::{StreamNeutralizer, neutralize_from};
use crate::output::text::{SafeText, neutralize_lines};

/// Joins neutralized lines the way a complete payload is written.
fn reference(input: &str) -> String {
    neutralize_lines(input)
        .iter()
        .map(SafeText::as_str)
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn chunks_carry_the_running_column_across_tab_boundaries() {
    let mut state = StreamNeutralizer::new();
    let mut output = neutralize_from(&mut state, "a");
    output.push_str(&neutralize_from(&mut state, "\tb"));

    assert_eq!(output, "a   b");
    assert_eq!(output, StreamNeutralizer::neutralize("a\tb"));
}

#[test]
fn chunks_carry_the_zero_width_run_across_combining_boundaries() {
    let marks = "\u{0301}".repeat(5);
    let (left, right) = marks.split_at(4 * '\u{0301}'.len_utf8());
    let mut state = StreamNeutralizer::new();
    let mut output = neutralize_from(&mut state, left);
    output.push_str(&neutralize_from(&mut state, right));

    let expected = format!("{}<U+0301>", "\u{0301}".repeat(4));
    assert_eq!(output, expected);
    assert_eq!(output, StreamNeutralizer::neutralize(&marks));
}

#[test]
fn chunks_preserve_pending_crlf_and_lone_carriage_returns() {
    let mut crlf = StreamNeutralizer::new();
    let mut crlf_output = neutralize_from(&mut crlf, "a\r");
    crlf_output.push_str(&neutralize_from(&mut crlf, "\nb"));
    assert_eq!(crlf_output, "a\nb");

    let mut lone = StreamNeutralizer::new();
    let mut lone_output = neutralize_from(&mut lone, "a\r");
    lone_output.push_str(&neutralize_from(&mut lone, "b"));
    assert_eq!(lone_output, "a<U+000D>b");

    let mut trailing = StreamNeutralizer::new();
    let mut trailing_output = neutralize_from(&mut trailing, "a\r");
    trailing.finish_into(&mut trailing_output);
    assert_eq!(trailing_output, "a<U+000D>");
}

#[test]
fn write_to_matches_the_reference_and_flushes_a_pending_carriage_return() {
    let mut state = StreamNeutralizer::new();
    let mut output = Vec::new();
    state
        .write_to("a\tb\r", &mut output)
        .expect("write first chunk");
    state
        .write_to("\nc", &mut output)
        .expect("write second chunk");
    state
        .write_to("\r", &mut output)
        .expect("write trailing CR");
    state.finish_to(&mut output).expect("finish stream");

    let text = String::from_utf8(output).expect("output is UTF-8");
    assert_eq!(text, reference("a\tb\r\nc\r"));
}

#[test]
fn every_two_way_split_matches_the_line_reference() {
    let input = "a\t\u{0301}\u{0301}\u{0301}\u{0301}\u{0301}\r\nb\rc\r";
    let characters: Vec<char> = input.chars().collect();
    for split in 0..=characters.len() {
        let left: String = characters.iter().take(split).collect();
        let right: String = characters.iter().skip(split).collect();
        let mut state = StreamNeutralizer::new();
        let mut output = String::new();
        state.push_into(&left, &mut output);
        state.push_into(&right, &mut output);
        state.finish_into(&mut output);
        assert_eq!(output, reference(input), "split at character {split}");
    }
}

proptest! {
    /// Every chunk split and finish matches the whole-input line reference.
    #[test]
    fn streaming_matches_the_reference_for_arbitrary_chunks(
        chunks in prop::collection::vec(
            prop::collection::vec(
                prop_oneof![
                    Just('\t'),
                    Just('\r'),
                    Just('\n'),
                    Just('\u{0301}'),
                    Just('\u{0301}'),
                    Just('\u{0301}'),
                    Just('\u{0301}'),
                    Just('\u{0301}'),
                    Just('\u{1b}'),
                    Just('a'),
                    any::<char>(),
                ],
                0..12,
            )
            .prop_map(|characters| characters.into_iter().collect::<String>()),
            0..8,
        )
    ) {
        let mut state = StreamNeutralizer::new();
        let mut streamed = String::new();
        for chunk in &chunks {
            state.push_into(chunk, &mut streamed);
        }
        state.finish_into(&mut streamed);
        let combined: String = chunks.concat();
        prop_assert_eq!(&streamed, &StreamNeutralizer::neutralize(&combined));
        prop_assert_eq!(streamed, reference(&combined));
    }
}
