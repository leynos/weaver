//! Property tests for `act refactor` argument-validation invariants.
//!
//! These tests cover rules that must hold across arbitrary trailing tokens and
//! arbitrary argument sequences. All properties use the counting metrics
//! double, so they do not touch the process-global atomic counters.

use proptest::{collection::vec, prelude::*};

use super::parse_refactor_args;
use crate::dispatch::{
    act::refactor::metrics::CountingRefactorMetrics,
    trace_capture::capture_trace,
};

/// Returns whether `token` is a valid trailing `KEY=VALUE` argument.
fn acceptable_trailing(token: &str) -> bool {
    !token.starts_with("--")
        && token
            .split_once('=')
            .is_some_and(|(key, _value)| !key.is_empty())
}

/// Builds a base request that uses the deprecated `offset=` position form.
///
/// The position contract accepts exactly one of `--position` or `offset=`, so
/// using the deprecated form avoids treating an `offset=` trailing token as a
/// conflict and keeps the trailing-token predicate exact.
fn arguments_with_extra(token: String) -> Vec<String> {
    vec![
        String::from("--provider"),
        String::from("rope"),
        String::from("--refactoring"),
        String::from("rename"),
        String::from("--file"),
        String::from("src/main.py"),
        String::from("offset=4"),
        token,
    ]
}

/// Generates trailing tokens across the interesting `KEY=VALUE` shapes.
fn trailing_token_strategy() -> impl Strategy<Value = String> {
    prop_oneof![
        any::<String>(),
        Just(String::new()),
        Just(String::from("=")),
        Just(String::from("--")),
        Just(String::from("key=")),
        Just(String::from("=value")),
        Just(String::from("a=b=c")),
        Just(String::from("--key=value")),
        Just(String::from("é=ü")),
    ]
}

/// Generates distinctive rejected trailing tokens for the redaction property.
fn distinctive_rejected_token_strategy() -> impl Strategy<Value = String> {
    any::<String>()
        .prop_map(|suffix| format!("secret-{suffix}"))
        .prop_filter("rejected token", |token| !acceptable_trailing(token))
}

/// Sums every failure counter recorded by `metrics`.
fn total_failures(metrics: &CountingRefactorMetrics) -> u64 {
    metrics.position_parse_errors()
        + metrics.missing_required_flags()
        + metrics.missing_flag_values()
        + metrics.conflicting_position_arguments()
        + metrics.malformed_trailing_arguments()
        + metrics.unsupported_providers()
        + metrics.unsupported_refactorings()
}

proptest! {
    #[test]
    fn trailing_token_acceptance_matches_key_value_contract(
        token in trailing_token_strategy(),
    ) {
        let arguments = arguments_with_extra(token.clone());
        let metrics = CountingRefactorMetrics::default();
        let result = parse_refactor_args(&arguments, &metrics);

        prop_assert_eq!(
            result.is_ok(),
            acceptable_trailing(&token),
            "token: {:?}",
            token
        );
    }

    #[test]
    fn malformed_trailing_warning_redacts_token_values(
        token in distinctive_rejected_token_strategy(),
    ) {
        let arguments = arguments_with_extra(token.clone());
        let metrics = CountingRefactorMetrics::default();
        let trace = capture_trace(|| {
            let _error = parse_refactor_args(&arguments, &metrics);
        });

        let warning = trace
            .events
            .iter()
            .find(|event| {
                event.fields.get("event").map(String::as_str)
                    == Some("malformed_trailing_arguments")
            })
            .expect("rejected token should emit a warning");
        for value in warning.fields.values() {
            prop_assert!(
                !value.contains(&token),
                "warning field leaked the token value"
            );
        }
    }

    #[test]
    fn rejected_requests_move_exactly_one_failure_counter(
        arguments in vec(any::<String>(), 0..=12),
    ) {
        let metrics = CountingRefactorMetrics::default();
        let result = parse_refactor_args(&arguments, &metrics);
        let total = total_failures(&metrics);
        let expected = u64::from(result.is_err());

        prop_assert_eq!(
            total,
            expected,
            "each parse outcome should move at most one failure counter"
        );
    }
}
