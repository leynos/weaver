//! Regression tests for the reworked location renderer.
//!
//! Each test names the defect it guards: the escape-byte leak, the tab caret,
//! the grouping split, and the unresolved note, exercised against
//! `output/render`.
//!
//! Each test names the defect it guards: the escape-byte leak, the tab caret,
//! the grouping split, and the unresolved note.

use rstest::rstest;

use super::*;
use crate::output::source::{SourceLocation, SourcePosition, SourceReference};

/// A location pointing at a file fixture.
fn path_location(path: &str, line: u32, column: u32) -> SourceLocation {
    SourceLocation {
        source: SourceReference::Path(path.into()),
        position: SourcePosition::new(Some(line), Some(column)),
        label: String::from("definition"),
    }
}

#[test]
fn renders_basic_context() {
    let location = SourceLocation {
        source: SourceReference::Path("/tmp/example.rs".into()),
        position: SourcePosition::new(Some(2), Some(5)),
        label: String::from("definition"),
    };
    let content = "fn main() {\n    let value = 1;\n    value\n}";
    let mut document = Document::default();
    render_context(
        &mut document,
        &location,
        content,
        TargetPosition { line: 2, column: 5 },
    );
    let output = document.paint(false);

    assert!(output.contains("2 |"));
    assert!(output.contains("^ definition"));
}

#[test]
fn renders_unresolved_location() {
    let location = SourceLocation::unresolved(
        String::from("/missing/file.rs"),
        SourcePosition::new(Some(3), Some(1)),
        String::from("diagnostic"),
        String::from("file not found"),
    );
    let output = render_locations(&[location]);
    assert!(output.contains("note: file not found"));
}

#[test]
fn neutralizes_an_escape_byte_in_a_source_line() {
    let path = write_temp("escape.rs", "let x = \"\u{1b}[31mred\";\n");
    let output = render_locations(&[path_location(path.to_str().unwrap_or_default(), 1, 1)]);

    assert!(
        !output.contains('\u{1b}'),
        "no escape byte may reach the terminal: {output:?}"
    );
    assert!(
        output.contains("<U+001B>[31mred"),
        "the escape is shown as its code point"
    );
}

#[test]
fn neutralizes_an_escape_byte_in_an_unresolved_reason() {
    let location = SourceLocation::unresolved(
        String::from("/missing\u{1b}[2J.rs"),
        SourcePosition::new(Some(1), Some(1)),
        String::from("definition"),
        String::from("reason\u{1b}[2J"),
    );
    let output = render_locations(&[location]);
    assert!(
        !output.contains('\u{1b}'),
        "reason is neutralized: {output:?}"
    );
    assert!(output.contains("<U+001B>[2J"));
}

#[test]
fn a_tab_indented_line_places_the_caret_by_cell_offset() {
    // A tab expands to four cells, so a definition at UTF-16 column 2 sits in
    // cell 4, not cell 1.
    let path = write_temp("tab.rs", "\tfn main() {}\n");
    let output = render_locations(&[path_location(path.to_str().unwrap_or_default(), 1, 2)]);

    let caret_line = output
        .lines()
        .find(|line| line.contains('^'))
        .unwrap_or_default();
    // The rendered line is `<gutter> | <indent><caret>`, so the caret's cell
    // offset is everything between the separator and the caret.
    let caret_column = caret_line.find('^').unwrap_or(0);
    let body_start = caret_line.find("| ").map_or(0, |position| position + 2);
    assert_eq!(
        caret_column - body_start,
        4,
        "the caret sits after the expanded tab: {caret_line:?}"
    );
}

#[test]
fn locations_in_one_file_share_a_group_header() {
    let path = write_temp("grouped.rs", "a\nb\nc\nd\ne\nf\n");
    let name = path.to_str().unwrap_or_default();
    let output = render_locations(&[path_location(name, 2, 1), path_location(name, 5, 1)]);

    assert_eq!(
        output.matches(name).count(),
        1,
        "one header per file: {output}"
    );
    assert!(output.contains("^ definition"));
}

#[rstest]
#[case::caret_at_column_one("abc", 1, 0)]
#[case::caret_inside_the_line("abc", 3, 2)]
#[case::caret_past_the_end("abc", 99, 3)]
#[case::caret_inside_a_surrogate_pair("😀x", 2, 0)]
fn caret_offset_marks_the_requested_cell(
    #[case] text: &str,
    #[case] column: u32,
    #[case] expected: usize,
) {
    let safe = neutralize(text);
    assert_eq!(caret_offset(&safe, column), expected);
}

/// Writes `contents` to a unique temporary directory and returns its path.
///
/// `tempfile::TempDir` serialises directory creation, so two tests running in
/// parallel cannot collide on the same path; an earlier hand-rolled directory
/// keyed only by process id could, and did under the full suite.
fn write_temp(name: &str, contents: &str) -> std::path::PathBuf {
    let directory = tempfile::tempdir().expect("create a render fixture directory");
    let path = directory.path().join(name);
    let parent = cap_std::fs::Dir::open_ambient_dir(directory.path(), cap_std::ambient_authority())
        .expect("open the render fixture directory");
    parent
        .write(name, contents)
        .expect("write the render fixture");
    // The directory must outlive the returned path, so it is leaked for the
    // duration of the test process. The suites are short-lived and the OS
    // reclaims it at exit.
    std::mem::forget(directory);
    path
}
