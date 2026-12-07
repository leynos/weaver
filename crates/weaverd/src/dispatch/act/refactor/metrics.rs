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
//! an error. `AtomicRefactorMetrics` is the production implementation backed
//! by private, process-local atomics. `NullRefactorMetrics` is the test-only
//! no-op implementation, and `CountingRefactorMetrics` records increments so
//! tests can assert exactly one counter moved per rejection.

use std::sync::atomic::{AtomicU64, Ordering};

/// Number of rejected `--position LINE:COL` values.
static POSITION_PARSE_ERROR_COUNT: AtomicU64 = AtomicU64::new(0);

/// Number of failed line/column to byte-offset conversions.
static POSITION_CONVERSION_ERROR_COUNT: AtomicU64 = AtomicU64::new(0);

/// Number of requests missing one or more required flags.
static MISSING_REQUIRED_FLAGS_COUNT: AtomicU64 = AtomicU64::new(0);

/// Number of flags supplied without their required value.
static MISSING_FLAG_VALUE_COUNT: AtomicU64 = AtomicU64::new(0);

/// Number of requests supplying both `--position` and deprecated `offset=`.
static CONFLICTING_POSITION_ARGUMENTS_COUNT: AtomicU64 = AtomicU64::new(0);

/// Number of requests with malformed or misplaced trailing arguments.
static MALFORMED_TRAILING_ARGUMENTS_COUNT: AtomicU64 = AtomicU64::new(0);

/// Number of requests naming an unsupported provider.
static UNSUPPORTED_PROVIDER_COUNT: AtomicU64 = AtomicU64::new(0);

/// Number of requests naming an unsupported refactoring.
static UNSUPPORTED_REFACTORING_COUNT: AtomicU64 = AtomicU64::new(0);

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

/// Production metrics backed by process-local atomic counters.
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct AtomicRefactorMetrics;

impl RefactorMetrics for AtomicRefactorMetrics {
    fn increment_parse_error(&self) {
        increment_error_counter(&POSITION_PARSE_ERROR_COUNT, "position_parse_error");
    }

    fn increment_conversion_error(&self) {
        increment_error_counter(
            &POSITION_CONVERSION_ERROR_COUNT,
            "position_conversion_error",
        );
    }

    fn increment_missing_required_flags(&self) {
        increment_error_counter(&MISSING_REQUIRED_FLAGS_COUNT, "missing_required_flags");
    }

    fn increment_missing_flag_value(&self) {
        increment_error_counter(&MISSING_FLAG_VALUE_COUNT, "missing_flag_value");
    }

    fn increment_conflicting_position_arguments(&self) {
        increment_error_counter(
            &CONFLICTING_POSITION_ARGUMENTS_COUNT,
            "conflicting_position_arguments",
        );
    }

    fn increment_malformed_trailing_arguments(&self) {
        increment_error_counter(
            &MALFORMED_TRAILING_ARGUMENTS_COUNT,
            "malformed_trailing_arguments",
        );
    }

    fn increment_unsupported_provider(&self) {
        increment_error_counter(&UNSUPPORTED_PROVIDER_COUNT, "unsupported_provider");
    }

    fn increment_unsupported_refactoring(&self) {
        increment_error_counter(&UNSUPPORTED_REFACTORING_COUNT, "unsupported_refactoring");
    }
}

/// Returns the number of rejected `--position LINE:COL` values observed by
/// this process.
pub(crate) fn position_parse_error_count() -> u64 {
    POSITION_PARSE_ERROR_COUNT.load(Ordering::Relaxed)
}

/// Returns the number of failed line/column to byte-offset conversions
/// observed by this process.
pub(crate) fn position_conversion_error_count() -> u64 {
    POSITION_CONVERSION_ERROR_COUNT.load(Ordering::Relaxed)
}

/// Returns the number of requests missing a required flag observed by this
/// process.
pub(crate) fn missing_required_flags_count() -> u64 {
    MISSING_REQUIRED_FLAGS_COUNT.load(Ordering::Relaxed)
}

/// Returns the number of flags supplied without a required value observed by
/// this process.
pub(crate) fn missing_flag_value_count() -> u64 { MISSING_FLAG_VALUE_COUNT.load(Ordering::Relaxed) }

/// Returns the number of conflicting `--position` and `offset=` requests
/// observed by this process.
pub(crate) fn conflicting_position_arguments_count() -> u64 {
    CONFLICTING_POSITION_ARGUMENTS_COUNT.load(Ordering::Relaxed)
}

/// Returns the number of requests with malformed trailing arguments observed
/// by this process.
pub(crate) fn malformed_trailing_arguments_count() -> u64 {
    MALFORMED_TRAILING_ARGUMENTS_COUNT.load(Ordering::Relaxed)
}

/// Returns the number of unsupported-provider requests observed by this
/// process.
pub(crate) fn unsupported_provider_count() -> u64 {
    UNSUPPORTED_PROVIDER_COUNT.load(Ordering::Relaxed)
}

/// Returns the number of unsupported-refactoring requests observed by this
/// process.
pub(crate) fn unsupported_refactoring_count() -> u64 {
    UNSUPPORTED_REFACTORING_COUNT.load(Ordering::Relaxed)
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

/// Recording metrics for unit tests that assert counter increments.
///
/// The counters use [`Cell`](std::cell::Cell) so the implementation stays
/// self-contained and each test owns an isolated set of counts.
#[cfg(test)]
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

#[cfg(test)]
impl CountingRefactorMetrics {
    /// Returns the number of recorded position parse failures.
    pub(super) const fn position_parse_errors(&self) -> u64 { self.position_parse_errors.get() }

    /// Returns the number of recorded position conversion failures.
    pub(super) const fn position_conversion_errors(&self) -> u64 {
        self.position_conversion_errors.get()
    }

    /// Returns the number of recorded missing-required-flag failures.
    pub(super) const fn missing_required_flags(&self) -> u64 { self.missing_required_flags.get() }

    /// Returns the number of recorded missing-flag-value failures.
    pub(super) const fn missing_flag_values(&self) -> u64 { self.missing_flag_values.get() }

    /// Returns the number of recorded conflicting-position failures.
    pub(super) const fn conflicting_position_arguments(&self) -> u64 {
        self.conflicting_position_arguments.get()
    }

    /// Returns the number of recorded malformed-trailing-argument failures.
    pub(super) const fn malformed_trailing_arguments(&self) -> u64 {
        self.malformed_trailing_arguments.get()
    }

    /// Returns the number of recorded unsupported-provider failures.
    pub(super) const fn unsupported_providers(&self) -> u64 { self.unsupported_providers.get() }

    /// Returns the number of recorded unsupported-refactoring failures.
    pub(super) const fn unsupported_refactorings(&self) -> u64 {
        self.unsupported_refactorings.get()
    }

    /// Increments one counter by one, saturating at [`u64::MAX`].
    const fn increment(counter: &std::cell::Cell<u64>) {
        counter.set(counter.get().saturating_add(1));
    }
}

#[cfg(test)]
impl RefactorMetrics for CountingRefactorMetrics {
    fn increment_parse_error(&self) { Self::increment(&self.position_parse_errors); }

    fn increment_conversion_error(&self) { Self::increment(&self.position_conversion_errors); }

    fn increment_missing_required_flags(&self) { Self::increment(&self.missing_required_flags); }

    fn increment_missing_flag_value(&self) { Self::increment(&self.missing_flag_values); }

    fn increment_conflicting_position_arguments(&self) {
        Self::increment(&self.conflicting_position_arguments);
    }

    fn increment_malformed_trailing_arguments(&self) {
        Self::increment(&self.malformed_trailing_arguments);
    }

    fn increment_unsupported_provider(&self) { Self::increment(&self.unsupported_providers); }

    fn increment_unsupported_refactoring(&self) { Self::increment(&self.unsupported_refactorings); }
}

/// Increments `counter` and logs the new value under `counter_name`.
fn increment_error_counter(counter: &AtomicU64, counter_name: &str) {
    let count = counter.fetch_add(1, Ordering::Relaxed).saturating_add(1);
    tracing::debug!(
        counter = counter_name,
        count,
        "incremented act refactor error counter"
    );
}

#[cfg(test)]
fn test_counter_values() -> [u64; 8] {
    [
        position_parse_error_count(),
        position_conversion_error_count(),
        missing_required_flags_count(),
        missing_flag_value_count(),
        conflicting_position_arguments_count(),
        malformed_trailing_arguments_count(),
        unsupported_provider_count(),
        unsupported_refactoring_count(),
    ]
}

#[cfg(test)]
fn reset_test_counters() {
    POSITION_PARSE_ERROR_COUNT.store(0, Ordering::Relaxed);
    POSITION_CONVERSION_ERROR_COUNT.store(0, Ordering::Relaxed);
    MISSING_REQUIRED_FLAGS_COUNT.store(0, Ordering::Relaxed);
    MISSING_FLAG_VALUE_COUNT.store(0, Ordering::Relaxed);
    CONFLICTING_POSITION_ARGUMENTS_COUNT.store(0, Ordering::Relaxed);
    MALFORMED_TRAILING_ARGUMENTS_COUNT.store(0, Ordering::Relaxed);
    UNSUPPORTED_PROVIDER_COUNT.store(0, Ordering::Relaxed);
    UNSUPPORTED_REFACTORING_COUNT.store(0, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    //! Unit tests for refactor metrics implementations.
    //!
    //! Tests that read or mutate the global `AtomicU64` counters must be
    //! annotated with `#[serial]` to prevent data races when the test suite is
    //! executed with the default multi-threaded test runner.
    //! FIXME(`#148`): remove `#[serial]` once global statics are replaced with
    //! an encapsulated metrics actor or registry.

    use serial_test::serial;

    use super::{AtomicRefactorMetrics, RefactorMetrics, reset_test_counters, test_counter_values};

    #[test]
    #[serial]
    fn atomic_metrics_increment_each_counter() {
        reset_test_counters();
        let metrics = AtomicRefactorMetrics;

        metrics.increment_parse_error();
        metrics.increment_conversion_error();
        metrics.increment_missing_required_flags();
        metrics.increment_missing_flag_value();
        metrics.increment_conflicting_position_arguments();
        metrics.increment_malformed_trailing_arguments();
        metrics.increment_unsupported_provider();
        metrics.increment_unsupported_refactoring();
        assert_eq!(test_counter_values(), [1; 8]);

        reset_test_counters();
    }
}
