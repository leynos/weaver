//! Exercise both sides of the host exchange without spawning a server.

use std::io::BufReader;

use rstest::rstest;

use super::*;
use crate::protocol::PluginOutput;

#[test]
fn host_round_trip() -> anyhow::Result<()> {
    let request = PluginRequest::new("rename-symbol", vec![]);
    let encoded = encode_request("test", &request)?;
    let expected = PluginResponse::success(PluginOutput::Diff {
        content: "漢🎄\n\"".repeat(4096),
    });
    let mut output = Vec::new();
    let mut matched = false;
    dispatch(
        &mut encoded.as_slice(),
        &mut output,
        |decoded| {
            matched = decoded == &request;
            expected.clone()
        },
        |_| PluginResponse::failure(vec![]),
    )?;
    let actual = read_response("test", &mut BufReader::with_capacity(3, output.as_slice()))?;
    anyhow::ensure!(matched, "request changed in transit");
    anyhow::ensure!(actual == expected, "response changed in transit");
    Ok(())
}

#[rstest]
#[case(REQUEST_LIMIT)]
#[case(RESPONSE_LIMIT)]
fn encoded_limit_counts_escape_and_lf(#[case] limit: usize) -> anyhow::Result<()> {
    let mut content = String::from("\n");
    content.push_str(&"x".repeat(limit - 5));
    let bytes = encode(&content, limit, "test", "response")?;
    anyhow::ensure!(
        bytes.len() == limit,
        "two quotes, escaped LF and terminal LF"
    );
    content.push('x');
    anyhow::ensure!(
        encode(&content, limit, "test", "response").is_err(),
        "oversized record published"
    );
    Ok(())
}

#[test]
fn oversized_success_is_never_a_patch() -> anyhow::Result<()> {
    let response = PluginResponse::success(PluginOutput::Diff {
        content: String::from("patch"),
    });
    let mut bytes = serde_json::to_vec(&response)?;
    bytes.resize(RESPONSE_LIMIT, b' ');
    bytes.push(b'\n');
    anyhow::ensure!(
        matches!(
            read_response("test", &mut bytes.as_slice()),
            Err(PluginError::InvalidOutput { .. })
        ),
        "oversized success accepted"
    );
    Ok(())
}

#[test]
fn production_budgets_are_stable() {
    assert_eq!(REQUEST_LIMIT, 8 * 1024 * 1024);
    assert_eq!(RESPONSE_LIMIT, 24 * 1024 * 1024);
}

#[rstest]
#[case(REQUEST_LIMIT + 1, true)]
#[case(RESPONSE_LIMIT, true)]
#[case(RESPONSE_LIMIT + 1, false)]
fn dispatch_and_host_share_the_response_budget(
    #[case] size: usize,
    #[case] admitted: bool,
) -> anyhow::Result<()> {
    let empty = PluginResponse::success(PluginOutput::Diff {
        content: String::new(),
    });
    let overhead = serde_json::to_vec(&empty)?.len() + 1;
    let response = PluginResponse::success(PluginOutput::Diff {
        content: "x".repeat(size - overhead),
    });
    let request = serde_json::to_vec(&PluginRequest::new("rename-symbol", vec![]))?;
    let mut output = Vec::new();
    let result = dispatch(
        &mut request.as_slice(),
        &mut output,
        |_| response.clone(),
        |_| PluginResponse::failure(vec![]),
    );
    if admitted {
        anyhow::ensure!(result.is_ok(), "admitted response refused");
        anyhow::ensure!(output.len() == size, "encoded boundary changed");
        anyhow::ensure!(read_response("test", &mut output.as_slice())? == response);
    } else {
        anyhow::ensure!(matches!(result, Err(PluginDispatchError::Serialize { .. })));
        anyhow::ensure!(output.is_empty(), "refused response prefix published");
        let mut oversized = serde_json::to_vec(&response)?;
        oversized.push(b'\n');
        anyhow::ensure!(matches!(
            read_response("test", &mut oversized.as_slice()),
            Err(PluginError::InvalidOutput { .. })
        ));
    }
    Ok(())
}

#[test]
fn oversized_request_is_refused_before_sandbox_launch() {
    use crate::{
        PluginKind,
        PluginManifest,
        PluginMetadata,
        process::SandboxExecutor,
        runner::PluginExecutor,
    };
    let manifest = PluginManifest::new(
        PluginMetadata::new("test", "0.1.0", PluginKind::Actuator),
        vec!["python".into()],
        std::path::PathBuf::from("/nonexistent/weaver-plugin-must-not-launch"),
    );
    let request = PluginRequest::new(
        "rename-symbol",
        vec![crate::protocol::FilePayload::new(
            "input.py".into(),
            "x".repeat(REQUEST_LIMIT),
        )],
    );
    assert!(
        matches!(
            SandboxExecutor.execute(&manifest, &request),
            Err(PluginError::SerializeRequest(_))
        ),
        "admission must precede sandbox setup and process launch"
    );
}
