//! `rstest` table covering `INV-PROBE`.
//!
//! Every rule in the probe has a positive and a negative row, so a rule that
//! was never exercised would fail the count of outcomes rather than pass
//! silently.

use std::collections::HashMap;

use mockable::MockEnv;
use rstest::rstest;

use super::probe::{HostFacts, term_is_dumb};
use crate::terminal::{StandardStream, StreamProbe};

/// Builds a `MockEnv` answering string lookups from `pairs`.
///
/// The probe reads only `string`, so one expectation covers every variable.
fn mock_env(pairs: &[(&str, &str)]) -> MockEnv {
    let map: HashMap<String, String> = pairs
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect();
    let mut env = MockEnv::new();
    env.expect_string()
        .returning(move |key| map.get(key).cloned());
    env
}

/// A descriptor double with fixed per-stream answers.
struct FixedStreams {
    /// `(is_terminal, size)` for input, output, and error.
    answers: [(bool, Option<(u16, u16)>); 3],
}

impl FixedStreams {
    /// Builds answers for the three streams.
    const fn new(
        input: (bool, Option<(u16, u16)>),
        output: (bool, Option<(u16, u16)>),
        error: (bool, Option<(u16, u16)>),
    ) -> Self {
        Self {
            answers: [input, output, error],
        }
    }

    /// Returns the slot for `stream`.
    const fn slot(stream: StandardStream) -> usize {
        match stream {
            StandardStream::Input => 0,
            StandardStream::Output => 1,
            StandardStream::Error => 2,
        }
    }
}

impl StreamProbe for FixedStreams {
    fn is_terminal(&self, stream: StandardStream) -> bool {
        self.answers
            .get(Self::slot(stream))
            .is_some_and(|(is_terminal, _)| *is_terminal)
    }

    fn size(&self, stream: StandardStream) -> Option<(u16, u16)> {
        self.answers
            .get(Self::slot(stream))
            .and_then(|(_, size)| *size)
    }
}

/// Builds streams whose output is a terminal of the given size when `tty`.
const fn output_stream(tty: bool, size: Option<(u16, u16)>) -> FixedStreams {
    FixedStreams::new((false, None), (tty, size), (false, None))
}

/// Builds a UTF-8-capable terminal environment with an optional `COLUMNS`.
fn terminal_env(columns: Option<&str>) -> MockEnv {
    let mut pairs = vec![("TERM", "xterm-256color"), ("LANG", "en_GB.UTF-8")];
    if let Some(value) = columns {
        pairs.push(("COLUMNS", value));
    }
    mock_env(&pairs)
}

#[test]
fn non_interactive_reports_no_terminal_or_size() {
    let facts = HostFacts::non_interactive();
    assert_eq!(
        (
            facts.stdin_is_terminal(),
            facts.stdout_is_terminal(),
            facts.stdout_columns(),
            facts.stdout_rows(),
            facts.columns_from_env(),
        ),
        (false, false, None, None, None),
        "no stream is a terminal and no size is known",
    );
    assert_eq!(
        (
            facts.is_dumb(),
            facts.is_utf8(),
            facts.is_no_color(),
            facts.stderr_is_terminal(),
            facts.stderr_columns(),
            facts.has_pager(),
        ),
        (true, false, false, false, None, false),
        "non-interactive output is dumb, uncoloured, and pagerless",
    );
}

#[test]
fn probe_reads_output_terminal_state_and_size() {
    let environment = terminal_env(None);
    let streams = output_stream(true, Some((100, 30)));
    let facts = HostFacts::probe(&environment, &streams);
    assert_eq!(
        (
            facts.stdout_is_terminal(),
            facts.stdout_columns(),
            facts.stdout_rows(),
        ),
        (true, Some(100), Some(30)),
        "output terminal state and size are read",
    );
    assert_eq!(
        (facts.is_dumb(), facts.is_utf8()),
        (false, true),
        "a capable UTF-8 terminal is reported as non-dumb",
    );
}

#[rstest]
#[case::absent(None, true)]
#[case::empty(Some(""), true)]
#[case::dumb(Some("dumb"), true)]
#[case::dumb_case_insensitive(Some("DUMB"), true)]
#[case::xterm(Some("xterm"), false)]
#[case::vt100(Some("vt100"), false)]
fn term_rule(#[case] term: Option<&str>, #[case] expected: bool) {
    assert_eq!(term_is_dumb(term), expected);
}

#[rstest]
#[case::absent(&[], false)]
#[case::lang_utf8(&[("LANG", "en_GB.UTF-8")], true)]
#[case::lang_utf8_compact(&[("LANG", "en_US.utf8")], true)]
#[case::lang_ascii(&[("LANG", "C")], false)]
#[case::lc_all_wins_over_lang(&[("LC_ALL", "C"), ("LANG", "en_GB.UTF-8")], false)]
#[case::empty_lc_all_falls_through(&[("LC_ALL", ""), ("LANG", "en_GB.UTF-8")], true)]
#[case::lc_ctype_beats_lang(&[("LC_CTYPE", "C"), ("LANG", "en_GB.UTF-8")], false)]
#[case::empty_everything(&[("LC_ALL", ""), ("LC_CTYPE", ""), ("LANG", "")], false)]
fn locale_rule(#[case] variables: &[(&str, &str)], #[case] expected: bool) {
    let environment = mock_env(variables);
    let streams = output_stream(true, Some((80, 24)));
    let facts = HostFacts::probe(&environment, &streams);
    assert_eq!(facts.is_utf8(), expected);
}

#[rstest]
#[case::absent(&[], false)]
#[case::set(&[("NO_COLOR", "1")], true)]
#[case::empty_counts_as_absent(&[("NO_COLOR", "")], false)]
#[case::any_non_empty_value(&[("NO_COLOR", "false")], true)]
fn no_color_rule(#[case] variables: &[(&str, &str)], #[case] expected: bool) {
    let environment = mock_env(variables);
    let streams = output_stream(true, Some((80, 24)));
    let facts = HostFacts::probe(&environment, &streams);
    assert_eq!(facts.is_no_color(), expected);
}

#[rstest]
#[case::valid(Some((100, 30)), Some(100))]
#[case::zero_columns(Some((0, 30)), None)]
#[case::zero_rows(Some((100, 0)), None)]
#[case::both_zero(Some((0, 0)), None)]
#[case::no_size(None, None)]
fn size_rule(#[case] size: Option<(u16, u16)>, #[case] expected: Option<u16>) {
    let environment = terminal_env(None);
    let streams = output_stream(true, size);
    let facts = HostFacts::probe(&environment, &streams);
    assert_eq!(facts.stdout_columns(), expected);
}

/// One stream-descriptor scenario for the isolation table.
struct StreamCase {
    /// Optional `COLUMNS` value supplied by the environment.
    columns: Option<&'static str>,
    /// `(is_terminal, size)` for standard input.
    input: (bool, Option<(u16, u16)>),
    /// `(is_terminal, size)` for standard output.
    output: (bool, Option<(u16, u16)>),
    /// `(is_terminal, size)` for standard error.
    error: (bool, Option<(u16, u16)>),
    /// Expected `(is_terminal, columns, rows)` for standard output.
    expected_output: (bool, Option<u16>, Option<u16>),
    /// Expected `(is_terminal, columns)` for standard error.
    expected_error: (bool, Option<u16>),
    /// Expected columns parsed from the environment.
    expected_env_columns: Option<u16>,
}

#[test]
fn stream_descriptor_facts_are_isolated() {
    let cases = [
        StreamCase {
            columns: None,
            input: (true, Some((120, 40))),
            output: (false, None),
            error: (true, Some((140, 50))),
            expected_output: (false, None, None),
            expected_error: (true, Some(140)),
            expected_env_columns: None,
        },
        StreamCase {
            columns: Some("100"),
            input: (true, Some((120, 40))),
            output: (true, Some((100, 30))),
            error: (true, None),
            expected_output: (true, Some(100), Some(30)),
            expected_error: (true, None),
            expected_env_columns: Some(100),
        },
        StreamCase {
            columns: Some("100"),
            input: (true, Some((120, 40))),
            output: (true, None),
            error: (true, Some((140, 50))),
            expected_output: (true, None, None),
            expected_error: (true, Some(140)),
            expected_env_columns: Some(100),
        },
    ];
    for case in &cases {
        let environment = terminal_env(case.columns);
        let streams = FixedStreams::new(case.input, case.output, case.error);
        let facts = HostFacts::probe(&environment, &streams);
        assert_eq!(
            (
                facts.stdout_is_terminal(),
                facts.stdout_columns(),
                facts.stdout_rows(),
            ),
            case.expected_output,
            "output descriptor facts are isolated",
        );
        assert_eq!(
            (facts.stderr_is_terminal(), facts.stderr_columns()),
            case.expected_error,
            "error descriptor facts are isolated",
        );
        assert_eq!(
            facts.columns_from_env(),
            case.expected_env_columns,
            "environment columns are reported independently",
        );
    }
}

#[rstest]
#[case::valid(Some((100, 30)), true, Some(100))]
#[case::zero_columns(Some((0, 30)), true, None)]
#[case::zero_rows(Some((100, 0)), true, None)]
#[case::no_size(None, true, None)]
#[case::not_a_terminal(None, false, None)]
fn stderr_probe_rule(
    #[case] size: Option<(u16, u16)>,
    #[case] is_terminal: bool,
    #[case] expected_columns: Option<u16>,
) {
    let environment = terminal_env(None);
    let streams = FixedStreams::new((false, None), (false, None), (is_terminal, size));
    let facts = HostFacts::probe(&environment, &streams);
    assert_eq!(facts.stderr_is_terminal(), is_terminal);
    assert_eq!(facts.stderr_columns(), expected_columns);
}

#[rstest]
#[case::valid(Some("100"), Some(100))]
#[case::malformed(Some("wide"), None)]
#[case::zero(Some("0"), None)]
#[case::negative(Some("-5"), None)]
#[case::oversized(Some("65536"), None)]
#[case::absent(None, None)]
fn columns_environment_rule(#[case] raw: Option<&str>, #[case] expected: Option<u16>) {
    let environment = terminal_env(raw);
    let streams = output_stream(false, None);
    let facts = HostFacts::probe(&environment, &streams);
    assert_eq!(facts.columns_from_env(), expected);
}

#[rstest]
#[case::terminal(true, true)]
#[case::pipe(false, false)]
fn input_terminal_state_is_probed_independently(#[case] input_tty: bool, #[case] expected: bool) {
    let environment = terminal_env(None);
    let streams = FixedStreams::new(
        (input_tty, input_tty.then_some((80, 24))),
        (false, None),
        (false, None),
    );
    let facts = HostFacts::probe(&environment, &streams);
    assert_eq!(facts.stdin_is_terminal(), expected);
    assert!(!facts.stdout_is_terminal());
    assert_eq!(facts.stdout_rows(), None);
}

#[rstest]
#[case::valid(Some((100, 30)), Some(30))]
#[case::zero_columns(Some((0, 30)), None)]
#[case::zero_rows(Some((100, 0)), None)]
#[case::both_zero(Some((0, 0)), None)]
#[case::no_size(None, None)]
fn rows_rule(#[case] size: Option<(u16, u16)>, #[case] expected: Option<u16>) {
    let environment = terminal_env(None);
    let streams = output_stream(true, size);
    let facts = HostFacts::probe(&environment, &streams);
    assert_eq!(facts.stdout_rows(), expected);
}

#[rstest]
#[case::unset(&[], true)]
#[case::empty(&[("PAGER", "")], false)]
#[case::blank(&[("PAGER", "  \t ")], false)]
#[case::cat(&[("PAGER", "cat")], false)]
#[case::cat_with_argument(&[("PAGER", "cat -n")], false)]
#[case::less(&[("PAGER", "less")], true)]
#[case::less_with_arguments(&[("PAGER", "less -FRX")], true)]
#[case::custom_program(&[("PAGER", "more")], true)]
fn pager_presence_rule(#[case] variables: &[(&str, &str)], #[case] expected: bool) {
    let environment = mock_env(variables);
    let streams = output_stream(true, Some((80, 24)));
    let facts = HostFacts::probe(&environment, &streams);
    assert_eq!(facts.has_pager(), expected);
}
