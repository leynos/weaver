//! Canonical operator-facing requirements for `act refactor`.
//!
//! This module keeps the required flags, supported provider names, supported
//! refactorings, and actionable error text aligned from one source of truth.

use weaver_plugins::CapabilityId;

use super::{manifests::built_in_provider_names, metrics::RefactorMetrics};
use crate::dispatch::{errors::DispatchError, router::DISPATCH_TARGET};

/// Flags required by `act refactor`, in operator-facing order.
const REQUIRED_FLAGS: &[&str] = &[
    "--provider <plugin>",
    "--refactoring <operation>",
    "--file <path>",
    "--position <line:col>",
];
/// Example target arguments appended to the suggested next command.
const NEXT_COMMAND_SUFFIX: &str = "--file path/to/file.py --position 1:1 new_name=renamed_symbol";

/// Mapping between an operator-facing refactoring name and its capability.
struct SupportedRefactoring {
    /// Name accepted on the command line.
    user_facing: &'static str,
    /// Operation name understood by the plugin capability resolver.
    capability_operation: &'static str,
    /// Capability dispatched to the plugin.
    capability: CapabilityId,
}

/// Declares the canonical refactoring table and its user-facing name slice.
macro_rules! supported_refactorings {
    (
        $(
            {
                user_facing: $user_facing:expr,
                capability_operation: $capability_operation:expr,
                capability: $capability:expr
            }
        ),+ $(,)?
    ) => {
        const SUPPORTED_REFACTORINGS: &[SupportedRefactoring] = &[
            $(
                SupportedRefactoring {
                    user_facing: $user_facing,
                    capability_operation: $capability_operation,
                    capability: $capability,
                },
            )+
        ];

        const SUPPORTED_REFACTORING_NAMES: &[&str] = &[$($user_facing),+];
    };
}

supported_refactorings!({
    user_facing: "rename",
    capability_operation: "rename-symbol",
    capability: CapabilityId::RenameSymbol
});

/// Returns the canonical built-in provider names accepted by `act refactor`.
pub(crate) const fn supported_provider_names() -> &'static [&'static str] {
    built_in_provider_names()
}

/// Returns the supported user-facing refactoring names accepted by
/// `act refactor`.
pub(crate) const fn supported_refactoring_names() -> &'static [&'static str] {
    SUPPORTED_REFACTORING_NAMES
}

/// The supported-value domain being validated.
#[derive(Debug, Clone, Copy)]
enum SupportedValueKind {
    /// Provider name.
    Provider,
    /// Refactoring name.
    Refactoring,
}

impl SupportedValueKind {
    /// Returns the operator-facing name of this domain.
    const fn label(self) -> &'static str {
        match self {
            Self::Provider => "provider",
            Self::Refactoring => "refactoring",
        }
    }

    /// Returns the supported values for this domain.
    const fn supported(self) -> &'static [&'static str] {
        match self {
            Self::Provider => supported_provider_names(),
            Self::Refactoring => supported_refactoring_names(),
        }
    }

    /// Returns the warning event name for a rejected value.
    const fn reject_event(self) -> &'static str {
        match self {
            Self::Provider => "unsupported_provider",
            Self::Refactoring => "unsupported_refactoring",
        }
    }

    /// Returns the debug event name for an accepted value.
    const fn accept_event(self) -> &'static str {
        match self {
            Self::Provider => "provider_supported",
            Self::Refactoring => "refactoring_supported",
        }
    }

    /// Records one rejection for this domain.
    fn increment_rejection(self, metrics: &dyn RefactorMetrics) {
        match self {
            Self::Provider => metrics.increment_unsupported_provider(),
            Self::Refactoring => metrics.increment_unsupported_refactoring(),
        }
    }
}

/// Validates an operator-supplied provider name.
///
/// Returns [`DispatchError::InvalidArguments`] when `provider` is not one of
/// [`supported_provider_names`]. A rejection increments the unsupported-provider
/// counter and emits a structured warning.
#[tracing::instrument(level = "debug", skip_all, fields(provider = %provider))]
pub(crate) fn validate_provider(
    provider: &str,
    metrics: &dyn RefactorMetrics,
) -> Result<(), DispatchError> {
    validate_supported(SupportedValueKind::Provider, provider, metrics)
}

/// Validates an operator-supplied refactoring name.
///
/// Returns [`DispatchError::InvalidArguments`] when `refactoring` is not one of
/// [`supported_refactoring_names`]. A rejection increments the
/// unsupported-refactoring counter and emits a structured warning.
#[tracing::instrument(level = "debug", skip_all, fields(refactoring = %refactoring))]
pub(crate) fn validate_refactoring(
    refactoring: &str,
    metrics: &dyn RefactorMetrics,
) -> Result<(), DispatchError> {
    validate_supported(SupportedValueKind::Refactoring, refactoring, metrics)
}

/// Validates `value` against the supported list for `kind`.
///
/// # Errors
///
/// Returns [`DispatchError::InvalidArguments`] when `value` is unsupported.
fn validate_supported(
    kind: SupportedValueKind,
    value: &str,
    metrics: &dyn RefactorMetrics,
) -> Result<(), DispatchError> {
    if !kind.supported().contains(&value) {
        kind.increment_rejection(metrics);
        tracing::warn!(
            target: DISPATCH_TARGET,
            event = kind.reject_event(),
            kind = kind.label(),
            value = %value,
            "act refactor rejected: unsupported value"
        );
        return Err(invalid_supported_value(kind, value));
    }
    tracing::debug!(
        target: DISPATCH_TARGET,
        event = kind.accept_event(),
        kind = kind.label(),
        value = %value,
        "act refactor accepted value"
    );
    Ok(())
}

/// Maps a user-facing refactoring name to the plugin capability operation.
///
/// For example, `rename` maps to `rename-symbol`. Returns
/// [`DispatchError::InvalidArguments`] when the supplied `refactoring` is not
/// supported.
pub(crate) fn effective_operation(refactoring: &str) -> Result<&'static str, DispatchError> {
    SUPPORTED_REFACTORINGS
        .iter()
        .find(|supported| supported.user_facing == refactoring)
        .map(|supported| supported.capability_operation)
        .ok_or_else(|| invalid_supported_value(SupportedValueKind::Refactoring, refactoring))
}

/// Maps a plugin capability operation to its corresponding [`CapabilityId`].
///
/// Returns [`DispatchError::InvalidArguments`] when `operation` is not present
/// in the canonical refactoring table.
pub(crate) fn capability_for_operation(operation: &str) -> Result<CapabilityId, DispatchError> {
    SUPPORTED_REFACTORINGS
        .iter()
        .find(|supported| supported.capability_operation == operation)
        .map(|supported| supported.capability)
        .ok_or_else(|| {
            let supported_operations = SUPPORTED_REFACTORINGS
                .iter()
                .map(|supported| supported.capability_operation)
                .collect::<Vec<_>>()
                .join(", ");
            DispatchError::invalid_arguments(format!(
                "act refactor does not support capability resolution for '{operation}' (supported \
                 capability operations: {supported_operations})"
            ))
        })
}

/// Builds the deterministic missing-arguments error for `act refactor`.
///
/// The returned [`DispatchError::InvalidArguments`] lists every required
/// top-level flag, the supported provider and refactoring values, and a next
/// command example. This is used when one or more required flags are absent.
pub(crate) fn missing_requirements_error() -> DispatchError {
    DispatchError::invalid_arguments(format!(
        "act refactor requires {}\n\n{}",
        format_required_flags(),
        guidance_lines()
    ))
}

/// Builds the valid-alternatives and next-command guidance block.
fn guidance_lines() -> String {
    let providers = supported_provider_names();
    let refactorings = supported_refactoring_names();
    format!(
        "Valid alternatives:\n  - Providers: {}\n  - Refactorings: {}\n\nNext command:\n  {}",
        providers.join(", "),
        refactorings.join(", "),
        next_command_example(&GuidanceValues {
            providers,
            refactorings,
        })
    )
}

/// Supported value lists used to build operator guidance.
struct GuidanceValues<'a> {
    /// Provider names.
    providers: &'a [&'static str],
    /// Refactoring names.
    refactorings: &'a [&'static str],
}

/// Builds an example `act refactor` command from the first supported values.
fn next_command_example(values: &GuidanceValues<'_>) -> String {
    let provider = values.providers.first().copied().unwrap_or("<plugin>");
    let refactoring = values
        .refactorings
        .first()
        .copied()
        .unwrap_or("<operation>");
    format!(
        concat!(
            "weaver act refactor --provider {} ",
            "--refactoring {} ",
            "{}"
        ),
        provider, refactoring, NEXT_COMMAND_SUFFIX
    )
}

/// Builds the invalid-arguments error for an unsupported `kind` value.
fn invalid_supported_value(kind: SupportedValueKind, value: &str) -> DispatchError {
    DispatchError::invalid_arguments(format!(
        "act refactor does not support {} '{value}'\n\n{}",
        kind.label(),
        guidance_lines()
    ))
}

/// Formats the required flags as a readable list with conjunctions.
fn format_required_flags() -> String {
    match REQUIRED_FLAGS {
        [] => String::new(),
        [only] => (*only).to_owned(),
        [first, second] => format!("{first} and {second}"),
        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    //! Unit tests for canonical act refactor requirements.

    use weaver_plugins::CapabilityId;

    use super::{
        capability_for_operation,
        effective_operation,
        missing_requirements_error,
        supported_provider_names,
        supported_refactoring_names,
        validate_provider,
        validate_refactoring,
    };
    use crate::dispatch::act::refactor::{
        metrics::NullRefactorMetrics,
        refactor_helpers::errors::invalid_arguments_message,
    };

    #[test]
    fn missing_requirements_error_lists_full_contract() {
        let message = invalid_arguments_message(missing_requirements_error())
            .expect("missing requirements should be an invalid-arguments error");

        for required in [
            "--provider <plugin>",
            "--refactoring <operation>",
            "--file <path>",
            "--position <line:col>",
        ] {
            assert!(
                message.contains(required),
                "missing '{required}' from: {message}"
            );
        }
        assert!(message.contains("Providers: rope, rust-analyzer"));
        assert!(message.contains("Refactorings: rename"));
        assert!(message.contains("Next command:"));
    }

    #[test]
    fn invalid_provider_error_lists_supported_values() {
        let message = invalid_arguments_message(
            validate_provider("missing-provider", &NullRefactorMetrics).expect_err("invalid"),
        )
        .expect("provider validation should be an invalid-arguments error");

        assert!(message.contains("does not support provider 'missing-provider'"));
        assert!(message.contains("Providers: rope, rust-analyzer"));
    }

    #[test]
    fn invalid_refactoring_error_lists_supported_values() {
        let message = invalid_arguments_message(
            validate_refactoring("extract-method", &NullRefactorMetrics).expect_err("invalid"),
        )
        .expect("refactoring validation should be an invalid-arguments error");

        assert!(message.contains("does not support refactoring 'extract-method'"));
        assert!(message.contains("Refactorings: rename"));
    }

    #[test]
    fn missing_requirements_error_snapshot() {
        let message = invalid_arguments_message(missing_requirements_error())
            .expect("missing requirements should be an invalid-arguments error");

        insta::assert_snapshot!("missing_requirements_error", message);
    }

    #[test]
    fn invalid_provider_error_snapshot() {
        let message = invalid_arguments_message(
            validate_provider("nonexistent-provider", &NullRefactorMetrics)
                .expect_err("provider should be invalid"),
        )
        .expect("provider validation should be an invalid-arguments error");

        insta::assert_snapshot!("invalid_provider_error", message);
    }

    #[test]
    fn invalid_refactoring_error_snapshot() {
        let message = invalid_arguments_message(
            validate_refactoring("extract-method", &NullRefactorMetrics)
                .expect_err("refactoring should be invalid"),
        )
        .expect("refactoring validation should be an invalid-arguments error");

        insta::assert_snapshot!("invalid_refactoring_error", message);
    }

    #[test]
    fn supported_lists_stay_canonical() {
        assert_eq!(supported_provider_names(), ["rope", "rust-analyzer"]);
        assert_eq!(supported_refactoring_names(), ["rename"]);
    }

    #[test]
    fn refactoring_table_drives_operation_mapping() {
        assert_eq!(
            effective_operation("rename").expect("supported"),
            "rename-symbol"
        );
        assert_eq!(
            capability_for_operation("rename-symbol").expect("supported"),
            CapabilityId::RenameSymbol
        );
    }
}
