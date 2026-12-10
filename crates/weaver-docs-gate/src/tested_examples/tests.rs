//! Unit tests for the tested-example loader.

use rstest::rstest;

use super::{TestedExampleError, load_tested_examples};

#[test]
fn loads_marked_examples_in_document_order() {
    let document = concat!(
        "# Guide\n",
        "\n",
        "<!-- tested-example: first -->\n",
        "```sh\n",
        "weaver --version\n",
        "```\n",
        "\n",
        "Some prose between examples.\n",
        "\n",
        "<!-- tested-example: second -->\n",
        "```text\n",
        "line one\n",
        "line two\n",
        "```\n",
    );

    let examples = load_tested_examples(document).expect("document should parse");

    assert_eq!(examples.len(), 2);
    let first = examples.first().expect("first example");
    assert_eq!(first.identifier(), "first");
    assert_eq!(first.language(), "sh");
    assert_eq!(first.body(), "weaver --version");
    let second = examples.get(1).expect("second example");
    assert_eq!(second.identifier(), "second");
    assert_eq!(second.language(), "text");
    assert_eq!(second.body(), "line one\nline two");
}

#[rstest]
#[case::unmarked_fence(
    "```sh\nweaver --version\n```\n",
    TestedExampleError::UnmarkedFence { line: 1 }
)]
#[case::unmarked_tilde_fence(
    "~~~sh\nweaver --version\n~~~\n",
    TestedExampleError::UnmarkedFence { line: 1 }
)]
#[case::unterminated_fence(
    concat!("<!-- tested-example: broken -->\n", "```sh\n", "weaver --version\n"),
    TestedExampleError::UnterminatedFence { line: 2 }
)]
#[case::missing_language(
    concat!("<!-- tested-example: broken -->\n", "```\n", "body\n", "```\n"),
    TestedExampleError::MissingLanguage { line: 2 }
)]
#[case::empty_identifier(
    concat!("<!-- tested-example: -->\n", "```text\n", "body\n", "```\n"),
    TestedExampleError::MissingIdentifier { line: 1 }
)]
#[case::malformed_marker(
    concat!("<!-- tested-example: broken\n", "```text\n", "body\n", "```\n"),
    TestedExampleError::MalformedMarker { line: 1 }
)]
#[case::dangling_marker(
    concat!("<!-- tested-example: broken -->\n", "ordinary prose\n"),
    TestedExampleError::DanglingMarker { line: 1 }
)]
#[case::duplicate_identifier(
    concat!(
        "<!-- tested-example: repeated -->\n",
        "```text\n",
        "first\n",
        "```\n",
        "\n",
        "<!-- tested-example: repeated -->\n",
        "```text\n",
        "second\n",
        "```\n",
    ),
    TestedExampleError::DuplicateIdentifier {
        identifier: String::from("repeated"),
        line: 6,
    }
)]
fn rejects_malformed_documents(#[case] document: &str, #[case] expected: TestedExampleError) {
    let error = load_tested_examples(document).expect_err("malformed document should fail");

    assert_eq!(error, expected);
}

#[rstest]
#[case::tilde_fence(
    concat!(
        "<!-- tested-example: tilde -->\n",
        "~~~sh\n",
        "weaver --version\n",
        "~~~\n",
    ),
    "sh",
    "weaver --version"
)]
#[case::short_run_does_not_close(
    concat!(
        "<!-- tested-example: long -->\n",
        "````text\n",
        "```\n",
        "still body\n",
        "````\n",
    ),
    "text",
    "```\nstill body"
)]
#[case::indented_closer_does_not_close(
    concat!(
        "<!-- tested-example: indented -->\n",
        "```text\n",
        "body\n",
        "    ```\n",
        "```\n",
    ),
    "text",
    "body\n    ```"
)]
#[case::final_blank_line(
    concat!(
        "<!-- tested-example: blank -->\n",
        "```text\n",
        "output\n",
        "\n",
        "```\n",
    ),
    "text",
    "output\n"
)]
fn loads_edge_case_fences(#[case] document: &str, #[case] language: &str, #[case] body: &str) {
    let examples = load_tested_examples(document).expect("document should parse");
    let example = examples.first().expect("edge-case example");

    assert_eq!(example.language(), language);
    assert_eq!(example.body(), body);
}

#[test]
fn marker_text_inside_a_body_is_not_treated_as_a_marker() {
    let document = concat!(
        "<!-- tested-example: outer -->\n",
        "```text\n",
        "<!-- tested-example: inner -->\n",
        "```\n",
    );

    let examples = load_tested_examples(document).expect("document should parse");

    assert_eq!(examples.len(), 1);
    assert_eq!(
        examples.first().expect("outer example").body(),
        "<!-- tested-example: inner -->"
    );
}
