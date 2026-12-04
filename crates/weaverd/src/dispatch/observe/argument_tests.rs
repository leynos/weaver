//! Invalid-argument coverage for the `observe graph-slice` dispatch handler.

use rstest::rstest;
use tempfile::TempDir;
use url::Url;

use super::{
    FusionBackends,
    SemanticBackendProvider,
    support::{backends_fixture, make_request},
};
use crate::dispatch::{
    errors::DispatchError,
    observe::graph_slice::handle,
    response::ResponseWriter,
};

/// Asserts a dispatch attempt failed with an `InvalidArguments` error whose
/// message mentions every expected fragment.
macro_rules! assert_invalid_arguments {
    ($result:expr, $($expected:expr),+ $(,)?) => {{
        match $result {
            Ok(_) => panic!("expected invalid arguments error, dispatch succeeded"),
            Err(DispatchError::InvalidArguments { message }) => {
                $(
                    assert!(
                        message.contains($expected),
                        "expected invalid-arguments message to contain {:?}, got: {message}",
                        $expected
                    );
                )+
            }
            Err(other) => panic!("expected invalid arguments error, got: {other:?}"),
        }
    }};
}

#[rstest]
#[case(&["--position", "10:5"], "missing required argument: --uri")]
#[case(
    &["--uri", "file:///src/main.rs", "--position", "bad"],
    "invalid argument value for --position"
)]
#[case(
    &["--uri", "https://example.com/main.rs", "--position", "1:1"],
    "expected a file URI"
)]
#[case(
    &["--uri", "file:///src/main.rs", "--position", "1:1", "--max-cards", "0"],
    "--max-cards must be >= 1"
)]
#[case(&["--uri", "file://%zz", "--position", "1:1"], "invalid URI")]
fn invalid_arguments_return_dispatch_error(
    backends_fixture: Result<(FusionBackends<SemanticBackendProvider>, TempDir), String>,
    #[case] arguments: &[&str],
    #[case] expected_substring: &str,
) -> Result<(), String> {
    let (mut backends, temp_dir) = backends_fixture?;
    let request = make_request(arguments)?;
    let mut buffer = Vec::new();
    let mut writer = ResponseWriter::new(&mut buffer);

    let result = handle(&request, &mut writer, &mut backends, temp_dir.path());

    assert_invalid_arguments!(result, expected_substring);
    Ok(())
}

#[rstest]
fn missing_source_file_returns_invalid_arguments(
    backends_fixture: Result<(FusionBackends<SemanticBackendProvider>, TempDir), String>,
) -> Result<(), String> {
    let (mut backends, temp_dir) = backends_fixture?;
    let path = temp_dir.path().join("missing.rs");
    let uri = Url::from_file_path(&path).expect("file uri").to_string();
    let request = make_request(&["--uri", &uri, "--position", "1:1"])?;
    let mut buffer = Vec::new();
    let mut writer = ResponseWriter::new(&mut buffer);

    let result = handle(&request, &mut writer, &mut backends, temp_dir.path());

    assert_invalid_arguments!(result, "unable to read source file", "missing.rs");
    Ok(())
}

/// A symlink planted inside the workspace must not expose a target outside it.
///
/// The boundary check runs after canonicalisation, so the rejection is based on
/// where the link really points. The error must name only the link's final
/// component; echoing the absolute path would leak the daemon's directory
/// layout to the client.
#[cfg(unix)]
#[rstest]
fn symlink_escaping_workspace_returns_invalid_arguments(
    backends_fixture: Result<(FusionBackends<SemanticBackendProvider>, TempDir), String>,
) -> Result<(), String> {
    let (mut backends, workspace) = backends_fixture?;
    let outside = TempDir::new().map_err(|error| format!("create outside dir: {error}"))?;
    let outside_file = outside.path().join("secret.rs");
    crate::tests::support::fs::write(&outside_file, "fn secret() {}\n")
        .map_err(|error| format!("write outside file: {error}"))?;
    let link_path = workspace.path().join("escape.rs");
    let (workspace_dir, link_name) = crate::cap_fs::open_parent_dir(&link_path)
        .map_err(|error| format!("open workspace directory: {error}"))?;
    workspace_dir
        .symlink_contents(&outside_file, &link_name)
        .map_err(|error| format!("create symlink: {error}"))?;
    let uri = Url::from_file_path(&link_path)
        .map_err(|()| "file uri".to_owned())?
        .to_string();
    let request = make_request(&["--uri", &uri, "--position", "1:4"])?;
    let mut buffer = Vec::new();
    let mut writer = ResponseWriter::new(&mut buffer);

    let message = match handle(&request, &mut writer, &mut backends, workspace.path()) {
        Err(DispatchError::InvalidArguments { message }) => message,
        Ok(_) => {
            return Err(String::from(
                "expected an invalid-arguments error, dispatch succeeded",
            ));
        }
        Err(other) => {
            return Err(format!(
                "expected an invalid-arguments error, got: {other:?}"
            ));
        }
    };

    if !message.contains("path resolves outside workspace boundary") {
        return Err(format!(
            "error must report the boundary violation, got: {message}"
        ));
    }
    if !message.contains("escape.rs") {
        return Err(format!(
            "error must name the offending file, got: {message}"
        ));
    }
    let absolute_link = link_path.to_string_lossy();
    if message.contains(absolute_link.as_ref()) {
        return Err(format!(
            "error must not expose the absolute link path, got: {message}"
        ));
    }
    let absolute_workspace = workspace.path().to_string_lossy();
    if message.contains(absolute_workspace.as_ref()) {
        return Err(format!(
            "error must not expose the absolute workspace path, got: {message}"
        ));
    }
    Ok(())
}
