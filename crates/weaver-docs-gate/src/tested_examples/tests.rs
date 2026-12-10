//! Unit tests for the tested-example loader.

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
    assert_eq!(examples[0].identifier(), "first");
    assert_eq!(examples[0].language(), "sh");
    assert_eq!(examples[0].body(), "weaver --version");
    assert_eq!(examples[1].identifier(), "second");
    assert_eq!(examples[1].language(), "text");
    assert_eq!(examples[1].body(), "line one\nline two");
}

#[test]
fn rejects_an_unmarked_fence() {
    let error = load_tested_examples("```sh\nweaver --version\n```\n")
        .expect_err("unmarked fence should fail");

    assert_eq!(error, TestedExampleError::UnmarkedFence { line: 1 });
}

#[test]
fn rejects_an_unterminated_fence() {
    let document = concat!(
        "<!-- tested-example: broken -->\n",
        "```sh\n",
        "weaver --version\n",
    );

    let error = load_tested_examples(document).expect_err("unterminated fence should fail");

    assert_eq!(error, TestedExampleError::UnterminatedFence { line: 2 });
}

#[test]
fn rejects_a_fence_without_a_language() {
    let document = concat!(
        "<!-- tested-example: broken -->\n",
        "```\n",
        "body\n",
        "```\n"
    );

    let error = load_tested_examples(document).expect_err("missing language should fail");

    assert_eq!(error, TestedExampleError::MissingLanguage { line: 2 });
}

#[test]
fn rejects_an_empty_identifier() {
    let document = concat!("<!-- tested-example: -->\n", "```text\n", "body\n", "```\n");

    let error = load_tested_examples(document).expect_err("empty identifier should fail");

    assert_eq!(error, TestedExampleError::MissingIdentifier { line: 1 });
}

#[test]
fn rejects_a_malformed_marker() {
    let document = concat!(
        "<!-- tested-example: broken\n",
        "```text\n",
        "body\n",
        "```\n"
    );

    let error = load_tested_examples(document).expect_err("malformed marker should fail");

    assert_eq!(error, TestedExampleError::MalformedMarker { line: 1 });
}

#[test]
fn rejects_a_marker_that_is_not_followed_by_a_fence() {
    let document = concat!("<!-- tested-example: broken -->\n", "ordinary prose\n");

    let error = load_tested_examples(document).expect_err("dangling marker should fail");

    assert_eq!(error, TestedExampleError::DanglingMarker { line: 1 });
}

#[test]
fn rejects_a_duplicate_identifier() {
    let document = concat!(
        "<!-- tested-example: repeated -->\n",
        "```text\n",
        "first\n",
        "```\n",
        "\n",
        "<!-- tested-example: repeated -->\n",
        "```text\n",
        "second\n",
        "```\n",
    );

    let error = load_tested_examples(document).expect_err("duplicate identifier should fail");

    assert_eq!(
        error,
        TestedExampleError::DuplicateIdentifier {
            identifier: String::from("repeated"),
            line: 6,
        }
    );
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
    assert_eq!(examples[0].body(), "<!-- tested-example: inner -->");
}
