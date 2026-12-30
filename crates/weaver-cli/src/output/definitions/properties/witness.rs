//! Witness cases and faulty doubles for the renderer property checkers.
//!
//! The witness tests prove that each hostile class the generators emit is
//! actually exercised and handled. The faulty-double tests feed deliberately
//! broken renderings to the same checkers and require rejection, so a checker
//! that silently accepts everything fails here.

use super::{
    checkers::{
        ContextBlock,
        Expected,
        ExpectedEntry,
        check_caret_line,
        check_conserve,
        check_context,
        check_erase,
        check_safe,
        check_select,
        check_width,
        display_width,
        expected_caret_cell,
        strip_sgr,
    },
    fixtures::{SingleCase, decorated, plain, render_one, styled_decorated},
};
use crate::output::text::neutralize;

/// One hostile-text witness class.
struct Witness {
    /// The class name, used in failure messages.
    name: &'static str,
    /// The raw source line.
    source: &'static str,
    /// The target column.
    column: u32,
    /// A fragment that must appear in the rendered output.
    fragment: &'static str,
    /// The pinned caret cell, when the arithmetic matters.
    pinned_caret: Option<usize>,
}

/// Every hostile class from the `ExecPlan`'s generators.
const WITNESSES: [Witness; 8] = [
    Witness {
        name: "escape",
        source: "a\u{1b}[31mb",
        column: 3,
        fragment: "a<U+001B>[31mb",
        pinned_caret: None,
    },
    Witness {
        name: "c1",
        source: "a\u{9b}mb",
        column: 3,
        fragment: "a<U+009B>mb",
        pinned_caret: None,
    },
    Witness {
        name: "bidi",
        source: "a\u{202e}b",
        column: 2,
        fragment: "a<U+202E>b",
        pinned_caret: None,
    },
    Witness {
        name: "tag",
        source: "a\u{e0020}b",
        column: 2,
        fragment: "a<U+E0020>b",
        pinned_caret: None,
    },
    Witness {
        name: "tab",
        source: "\tfn",
        column: 2,
        fragment: "    fn",
        pinned_caret: Some(4),
    },
    Witness {
        name: "wide",
        source: "界x",
        column: 2,
        fragment: "界x",
        pinned_caret: Some(2),
    },
    Witness {
        name: "combining",
        source: "e\u{301}x",
        column: 2,
        fragment: "e\u{301}x",
        pinned_caret: Some(1),
    },
    Witness {
        name: "astral",
        source: "😀x",
        column: 2,
        fragment: "😀x",
        pinned_caret: Some(0),
    },
];

/// Returns the content cell of the caret in `output`.
fn caret_cell(output: &str, gutter: usize) -> usize {
    let line = output
        .lines()
        .find(|line| line.contains('^'))
        .expect("caret line");
    let before = line.split('^').next().unwrap_or_default();
    display_width(before)
        .checked_sub(gutter)
        .expect("caret line includes the gutter")
}

#[test]
fn witness_classes_are_all_rendered_safely() {
    for witness in &WITNESSES {
        let source = format!("{}\n", witness.source);
        let single = SingleCase::new("/work/witness.rs", Some(&source), 1, witness.column);
        let output = render_one(single, decorated(None, true));
        check_safe(&output, false).expect(witness.name);
        assert!(
            output.contains(witness.fragment),
            "{}: missing {:?} in {output:?}",
            witness.name,
            witness.fragment
        );
        let expected = expected_caret_cell(&neutralize(witness.source), witness.column);
        if let Some(pinned) = witness.pinned_caret {
            assert_eq!(expected, pinned, "{}: pinned caret", witness.name);
        }
        assert_eq!(caret_cell(&output, 4), expected, "{}: caret", witness.name);
    }
}

#[test]
fn witness_unavailable_sources_get_notes() {
    let single = SingleCase::new("/work/empty.rs", Some(""), 1, 1);
    let empty = render_one(single, decorated(None, true));
    assert!(
        empty.contains("note: the source file is empty"),
        "{empty:?}"
    );

    let short_case = SingleCase::new("/work/short.rs", Some("one\n"), 5, 1);
    let short = render_one(short_case, decorated(None, true));
    assert!(
        short.contains("note: the target line is outside the file"),
        "{short:?}"
    );

    let missing_case = SingleCase::new("/work/missing.rs", None, 1, 1);
    let missing = render_one(missing_case, decorated(None, true));
    assert!(
        missing.contains("note: the source file could not be read"),
        "{missing:?}"
    );
}

#[test]
fn witness_long_path_wraps_and_is_conserved() {
    let path = format!("/work/{}/file.rs", "segment/".repeat(12));
    let single = SingleCase::new(&path, Some("fn main() {}\n"), 1, 1);
    let output = render_one(single, decorated(Some(20), true));
    check_width(&output, Some(20)).expect("long path fits 20 columns");
    let expected = Expected {
        plain: false,
        width: Some(20),
        entries: vec![ExpectedEntry {
            display: path,
            line: 1,
            column: 1,
        }],
    };
    check_select(&output, &expected).expect("table does not fit");
    check_conserve(&output, &expected).expect("value is recoverable");
}

#[test]
fn faulty_double_with_colour_in_text_is_rejected() {
    let single = SingleCase::new("/work/a.rs", Some("one\n"), 1, 1);
    let real = render_one(single, decorated(None, true));
    check_safe(&real, false).expect("real output is safe");
    check_erase(&real, &real).expect("real output is erase invariant");
    let faulty = format!("\u{1b}[31m{real}\u{1b}[0m");
    assert_eq!(strip_sgr(&faulty), real);
    assert!(
        check_safe(&faulty, false).is_err(),
        "colour in unstyled output must be rejected"
    );
    assert!(
        check_safe(&faulty, true).is_err(),
        "an undeclared colour sequence must be rejected even when styled"
    );
    assert!(
        check_erase(format!("{real}x"), &real).is_err(),
        "visible text added by styling must be rejected"
    );
}

#[test]
fn styled_output_uses_only_table_4_and_erases_to_the_unstyled_render() {
    let single = SingleCase::new("/work/a.rs", Some("one\n"), 1, 1);
    let unstyled = render_one(single, decorated(Some(100), true));
    let styled = render_one(single, styled_decorated(Some(100), true));
    assert_ne!(styled, unstyled, "the styled render must carry sequences");
    check_safe(&unstyled, false).expect("unstyled output has no escape");
    check_safe(&styled, true).expect("styled output uses only Table 4");
    check_erase(&styled, &unstyled).expect("erasing SGR recovers the unstyled render");

    let faulty = format!("{styled}\u{1b}[2J");
    assert!(
        check_safe(&faulty, true).is_err(),
        "a non-SGR escape must be rejected even when styled"
    );
    let leaked = format!("{unstyled}\u{1b}[1m");
    assert!(
        check_safe(&leaked, false).is_err(),
        "an escape in unstyled output must be rejected"
    );
}

#[test]
fn faulty_double_with_missing_heading_is_rejected() {
    let single = SingleCase::new("/work/a.rs", Some("one\n"), 1, 1);
    let output = render_one(single, decorated(Some(100), false));
    let expected = Expected {
        plain: false,
        width: Some(100),
        entries: vec![ExpectedEntry {
            display: String::from("/work/a.rs"),
            line: 1,
            column: 1,
        }],
    };
    check_select(&output, &expected).expect("real table is selected");
    let faulty = output
        .lines()
        .filter(|line| !(line.contains("No.") && line.contains("File") && line.contains("Column")))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        check_select(&faulty, &expected).is_err(),
        "a table without its heading row must be rejected"
    );
}

#[test]
fn faulty_double_with_byte_based_caret_is_rejected() {
    let single = SingleCase::new("/work/a.rs", Some("😀x\n"), 1, 2);
    let output = render_one(single, decorated(None, true));
    let caret_line = output
        .lines()
        .find(|line| line.contains('^'))
        .expect("caret line");
    check_caret_line(caret_line, 4, 0).expect("real caret is in the emoji cell");
    let faulty_line = caret_line.replacen('^', " ^", 1);
    assert!(
        check_caret_line(&faulty_line, 4, 0).is_err(),
        "a byte-based caret must be rejected"
    );
}

#[test]
fn faulty_double_with_dropped_continuation_is_rejected() {
    let path = format!("/work/{}/file.rs", "segment/".repeat(12));
    let single = SingleCase::new(&path, Some("fn main() {}\n"), 1, 1);
    let output = render_one(single, plain(Some(20)));
    let expected = Expected {
        plain: true,
        width: Some(20),
        entries: vec![ExpectedEntry {
            display: path,
            line: 1,
            column: 1,
        }],
    };
    check_conserve(&output, &expected).expect("real continuation is indented");
    let faulty = output
        .lines()
        .map(|line| line.strip_prefix("  ").unwrap_or(line))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        check_conserve(&faulty, &expected).is_err(),
        "a dropped continuation indent must be rejected"
    );
}

#[test]
fn faulty_double_with_exchanged_locations_is_rejected() {
    let expected = Expected {
        plain: true,
        width: None,
        entries: vec![
            ExpectedEntry {
                display: String::from("/a"),
                line: 7,
                column: 11,
            },
            ExpectedEntry {
                display: String::from("/b"),
                line: 13,
                column: 17,
            },
        ],
    };
    let exchanged = concat!(
        "Definition 1 of 2\n",
        "File: /a\n",
        "Line: 13\n",
        "Column: 17\n",
        "Definition 2 of 2\n",
        "File: /b\n",
        "Line: 7\n",
        "Column: 11\n",
    );
    assert!(
        check_conserve(exchanged, &expected).is_err(),
        "exchanging two definitions' locations must be rejected"
    );

    let faithful = concat!(
        "Definition 1 of 2\n",
        "File: /a\n",
        "Line: 7\n",
        "Column: 11\n",
        "Definition 2 of 2\n",
        "File: /b\n",
        "Line: 13\n",
        "Column: 17\n",
    );
    check_conserve(faithful, &expected).expect("faithful locations are accepted");
}

#[test]
fn faulty_double_with_missing_block_marker_is_rejected() {
    let blocks = vec![
        ContextBlock {
            target: 1,
            lines: vec![String::from("Source line 1 (definition): alpha")],
        },
        ContextBlock {
            target: 3,
            lines: vec![String::from("Source line 3 (definition): beta")],
        },
    ];
    let missing_marker = "Source line 1 (definition): alpha\nSource line 3: beta\n";
    assert!(
        check_context(missing_marker, &blocks, 0).is_err(),
        "a later block without its target marker must be rejected"
    );
    let complete = concat!(
        "Source line 1 (definition): alpha\n",
        "Source line 3 (definition): beta\n",
    );
    check_context(complete, &blocks, 0).expect("marked blocks are accepted");
}
