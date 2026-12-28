//! Delivery sink-invariant tests for `INV-DELIVER`.

use ortho_config::NoOpLocalizer;
use rstest::rstest;

use super::{Ending, is_success, read_ending};
use crate::output::delivery::{CollectedDocument, Deliverer, MockPager, PagerOutcome};

#[rstest]
fn delivery_obeys_inv_deliver_for_every_ending_and_pager_outcome(
    #[values(
        Ending::Success,
        Ending::Failure,
        Ending::MissingExit,
        Ending::Malformed,
        Ending::ReadError,
        Ending::EmptyLineLimit
    )]
    ending: Ending,
    #[values(
        PagerOutcome::Delivered,
        PagerOutcome::NotStarted,
        PagerOutcome::Failed
    )]
    pager_outcome: PagerOutcome,
) {
    let localizer = NoOpLocalizer;
    let response = read_ending(ending, &localizer);
    let read_stderr = response.stderr;
    let document = response.document.expect("every ending collects a document");
    let expected = document.text.clone();
    let mut pager = MockPager::new();
    if is_success(ending) {
        let expected_for_pager = expected.clone();
        pager.expect_page().times(1).returning(move |shown| {
            assert_eq!(
                shown,
                expected_for_pager.as_str(),
                "pager receives the document exactly once"
            );
            pager_outcome
        });
        if pager_outcome == PagerOutcome::NotStarted {
            pager
                .expect_stays_silent_when_not_started()
                .times(1)
                .return_const(false);
        }
    }
    let status_is_zero = matches!(response.status, Ok(0));
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let mut deliverer = Deliverer::new(&mut pager, &mut stdout, &mut stderr, &localizer);
    deliverer
        .deliver(&document, status_is_zero)
        .expect("delivery succeeds");

    let stdout_text = String::from_utf8_lossy(&stdout).into_owned();
    let stderr_text = format!("{read_stderr}{}", String::from_utf8_lossy(&stderr));
    assert_matches_ending(
        ending,
        pager_outcome,
        ExpectedStreams {
            expected: &expected,
            stdout: &stdout_text,
            stderr: &stderr_text,
        },
    );
}

/// The document text and observed sink contents for one ending.
#[derive(Clone, Copy)]
struct ExpectedStreams<'a> {
    /// The collected document text.
    expected: &'a str,
    /// Text observed on standard output.
    stdout: &'a str,
    /// Text observed on standard error.
    stderr: &'a str,
}

/// Asserts the single-sink rule for one ending and pager outcome.
fn assert_matches_ending(
    ending: Ending,
    pager_outcome: PagerOutcome,
    streams: ExpectedStreams<'_>,
) {
    let ExpectedStreams {
        expected,
        stdout,
        stderr,
    } = streams;
    if !is_success(ending) {
        assert_eq!(stdout, expected, "collected text is never dropped");
        assert!(
            !stderr.contains("pager"),
            "pager is never used outside a zero exit: {stderr:?}"
        );
        return;
    }
    match pager_outcome {
        PagerOutcome::Delivered => {
            assert_eq!(stdout, "", "a delivered pager is the only sink");
            assert_eq!(stderr, "", "no notice after delivery");
        }
        PagerOutcome::NotStarted => {
            assert_eq!(stdout, expected, "text falls back to standard output");
            assert!(
                stderr.contains("pager"),
                "a configured pager failure is reported: {stderr:?}"
            );
        }
        PagerOutcome::Failed => {
            assert_eq!(stdout, "", "failed pager text is not written again");
            assert!(
                stderr.contains("--no-pager"),
                "failure notice names --no-pager: {stderr:?}"
            );
        }
    }
}

#[test]
fn silent_not_started_fallback_writes_text_without_a_notice() {
    let localizer = NoOpLocalizer;
    let document = CollectedDocument {
        text: String::from("line one\nline two\n"),
        may_page: true,
        rows: Some(1),
        payload_notice: None,
    };
    let mut pager = MockPager::new();
    pager
        .expect_page()
        .times(1)
        .return_const(PagerOutcome::NotStarted);
    pager
        .expect_stays_silent_when_not_started()
        .times(1)
        .return_const(true);
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let mut deliverer = Deliverer::new(&mut pager, &mut stdout, &mut stderr, &localizer);
    deliverer
        .deliver(&document, true)
        .expect("delivery succeeds");
    assert_eq!(
        String::from_utf8_lossy(&stdout),
        "line one\nline two\n",
        "silent fallback writes the document"
    );
    assert_eq!(stderr, b"", "the implicit default is silent");
}

#[test]
fn ineligible_documents_never_call_the_pager() {
    let localizer = NoOpLocalizer;
    let long_text = "line one\nline two\n";
    let cases = [
        (false, true, Some(1), long_text),
        (true, false, Some(1), long_text),
        (true, true, None, long_text),
        (true, true, Some(2), "line one\nline two\n"),
    ];
    for (status_is_zero, may_page, rows, text) in cases {
        let mut pager = MockPager::new();
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let document = CollectedDocument {
            text: String::from(text),
            may_page,
            rows,
            payload_notice: None,
        };
        let mut deliverer = Deliverer::new(&mut pager, &mut stdout, &mut stderr, &localizer);
        deliverer
            .deliver(&document, status_is_zero)
            .expect("delivery succeeds");
        assert_eq!(String::from_utf8_lossy(&stdout), text);
        assert_eq!(
            stderr, b"",
            "no notice without paging: status={status_is_zero} may_page={may_page} rows={rows:?}"
        );
    }
}

#[test]
#[should_panic(expected = "failed pager text is not written again")]
fn a_double_that_resends_after_failed_is_rejected() {
    let expected = "line one\nline two\n";
    assert_matches_ending(
        Ending::Success,
        PagerOutcome::Failed,
        ExpectedStreams {
            expected,
            stdout: expected,
            stderr: "",
        },
    );
}
