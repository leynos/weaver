//! Near-limit source-line tests for compact and bounded rendering.
//!
//! A single-line source file near the read cap must not require per-character
//! descriptor structs to render: narrow views clip around the caret, while
//! plain output still prints the complete safe line. Mixed shapes exercise the
//! packed metadata and forward-cursor wrapping paths.

use unicode_width::UnicodeWidthStr;

use super::helpers::{RecordingSources, definition, policy, render_document, render_with};

/// Returns a length one byte below the source read cap.
fn near_limit_length() -> usize {
    usize::try_from(crate::output::source::MAX_SOURCE_BYTES)
        .expect("the source cap fits in usize")
        .saturating_sub(1)
}

/// Builds a single-line source file one byte below the read cap, plus newline.
fn near_limit_source() -> String { mixed_source("x", near_limit_length()) }

/// Builds a source file whose single line repeats `pattern`, plus newline.
fn mixed_source(pattern: &str, repeats: usize) -> String {
    let mut source = pattern.repeat(repeats);
    source.push('\n');
    source
}

/// Builds a near-limit source line alternating a safe scalar and a tab.
fn near_limit_mixed_source() -> String {
    let repeats = near_limit_length()
        .checked_div(2)
        .expect("a near-limit length is non-zero");
    mixed_source("a\t", repeats)
}

/// Renders `source` narrow and asserts clipping keeps the caret visible.
fn assert_windowed(source: &str, path: &str) {
    let line_length = source.len().saturating_sub(1);
    let column = u32::try_from(
        line_length
            .checked_div(2)
            .expect("a near-limit length is non-zero"),
    )
    .expect("the column fits in u32");
    let uri = format!("file://{path}");
    let sources = RecordingSources::new(&[(path, Ok(source))]);

    let output = render_with(
        &[definition(&uri, 1, column)],
        policy(false, true, Some(30)),
        &sources,
    );

    for line in output.lines() {
        assert!(
            UnicodeWidthStr::width(line) <= 30,
            "windowed line exceeds 30 columns: {line:?}"
        );
    }
    let target = output
        .lines()
        .find(|line| line.starts_with("1 │ "))
        .expect("target line");
    assert!(target.contains('‹'), "left clip marker: {target:?}");
    assert!(target.contains('›'), "right clip marker: {target:?}");
    let caret = output
        .lines()
        .find(|line| line.contains('^'))
        .expect("caret line");
    let caret_byte = caret.find('^').expect("caret byte");
    let caret_cell = UnicodeWidthStr::width(caret.get(..caret_byte).unwrap_or_default());
    assert_eq!(
        caret_cell, 28,
        "caret sits at window cell 24 after the 4-cell gutter: {caret:?}"
    );
}

/// A narrow decorated view clips a near-limit line around the caret.
#[test]
fn near_limit_line_is_windowed_with_the_caret_in_view() {
    let source = near_limit_source();
    assert_windowed(&source, "/work/long.rs");
}

/// Unbounded plain output retains every character of a near-limit line.
#[test]
fn near_limit_line_is_complete_in_unbounded_plain_output() {
    let source = near_limit_source();
    let line_length = source.len().saturating_sub(1);
    let sources = RecordingSources::new(&[("/work/long.rs", Ok(source.as_str()))]);

    let output = render_with(
        &[definition("file:///work/long.rs", 1, 1)],
        policy(true, false, None),
        &sources,
    );

    let prefix = "Source line 1 (definition): ";
    let spoken = output
        .lines()
        .find(|line| line.starts_with(prefix))
        .expect("spoken source line");
    assert_eq!(
        spoken.len(),
        prefix.len().saturating_add(line_length),
        "plain output must keep every source character"
    );
    let tail = spoken.strip_prefix(prefix).expect("spoken source prefix");
    assert!(
        tail.bytes().all(|byte| byte == b'x'),
        "plain output must preserve the whole source line"
    );
}

/// A near-limit mixed line clips around the caret with bounded metadata.
#[test]
fn near_limit_mixed_line_is_windowed_with_the_caret_in_view() {
    let source = near_limit_mixed_source();
    assert_windowed(&source, "/work/mixed.rs");
}

/// A bounded-width plain render wraps a mixed line through forward slices.
#[test]
fn bounded_width_mixed_line_wraps_into_short_lines() {
    let repeats = 16_384usize;
    let source = mixed_source("q\t", repeats);
    let sources = RecordingSources::new(&[("/work/mixed.rs", Ok(source.as_str()))]);

    let output = render_with(
        &[definition("file:///work/mixed.rs", 1, 1)],
        policy(true, false, Some(20)),
        &sources,
    );

    for line in output.lines() {
        assert!(
            UnicodeWidthStr::width(line) <= 20,
            "mixed line exceeds 20 columns: {line:?}"
        );
    }
    assert!(
        output.lines().count() > 1000,
        "the mixed line wraps into many segments"
    );
    assert_eq!(
        output.matches('q').count(),
        repeats,
        "every mixed scalar is retained across segments"
    );
    assert!(!output.contains('\t'), "tabs are expanded before wrapping");
}

/// A near-limit tab-heavy line wraps at a bounded width without retaining
/// per-line span records.
#[test]
fn near_limit_tab_line_wraps_at_bounded_width_without_retaining_lines() {
    let length = near_limit_length();
    let source = mixed_source("\t", length);
    let sources = RecordingSources::new(&[("/work/tabs.rs", Ok(source.as_str()))]);

    let document = render_document(
        &[definition("file:///work/tabs.rs", 1, 1)],
        policy(true, false, Some(20)),
        &sources,
    );
    let retained = document.retained_heap_bytes();
    let output = document.into_paint(false);
    assert!(output.is_ascii(), "every wrapped byte is ASCII");

    let prefix = "Source line 1 (definition): ";
    let expanded = length
        .checked_mul(4)
        .expect("the expanded line fits in usize");
    let total_cells = prefix.width().saturating_add(expanded);
    let expected_source_lines = 1usize.saturating_add(total_cells.saturating_sub(20).div_ceil(18));

    let mut source_started = false;
    let mut source_lines = 0usize;
    let mut source_bytes = 0usize;
    for line in output.lines() {
        assert!(
            line.len() <= 20,
            "wrapped line exceeds 20 columns: {line:?}"
        );
        if !source_started && line.starts_with("Source") {
            source_started = true;
        }
        if source_started {
            source_lines = source_lines.saturating_add(1);
            source_bytes = source_bytes.saturating_add(line.len());
        }
    }
    assert!(source_started, "the spoken source line is present");
    assert_eq!(
        source_lines, expected_source_lines,
        "every wrapped source segment is emitted"
    );
    assert!(
        source_lines > 3_000_000,
        "the near-limit tab line wraps into millions of lines"
    );
    assert_eq!(
        source_bytes,
        total_cells.saturating_add(2 * (source_lines - 1)),
        "every prefix byte, expanded space, and continuation indent is retained"
    );
    assert!(!output.contains('\t'), "tabs are expanded before wrapping");
    assert!(
        retained <= output.len().saturating_mul(2),
        concat!(
            "retained document storage is proportional to the output: ",
            "{} bytes for {} output bytes"
        ),
        retained,
        output.len()
    );
}
