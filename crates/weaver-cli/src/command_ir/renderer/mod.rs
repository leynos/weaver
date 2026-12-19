//! Converts a command node's renderer discriminant into `OrthoConfig` metadata.
//!
//! The command tree stays a framework-independent `const`, so it records only
//! which renderer a node declares. This module owns the translation into the
//! documentation IR's `RendererMetadata`, keeping the vocabulary in one place.

use ortho_config::docs::{
    AccessibilityPolicy,
    ClosedStdinPolicy,
    InheritancePolicy,
    PlainPolicy,
    RenderWidth,
    RendererField,
    RendererFieldLocalization,
    RendererMetadata,
    RendererRecord,
    StreamContent,
    TogglePolicy,
    TtyPolicy,
};

use crate::command_tree::RendererKind;

/// Projects a node's renderer discriminant, returning `None` when undeclared.
#[must_use]
pub(crate) fn metadata(kind: RendererKind) -> Option<RendererMetadata> {
    match kind {
        RendererKind::Undeclared => None,
        RendererKind::DefinitionsGetHuman => Some(definitions_get_human()),
    }
}

/// Declares the localized human renderer for `definitions get`.
///
/// The machine record stays undeclared until roadmap 13.2.2; agent context
/// then reports machine support as false. `subprocess_inheritance` is allowed
/// because the pager inherits standard output, while progress is forbidden
/// from passing through to a downstream consumer.
fn definitions_get_human() -> RendererMetadata {
    RendererMetadata {
        human: Some(RendererRecord {
            supported: Some(true),
            tty: Some(TtyPolicy::Adapts),
            closed_stdin: Some(ClosedStdinPolicy::Ignored),
            colour: Some(TogglePolicy::Auto),
            emoji: Some(TogglePolicy::Never),
            progress: Some(TogglePolicy::Auto),
            pager: Some(TogglePolicy::Auto),
            width: Some(RenderWidth::Terminal),
            accessibility: Some(AccessibilityPolicy::TextEquivalent),
            plain: Some(PlainPolicy::Available),
            stdout: Some(StreamContent::Text),
            stderr: Some(StreamContent::Text),
            progress_inheritance: Some(InheritancePolicy::Forbidden),
            subprocess_inheritance: Some(InheritancePolicy::Allowed),
            fields: vec![
                field("path", RendererFieldLocalization::NonLocalized),
                field("line", RendererFieldLocalization::NonLocalized),
                field("column", RendererFieldLocalization::NonLocalized),
                field("label", RendererFieldLocalization::Localized),
            ],
        }),
        machine: None,
    }
}

/// Builds one output-field localization declaration.
fn field(id: &str, localization: RendererFieldLocalization) -> RendererField {
    RendererField {
        id: id.to_owned(),
        localization,
    }
}

#[cfg(test)]
mod tests;
