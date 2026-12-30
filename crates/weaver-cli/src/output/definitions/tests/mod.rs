//! Unit tests for the definitions renderer and its source-read contract.

mod helpers;
mod long_lines;

use std::path::PathBuf;

use unicode_width::UnicodeWidthStr;

use self::helpers::{RecordingSources, definition, first_definition};
pub(in crate::output::definitions) use self::helpers::{
    plan_definitions,
    plan_sources,
    policy,
    render_with,
};

#[test]
fn plain_layout_matches_the_plan_example() {
    let output = render_with(
        &plan_definitions(),
        policy(true, false, None),
        &plan_sources(),
    );
    let expected = concat!(
        "2 definitions\n",
        "\n",
        "Definition 1 of 2\n",
        "File: /work/src/settings/config.rs\n",
        "Line: 42\n",
        "Column: 8\n",
        "Source line 40: /// Loads settings.\n",
        "Source line 41: #[must_use]\n",
        "Source line 42 (definition): pub fn load() -> Settings {\n",
        "Source line 43:     Settings::default()\n",
        "Source line 44: }\n",
        "\n",
        "Definition 2 of 2\n",
        "File: /work/src/settings/legacy.rs\n",
        "Line: 7\n",
        "Column: 5\n",
        "Source line 5: fn legacy() {\n",
        "Source line 6:     call();\n",
        "Source line 7 (definition):     result\n",
        "Source line 8: }\n",
        "Source line 9: // 9\n",
    );
    assert_eq!(output, expected);
}

#[test]
fn wide_decorated_layout_matches_the_plan_example() {
    let output = render_with(
        &plan_definitions(),
        policy(false, true, Some(100)),
        &plan_sources(),
    );
    let expected = concat!(
        "2 definitions\n",
        "\n",
        "No.  File                          Line  Column\n",
        "───  ────────────────────────────  ────  ──────\n",
        "  1  /work/src/settings/config.rs    42       8\n",
        "  2  /work/src/settings/legacy.rs     7       5\n",
        "\n",
        "/work/src/settings/config.rs\n",
        "  ╭─▶ 42:8\n",
        "   │\n",
        "40 │ /// Loads settings.\n",
        "41 │ #[must_use]\n",
        "42 │ pub fn load() -> Settings {\n",
        "   │        ^ definition\n",
        "43 │     Settings::default()\n",
        "44 │ }\n",
        "\n",
        "/work/src/settings/legacy.rs\n",
        " ╭─▶ 7:5\n",
        "  │\n",
        "5 │ fn legacy() {\n",
        "6 │     call();\n",
        "7 │     result\n",
        "  │     ^ definition\n",
        "8 │ }\n",
        "9 │ // 9\n",
    );
    assert_eq!(output, expected);
}

#[test]
fn narrow_layout_uses_labelled_blocks_and_fits_the_width() {
    let output = render_with(
        &plan_definitions(),
        policy(false, true, Some(24)),
        &plan_sources(),
    );
    let summary = concat!(
        "Definition 1 of 2\n",
        "File: /work/src/settings\n",
        "  /config.rs\n",
        "Line: 42\n",
        "Column: 8\n",
    );
    assert!(output.contains(summary), "narrow summary missing: {output}");
    assert!(
        !output.contains("No.  File"),
        "the table must not be emitted when it does not fit"
    );
    for line in output.lines() {
        assert!(
            UnicodeWidthStr::width(line) <= 24,
            "line exceeds 24 columns ({line:?}): {output}"
        );
    }
}

#[test]
fn every_width_and_glyph_set_stays_within_the_bound() {
    for width in [20u16, 24, 60, 100] {
        for unicode in [false, true] {
            let output = render_with(
                &plan_definitions(),
                policy(false, unicode, Some(width)),
                &plan_sources(),
            );
            for line in output.lines() {
                assert!(
                    UnicodeWidthStr::width(line) <= usize::from(width),
                    "width={width} unicode={unicode}: {line:?}"
                );
            }
        }
        let plain = render_with(
            &plan_definitions(),
            policy(true, false, Some(width)),
            &plan_sources(),
        );
        for line in plain.lines() {
            assert!(
                UnicodeWidthStr::width(line) <= usize::from(width),
                "plain width={width}: {line:?}"
            );
        }
    }
}

#[test]
fn plain_mode_without_a_width_never_wraps_a_path() {
    let sources = RecordingSources::new(&[(
        "/work/src/settings/a-very-long-file-name-that-would-wrap-in-a-terminal.rs",
        Ok("fn main() {}\n"),
    )]);
    let definitions = [definition(
        "file:///work/src/settings/a-very-long-file-name-that-would-wrap-in-a-terminal.rs",
        1,
        1,
    )];
    let output = render_with(&definitions, policy(true, false, None), &sources);
    assert!(
        output.contains(
            "File: /work/src/settings/a-very-long-file-name-that-would-wrap-in-a-terminal.rs\n"
        ),
        "plain output is unbounded by default: {output}"
    );
}

#[test]
fn a_value_moves_to_the_next_line_when_the_label_leaves_too_few_cells() {
    let output = render_with(
        &first_definition(),
        policy(true, false, Some(12)),
        &plan_sources(),
    );
    let lines: Vec<&str> = output.lines().collect();
    let file_index = lines
        .iter()
        .position(|line| *line == "File:")
        .expect("label on its own line");
    let value_line = lines.get(file_index + 1).copied().unwrap_or_default();
    assert!(
        value_line.starts_with("  /work/"),
        "value starts indented on the next line: {value_line:?}"
    );
}

#[test]
fn table_is_selected_exactly_when_it_fits() {
    let fits = render_with(
        &first_definition(),
        policy(false, false, Some(47)),
        &plan_sources(),
    );
    assert!(fits.contains("No.  File"), "47 columns fits the table");

    let does_not_fit = render_with(
        &first_definition(),
        policy(false, false, Some(46)),
        &plan_sources(),
    );
    assert!(
        !does_not_fit.contains("No.  File"),
        "46 columns falls back to labelled blocks"
    );
    assert!(does_not_fit.contains("Definition 1 of 1"));
}

#[test]
fn an_unbounded_decorated_render_always_uses_the_table() {
    let output = render_with(
        &plan_definitions(),
        policy(false, false, None),
        &plan_sources(),
    );
    assert!(output.contains("No.  File"));
    assert!(
        output.contains("--> 42:8"),
        "ASCII fallback header: {output}"
    );
}

#[test]
fn an_empty_payload_reports_none_found() {
    let output = render_with(&[], policy(false, true, Some(100)), &plan_sources());
    assert_eq!(output, "No definitions found.\n");
}

#[test]
fn a_missing_source_renders_a_note_in_both_layouts() {
    let definitions = [definition("file:///work/missing.rs", 3, 1)];
    let sources = RecordingSources::new(&[]);
    for (plain, unicode) in [(true, false), (false, true)] {
        let output = render_with(&definitions, policy(plain, unicode, Some(80)), &sources);
        assert!(
            output.contains("note: the source file could not be read"),
            "plain={plain} unicode={unicode}: {output}"
        );
        assert!(output.contains("/work/missing.rs"));
    }
}

#[test]
fn an_unresolved_uri_is_shown_with_its_reason() {
    let definitions = [definition("untitled:some/file", 1, 1)];
    let sources = RecordingSources::new(&[]);
    let output = render_with(&definitions, policy(true, false, None), &sources);
    assert!(output.contains("untitled:some/file"));
    assert!(output.contains("note: unsupported URI scheme"), "{output}");
}

#[test]
fn an_empty_source_and_an_out_of_range_line_each_get_a_note() {
    let sources = RecordingSources::new(&[("/work/empty.rs", Ok(""))]);
    let empty = render_with(
        &[definition("file:///work/empty.rs", 1, 1)],
        policy(true, false, None),
        &sources,
    );
    assert!(empty.contains("note: the source file is empty"), "{empty}");

    let small_sources = RecordingSources::new(&[("/work/small.rs", Ok("one\n"))]);
    let out_of_range = render_with(
        &[definition("file:///work/small.rs", 5, 1)],
        policy(true, false, None),
        &small_sources,
    );
    assert!(
        out_of_range.contains("note: the target line is outside the file"),
        "{out_of_range}"
    );
}

#[test]
fn each_distinct_path_is_read_at_most_once() {
    let mut definitions = Vec::new();
    for _ in 0..1_000 {
        definitions.push(definition("file:///work/src/settings/legacy.rs", 7, 5));
    }
    let sources = plan_sources();
    let _ = render_with(&definitions, policy(true, false, None), &sources);
    assert_eq!(
        sources.reads(),
        vec![PathBuf::from("/work/src/settings/legacy.rs")],
        "one read serves every definition naming the same path"
    );
}

#[test]
fn grouping_uses_the_raw_uri_and_keeps_first_seen_order() {
    let sources = RecordingSources::new(&[
        ("/work/a.rs", Ok("a\nb\nc\n")),
        ("/work/b.rs", Ok("a\nb\nc\n")),
    ]);
    let definitions = [
        definition("file:///work/a.rs", 1, 1),
        definition("file:///work/b.rs", 2, 1),
        definition("file:///work/a.rs", 3, 1),
    ];
    let output = render_with(&definitions, policy(false, true, None), &sources);
    let headers: Vec<&str> = output
        .lines()
        .filter(|line| *line == "/work/a.rs" || *line == "/work/b.rs")
        .collect();
    assert_eq!(headers, vec!["/work/a.rs", "/work/b.rs"]);
    let a_second = output
        .find("3:1")
        .expect("third definition appears in its group");
    let b_first = output
        .find("2:1")
        .expect("second definition appears in its group");
    assert!(a_second < b_first, "a.rs group precedes b.rs: {output}");
}

#[test]
fn a_tab_and_an_astral_scalar_place_the_caret_by_cell() {
    let tab_sources = RecordingSources::new(&[("/work/tab.rs", Ok("\tfn main() {}\n"))]);
    let tab_output = render_with(
        &[definition("file:///work/tab.rs", 1, 2)],
        policy(false, true, None),
        &tab_sources,
    );
    let tab_caret = caret_column(&tab_output);
    assert_eq!(tab_caret, 8, "prefix 4 + expanded tab 4: {tab_output}");

    let astral_sources = RecordingSources::new(&[("/work/astral.rs", Ok("😀x\n"))]);
    let astral_output = render_with(
        &[definition("file:///work/astral.rs", 1, 2)],
        policy(false, true, None),
        &astral_sources,
    );
    assert_eq!(
        caret_column(&astral_output),
        4,
        "column 2 is inside the first piece: {astral_output}"
    );
}

/// Returns the display column of the first `^` in `output`.
fn caret_column(output: &str) -> usize {
    let line = output
        .lines()
        .find(|line| line.contains('^'))
        .expect("a caret line");
    let byte = line.find('^').expect("caret byte");
    let prefix = line.get(..byte).unwrap_or_default();
    UnicodeWidthStr::width(prefix)
}

#[test]
fn a_long_target_line_is_windowed_with_clip_markers() {
    let source = "x".repeat(80) + "\n";
    let sources = RecordingSources::new(&[("/work/long.rs", Ok(source.as_str()))]);
    let output = render_with(
        &[definition("file:///work/long.rs", 1, 40)],
        policy(false, true, Some(30)),
        &sources,
    );
    let target = output
        .lines()
        .find(|line| line.starts_with("1 │ "))
        .expect("target line");
    assert!(target.contains('‹'), "left clip marker: {target:?}");
    assert!(target.contains('›'), "right clip marker: {target:?}");
    for line in output.lines() {
        assert!(
            UnicodeWidthStr::width(line) <= 30,
            "line exceeds width: {line:?}"
        );
    }
    let caret_line = output
        .lines()
        .find(|line| line.contains('^'))
        .expect("caret line");
    assert!(UnicodeWidthStr::width(caret_line) <= 30);
}

#[test]
fn a_caret_label_that_does_not_fit_moves_to_its_own_line() {
    let sources = RecordingSources::new(&[("/work/a.rs", Ok("abcdefghij\n"))]);
    let output = render_with(
        &[definition("file:///work/a.rs", 1, 10)],
        policy(false, true, Some(20)),
        &sources,
    );
    let caret_line = output
        .lines()
        .find(|line| line.contains('^'))
        .expect("caret line");
    assert!(
        !caret_line.contains("definition"),
        "the label moved off the caret line: {caret_line:?}"
    );
    assert!(
        output
            .lines()
            .any(|line| line.ends_with("definition") && line.contains('\u{2502}')),
        "the label appears on its own gutter-prefixed line: {output}"
    );
}
