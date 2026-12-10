//! Integration tests binding the published provider migration guide to the
//! `act refactor` handler.
//!
//! Each case loads its invocation from the shipped guide, arranges the fixture
//! the guide names, and drives the real handler with the stub runtime. The
//! historical examples must fail during argument validation, before provider
//! resolution. The updated examples must resolve the documented provider and
//! emit the deprecation warning the guide quotes.

use camino::Utf8Path;
use rstest::rstest;
use serial_test::serial;
use tempfile::TempDir;

use super::{
    RefactorContext,
    ResponseWriter,
    handle,
    refactor_helpers::{
        builders::{build_backends, command_request},
        content::{original_content_for, routed_patch_path, updated_content_for},
        provider_migration::{argument_value, example_arguments, guide_example},
        stub_runtime::{RoutingMode, RuntimeMode, StubRuntime},
    },
};
use crate::{
    test_helpers::{ensure_same, ensure_same_ref, ensure_true},
    tests::support::fs as test_fs,
};

/// Outcome of one documented invocation.
struct DocumentedRun {
    /// Exit status reported by the handler.
    status: i32,
    /// Rendered dispatch error, when the handler rejected the request.
    error: Option<String>,
    /// Bytes written to the response writer.
    stream: String,
    /// Workspace-relative file named by the documented `--file` flag.
    target_file: String,
    /// Contents of the routed patch target after the handler returns.
    patched_content: String,
}

/// Runs a documented example against the handler with the stub runtime.
fn run_documented_example(identifier: &str, routing: RoutingMode) -> Result<DocumentedRun, String> {
    let example = guide_example(identifier)?;
    let arguments = example_arguments(&example)?;
    let file = argument_value(&arguments, "--file")
        .ok_or_else(|| format!("example '{identifier}' has no --file"))?;
    let target_file = file.to_owned();

    let workspace = TempDir::new().map_err(|error| format!("workspace: {error}"))?;
    let socket_dir = TempDir::new().map_err(|error| format!("socket dir: {error}"))?;
    arrange_routed_fixture(workspace.path(), Utf8Path::new(file))?;

    let request = command_request(arguments);
    let runtime = StubRuntime {
        routing,
        execution: RuntimeMode::DiffSuccess,
    };
    let mut output = Vec::new();
    let mut writer = ResponseWriter::new(&mut output);
    let mut backends = build_backends(&socket_dir.path().join("socket.sock"));

    let result = handle(
        &request,
        &mut writer,
        RefactorContext {
            backends: &mut backends,
            workspace_root: workspace.path(),
            runtime: &runtime,
        },
    );

    let (status, error) = match result {
        Ok(dispatch) => (dispatch.status, None),
        Err(dispatch_error) => (
            dispatch_error.exit_status(),
            Some(dispatch_error.to_string()),
        ),
    };

    let patch_file = routed_patch_path(Utf8Path::new(&target_file).as_std_path());
    let patched_content =
        test_fs::read_to_string(workspace.path().join(patch_file)).map_err(|read_error| {
            format!(
                "read routed patch target '{}': {read_error}",
                patch_file.display()
            )
        })?;

    Ok(DocumentedRun {
        status,
        error,
        stream: String::from_utf8(output)
            .map_err(|utf8_error| format!("response utf8: {utf8_error}"))?,
        target_file,
        patched_content,
    })
}

/// Writes the original fixture content for the target and its routed patch path.
///
/// The stub runtime builds the diff from the target file's language, so both
/// paths must start from the target's original content; the patch header names
/// the routed path, which is where the diff is applied.
fn arrange_routed_fixture(workspace: &std::path::Path, target: &Utf8Path) -> Result<(), String> {
    let content = original_content_for(target.as_std_path());
    write_fixture(workspace, target, content)?;
    let patch_path = routed_patch_path(target.as_std_path());
    if patch_path != target.as_std_path() {
        let patch_utf8 = Utf8Path::from_path(patch_path)
            .ok_or_else(|| format!("patch path is not UTF-8: {}", patch_path.display()))?;
        write_fixture(workspace, patch_utf8, content)?;
    }
    Ok(())
}

/// Writes one fixture file, creating missing parent directories.
fn write_fixture(
    workspace: &std::path::Path,
    relative: &Utf8Path,
    content: &str,
) -> Result<(), String> {
    let path = workspace.join(relative.as_std_path());
    if let Some(parent) = path.parent() {
        test_fs::create_dir_all(parent)
            .map_err(|error| format!("create fixture directory: {error}"))?;
    }
    test_fs::write(&path, content).map_err(|error| {
        format!(
            "write fixture {}: {error}",
            relative.as_std_path().display()
        )
    })
}

#[rstest]
#[case::python_before("provider-migration-python-before", RoutingMode::Python)]
#[case::rust_before("provider-migration-rust-before", RoutingMode::Rust)]
// FIXME(`#148`): `#[serial]` required until global AtomicU64 metrics statics are
// replaced with an encapsulated metrics actor or registry.
#[serial]
fn historical_examples_fail_before_provider_resolution(
    #[case] identifier: &str,
    #[case] routing: RoutingMode,
) -> Result<(), String> {
    let run = run_documented_example(identifier, routing)?;

    ensure_same(run.status, 1, "historical command status")?;
    let error = run
        .error
        .ok_or("historical command should return a dispatch error")?;
    let detail = format!("missing-provider diagnostic, got: {error}");
    ensure_true(error.contains("requires --provider <plugin>"), &detail)?;
    ensure_true(
        run.stream.is_empty(),
        "no resolution output before validation",
    )?;

    let expected = original_content_for(Utf8Path::new(&run.target_file).as_std_path());
    ensure_same_ref(
        run.patched_content.as_str(),
        expected,
        "unchanged routed patch target",
    )
}

#[rstest]
#[case::python("provider-migration-python-after", RoutingMode::Python, "rope")]
#[case::rust("provider-migration-rust-after", RoutingMode::Rust, "rust-analyzer")]
// FIXME(`#148`): `#[serial]` required until global AtomicU64 metrics statics are
// replaced with an encapsulated metrics actor or registry.
#[serial]
fn updated_examples_resolve_the_documented_provider(
    #[case] identifier: &str,
    #[case] routing: RoutingMode,
    #[case] provider: &str,
) -> Result<(), String> {
    let run = run_documented_example(identifier, routing)?;

    if run.status != 0 {
        return Err(format!(
            "expected updated command status 0, got {}; error={:?}; stream={}",
            run.status, run.error, run.stream
        ));
    }

    // The resolution envelope is nested in the JSONL `data` string, so its
    // quotes reach the transcript escaped.
    let selected = format!("\\\"selected_provider\\\":\\\"{provider}\\\"");
    ensure_true(run.stream.contains(selected.as_str()), selected.as_str())?;
    let requested = format!("\\\"requested_provider\\\":\\\"{provider}\\\"");
    ensure_true(run.stream.contains(requested.as_str()), requested.as_str())?;
    let explicit = "\\\"selection_mode\\\":\\\"explicit_provider\\\"";
    ensure_true(run.stream.contains(explicit), explicit)?;

    let expected = updated_content_for(Utf8Path::new(&run.target_file).as_std_path());
    ensure_same_ref(
        run.patched_content.as_str(),
        expected,
        "updated routed patch target",
    )?;

    let warning = guide_example("provider-migration-offset-warning")?;
    ensure_true(
        run.stream.contains(warning.body()),
        "documented deprecation warning",
    )
}
