//! Cases for public plugin framing and lifecycle checks.
//!
//! Shell fixtures read their request before writing, avoiding accidental stdin
//! failures. Shared runner callbacks own only this target's scenario selection.

use std::path::PathBuf;

use weaver_plugins::{
    PluginError,
    PluginKind,
    PluginManifest,
    PluginMetadata,
    PluginRequest,
    process::SandboxExecutor,
    runner::PluginExecutor,
};

/// No extra inherited scenario variables are required.
pub const SCENARIO_ENV: [(&str, &str); 0] = [];
/// One public-boundary case selected by the shared process runner.
pub type Case = (&'static str, fn() -> anyhow::Result<()>);

/// Public-boundary cases in listing order.
pub const CASES: &[Case] = &[
    ("plugin::normal", normal),
    ("plugin::request", request),
    ("plugin::response", response),
    ("plugin::timeout", timeout),
    ("plugin::stderr", stderr),
];

/// Exercise the normal contract through the public executor.
fn normal() -> anyhow::Result<()> { worker("normal") }

/// Exercise the request contract through the public executor.
fn request() -> anyhow::Result<()> { worker("request") }

/// Exercise the response contract through the public executor.
fn response() -> anyhow::Result<()> { worker("response") }

/// Exercise the timeout contract through the public executor.
fn timeout() -> anyhow::Result<()> { worker("timeout") }

/// Exercise the stderr contract through the public executor.
fn stderr() -> anyhow::Result<()> { worker("stderr") }

/// Construct manifests at the same public boundary used by the daemon.
fn worker(case: &str) -> anyhow::Result<()> {
    if case == "request" {
        let manifest = PluginManifest::new(
            PluginMetadata::new("refused", "0.1.0", PluginKind::Actuator),
            vec!["python".into()],
            PathBuf::from("/nonexistent-weaver-plugin"),
        );
        let result = SandboxExecutor.execute(
            &manifest,
            &PluginRequest::new("x".repeat(8 * 1024 * 1024), vec![]),
        );
        anyhow::ensure!(
            matches!(&result, Err(PluginError::SerializeRequest(error)) if error.to_string().contains("exceeds 8388608 bytes")),
            "oversized request must be refused before spawning, got {result:?}"
        );
        return Ok(());
    }
    let script = match case {
        "timeout" => "while :; do :; done",
        "normal" => {
            r#"IFS= read -r request; printf '{"success":false,"output":{"kind":"empty"}}\n'"#
        }
        "response" => concat!(
            "IFS= read -r request; printf \
             '{\"success\":true,\"output\":{\"kind\":\"empty\"},\"padding\":\"'; ",
            "chunk=x; i=0; while [ $i -lt 10 ]; do chunk=$chunk$chunk; i=$((i + 1)); done; ",
            "i=0; while [ $i -lt 24577 ]; do printf '%s' \"$chunk\"; i=$((i + 1)); done; ",
            "printf '\"}\n'"
        ),
        "stderr" => concat!(
            "IFS= read -r request; i=0; while [ $i -lt 8192 ]; do printf '\\033\\377x' >&2; ",
            "i=$((i + 1)); done; ",
            "printf '{\"success\":false,\"output\":{\"kind\":\"empty\"}}\\n'"
        ),
        _ => anyhow::bail!("unknown worker case"),
    };
    let manifest = PluginManifest::new(
        PluginMetadata::new("public-fixture", "0.1.0", PluginKind::Actuator),
        vec!["python".into()],
        PathBuf::from("/bin/sh"),
    )
    .with_args(vec!["-c".into(), script.into()])
    .with_timeout_secs(if case == "timeout" { 1 } else { 10 });
    let result = SandboxExecutor.execute(&manifest, &PluginRequest::new("rename", vec![]));
    match (case, result) {
        (
            "timeout",
            Err(PluginError::Timeout {
                name,
                timeout_secs: 1,
                message,
            }),
        ) => {
            anyhow::ensure!(name == "public-fixture", "preserve plugin identity");
            anyhow::ensure!(message.contains("terminated"), "report child cleanup");
        }
        ("stderr" | "normal", Ok(response)) => {
            anyhow::ensure!(!response.is_success(), "preserve response alongside stderr");
        }
        ("response", Err(PluginError::InvalidOutput { message, .. })) => {
            anyhow::ensure!(
                message.contains("exceeds 25165824 bytes"),
                "must reject the encoded response size, got {message}"
            );
        }
        (_, result) => anyhow::bail!("unexpected public executor result {result:?}"),
    }
    Ok(())
}
