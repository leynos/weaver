//! Unit tests for refactor source position conversion.

use rstest::rstest;

use crate::dispatch::act::refactor::{
    positions::{LineCol, line_col_to_byte_offset, parse_line_col},
    refactor_helpers::errors::invalid_arguments_message,
};

/// A valid `LINE:COL` example and the position it parses to.
#[derive(Debug, Clone, Copy)]
struct ValidPositionCase {
    /// Raw `LINE:COL` value.
    value: &'static str,
    /// Parsed position expected from `value`.
    expected: LineCol,
}

#[rstest]
#[case::start(ValidPositionCase { value: "1:1", expected: LineCol { line: 1, column: 1 } })]
#[case::middle(ValidPositionCase { value: "12:34", expected: LineCol { line: 12, column: 34 } })]
fn parse_line_col_accepts_valid_values(#[case] case: ValidPositionCase) {
    assert_eq!(
        parse_line_col(case.value).expect("position parses"),
        case.expected
    );
}

/// An invalid `LINE:COL` example and its expected message fragment.
#[derive(Debug, Clone, Copy)]
struct InvalidPositionCase {
    /// Raw `LINE:COL` value.
    value: &'static str,
    /// Message fragment expected from parsing `value`.
    expected_message: &'static str,
}

#[rstest]
#[case::missing_colon(InvalidPositionCase { value: "1", expected_message: "LINE:COL" })]
#[case::non_numeric_line(InvalidPositionCase { value: "x:1", expected_message: "invalid line number" })]
#[case::non_numeric_column(InvalidPositionCase { value: "1:x", expected_message: "invalid column number" })]
#[case::zero_line(InvalidPositionCase { value: "0:1", expected_message: "line number must be >= 1" })]
#[case::zero_column(InvalidPositionCase { value: "1:0", expected_message: "column number must be >= 1" })]
fn parse_line_col_rejects_invalid_values(#[case] case: InvalidPositionCase) {
    let message =
        invalid_arguments_message(parse_line_col(case.value).expect_err("position should fail"))
            .expect("position parsing should fail with invalid arguments");

    assert!(message.contains(case.expected_message), "{message}");
}

#[rstest]
#[case::ascii_start("hello\n", 1, 1, 0)]
#[case::ascii_middle("hello\n", 1, 5, 4)]
#[case::ascii_end("hello\n", 1, 6, 5)]
#[case::eof_without_trailing_newline("hello", 1, 6, 5)]
#[case::second_line("hello\nworld\n", 2, 2, 7)]
#[case::multibyte_middle("héllo\n", 1, 3, 3)]
#[case::multibyte_end("héllo\n", 1, 6, 6)]
#[case::multibyte_eof_without_trailing_newline("héllo", 1, 6, 6)]
#[case::empty_line("hello\n\nworld\n", 2, 1, 6)]
#[case::crlf_line("hello\r\nworld\r\n", 2, 1, 7)]
fn line_col_to_byte_offset_accepts_valid_positions(
    #[case] content: &str,
    #[case] line: u32,
    #[case] column: u32,
    #[case] expected: usize,
) {
    assert_eq!(
        line_col_to_byte_offset(content, line, column, None).expect("position converts"),
        expected
    );
}

#[rstest]
#[case::line_past_end("hello\n", 2, 1)]
#[case::column_past_end("hello\n", 1, 7)]
#[case::empty_line_column_past_end("hello\n\nworld\n", 2, 2)]
fn line_col_to_byte_offset_rejects_out_of_range_positions(
    #[case] content: &str,
    #[case] line: u32,
    #[case] column: u32,
) {
    let message = invalid_arguments_message(
        line_col_to_byte_offset(content, line, column, None).expect_err("position should fail"),
    )
    .expect("offset conversion should fail with invalid arguments");

    assert!(message.contains("out of range"), "{message}");
}

mod counter_tests {
    //! Counter tests for command-side position metrics.

    use crate::dispatch::{
        act::refactor::{
            metrics::{CountingRefactorMetrics, RefactorMetrics},
            positions::{LineCol, line_col_to_byte_offset, parse_line_col},
        },
        errors::DispatchError,
    };

    fn parse_with_metrics(
        value: &str,
        metrics: &dyn RefactorMetrics,
    ) -> Result<LineCol, DispatchError> {
        parse_line_col(value).inspect_err(|_error| {
            metrics.increment_parse_error();
        })
    }

    fn convert_with_metrics(
        content: &str,
        line: u32,
        column: u32,
        metrics: &dyn RefactorMetrics,
    ) -> Result<usize, DispatchError> {
        line_col_to_byte_offset(content, line, column, None).inspect_err(|_error| {
            metrics.increment_conversion_error();
        })
    }

    #[test]
    fn parse_success_does_not_increment_parse_counter() {
        let metrics = CountingRefactorMetrics::default();

        let _ = parse_with_metrics("1:1", &metrics).expect("position parses");

        assert_eq!(metrics.position_parse_errors(), 0);
    }

    #[test]
    fn parse_failure_increments_parse_counter_once() {
        let metrics = CountingRefactorMetrics::default();

        let _ = parse_with_metrics("1", &metrics).expect_err("position should fail");

        assert_eq!(metrics.position_parse_errors(), 1);
    }

    #[test]
    fn conversion_success_does_not_increment_conversion_counter() {
        let metrics = CountingRefactorMetrics::default();

        let _ = convert_with_metrics("hello\n", 1, 1, &metrics).expect("position converts");

        assert_eq!(metrics.position_conversion_errors(), 0);
    }

    #[test]
    fn conversion_failure_increments_conversion_counter_once() {
        let metrics = CountingRefactorMetrics::default();

        let _ = convert_with_metrics("hello\n", 2, 1, &metrics).expect_err("position should fail");

        assert_eq!(metrics.position_conversion_errors(), 1);
    }
}

mod property_tests {
    //! Property tests for source position parsing and conversion.

    use proptest::{collection::vec, prelude::*};

    use crate::dispatch::act::refactor::positions::{
        LineCol,
        line_col_to_byte_offset,
        parse_line_col,
    };

    fn ascii_line_strategy() -> impl Strategy<Value = String> {
        vec(0x20u8..=0x7eu8, 0..=128).prop_map(|bytes| bytes.into_iter().map(char::from).collect())
    }

    fn ascii_lines_strategy() -> impl Strategy<Value = Vec<String>> {
        vec(ascii_line_strategy(), 1..=16)
    }

    fn newline_terminated_content_strategy() -> impl Strategy<Value = String> {
        ascii_lines_strategy().prop_map(|lines| {
            let mut content = lines.join("\n");
            content.push('\n');
            content
        })
    }

    fn unicode_line_strategy() -> impl Strategy<Value = String> {
        vec(any::<char>(), 0..=128).prop_map(|chars| chars.into_iter().collect())
    }

    fn unicode_content_strategy() -> impl Strategy<Value = String> {
        vec(unicode_line_strategy(), 1..=8).prop_map(|lines| {
            let mut content = lines.join("\n");
            content.push('\n');
            content
        })
    }

    fn line_start(content: &str, line: u32) -> usize {
        content
            .split_inclusive('\n')
            .take(line.saturating_sub(1) as usize)
            .map(str::len)
            .sum()
    }

    proptest! {
        #[test]
        fn line_col_to_byte_offset_returns_char_boundary_for_valid_ascii_positions(
            content in newline_terminated_content_strategy(),
            line_index in 0usize..16,
            column_index in 0usize..129,
        ) {
            let lines: Vec<&str> = content.split_inclusive('\n').collect();
            let actual_line_index = line_index
                .checked_rem(lines.len())
                .expect("generated content has at least one line");
            let visible_line = lines
                .get(actual_line_index)
                .copied()
                .expect("line index is bounded by the line count")
                .trim_end_matches('\n');
            let column_count = visible_line.chars().count() + 1;
            let line = u32::try_from(actual_line_index + 1)
                .expect("line number fits in u32");
            let bounded_column_index = column_index
                .checked_rem(column_count)
                .expect("column count is at least one");
            let column = u32::try_from(bounded_column_index + 1)
                .expect("column number fits in u32");

            let offset = line_col_to_byte_offset(&content, line, column, None)
                .expect("generated position is valid");

            prop_assert!(content.is_char_boundary(offset));
        }

        #[test]
        fn line_col_to_byte_offset_is_monotonic_across_ascii_columns(
            line in ascii_line_strategy(),
        ) {
            let content = format!("{line}\n");
            let mut previous = 0usize;

            for column_index in 1..=(line.len() + 1) {
                let column = u32::try_from(column_index).expect("column fits in u32");
                let offset = line_col_to_byte_offset(&content, 1, column, None)
                    .expect("column is valid for generated line");
                prop_assert!(offset >= previous);
                previous = offset;
            }
        }

        #[test]
        fn line_col_to_byte_offset_rejects_lines_past_terminated_content(
            content in newline_terminated_content_strategy(),
            extra_line in 1u32..=1024,
            column in 1u32..=1024,
        ) {
            let line_count = u32::try_from(content.split_inclusive('\n').count())
                .expect("generated content line count fits in u32");
            let line = line_count.saturating_add(extra_line);

            prop_assert!(line_col_to_byte_offset(&content, line, column, None).is_err());
        }

        #[test]
        fn line_col_to_byte_offset_has_crlf_lf_parity_relative_to_line_start(
            lines in ascii_lines_strategy(),
            line_index in 0usize..16,
            column_index in 0usize..129,
        ) {
            let actual_line_index = line_index
                .checked_rem(lines.len())
                .expect("generated content has at least one line");
            let line = u32::try_from(actual_line_index + 1)
                .expect("line number fits in u32");
            let visible_line = lines
                .get(actual_line_index)
                .cloned()
                .expect("line index is bounded by the line count");
            let bounded_column_index = column_index
                .checked_rem(visible_line.len() + 1)
                .expect("column bound is at least one");
            let column = u32::try_from(bounded_column_index + 1)
                .expect("column number fits in u32");
            let lf_content = format!("{}\n", lines.join("\n"));
            let crlf_content = format!("{}\r\n", lines.join("\r\n"));

            let lf_offset = line_col_to_byte_offset(&lf_content, line, column, None)
                .expect("LF position is valid");
            let crlf_offset = line_col_to_byte_offset(&crlf_content, line, column, None)
                .expect("CRLF position is valid");

            prop_assert_eq!(
                lf_offset - line_start(&lf_content, line),
                crlf_offset - line_start(&crlf_content, line),
            );
        }

        #[test]
        fn line_col_to_byte_offset_never_panics_for_unicode_content(
            content in unicode_content_strategy(),
            line in any::<u32>(),
            column in any::<u32>(),
        ) {
            drop(line_col_to_byte_offset(&content, line, column, None));
        }

        #[test]
        fn parse_line_col_round_trips_positive_values(
            line in 1u32..=9999,
            column in 1u32..=9999,
        ) {
            let value = format!("{line}:{column}");

            let parsed = parse_line_col(&value).expect("generated position parses");
            prop_assert_eq!(parsed, LineCol { line, column });
        }
    }
}

mod scalar_positions {
    //! Build the independent boundary map while constructing the source.

    use proptest::{collection::vec, prelude::*};
    use weaver_cards::{CardExtractionInput, DetailLevel, TreeSitterCardExtractor};

    use super::{invalid_arguments_message, line_col_to_byte_offset};

    proptest! {
        #[test]
        fn both_adapters_select_the_same_function(prefix in "[x🦀é\t\u{301}]{0,20}") {
            let leading = format!("\r\n/*{prefix}*/ ");
            let source = format!("{leading}fn selected() {{}}");
            let column = u32::try_from(prefix.chars().count()).expect("bounded prefix") + 6;
            let offset = line_col_to_byte_offset(&source, 2, column, None)
                .map_err(|error| TestCaseError::fail(error.to_string()))?;
            prop_assert_eq!(offset, leading.len());
            let card = TreeSitterCardExtractor::new().extract(CardExtractionInput {
                path: concat!(env!("CARGO_MANIFEST_DIR"), "/lib.rs").as_ref(),
                source: &source,
                line: 2,
                column,
                detail: DetailLevel::Minimal,
            }).map_err(|error| TestCaseError::fail(error.to_string()))?;
            prop_assert_eq!(card.symbol.symbol_ref.name, "selected");
        }

        #[test]
        fn scalar_positions_round_trip(
            lines in vec((vec(prop::sample::select(vec!['x', '🦀', '\u{301}', '\t', 'é']), 0..10), any::<bool>()), 0..6),
        ) {
            let mut source = String::new();
            let mut boundaries = std::collections::BTreeMap::new();
            let mut row = 1u32;
            for (text, crlf) in lines {
                let mut column = 1u32;
                boundaries.insert(source.len(), (row, column));
                for scalar in text {
                    source.push(scalar);
                    column += 1;
                    boundaries.insert(source.len(), (row, column));
                }
                source.push_str(if crlf { "\r\n" } else { "\n" });
                row += 1;
            }
            for (&byte, &(line, column)) in &boundaries {
                let actual = line_col_to_byte_offset(&source, line, column, None)
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                prop_assert_eq!(actual, byte);
                prop_assert!(source.is_char_boundary(actual));
                prop_assert_eq!(boundaries.get(&actual).copied(), Some((line, column)));
            }
            for (line, column) in [(0, 1), (1, 0), (row, 1), (1, u32::MAX), (u32::MAX, 1)] {
                let error = line_col_to_byte_offset(&source, line, column, Some("a.rs".as_ref()))
                    .expect_err("invalid position must fail");
                let message = invalid_arguments_message(error).map_err(TestCaseError::fail)?;
                prop_assert_eq!(message, format!("position {line}:{column} is out of range for the target file 'a.rs'"));
            }
        }
    }
}
