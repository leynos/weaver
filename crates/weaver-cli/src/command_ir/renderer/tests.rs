//! Tests for the renderer-metadata translation.

use ortho_config::docs::RendererFieldLocalization;

use super::{RendererKind, metadata};

#[test]
fn undeclared_renderers_project_to_none() {
    assert_eq!(metadata(RendererKind::Undeclared), None);
}

#[test]
fn definitions_get_declares_the_human_record_and_leaves_machine_undeclared() {
    let projected = metadata(RendererKind::DefinitionsGetHuman)
        .expect("definitions get should declare a renderer");
    assert!(projected.machine.is_none(), "machine record stays open");
    let human = projected.human.expect("human record should be present");
    assert_eq!(human.supported, Some(true));
    assert_eq!(
        human.fields,
        vec![
            field("path", RendererFieldLocalization::NonLocalized),
            field("line", RendererFieldLocalization::NonLocalized),
            field("column", RendererFieldLocalization::NonLocalized),
            field("label", RendererFieldLocalization::Localized),
        ]
    );
}

/// Builds one expected localized field declaration.
fn field(id: &str, localization: RendererFieldLocalization) -> ortho_config::docs::RendererField {
    ortho_config::docs::RendererField {
        id: id.to_owned(),
        localization,
    }
}
