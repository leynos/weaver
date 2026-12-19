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
                        definitions_get_fields(),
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

/// Builds the expected fields for `definitions get` in declaration order.
fn definitions_get_fields() -> Vec<FieldMetadata> {
    vec![
        field(
            "uri",
            "weaver-command-definitions-get-uri",
            FieldKind::RequiredString("URI"),
        ),
        field(
            "position",
            "weaver-command-definitions-get-position",
            FieldKind::RequiredString("LINE:COLUMN"),
        ),
        field(
            "plain",
            "weaver-command-definitions-get-plain",
            FieldKind::OptionalBool,
        ),
        field(
            "no-pager",
            "weaver-command-definitions-get-no-pager",
            FieldKind::OptionalBool,
        ),
        field(
            "width",
            "weaver-command-definitions-get-width",
            FieldKind::ColumnWidth,
        ),
        field(
            "color",
            "weaver-command-definitions-get-color",
            FieldKind::ColorChoice,
        ),
    ]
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

/// The value shape of one expected CLI field.
#[derive(Clone, Copy)]
enum FieldKind {
    /// A required string value with the supplied value name.
    RequiredString(&'static str),
    /// An optional boolean accepting `true` or `false`.
    OptionalBool,
    /// An optional sixteen-bit unsigned column width.
    ColumnWidth,
    /// An optional colour-choice enum.
    ColorChoice,
}

/// Builds one expected field with CLI metadata in the shape requested by `kind`.
fn field(name: &str, help_id: &str, kind: FieldKind) -> FieldMetadata {
    let (value, value_name, required, value_optional, possible_values) = match kind {
        FieldKind::RequiredString(value_name) => (
            ValueType::String,
            value_name.to_owned(),
            true,
            false,
            Vec::new(),
        ),
        FieldKind::OptionalBool => (
            ValueType::Bool,
            String::from("BOOL"),
            false,
            true,
            vec![String::from("true"), String::from("false")],
        ),
        FieldKind::ColumnWidth => (
            ValueType::Integer {
                bits: 16,
                signed: false,
            },
            String::from("COLUMNS"),
            false,
            false,
            Vec::new(),
        ),
        FieldKind::ColorChoice => {
            let variants = ["auto", "always", "never"];
            let values = || variants.iter().map(|value| (*value).to_owned()).collect();
            (
                ValueType::Enum { variants: values() },
                String::from("WHEN"),
                false,
                false,
                values(),
            )
        }
    };
    FieldMetadata {
        name: name.to_owned(),
        help_id: help_id.to_owned(),
        long_help_id: None,
        value: Some(value),
        default: None,
        required,
        deprecated: None,
        cli: Some(CliMetadata {
            long: Some(name.to_owned()),
            short: None,
            value_name: Some(value_name),
            multiple: false,
            takes_value: true,
            value_optional,
            possible_values,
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
