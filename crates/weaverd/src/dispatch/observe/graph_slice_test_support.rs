//! Fixtures and fallible helpers shared by the `observe graph-slice` tests.
//!
//! Every helper here propagates failure to the calling test so panics stay in
//! test bodies, where the reported line number is useful.

use std::path::Path;

use camino::Utf8PathBuf;
use rstest::fixture;
use serde_json::Value;
use tempfile::TempDir;
use url::Url;
use weaver_cards::{DEFAULT_CACHE_CAPACITY, DetailLevel};
use weaver_config::{CapabilityMatrix, Config, SocketEndpoint};

use crate::{
    backends::FusionBackends,
    dispatch::{
        observe::graph_slice::handle,
        request::CommandRequest,
        response::ResponseWriter,
        workspace::WorkspaceBoundary,
    },
    semantic_provider::SemanticBackendProvider,
    tests::support::fs as test_fs,
};

#[fixture]
pub(crate) fn backends_fixture()
-> Result<(FusionBackends<SemanticBackendProvider>, TempDir), String> {
    let dir = TempDir::new().map_err(|error| format!("create temp dir: {error}"))?;
    let socket_path = dir
        .path()
        .join("socket.sock")
        .to_string_lossy()
        .into_owned();
    let config = Config {
        daemon_socket: SocketEndpoint::unix(socket_path),
        ..Config::default()
    };
    let provider =
        SemanticBackendProvider::new(CapabilityMatrix::default(), DEFAULT_CACHE_CAPACITY);
    Ok((FusionBackends::new(config, provider), dir))
}

pub(crate) fn write_source(
    temp_dir: &TempDir,
    name: &str,
    content: &str,
) -> Result<Utf8PathBuf, String> {
    let raw_path = temp_dir.path().join(name);
    let path = Utf8PathBuf::from_path_buf(raw_path)
        .map_err(|rejected| format!("fixture path should be UTF-8: {rejected:?}"))?;
    test_fs::write(&path, content).map_err(|error| error.to_string())?;
    Ok(path)
}

pub(crate) fn make_request(arguments: &[&str]) -> Result<CommandRequest, String> {
    let payload = serde_json::json!({
        "command": {"domain": "observe", "operation": "graph-slice"},
        "arguments": arguments,
    });
    let json =
        serde_json::to_vec(&payload).map_err(|error| format!("serialise request: {error}"))?;
    crate::dispatch::request::parse(&json).map_err(|error| format!("request: {error}"))
}

pub(crate) fn response_payload(output: Vec<u8>) -> Result<Value, String> {
    let response = String::from_utf8(output).map_err(|error| format!("utf8: {error}"))?;
    let mut stdout_data = None;
    for line in response.lines() {
        let envelope: Value =
            serde_json::from_str(line).map_err(|error| format!("envelope: {error}"))?;
        if envelope.get("stream").and_then(|value| value.as_str()) == Some("stdout") {
            stdout_data = Some(
                envelope
                    .get("data")
                    .and_then(|value| value.as_str())
                    .ok_or_else(|| "stdout data".to_owned())?
                    .to_owned(),
            );
            break;
        }
    }
    let data = stdout_data.ok_or_else(|| "no stdout envelope".to_owned())?;
    serde_json::from_str(&data).map_err(|error| format!("payload: {error}"))
}

pub(crate) fn detail_value(detail: DetailLevel) -> &'static str {
    match detail {
        DetailLevel::Minimal => "minimal",
        DetailLevel::Signature => "signature",
        DetailLevel::Structure => "structure",
        DetailLevel::Semantic => "semantic",
        _ => "full",
    }
}

/// Creates a symlink named `link_name` inside `workspace_root`.
#[cfg(unix)]
pub(crate) fn symlink_inside(
    workspace_root: &Path,
    target: &Path,
    link_name: &str,
) -> Result<(), String> {
    let (dir, name) = crate::cap_fs::open_parent_dir(&workspace_root.join(link_name))
        .map_err(|error| format!("open workspace directory: {error}"))?;
    dir.symlink_contents(target, name)
        .map_err(|error| format!("create symlink: {error}"))
}

/// Opens `root` as the workspace boundary a test dispatches against.
pub(crate) fn open_workspace(root: &Path) -> Result<WorkspaceBoundary, String> {
    WorkspaceBoundary::open(root.to_path_buf())
        .map_err(|error| format!("open workspace boundary: {error}"))
}

pub(crate) fn dispatch_payload(
    request: &CommandRequest,
    backends: &mut FusionBackends<SemanticBackendProvider>,
    workspace_root: &Path,
) -> Result<(i32, Value), String> {
    let workspace = open_workspace(workspace_root)?;
    let mut output = Vec::new();
    let mut writer = ResponseWriter::new(&mut output);
    let result = handle(request, &mut writer, backends, &workspace)
        .map_err(|error| format!("dispatch fails: {error}"))?;
    response_payload(output).map(|payload| (result.status, payload))
}

/// A source fixture plus the graph-slice arguments that follow `--uri`.
pub(crate) struct SourceRequest<'a> {
    pub(crate) temp_dir: &'a TempDir,
    pub(crate) filename: &'a str,
    pub(crate) content: &'a str,
    pub(crate) arguments: &'a [&'a str],
}

/// Writes the fixture and builds the request that targets it.
pub(crate) fn prepare_request(source: &SourceRequest<'_>) -> Result<CommandRequest, String> {
    let path = write_source(source.temp_dir, source.filename, source.content)?;
    let uri = Url::from_file_path(&path)
        .map_err(|()| "file uri".to_owned())?
        .to_string();
    let mut arguments = vec!["--uri", uri.as_str()];
    arguments.extend_from_slice(source.arguments);
    make_request(&arguments)
}

/// Writes the fixture, dispatches it, and returns the status and payload.
pub(crate) fn dispatch_source(
    backends: &mut FusionBackends<SemanticBackendProvider>,
    source: &SourceRequest<'_>,
) -> Result<(i32, Value), String> {
    let request = prepare_request(source)?;
    dispatch_payload(&request, backends, source.temp_dir.path())
}

/// Renders `count` distinct single-symbol functions as Rust source.
///
/// The rendering keeps every function on a single non-blank line so callers can
/// reason about the number of discovery positions a fixture produces.
pub(crate) fn render_functions(count: usize) -> String {
    (0..count).fold(String::new(), |mut source, index| {
        source.push_str("fn item_");
        source.push_str(&index.to_string());
        source.push_str("() {}\n");
        source
    })
}

/// Renders `count` single-symbol functions separated by blank lines.
///
/// A fixture built this way has `count` non-blank lines and
/// `count * (1 + blanks_between)` lines in total, so a test can tell a reported
/// total line count apart from a reported non-blank count. With
/// `blanks_between == 0` this is exactly [`render_functions`].
pub(crate) fn render_padded_functions(count: usize, blanks_between: usize) -> String {
    (0..count).fold(String::new(), |mut source, index| {
        source.push_str("fn item_");
        source.push_str(&index.to_string());
        source.push_str("() {}\n");
        for _ in 0..blanks_between {
            source.push('\n');
        }
        source
    })
}
