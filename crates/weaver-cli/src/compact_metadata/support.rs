//! Shared fixtures for the compact-context tests.
//!
//! Every test builds its context through these helpers, so the fixture paths
//! and the declared manifest shape cannot drift between test files.

use ortho_config::{SkillCommandRef, SkillManifest};
use rstest::fixture;

pub(super) use super::build_extension;
use super::{PILOT_SKILL_ID, WeaverCommandExtension};
use crate::command_surface::PILOT_COMMAND;

/// The pilot's declared long flags, in documentation order.
pub(super) const PILOT_FLAGS: &[&str] = &["uri", "position"];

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
#[fixture]
pub(super) fn shipped_extension() -> WeaverCommandExtension<'static> {
    build_extension(PILOT_COMMAND).expect("the built-in tree must build a compact context")
}

/// Returns the pilot's unique path.
pub(super) fn pilot_path(extension: &WeaverCommandExtension<'_>) -> Vec<String> {
    extension
        .pilot_path()
        .expect("the pilot must have one path")
}

/// Builds an extension declaring one pilot manifest that claims `flags`.
pub(super) fn linked_claiming(flags: &[&str]) -> WeaverCommandExtension<'static> {
    let extension = build_extension(PILOT_COMMAND).expect("context must build");
    let path = pilot_path(&extension);
    extension.with_skill_manifests(vec![manifest_claiming(PILOT_SKILL_ID, &path, flags)])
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
