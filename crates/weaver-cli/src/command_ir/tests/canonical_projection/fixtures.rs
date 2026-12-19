//! Hand-built expected metadata for the canonical command projection.
//!
//! Keeping the expectation independent of the production projection means a
//! regression in that code cannot silently rewrite what the tests assert.

use ortho_config::docs::{
    AccessibilityPolicy,
    CliMetadata,
    ClosedStdinPolicy,
    DocMetadata,
    FieldMetadata,
    HeadingIds,
    InheritancePolicy,
    ORTHO_DOCS_IR_VERSION,
    PlainPolicy,
    RenderWidth,
    RendererField,
    RendererFieldLocalization,
    RendererMetadata,
    RendererRecord,
    SectionsMetadata,
    StreamContent,
    TogglePolicy,
    TtyPolicy,
    ValueType,
};

/// Builds the expected metadata for the built-in command tree by hand.
pub(super) fn canonical_projection() -> DocMetadata {
    command(
        ("weaver", Some("weaver"), "weaver-command-root"),
        vec![],
        vec![
            command(
                ("definitions", None, "weaver-command-definitions"),
                vec![],
                vec![with_renderer(
                    command(
                        ("definitions get", None, "weaver-command-definitions-get"),
                        vec![
                            field("uri", "weaver-command-definitions-get-uri", "URI"),
                            field(
                                "position",
                                "weaver-command-definitions-get-position",
                                "LINE:COLUMN",
                            ),
                            optional_bool_field("plain", "weaver-command-definitions-get-plain"),
                            optional_bool_field(
                                "no-pager",
                                "weaver-command-definitions-get-no-pager",
                            ),
                            column_width_field("width", "weaver-command-definitions-get-width"),
                            color_choice_field("color", "weaver-command-definitions-get-color"),
                        ],
                        vec![],
                    ),
                    human_renderer(),
                )],
            ),
            command(
                ("daemon", None, "weaver-command-daemon"),
                vec![],
                vec![
                    command(
                        ("daemon start", None, "weaver-command-daemon-start"),
                        vec![],
                        vec![],
                    ),
                    command(
                        ("daemon stop", None, "weaver-command-daemon-stop"),
                        vec![],
                        vec![],
                    ),
                    command(
                        ("daemon status", None, "weaver-command-daemon-status"),
                        vec![],
                        vec![],
                    ),
                ],
            ),
        ],
    )
}

/// Attaches the expected renderer declaration to a command fixture.
fn with_renderer(mut metadata: DocMetadata, renderer: RendererMetadata) -> DocMetadata {
    metadata.renderer = Some(renderer);
    metadata
}

/// Builds the declared human renderer for `definitions get`, with the machine
/// record left undeclared until 13.2.2.
fn human_renderer() -> RendererMetadata {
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
                renderer_field("path", RendererFieldLocalization::NonLocalized),
                renderer_field("line", RendererFieldLocalization::NonLocalized),
                renderer_field("column", RendererFieldLocalization::NonLocalized),
                renderer_field("label", RendererFieldLocalization::Localized),
            ],
        }),
        machine: None,
    }
}

/// Builds one declaration of whether an output field may be localized.
fn renderer_field(id: &str, localization: RendererFieldLocalization) -> RendererField {
    RendererField {
        id: id.to_owned(),
        localization,
    }
}

/// Assembles one expected command node with the shared canonical sections and
/// no optional metadata, keeping the fixture focused on names and nesting.
fn command(
    (app_name, bin_name, about_id): (&str, Option<&str>, &str),
    fields: Vec<FieldMetadata>,
    subcommands: Vec<DocMetadata>,
) -> DocMetadata {
    DocMetadata {
        ir_version: ORTHO_DOCS_IR_VERSION.to_owned(),
        app_name: app_name.to_owned(),
        bin_name: bin_name.map(str::to_owned),
        about_id: about_id.to_owned(),
        synopsis_id: None,
        sections: canonical_sections(),
        fields,
        subcommands,
        behaviour: None,
        renderer: None,
        output: None,
        profiles: None,
        windows: None,
    }
}

/// Builds an optional boolean field with CLI metadata for the expected tree.
fn optional_bool_field(name: &str, help_id: &str) -> FieldMetadata {
    FieldMetadata {
        name: name.to_owned(),
        help_id: help_id.to_owned(),
        long_help_id: None,
        value: Some(ValueType::Bool),
        default: None,
        required: false,
        deprecated: None,
        cli: Some(CliMetadata {
            long: Some(name.to_owned()),
            short: None,
            value_name: Some("BOOL".to_owned()),
            multiple: false,
            takes_value: true,
            value_optional: true,
            possible_values: vec!["true".to_owned(), "false".to_owned()],
            hide_in_help: false,
        }),
        env: None,
        file: None,
        examples: Vec::new(),
        links: Vec::new(),
        notes: Vec::new(),
        profile_field: None,
    }
}

/// Builds the optional integer width field with CLI metadata for the expected
/// tree.
fn column_width_field(name: &str, help_id: &str) -> FieldMetadata {
    FieldMetadata {
        name: name.to_owned(),
        help_id: help_id.to_owned(),
        long_help_id: None,
        value: Some(ValueType::Integer {
            bits: 16,
            signed: false,
        }),
        default: None,
        required: false,
        deprecated: None,
        cli: Some(CliMetadata {
            long: Some(name.to_owned()),
            short: None,
            value_name: Some("COLUMNS".to_owned()),
            multiple: false,
            takes_value: true,
            value_optional: false,
            possible_values: Vec::new(),
            hide_in_help: false,
        }),
        env: None,
        file: None,
        examples: Vec::new(),
        links: Vec::new(),
        notes: Vec::new(),
        profile_field: None,
    }
}

/// Builds the optional colour-choice enum field with CLI metadata.
fn color_choice_field(name: &str, help_id: &str) -> FieldMetadata {
    FieldMetadata {
        name: name.to_owned(),
        help_id: help_id.to_owned(),
        long_help_id: None,
        value: Some(ValueType::Enum {
            variants: vec!["auto".to_owned(), "always".to_owned(), "never".to_owned()],
        }),
        default: None,
        required: false,
        deprecated: None,
        cli: Some(CliMetadata {
            long: Some(name.to_owned()),
            short: None,
            value_name: Some("WHEN".to_owned()),
            multiple: false,
            takes_value: true,
            value_optional: false,
            possible_values: vec!["auto".to_owned(), "always".to_owned(), "never".to_owned()],
            hide_in_help: false,
        }),
        env: None,
        file: None,
        examples: Vec::new(),
        links: Vec::new(),
        notes: Vec::new(),
        profile_field: None,
    }
}

/// Builds a required string field with CLI metadata for the expected tree, so
/// field-level expectations stay declarative beside the command they belong to.
fn field(name: &str, help_id: &str, value_name: &str) -> FieldMetadata {
    FieldMetadata {
        name: name.to_owned(),
        help_id: help_id.to_owned(),
        long_help_id: None,
        value: Some(ValueType::String),
        default: None,
        required: true,
        deprecated: None,
        cli: Some(CliMetadata {
            long: Some(name.to_owned()),
            short: None,
            value_name: Some(value_name.to_owned()),
            multiple: false,
            takes_value: true,
            value_optional: false,
            possible_values: Vec::new(),
            hide_in_help: false,
        }),
        env: None,
        file: None,
        examples: Vec::new(),
        links: Vec::new(),
        notes: Vec::new(),
        profile_field: None,
    }
}

/// Returns the heading identifiers every expected command shares, letting the
/// fixture vary only command-specific data while still asserting headings.
fn canonical_sections() -> SectionsMetadata {
    SectionsMetadata {
        headings_ids: HeadingIds {
            name: "weaver-doc-heading-name".to_owned(),
            synopsis: "weaver-doc-heading-synopsis".to_owned(),
            description: "weaver-doc-heading-description".to_owned(),
            options: "weaver-doc-heading-options".to_owned(),
            environment: "weaver-doc-heading-environment".to_owned(),
            files: "weaver-doc-heading-files".to_owned(),
            precedence: "weaver-doc-heading-precedence".to_owned(),
            exit_status: "weaver-doc-heading-exit-status".to_owned(),
            examples: "weaver-doc-heading-examples".to_owned(),
            see_also: "weaver-doc-heading-see-also".to_owned(),
            commands: Some("weaver-doc-heading-commands".to_owned()),
        },
        discovery: None,
        precedence: None,
        examples: Vec::new(),
        links: Vec::new(),
        notes: Vec::new(),
    }
}
