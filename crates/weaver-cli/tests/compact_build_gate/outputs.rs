//! Generated-output scanning for the compact-context build gate.
//!
//! The build gate checks that a refused build writes no generated output and a
//! successful build writes both. This module walks the isolated target
//! directory and reports compact-context, manual-page, and generated-man paths.

use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, ensure};
use cap_std::{ambient_authority, fs::Dir};

/// Generated compact context filename written by the build script.
pub(super) const AGENT_CONTEXT_FILE: &str = "agent-context.json";

/// Generated manual page filename written by the build script.
pub(super) const MANUAL_PAGE_FILE: &str = "weaver.1";

/// Collects generated compact-context and manual-page files beneath `target`.
pub(super) fn generated_outputs(target: &Path) -> Result<Vec<PathBuf>> {
    let root = Dir::open_ambient_dir(target, ambient_authority())
        .with_context(|| format!("open isolated target {}", target.display()))?;
    let mut found = Vec::new();
    collect_generated_outputs(&root, Path::new(""), &mut found)
        .with_context(|| format!("scan isolated target {}", target.display()))?;
    Ok(found)
}

/// Reports whether a relative target path is a generated build output.
fn is_generated_output(name: &OsStr, relative: &Path) -> bool {
    name == OsStr::new(AGENT_CONTEXT_FILE)
        || name == OsStr::new(MANUAL_PAGE_FILE)
        || relative.starts_with("generated-man")
}

/// Walks `directory`, recording agent-context, manual-page, or generated-man files.
fn collect_generated_outputs(
    directory: &Dir,
    prefix: &Path,
    found: &mut Vec<PathBuf>,
) -> Result<()> {
    for item in directory.entries()? {
        let entry = item?;
        let name = entry.file_name();
        let relative = prefix.join(&name);
        let file_type = entry.file_type()?;
        if file_type.is_dir() {
            let child = directory.open_dir(&name)?;
            collect_generated_outputs(&child, &relative, found)?;
            continue;
        }
        if file_type.is_file() && is_generated_output(&name, &relative) {
            found.push(relative);
        }
    }
    Ok(())
}

/// Reads the binary's freshness from Cargo's JSON message stream.
///
/// A fresh build-script executable alone cannot show whether Cargo ran it.
pub(super) fn verify_fresh_build(unchanged: &std::process::Output) -> Result<()> {
    use serde_json::Value;

    ensure!(
        unchanged.status.success(),
        "the unchanged workspace must still build:\n{}",
        String::from_utf8_lossy(&unchanged.stderr)
    );
    let messages = serde_json::Deserializer::from_slice(&unchanged.stdout).into_iter::<Value>();
    for message in messages {
        let event = message.context("decode Cargo build message")?;
        if event.get("reason").and_then(Value::as_str) == Some("compiler-artifact")
            && event.pointer("/target/name").and_then(Value::as_str) == Some("weaver")
        {
            ensure!(
                event.get("fresh").and_then(Value::as_bool) == Some(true),
                "Cargo did not report a fresh weaver binary"
            );
            return Ok(());
        }
    }
    anyhow::bail!("Cargo did not report the weaver binary")
}
