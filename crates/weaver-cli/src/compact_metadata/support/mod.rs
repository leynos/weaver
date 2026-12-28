//! Shared fixtures for the compact-context tests.
//!
//! Every test builds its context through these helpers, so the fixture paths
//! and the declared manifest shape cannot drift between test files.

use ortho_config::{SkillCommandRef, SkillManifest};
use rstest::fixture;

pub(super) use super::build_extension;
use super::{CompactContextError, PILOT_SKILL_ID, WeaverCommandExtension};
use crate::command_surface::PILOT_COMMAND;

/// The pilot's declared long flags, in documentation order.
pub(super) const PILOT_FLAGS: &[&str] = &["uri", "position", "plain", "no-pager", "width", "color"];

/// Independent enumeration of the projection's invocation paths.
///
/// Written out here rather than derived from the tree, so a change to the
/// traversal or the naming choice cannot silently agree with itself.
pub(super) const EXPECTED_PATHS: &[&[&str]] = &[
    &["weaver"],
    &["weaver", "daemon"],
    &["weaver", "daemon", "start"],
    &["weaver", "daemon", "status"],
    &["weaver", "daemon", "stop"],
    &["weaver", "definitions"],
    &["weaver", "definitions", "get"],
];

/// Returns `segments` as owned `String`s.
pub(super) fn suffix(segments: &[&str]) -> Vec<String> {
    segments.iter().map(|s| (*s).to_owned()).collect()
}

/// Returns the expected paths as owned segment vectors.
pub(super) fn expected_paths() -> Vec<Vec<String>> {
    EXPECTED_PATHS.iter().map(|p| suffix(p)).collect()
}

/// Builds the shipped compact-context extension.
///
/// # Errors
///
/// Returns [`CompactContextError`] when the built-in command tree cannot yield
/// a valid compact context or pilot path.
#[fixture]
pub(super) fn shipped_extension() -> Result<WeaverCommandExtension<'static>, CompactContextError> {
    build_extension(PILOT_COMMAND)
}

/// Returns the pilot's unique path.
///
/// # Errors
///
/// Returns [`CompactContextError`] when the pilot path is absent or ambiguous.
pub(super) fn pilot_path(
    extension: &WeaverCommandExtension<'_>,
) -> Result<Vec<String>, CompactContextError> {
    extension.pilot_path()
}

/// Builds an extension declaring one pilot manifest that claims `flags`.
///
/// # Errors
///
/// Returns [`CompactContextError`] when the built-in command tree cannot yield
/// a valid compact context or pilot path.
pub(super) fn linked_claiming(
    flags: &[&str],
) -> Result<WeaverCommandExtension<'static>, CompactContextError> {
    let extension = build_extension(PILOT_COMMAND)?;
    let path = pilot_path(&extension)?;
    Ok(extension.with_skill_manifests(vec![manifest_claiming(PILOT_SKILL_ID, &path, flags)]))
}

/// Builds a declared pilot manifest claiming one path and a set of flags.
pub(super) fn manifest_claiming(id: &str, path: &[String], flags: &[&str]) -> SkillManifest {
    SkillManifest {
        id: id.to_owned(),
        path: format!("fixtures/definition/{id}/SKILL.md").into(),
        manifest_schema_version: "v1".to_owned(),
        commands: vec![SkillCommandRef {
            path: path.to_vec(),
            flags: flags.iter().map(|f| (*f).to_owned()).collect(),
        }],
    }
}

mod assertions;
pub(super) use assertions::{
    MessageFragment,
    ensure_condition,
    ensure_eq,
    ensure_message_contains,
};
