//! Unit tests for the tested-example loader.

use proptest::prelude::*;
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
#[case::container_fence(
    concat!(
        "<!-- tested-example: quoted -->\n",
        "> ```sh\n",
        "> weaver --version\n",
        "> ```\n",
    ),
    TestedExampleError::ContainerFence { line: 2 }
)]
#[case::unmarked_container_fence(
    "> ```sh\n> weaver --version\n> ```\n",
    TestedExampleError::ContainerFence { line: 1 }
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

proptest! {
    #[test]
    fn a_closer_closes_a_fence_only_when_it_is_long_enough(
        character in prop::sample::select(vec!['`', '~']),
        opener_len in 3usize..=12,
        closer_len in 0usize..=15,
    ) {
        let opener: String = std::iter::repeat_n(character, opener_len).collect();
        let closer: String = std::iter::repeat_n(character, closer_len).collect();
        let document =
            format!("<!-- tested-example: sample -->\n{opener}text\nbody\n{closer}\n");

        let result = load_tested_examples(&document);

        if closer_len >= opener_len {
            let examples = result.expect("document should parse");
            prop_assert_eq!(examples.len(), 1);
            prop_assert_eq!(examples.first().expect("example").body(), "body");
        } else {
            prop_assert_eq!(
                result,
                Err(TestedExampleError::UnterminatedFence { line: 2 })
            );
        }
    }

    #[test]
    fn a_closer_with_a_different_character_does_not_close(
        opener_char in prop::sample::select(vec!['`', '~']),
        closer_char in prop::sample::select(vec!['`', '~']),
        length in 3usize..=12,
    ) {
        prop_assume!(opener_char != closer_char);
        let opener: String = std::iter::repeat_n(opener_char, length).collect();
        let closer: String = std::iter::repeat_n(closer_char, length).collect();
        let document =
            format!("<!-- tested-example: sample -->\n{opener}text\nbody\n{closer}\n");

        prop_assert_eq!(
            load_tested_examples(&document),
            Err(TestedExampleError::UnterminatedFence { line: 2 })
        );
    }

    #[test]
    fn a_closer_indented_by_more_than_three_spaces_does_not_close(
        indentation in 0usize..=6,
    ) {
        let closer = format!("{}```", " ".repeat(indentation));
        let document =
            format!("<!-- tested-example: sample -->\n```text\nbody\n{closer}\n");

        let result = load_tested_examples(&document);

        if indentation <= 3 {
            let examples = result.expect("document should parse");
            prop_assert_eq!(examples.first().expect("example").body(), "body");
        } else {
            prop_assert_eq!(
                result,
                Err(TestedExampleError::UnterminatedFence { line: 2 })
            );
        }
    }

    #[test]
    fn duplicate_identifiers_are_rejected(
        identifier in "[a-z][a-z0-9-]{0,10}",
    ) {
        let document = format!(
            "<!-- tested-example: {identifier} -->\n```text\nfirst\n```\n\n\
             <!-- tested-example: {identifier} -->\n```text\nsecond\n```\n"
        );

        prop_assert_eq!(
            load_tested_examples(&document),
            Err(TestedExampleError::DuplicateIdentifier {
                identifier,
                line: 6,
            })
        );
    }

    #[test]
    fn a_marker_followed_by_prose_is_rejected(
        identifier in "[a-z][a-z0-9-]{0,10}",
        prose in "[a-z ]{1,20}",
    ) {
        let document = format!("<!-- tested-example: {identifier} -->\n{prose}\n");

        prop_assert_eq!(
            load_tested_examples(&document),
            Err(TestedExampleError::DanglingMarker { line: 1 })
        );
    }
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
