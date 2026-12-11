//! Loader adapter binding the published provider migration guide.
//!
//! The `act refactor` tests load invocations from the shipped guide so the
//! documented migration path is exercised as written. This adapter owns the
//! guide location and the small amount of command-line parsing the tests need;
//! the general fence parser lives in `weaver-docs-gate`.

use weaver_docs_gate::{TestedExample, load_tested_examples};

/// The published migration guide under test.
const PROVIDER_MIGRATION_GUIDE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../docs/weaver-act-refactor-provider-migration-guide.md"
));

/// Returns the example with `identifier` from the published guide.
///
/// # Errors
///
/// Returns a description when the guide fails to parse or does not contain the
/// requested identifier.
pub(crate) fn guide_example(identifier: &str) -> Result<TestedExample, String> {
    let examples = load_tested_examples(PROVIDER_MIGRATION_GUIDE)
        .map_err(|error| format!("load provider migration guide: {error}"))?;
    examples
        .into_iter()
        .find(|example| example.identifier() == identifier)
        .ok_or_else(|| format!("provider migration guide has no example '{identifier}'"))
}

/// Splits a documented invocation into daemon request arguments.
///
/// The documented command begins with the CLI prefix `weaver act refactor`.
/// The daemon receives only the flags that follow it, because its request
/// envelope already carries the domain and operation, so the returned vector
/// excludes the prefix and can be passed straight to [`command_request`].
///
/// # Errors
///
/// Returns a description when the body is empty, does not start with
/// `weaver act refactor`, or carries no flags after the prefix.
///
/// [`command_request`]: super::builders::command_request
pub(crate) fn example_arguments(example: &TestedExample) -> Result<Vec<String>, String> {
    let mut tokens = example.body().split_whitespace();
    for expected in ["weaver", "act", "refactor"] {
        match tokens.next() {
            Some(token) if token == expected => {}
            Some(other) => {
                return Err(format!(
                    concat!(
                        "documented example must start with 'weaver act refactor', got ",
                        "'{other}' where '{expected}' was expected"
                    ),
                    other = other,
                    expected = expected
                ));
            }
            None => {
                return Err(format!(
                    "documented example is missing the '{expected}' token"
                ));
            }
        }
    }
    let arguments: Vec<String> = tokens.map(str::to_owned).collect();
    if arguments.is_empty() {
        return Err(String::from(
            "documented example has no flags after 'weaver act refactor'",
        ));
    }
    Ok(arguments)
}

/// Returns the value following `flag` in a parsed argument list.
pub(crate) fn argument_value<'a>(arguments: &'a [String], flag: &str) -> Option<&'a str> {
    arguments.windows(2).find_map(|pair| {
        let current = pair.first()?;
        let value = pair.get(1)?;
        (current == flag).then_some(value.as_str())
    })
}

#[cfg(test)]
mod tests {
    //! Unit tests for the guide adapter.

    use super::{argument_value, example_arguments, guide_example};

    #[test]
    fn guide_exposes_the_documented_examples() {
        for identifier in [
            "provider-migration-python-before",
            "provider-migration-python-after",
            "provider-migration-rust-before",
            "provider-migration-rust-after",
            "provider-migration-offset-warning",
        ] {
            let example = guide_example(identifier).expect("example should exist");
            assert_eq!(example.identifier(), identifier);
        }
    }

    #[test]
    fn command_examples_parse_without_the_cli_prefix() {
        let example =
            guide_example("provider-migration-python-after").expect("example should exist");
        let arguments = example_arguments(&example).expect("example should parse");

        assert_eq!(argument_value(&arguments, "--provider"), Some("rope"));
        assert_eq!(argument_value(&arguments, "--refactoring"), Some("rename"));
        assert_eq!(argument_value(&arguments, "--file"), Some("src/main.py"));
    }

    #[test]
    fn warning_example_quotes_the_daemon_warning() {
        let example = guide_example("provider-migration-offset-warning").expect("example exists");

        assert_eq!(example.language(), "text");
        assert_eq!(
            example.body(),
            "Warning: 'offset=' is deprecated; use '--position LINE:COL' instead."
        );
    }
}
