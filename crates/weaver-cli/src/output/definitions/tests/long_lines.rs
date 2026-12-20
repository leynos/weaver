//! Near-limit source-line tests for compact and bounded rendering.
//!
//! A single-line source file near the read cap must not require per-character
//! metadata to render: a narrow decorated view clips around the caret, while
//! plain output still prints the complete safe line.

use unicode_width::UnicodeWidthStr;

use super::helpers::{RecordingSources, definition, policy, render_with};

/// Builds a single-line source file one byte below the read cap, plus newline.
fn near_limit_source() -> String {
    let length = usize::try_from(crate::output::source::MAX_SOURCE_BYTES)
        .expect("the source cap fits in usize")
        .saturating_sub(1);
    let mut source = "x".repeat(length);
    source.push('\n');
    source
}

/// A narrow decorated view clips a near-limit line around the caret.
#[test]
fn near_limit_line_is_windowed_with_the_caret_in_view() {
    let source = near_limit_source();
    let line_length = source.len().saturating_sub(1);
    let column = u32::try_from(
        line_length
            .checked_div(2)
            .expect("a near-limit length is non-zero"),
    )
    .expect("the column fits in u32");
    let sources = RecordingSources::new(&[("/work/long.rs", Ok(source.as_str()))]);

    let output = render_with(
        &[definition("file:///work/long.rs", 1, column)],
        policy(false, true, Some(30)),
        &sources,
    );

    for line in output.lines() {
        assert!(
            UnicodeWidthStr::width(line) <= 30,
            "line exceeds 30 columns: {line:?}"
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
