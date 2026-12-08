//! Contract tests for the `rename-symbol` request mapping.
//!
//! These cases verify that `act refactor` translates operator input into the
//! plugin request shape expected by rename-capable backends, including URI,
//! position, and trailing argument handling.
//!
//! Keep this module focused on request-construction stability. Broader handler
//! outcomes, capability resolution, rollback behaviour, and lower-level
//! argument parsing are covered by the sibling `tests`, `resolution_tests`,
//! `rollback_tests`, and other refactor test modules.

use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};

use rstest::{fixture, rstest};
use serial_test::serial;
use tempfile::TempDir;
use url::Url;
use weaver_plugins::{CapabilityId, PluginError, PluginOutput, PluginRequest, PluginResponse};
use weaver_test_macros::allow_fixture_expansion_lints;

use crate::{
    dispatch::act::refactor::{
        RefactorContext,
        RefactorPluginRuntime,
        ResponseWriter,
        handle,
        refactor_helpers::builders::{build_backends, command_request},
        resolution::{
            CandidateEvaluation,
            CapabilityResolutionDetails,
            CapabilityResolutionEnvelope,
            ResolutionOutcome,
            ResolutionRequest,
            SelectionMode,
        },
        rust_analyzer_manifest,
    },
    test_helpers::{ensure_same, ensure_true},
    tests::support::fs as test_fs,
};

struct InspectingRuntime {
    captured: Mutex<Option<PluginRequest>>,
    response: PluginResponse,
    provider: &'static str,
    language: &'static str,
}

impl RefactorPluginRuntime for InspectingRuntime {
    fn resolve(
        &self,
        _request: ResolutionRequest<'_>,
    ) -> Result<CapabilityResolutionEnvelope, PluginError> {
        Ok(CapabilityResolutionEnvelope::from_details(
            CapabilityResolutionDetails {
                capability: CapabilityId::RenameSymbol,
                language: Some(String::from(self.language)),
                requested_provider: Some(String::from(self.provider)),
                selected_provider: Some(String::from(self.provider)),
                selection_mode: SelectionMode::ExplicitProvider,
                outcome: ResolutionOutcome::Selected,
                refusal_reason: None,
                candidates: vec![CandidateEvaluation {
                    provider: String::from(self.provider),
                    accepted: true,
                    reason: super::resolution::CandidateReason::MatchedLanguageAndCapability,
                }],
            },
        ))
    }

    fn execute(
        &self,
        _provider: &str,
        request: &PluginRequest,
    ) -> Result<PluginResponse, PluginError> {
        let mut guard = self
            .captured
            .lock()
            .map_err(|error| PluginError::NotFound {
                name: format!("lock poisoned: {error}"),
            })?;
        *guard = Some(request.clone());
        Ok(self.response.clone())
    }
}

const NOTES_DIFF: &str = concat!(
    "diff --git a/notes.txt b/notes.txt\n",
    "<<<<<<< SEARCH\n",
    "hello world\n",
    "=======\n",
    "hello woven\n",
    ">>>>>>> REPLACE\n",
);

#[allow_fixture_expansion_lints]
#[fixture]
fn socket_dir() -> Result<TempDir, String> {
    TempDir::new().map_err(|e| format!("failed to create socket dir: {e}"))
}

struct RenameDispatch<'a> {
    file: &'a str,
    provider: &'static str,
    language: &'static str,
    position: Option<&'a str>,
    extra_args: Vec<String>,
    socket_dir: &'a TempDir,
}

/// The rename-specific slice of a captured plugin request.
struct RenameArguments {
    operation: String,
    uri: Option<String>,
    position: Option<String>,
    new_name: Option<String>,
    has_offset: bool,
}

struct RenameContractCase {
    file: &'static str,
    provider: &'static str,
    language: &'static str,
    position_argument: Option<&'static str>,
    extra_args: Vec<String>,
    position: Option<&'static str>,
    new_name: Option<&'static str>,
}

/// Dispatches a rename request through the handler and returns the captured
/// `PluginRequest` for inspection.
fn dispatch_inspecting_rename(
    config: RenameDispatch<'_>,
) -> Result<(PluginRequest, PathBuf, String), String> {
    let workspace = TempDir::new().map_err(|e| format!("workspace: {e}"))?;
    let file_path = workspace.path().join(config.file);
    test_fs::write(&file_path, "hello world\n").map_err(|e| format!("write: {e}"))?;
    let runtime = InspectingRuntime {
        captured: Mutex::new(None),
        response: PluginResponse::success(PluginOutput::Diff {
            content: NOTES_DIFF.replace("notes.txt", config.file),
        }),
        provider: config.provider,
        language: config.language,
    };
    let mut args = vec![
        String::from("--provider"),
        String::from(config.provider),
        String::from("--refactoring"),
        String::from("rename"),
        String::from("--file"),
        String::from(config.file),
    ];
    if let Some(position) = config.position {
        args.push(String::from("--position"));
        args.push(position.to_owned());
    }
    args.extend(config.extra_args);
    let request = command_request(args);
    let socket_path = config.socket_dir.path().join("socket.sock");
    let mut backends = build_backends(&socket_path);
    let mut output = Vec::new();
    let mut writer = ResponseWriter::new(&mut output);
    handle(
        &request,
        &mut writer,
        RefactorContext {
            backends: &mut backends,
            workspace_root: workspace.path(),
            runtime: &runtime,
        },
    )
    .map_err(|e| format!("dispatch result: {e}"))?;

    let captured = runtime
        .captured
        .into_inner()
        .map_err(|error| format!("captured request lock poisoned: {error}"))?
        .ok_or_else(|| String::from("request should be captured"))?;
    let response_stream = String::from_utf8(output).map_err(|e| format!("response utf8: {e}"))?;
    Ok((captured, file_path, response_stream))
}

/// Projects the captured request onto the fields the rename contract pins down.
fn rename_arguments(request: &PluginRequest) -> RenameArguments {
    let args = request.arguments();
    let string_argument = |key: &str| {
        args.get(key)
            .and_then(|value| value.as_str())
            .map(str::to_owned)
    };
    RenameArguments {
        operation: request.operation().to_owned(),
        uri: string_argument("uri"),
        position: string_argument("position"),
        new_name: string_argument("new_name"),
        has_offset: args.contains_key("offset"),
    }
}

/// Builds the `file://` URI the handler is expected to send for `path`.
fn file_uri(path: &Path) -> Result<String, String> {
    Url::from_file_path(path)
        .map_err(|()| format!("failed to build URI for '{}'", path.display()))
        .map(|uri| uri.to_string())
}

#[rstest]
#[case(RenameContractCase {
    file: "notes.py",
    provider: "rope",
    language: "python",
    position_argument: Some("1:5"),
    extra_args: vec![String::from("new_name=woven")],
    position: Some("4"),
    new_name: Some("woven"),
})]
#[case(RenameContractCase {
    file: "notes.py",
    provider: "rope",
    language: "python",
    position_argument: Some("1:5"),
    extra_args: vec![
        String::from("uri=stale_value"),
        String::from("new_name=woven"),
    ],
    position: Some("4"),
    new_name: Some("woven"),
})]
#[case(RenameContractCase {
    file: "notes.rs",
    provider: "rust-analyzer",
    language: "rust",
    position_argument: Some("1:5"),
    extra_args: vec![String::from("new_name=woven")],
    position: Some("4"),
    new_name: Some("woven"),
})]
// FIXME(`#148`): `#[serial]` required until global AtomicU64 metrics statics are
// replaced with an encapsulated metrics actor or registry.
#[serial]
fn handler_rename_contract_parametrised(
    socket_dir: Result<TempDir, String>,
    #[case] case: RenameContractCase,
) -> Result<(), String> {
    let dir = socket_dir?;
    let (plugin_request, file_path, _response_stream) =
        dispatch_inspecting_rename(RenameDispatch {
            file: case.file,
            provider: case.provider,
            language: case.language,
            position: case.position_argument,
            extra_args: case.extra_args,
            socket_dir: &dir,
        })?;
    let expected_uri = file_uri(&file_path)?;
    let arguments = rename_arguments(&plugin_request);

    ensure_same(arguments.operation.as_str(), "rename-symbol", "operation")?;
    ensure_same(
        arguments.uri.as_deref(),
        Some(expected_uri.as_str()),
        "request URI",
    )?;
    ensure_same(arguments.position.as_deref(), case.position, "position")?;
    ensure_true(!arguments.has_offset, "no offset flag")?;
    ensure_same(arguments.new_name.as_deref(), case.new_name, "new name")
}

#[rstest]
// FIXME(`#148`): `#[serial]` required until global AtomicU64 metrics statics are
// replaced with an encapsulated metrics actor or registry.
#[serial]
fn handler_rejects_conflicting_offset_and_position(
    socket_dir: Result<TempDir, String>,
) -> Result<(), String> {
    let dir = socket_dir?;
    let error = dispatch_inspecting_rename(RenameDispatch {
        file: "notes.py",
        provider: "rope",
        language: "python",
        position: Some("1:5"),
        extra_args: vec![String::from("offset=4"), String::from("new_name=woven")],
        socket_dir: &dir,
    })
    .expect_err("rename request should reject conflicting offset and position");

    ensure_true(
        error.contains("must not supply both '--position' and deprecated 'offset='"),
        "conflicting offset and position to be rejected",
    )
}

#[rstest]
// FIXME(`#148`): `#[serial]` required until global AtomicU64 metrics statics are
// replaced with an encapsulated metrics actor or registry.
#[serial]
fn handler_rejects_missing_position(socket_dir: Result<TempDir, String>) -> Result<(), String> {
    let dir = socket_dir?;
    let error = dispatch_inspecting_rename(RenameDispatch {
        file: "notes.py",
        provider: "rope",
        language: "python",
        position: None,
        extra_args: vec![String::from("new_name=woven")],
        socket_dir: &dir,
    })
    .expect_err("rename request should require --position");

    ensure_true(
        error.contains("--position <line:col>"),
        "missing position to be rejected",
    )
}

#[rstest]
// FIXME(`#148`): `#[serial]` required until global AtomicU64 metrics statics are
// replaced with an encapsulated metrics actor or registry.
#[serial]
fn handler_accepts_deprecated_offset_without_position(
    socket_dir: Result<TempDir, String>,
) -> Result<(), String> {
    let dir = socket_dir?;
    let (plugin_request, _, response_stream) = dispatch_inspecting_rename(RenameDispatch {
        file: "notes.py",
        provider: "rope",
        language: "python",
        position: None,
        extra_args: vec![String::from("offset=4"), String::from("new_name=woven")],
        socket_dir: &dir,
    })?;

    let args = plugin_request.arguments();
    ensure_same(
        args.get("position").and_then(|value| value.as_str()),
        Some("4"),
        "converted position",
    )?;
    ensure_true(!args.contains_key("offset"), "offset flag to be dropped")?;
    ensure_true(
        response_stream.contains("Warning: 'offset=' is deprecated"),
        "deprecation warning",
    )
}

#[test]
fn rust_analyzer_manifest_declares_rename_symbol_capability() {
    let manifest = rust_analyzer_manifest(std::path::PathBuf::from(
        "/usr/bin/weaver-plugin-rust-analyzer",
    ));

    assert_eq!(manifest.capabilities(), &[CapabilityId::RenameSymbol]);
}
