//! Error-returning assertions for the compact-context unit tests.
//!
//! `panic_in_result_fn` forbids standard assertion macros in tests that return
//! `Result`, so these helpers report a failed predicate as a
//! [`CompactContextError`]. Keeping them in their own module also keeps the
//! fixture helpers in `support/mod.rs` focused and below `CodeScene`'s
//! string-heavy argument threshold.

use super::CompactContextError;

/// Failure message attached to a failed test predicate.
pub(in crate::compact_metadata) struct FailureContext(String);

impl From<&str> for FailureContext {
    fn from(message: &str) -> Self { Self(message.to_owned()) }
}

impl From<String> for FailureContext {
    fn from(message: String) -> Self { Self(message) }
}

/// Expected fragment in a diagnostic message.
#[derive(Clone, Copy)]
pub(in crate::compact_metadata) struct MessageFragment(
    pub(in crate::compact_metadata) &'static str,
);

/// Reports a failed test predicate as an error, avoiding panics in fallible tests.
///
/// `panic_in_result_fn` denies assertion macros in `Result`-returning tests, so
/// these tests return errors carrying the observed value and expectation.
///
/// # Errors
///
/// Returns [`CompactContextError::SkillValidation`] carrying `context` when
/// `condition` is false.
#[track_caller]
pub(in crate::compact_metadata) fn ensure_condition(
    condition: bool,
    context: impl Into<FailureContext>,
) -> Result<(), CompactContextError> {
    if condition {
        return Ok(());
    }
    Err(CompactContextError::SkillValidation {
        message: context.into().0,
    })
}

/// Reports whether `left == right`, returning an error with both values otherwise.
///
/// # Errors
///
/// Returns [`CompactContextError::SkillValidation`] with `context` and both
/// observed values when `left` does not equal `right`.
#[track_caller]
pub(in crate::compact_metadata) fn ensure_eq<T, U>(
    left: &T,
    right: &U,
    context: impl Into<FailureContext>,
) -> Result<(), CompactContextError>
where
    T: PartialEq<U> + std::fmt::Debug,
    U: std::fmt::Debug,
{
    if left == right {
        return Ok(());
    }
    Err(CompactContextError::SkillValidation {
        message: format!("{}: expected {right:?}, got {left:?}", context.into().0),
    })
}

/// Reports whether `message` contains `expected`, returning an error otherwise.
///
/// # Errors
///
/// Returns [`CompactContextError::SkillValidation`] carrying `context` and
/// `message` when the expected fragment is absent.
#[track_caller]
pub(in crate::compact_metadata) fn ensure_message_contains(
    message: &str,
    expected: MessageFragment,
    context: impl Into<FailureContext>,
) -> Result<(), CompactContextError> {
    ensure_condition(
        message.contains(expected.0),
        format!("{}: {message}", context.into().0),
    )
}
