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
    let bytes = encode(&content, limit)?;
    anyhow::ensure!(
        bytes.len() == limit,
        "two quotes, escaped LF and terminal LF"
    );
    content.push('x');
    anyhow::ensure!(
        encode(&content, limit).is_err(),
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
