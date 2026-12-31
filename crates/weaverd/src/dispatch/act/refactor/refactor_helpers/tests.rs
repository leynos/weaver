//! Contract tests for the shared `act refactor` test helpers.
//!
//! This module checks the `builders`, `content` and `resolutions` helpers in
//! `refactor_helpers`. It is compiled only under `cfg(test)`, as wired from
//! `refactor_helpers.rs`. Behaviour scenarios use these helpers, so these
//! tests detect a changed helper contract independently of plugin execution.

use std::path::Path;

use rstest::rstest;
use weaver_config::SocketEndpoint;
use weaver_plugins::CapabilityId;

use super::{builders, content, resolutions};
use crate::dispatch::act::refactor::resolution::{
    CandidateReason,
    RefusalReason,
    ResolutionOutcome,
    SelectionMode,
};

#[test]
fn request_builders_replace_even_unrelated_command_state() {
    let mut request = builders::command_request(vec![String::from("first")]);
    assert_eq!(request.command.domain, "act", "initial domain");
    assert_eq!(request.command.operation, "refactor", "initial operation");
    assert_eq!(request.arguments, ["first"], "initial arguments");
    assert!(request.patch.is_none(), "initial patch");

    request.command.domain = String::from("observe");
    request.command.operation = String::from("get-card");
    request.patch = Some(String::from("stale"));
    builders::configure_request(&mut request, vec![String::from("second")]);
    assert_eq!(request.command.domain, "act", "restored domain");
    assert_eq!(request.command.operation, "refactor", "restored operation");
    assert_eq!(request.arguments, ["second"], "replacement arguments");
    assert!(request.patch.is_none(), "stale patch must be discarded");
}

#[test]
fn backends_use_the_supplied_socket() {
    let socket = "fixture.sock";
    let backends = builders::build_backends(Path::new(socket));
    assert_eq!(
        backends.config().daemon_socket,
        SocketEndpoint::unix(socket),
        "fixture socket"
    );
}

#[rstest]
#[case("a.py", content::FileKind::Python, "old_name = 1", "notes.txt")]
#[case("a.rs", content::FileKind::Rust, "let old_name = 1;", "notes.txt")]
#[case("a.xyz", content::FileKind::Other, "hello world", "a.xyz")]
fn routed_diffs_preserve_source_kind_and_change_only_the_header(
    #[case] file: &str,
    #[case] kind: content::FileKind,
    #[case] fragment: &str,
    #[case] target: &str,
) {
    let path = Path::new(file);
    assert_eq!(
        std::mem::discriminant(&content::classify_file(path)),
        std::mem::discriminant(&kind),
        "file kind for {file}"
    );
    let before = content::original_content_for(path);
    let after = content::updated_content_for(path);
    assert!(before.contains(fragment), "source fixture for {file}");
    assert_eq!(
        after,
        before
            .replace("old_name", "woven")
            .replace("world", "woven"),
        "rename for {file}"
    );
    assert_eq!(
        content::routed_patch_path(path),
        Path::new(target),
        "routing"
    );
    let body = format!("<<<<<<< SEARCH\n{before}=======\n{after}>>>>>>> REPLACE\n");
    assert_eq!(
        content::routed_diff_for(path),
        format!("diff --git a/{target} b/{target}\n{body}"),
        "complete header"
    );
    assert_eq!(
        content::routed_malformed_diff_for(path),
        format!("diff --git a/{target}\n{body}"),
        "missing destination"
    );
}

#[rstest]
#[case(Some("python"), ResolutionOutcome::Selected)]
#[case(None, ResolutionOutcome::Refused)]
fn automatic_resolution_reports_the_candidate_decision(
    #[case] language: Option<&'static str>,
    #[case] outcome: ResolutionOutcome,
) {
    let context = resolutions::AutoResolutionContext {
        capability: CapabilityId::RenameSymbol,
        requested_provider: None,
        selection_mode: SelectionMode::Automatic,
    };
    let rejected = resolutions::rejected_candidate("rope", CandidateReason::UnsupportedLanguage);
    assert_eq!(rejected.provider, "rope", "rejected provider");
    assert!(!rejected.accepted, "candidate must be rejected");
    assert_eq!(
        rejected.reason,
        CandidateReason::UnsupportedLanguage,
        "reason"
    );
    let envelope = resolutions::resolve_auto_language(&context, language, "rope", vec![rejected]);
    let details = envelope.details();
    assert_eq!(details.outcome, outcome, "resolution outcome");
    assert_eq!(details.language.as_deref(), language, "language");
    assert_eq!(
        details.selected_provider(),
        language.map(|_| "rope"),
        "provider"
    );
    assert_eq!(
        details.refusal_reason,
        language
            .is_none()
            .then_some(RefusalReason::UnsupportedLanguage),
        "refusal"
    );
    let [candidate] = details.candidates.as_slice() else {
        panic!("expected exactly one candidate");
    };
    assert_eq!(candidate.accepted, language.is_some(), "acceptance");
}
