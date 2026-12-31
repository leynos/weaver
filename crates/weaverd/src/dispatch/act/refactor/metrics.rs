//! Metrics for `act refactor`.
//!
//! This module records user-facing position and argument-validation failures.
//! Parse errors count rejected `--position LINE:COL` values in
//! `parse_refactor_args`, while conversion errors count failures in request
//! building when a validated line/column position cannot be translated into
//! the byte offset expected by rename providers. Validation counters classify
//! why the command was refused before any plugin work began.
//!
//! `RefactorMetrics` is threaded through argument parsing and request building
//! so those command-side call sites increment counters only when they observe
//! an error. Each invocation owns its own `CountingRefactorMetrics`.
//! Tests can use `NullRefactorMetrics` when increments are irrelevant.

/// Records position and argument-validation failures for `act refactor`.
pub(super) trait RefactorMetrics {
    /// Records one rejected `--position LINE:COL` value.
    fn increment_parse_error(&self);

    /// Records one failed line/column to byte-offset conversion.
    fn increment_conversion_error(&self);

    /// Records one request missing a required flag.
    fn increment_missing_required_flags(&self);

    /// Records one flag supplied without its required value.
    fn increment_missing_flag_value(&self);

    /// Records one request supplying both `--position` and `offset=`.
    fn increment_conflicting_position_arguments(&self);

    /// Records one request with malformed or misplaced trailing arguments.
    fn increment_malformed_trailing_arguments(&self);

    /// Records one request naming an unsupported provider.
    fn increment_unsupported_provider(&self);

    /// Records one request naming an unsupported refactoring.
    fn increment_unsupported_refactoring(&self);
}

/// No-op metrics for pure unit tests that do not assert increments.
#[cfg(test)]
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct NullRefactorMetrics;

#[cfg(test)]
impl RefactorMetrics for NullRefactorMetrics {
    fn increment_parse_error(&self) {}

    fn increment_conversion_error(&self) {}

    fn increment_missing_required_flags(&self) {}

    fn increment_missing_flag_value(&self) {}

    fn increment_conflicting_position_arguments(&self) {}

    fn increment_malformed_trailing_arguments(&self) {}

    fn increment_unsupported_provider(&self) {}

    fn increment_unsupported_refactoring(&self) {}
}

/// Request-local registry shared by parsing and request construction.
///
/// A request runs synchronously on one thread. Keeping the counts here
/// prevents concurrent requests from observing one another's failures.
#[derive(Debug, Default)]
pub(super) struct CountingRefactorMetrics {
    position_parse_errors: std::cell::Cell<u64>,
    position_conversion_errors: std::cell::Cell<u64>,
    missing_required_flags: std::cell::Cell<u64>,
    missing_flag_values: std::cell::Cell<u64>,
    conflicting_position_arguments: std::cell::Cell<u64>,
    malformed_trailing_arguments: std::cell::Cell<u64>,
    unsupported_providers: std::cell::Cell<u64>,
    unsupported_refactorings: std::cell::Cell<u64>,
}

impl CountingRefactorMetrics {
    /// Returns the number of recorded position parse failures.
    #[cfg(test)]
    pub(super) const fn position_parse_errors(&self) -> u64 { self.position_parse_errors.get() }

    /// Returns the number of recorded position conversion failures.
    #[cfg(test)]
    pub(super) const fn position_conversion_errors(&self) -> u64 {
        self.position_conversion_errors.get()
    }

    /// Returns the number of recorded missing-required-flag failures.
    #[cfg(test)]
    pub(super) const fn missing_required_flags(&self) -> u64 { self.missing_required_flags.get() }

    /// Returns the number of recorded missing-flag-value failures.
    #[cfg(test)]
    pub(super) const fn missing_flag_values(&self) -> u64 { self.missing_flag_values.get() }

    /// Returns the number of recorded conflicting-position failures.
    #[cfg(test)]
    pub(super) const fn conflicting_position_arguments(&self) -> u64 {
        self.conflicting_position_arguments.get()
    }

    /// Returns the number of recorded malformed-trailing-argument failures.
    #[cfg(test)]
    pub(super) const fn malformed_trailing_arguments(&self) -> u64 {
        self.malformed_trailing_arguments.get()
    }

    /// Returns the number of recorded unsupported-provider failures.
    #[cfg(test)]
    pub(super) const fn unsupported_providers(&self) -> u64 { self.unsupported_providers.get() }

    /// Returns the number of recorded unsupported-refactoring failures.
    #[cfg(test)]
    pub(super) const fn unsupported_refactorings(&self) -> u64 {
        self.unsupported_refactorings.get()
    }

    /// Increments one counter by one, saturating at [`u64::MAX`].
    fn increment(counter: &std::cell::Cell<u64>, name: &'static str) {
        let count = counter.get().saturating_add(1);
        counter.set(count);
        tracing::debug!(
            counter = name,
            count,
            "incremented act refactor error counter"
        );
    }
}

impl RefactorMetrics for CountingRefactorMetrics {
    fn increment_parse_error(&self) {
        Self::increment(&self.position_parse_errors, "position_parse_error");
    }

    fn increment_conversion_error(&self) {
        Self::increment(
            &self.position_conversion_errors,
            "position_conversion_error",
        );
    }

    fn increment_missing_required_flags(&self) {
        Self::increment(&self.missing_required_flags, "missing_required_flags");
    }

    fn increment_missing_flag_value(&self) {
        Self::increment(&self.missing_flag_values, "missing_flag_value");
    }

    fn increment_conflicting_position_arguments(&self) {
        Self::increment(
            &self.conflicting_position_arguments,
            "conflicting_position_arguments",
        );
    }

    fn increment_malformed_trailing_arguments(&self) {
        Self::increment(
            &self.malformed_trailing_arguments,
            "malformed_trailing_arguments",
        );
    }

    fn increment_unsupported_provider(&self) {
        Self::increment(&self.unsupported_providers, "unsupported_provider");
    }

    fn increment_unsupported_refactoring(&self) {
        Self::increment(&self.unsupported_refactorings, "unsupported_refactoring");
    }
}

#[cfg(test)]
mod tests {
    //! Isolation and saturation of the request registry.

    use proptest::prelude::*;

    use super::{CountingRefactorMetrics, RefactorMetrics};

    fn counts(metrics: &CountingRefactorMetrics) -> [u64; 8] {
        [
            metrics.position_parse_errors(),
            metrics.position_conversion_errors(),
            metrics.missing_required_flags(),
            metrics.missing_flag_values(),
            metrics.conflicting_position_arguments(),
            metrics.malformed_trailing_arguments(),
            metrics.unsupported_providers(),
            metrics.unsupported_refactorings(),
        ]
    }

    proptest! {
        #[test]
        fn arbitrary_interleavings_preserve_request_isolation(
            operations in prop::collection::vec((0_usize..4, 0_usize..8), 0..256),
        ) {
            let registries: [CountingRefactorMetrics; 4] = std::array::from_fn(|_| {
                CountingRefactorMetrics::default()
            });
            let mut expected = [[0_u64; 8]; 4];
            let increments: [fn(&CountingRefactorMetrics); 8] = [
                CountingRefactorMetrics::increment_parse_error,
                CountingRefactorMetrics::increment_conversion_error,
                CountingRefactorMetrics::increment_missing_required_flags,
                CountingRefactorMetrics::increment_missing_flag_value,
                CountingRefactorMetrics::increment_conflicting_position_arguments,
                CountingRefactorMetrics::increment_malformed_trailing_arguments,
                CountingRefactorMetrics::increment_unsupported_provider,
                CountingRefactorMetrics::increment_unsupported_refactoring,
            ];
            for (registry, kind) in operations {
                let metrics = registries.get(registry).expect("generated registry index");
                let increment = increments.get(kind).expect("generated counter index");
                increment(metrics);
                let row = expected.get_mut(registry).expect("generated model index");
                *row.get_mut(kind).expect("generated model counter") += 1;
                for (metrics, model) in registries.iter().zip(expected) {
                    prop_assert_eq!(counts(metrics), model);
                }
            }
        }

        #[test]
        fn arbitrary_counter_states_saturate(
            start in prop_oneof![any::<u64>(), (u64::MAX - 16)..=u64::MAX],
        ) {
            let counter = std::cell::Cell::new(start);
            CountingRefactorMetrics::increment(&counter, "property_counter");
            let expected = u128::from(start) + 1;
            prop_assert_eq!(u128::from(counter.get()), expected.min(u128::from(u64::MAX)));
            prop_assert!(counter.get() >= start);
        }
    }

    #[test]
    fn interleaved_requests_have_independent_counts() {
        let first = CountingRefactorMetrics::default();
        let second = CountingRefactorMetrics::default();
        first.increment_parse_error();
        second.increment_conversion_error();
        first.increment_parse_error();
        assert_eq!(first.position_parse_errors(), 2, "first parse count");
        assert_eq!(second.position_parse_errors(), 0, "second parse count");
        assert_eq!(
            first.position_conversion_errors(),
            0,
            "first conversion count"
        );
        assert_eq!(
            second.position_conversion_errors(),
            1,
            "second conversion count"
        );
    }

    #[test]
    fn a_full_counter_never_wraps() {
        let metrics = CountingRefactorMetrics::default();
        metrics.position_parse_errors.set(u64::MAX);
        metrics.increment_parse_error();
        assert_eq!(metrics.position_parse_errors(), u64::MAX, "saturated count");
    }
}
