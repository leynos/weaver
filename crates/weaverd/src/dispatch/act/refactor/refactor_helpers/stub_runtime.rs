//! Stub refactor plugin runtime driving the `act refactor` behavioural suite.
//!
//! The stub replaces both capability resolution and plugin execution so the
//! scenarios can pin handler behaviour without launching real plugins.

use weaver_plugins::{PluginError, PluginOutput, PluginRequest, PluginResponse};
use weaver_syntax::SupportedLanguage;

use super::{
    content::{routed_diff_for, routed_malformed_diff_for},
    resolutions::{
        AutoResolutionContext,
        RefusedResolution,
        refused_resolution,
        rejected_candidate,
        resolve_auto_language,
    },
};
use crate::dispatch::act::refactor::{
    RefactorPluginRuntime,
    resolution::{
        CandidateEvaluation,
        CandidateReason,
        CapabilityResolutionEnvelope,
        RefusalReason,
        ResolutionRequest,
        SelectionMode,
    },
};

/// Plugin execution outcome the stub should produce.
#[derive(Clone, Copy, Default)]
pub(crate) enum RuntimeMode {
    #[default]
    DiffSuccess,
    RuntimeError,
    MalformedDiff,
    EmptySuccess,
}

/// Capability resolution outcome the stub should produce.
///
/// `Python` and `Rust` stand in for registry-backed routing: the stub selects
/// the plugin registered for that language only when the request names it
/// explicitly, and refuses an omitted or different provider. A test therefore
/// cannot pass with a preset selection that ignores the requested provider.
#[derive(Clone, Copy, Default)]
pub(crate) enum RoutingMode {
    #[default]
    Python,
    Rust,
    UnsupportedLanguage,
    ExplicitProviderMismatch,
}

pub(crate) struct StubRuntime {
    pub(crate) routing: RoutingMode,
    pub(crate) execution: RuntimeMode,
}

fn refused_candidates(
    requested_provider: Option<&str>,
    default_reason: CandidateReason,
) -> Vec<CandidateEvaluation> {
    ["rope", "rust-analyzer"]
        .iter()
        .map(|&p| {
            let reason = if requested_provider == Some(p) {
                CandidateReason::ExplicitProviderMismatch
            } else {
                default_reason
            };
            rejected_candidate(p, reason)
        })
        .collect()
}

/// Resolution plan implied by one stub routing mode.
///
/// Keeping this total avoids an unreachable fallback: every mode states
/// whether it selects a provider, and what refusal it reports otherwise.
struct RoutingPlan {
    provider: Option<&'static str>,
    refusal_reason: RefusalReason,
    candidate_reason: CandidateReason,
}

fn routing_plan(mode: RoutingMode) -> RoutingPlan {
    match mode {
        RoutingMode::Python => RoutingPlan {
            provider: Some("rope"),
            refusal_reason: RefusalReason::UnsupportedLanguage,
            candidate_reason: CandidateReason::UnsupportedLanguage,
        },
        RoutingMode::Rust => RoutingPlan {
            provider: Some("rust-analyzer"),
            refusal_reason: RefusalReason::UnsupportedLanguage,
            candidate_reason: CandidateReason::UnsupportedLanguage,
        },
        RoutingMode::UnsupportedLanguage => RoutingPlan {
            provider: None,
            refusal_reason: RefusalReason::UnsupportedLanguage,
            candidate_reason: CandidateReason::UnsupportedLanguage,
        },
        RoutingMode::ExplicitProviderMismatch => RoutingPlan {
            provider: None,
            refusal_reason: RefusalReason::ExplicitProviderMismatch,
            candidate_reason: CandidateReason::NotRequested,
        },
    }
}

/// Returns the language-bound provider for an automatic-routing mode.
fn language_provider(mode: RoutingMode) -> Option<&'static str> {
    match mode {
        RoutingMode::Python => Some("rope"),
        RoutingMode::Rust => Some("rust-analyzer"),
        RoutingMode::UnsupportedLanguage | RoutingMode::ExplicitProviderMismatch => None,
    }
}

/// Resolves the routing plan for a request that names `requested_provider`.
///
/// The registry-backed modes select their provider only when the request names
/// it explicitly. An omitted provider is refused with `NoMatchingProvider`
/// rather than silently selected, and a different explicit provider is refused
/// as a mismatch, mirroring the real daemon's registry lookup.
fn explicit_routing_plan(mode: RoutingMode, requested_provider: Option<&str>) -> RoutingPlan {
    match language_provider(mode) {
        Some(provider) if requested_provider.is_some() && requested_provider != Some(provider) => {
            RoutingPlan {
                provider: None,
                refusal_reason: RefusalReason::ExplicitProviderMismatch,
                candidate_reason: CandidateReason::ExplicitProviderMismatch,
            }
        }
        Some(_) if requested_provider.is_none() => RoutingPlan {
            provider: None,
            refusal_reason: RefusalReason::NoMatchingProvider,
            candidate_reason: CandidateReason::NotRequested,
        },
        Some(provider) => RoutingPlan {
            provider: Some(provider),
            refusal_reason: RefusalReason::UnsupportedLanguage,
            candidate_reason: CandidateReason::UnsupportedLanguage,
        },
        None => routing_plan(mode),
    }
}

impl RefactorPluginRuntime for StubRuntime {
    fn resolve(
        &self,
        request: ResolutionRequest<'_>,
    ) -> Result<CapabilityResolutionEnvelope, PluginError> {
        let language = SupportedLanguage::from_path(request.target_file());
        let language_name = language.map(SupportedLanguage::as_str);
        let requested_provider = request.explicit_provider();
        let selection_mode = if requested_provider.is_some() {
            SelectionMode::ExplicitProvider
        } else {
            SelectionMode::Automatic
        };
        let auto_context = AutoResolutionContext {
            capability: request.capability(),
            requested_provider,
            selection_mode,
        };

        let plan = explicit_routing_plan(self.routing, requested_provider);
        Ok(plan.provider.map_or_else(
            || {
                refused_resolution(RefusedResolution {
                    capability: request.capability(),
                    language: language_name,
                    requested_provider,
                    selection_mode,
                    refusal_reason: plan.refusal_reason,
                    candidates: refused_candidates(requested_provider, plan.candidate_reason),
                })
            },
            |provider| {
                resolve_auto_language(
                    &auto_context,
                    language_name,
                    provider,
                    refused_candidates(requested_provider, CandidateReason::UnsupportedLanguage),
                )
            },
        ))
    }

    fn execute(
        &self,
        _provider: &str,
        request: &PluginRequest,
    ) -> Result<PluginResponse, PluginError> {
        let file_payload = request
            .files()
            .first()
            .ok_or_else(|| PluginError::NotFound {
                name: String::from("file payload"),
            })?;

        match self.execution {
            RuntimeMode::DiffSuccess => Ok(PluginResponse::success(PluginOutput::Diff {
                content: routed_diff_for(file_payload.path()),
            })),
            RuntimeMode::RuntimeError => Err(PluginError::NotFound {
                name: String::from("rope"),
            }),
            RuntimeMode::MalformedDiff => Ok(PluginResponse::success(PluginOutput::Diff {
                content: routed_malformed_diff_for(file_payload.path()),
            })),
            RuntimeMode::EmptySuccess => Ok(PluginResponse::success(PluginOutput::Empty)),
        }
    }
}

#[cfg(test)]
mod tests {
    //! Unit tests for the stub routing policy.
    //!
    //! These cases reach the registry-backed branches that the handler's
    //! required-flag validation makes unreachable from a documented command
    //! without a provider.

    use std::path::Path;

    use rstest::rstest;
    use weaver_plugins::CapabilityId;

    use super::{RefactorPluginRuntime, RoutingMode, RuntimeMode, StubRuntime};
    use crate::dispatch::act::refactor::resolution::{
        CapabilityResolutionEnvelope,
        RefusalReason,
        ResolutionOutcome,
        ResolutionRequest,
        SelectionMode,
    };

    /// Resolves `file` against the stub in `mode` for `provider`.
    fn resolve(
        mode: RoutingMode,
        file: &str,
        provider: Option<&str>,
    ) -> CapabilityResolutionEnvelope {
        let runtime = StubRuntime {
            routing: mode,
            execution: RuntimeMode::DiffSuccess,
        };
        let request = ResolutionRequest::new(CapabilityId::RenameSymbol, Path::new(file), provider);
        runtime
            .resolve(request)
            .expect("stub resolution should not fail")
    }

    #[rstest]
    #[case::python_without_provider(RoutingMode::Python, "notes.py", None)]
    #[case::rust_without_provider(RoutingMode::Rust, "notes.rs", None)]
    fn an_omitted_provider_is_refused(
        #[case] mode: RoutingMode,
        #[case] file: &str,
        #[case] provider: Option<&str>,
    ) {
        let resolution = resolve(mode, file, provider);
        let details = resolution.details();

        assert_eq!(details.outcome, ResolutionOutcome::Refused);
        assert_eq!(
            details.refusal_reason,
            Some(RefusalReason::NoMatchingProvider)
        );
        assert!(details.selected_provider.is_none());
    }

    #[rstest]
    #[case::python_with_rust_analyzer(RoutingMode::Python, "notes.py", Some("rust-analyzer"))]
    #[case::rust_with_rope(RoutingMode::Rust, "notes.rs", Some("rope"))]
    fn a_mismatched_provider_is_refused(
        #[case] mode: RoutingMode,
        #[case] file: &str,
        #[case] provider: Option<&str>,
    ) {
        let resolution = resolve(mode, file, provider);
        let details = resolution.details();

        assert_eq!(details.outcome, ResolutionOutcome::Refused);
        assert_eq!(
            details.refusal_reason,
            Some(RefusalReason::ExplicitProviderMismatch)
        );
        assert!(details.selected_provider.is_none());
    }

    #[rstest]
    #[case::python_with_rope(RoutingMode::Python, "notes.py", "rope")]
    #[case::rust_with_rust_analyzer(RoutingMode::Rust, "notes.rs", "rust-analyzer")]
    fn a_matching_provider_is_selected(
        #[case] mode: RoutingMode,
        #[case] file: &str,
        #[case] provider: &str,
    ) {
        let resolution = resolve(mode, file, Some(provider));
        let details = resolution.details();

        assert_eq!(details.outcome, ResolutionOutcome::Selected);
        assert_eq!(details.selected_provider.as_deref(), Some(provider));
        assert_eq!(details.requested_provider.as_deref(), Some(provider));
        assert_eq!(details.selection_mode, SelectionMode::ExplicitProvider);
    }
}
