//! Independent canonical contract tests for the recursive command projection.

use ortho_config::docs::{
    CliMetadata,
    DocMetadata,
    FieldMetadata,
    HeadingIds,
    ORTHO_DOCS_IR_VERSION,
    SectionsMetadata,
    ValueType,
};

use super::super::project;
use crate::command_tree;

#[test]
fn canonical_projection_matches_the_independent_command_contract() {
    let metadata =
        project(command_tree::root()).expect("the built-in command tree should be bounded");

    assert_canonical_command(&canonical_projection(), &metadata, "weaver");
}

#[test]
fn projection_omits_undeclared_optional_metadata_from_the_wire() {
    let metadata =
        project(command_tree::root()).expect("the built-in command tree should be bounded");
    let value = serde_json::to_value(&metadata).expect("metadata should serialize");

    assert_metadata_value_omits_optional_slots(&value);
}

/// Recursively asserts that undeclared optional metadata is absent from the
/// serialized command tree, rather than present as a `null` key.
fn assert_metadata_value_omits_optional_slots(value: &serde_json::Value) {
    let object = value
        .as_object()
        .expect("each command node should serialize as an object");
    assert!(
        !object.contains_key("renderer"),
        "renderer should be omitted"
    );
    assert!(!object.contains_key("output"), "output should be omitted");
    assert_fields_omit_profile_field(object);
    assert_subcommands_omit_optional_slots(object);
}

/// Asserts that every serialized field omits the undeclared `profile_field`.
fn assert_fields_omit_profile_field(object: &serde_json::Map<String, serde_json::Value>) {
    let Some(fields) = object.get("fields").and_then(serde_json::Value::as_array) else {
        return;
    };
    for field_value in fields {
        let field = field_value
            .as_object()
            .expect("each field should serialize as an object");
        assert!(
            !field.contains_key("profile_field"),
            "profile_field should be omitted"
        );
    }
}

/// Recurses into every serialized subcommand.
fn assert_subcommands_omit_optional_slots(object: &serde_json::Map<String, serde_json::Value>) {
    let Some(subcommands) = object
        .get("subcommands")
        .and_then(serde_json::Value::as_array)
    else {
        return;
    };
    for subcommand in subcommands {
        assert_metadata_value_omits_optional_slots(subcommand);
    }
}

/// Builds the expected metadata for the built-in command tree by hand.
/// Keeping the expectation independent of the production projection means a
/// regression in that code cannot silently rewrite what the test asserts.
fn canonical_projection() -> DocMetadata {
    command(
        ("weaver", Some("weaver"), "weaver-command-root"),
        vec![],
        vec![
            command(
                ("definitions", None, "weaver-command-definitions"),
                vec![],
                vec![command(
                    ("definitions get", None, "weaver-command-definitions-get"),
                    vec![
                        field("uri", "weaver-command-definitions-get-uri", "URI"),
                        field(
                            "position",
                            "weaver-command-definitions-get-position",
                            "LINE:COLUMN",
                        ),
                        optional_bool_field("plain", "weaver-command-definitions-get-plain"),
                        column_width_field("width", "weaver-command-definitions-get-width"),
                        color_choice_field("color", "weaver-command-definitions-get-color"),
                    ],
                    vec![],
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

/// Recursively compares an actual projection against the expected fixture,
/// prefixing each failure with its command path. Lengths are checked before
/// zipping so missing or extra nodes fail with a readable path, not truncation.
fn assert_canonical_command(expected: &DocMetadata, actual: &DocMetadata, path: &str) {
    assert_canonical_identity(expected, actual, path);
    assert_canonical_options(expected, actual, path);
    assert_canonical_fields(expected, actual, path);
    assert_canonical_subcommands(expected, actual, path);
}

/// Compares the identifying metadata shared by every command node.
fn assert_canonical_identity(expected: &DocMetadata, actual: &DocMetadata, path: &str) {
    assert_eq!(actual.ir_version, expected.ir_version, "{path}.ir_version");
    assert_eq!(actual.app_name, expected.app_name, "{path}.app_name");
    assert_eq!(actual.bin_name, expected.bin_name, "{path}.bin_name");
    assert_eq!(actual.about_id, expected.about_id, "{path}.about_id");
    assert_eq!(
        actual.synopsis_id, expected.synopsis_id,
        "{path}.synopsis_id"
    );
}

/// Compares the optional sections and profiles attached to a command node.
fn assert_canonical_options(expected: &DocMetadata, actual: &DocMetadata, path: &str) {
    assert_eq!(actual.sections, expected.sections, "{path}.sections");
    assert_eq!(actual.behaviour, expected.behaviour, "{path}.behaviour");
    assert_eq!(actual.renderer, expected.renderer, "{path}.renderer");
    assert_eq!(actual.output, expected.output, "{path}.output");
    assert_eq!(actual.profiles, expected.profiles, "{path}.profiles");
    assert_eq!(actual.windows, expected.windows, "{path}.windows");
}

/// Compares the projected fields of one command node, in order.
fn assert_canonical_fields(expected: &DocMetadata, actual: &DocMetadata, path: &str) {
    assert_eq!(
        actual.fields.len(),
        expected.fields.len(),
        "{path}.fields length and order"
    );
    for (index, (expected_field, actual_field)) in
        expected.fields.iter().zip(&actual.fields).enumerate()
    {
        assert_eq!(actual_field, expected_field, "{path}.fields[{index}]");
    }
}

/// Recurses into the subcommands, excluding daemon passthrough nodes.
fn assert_canonical_subcommands(expected: &DocMetadata, actual: &DocMetadata, path: &str) {
    assert_eq!(
        actual.subcommands.len(),
        expected.subcommands.len(),
        "{path}.subcommands and daemon-passthrough exclusion"
    );
    for (expected_child, actual_child) in expected.subcommands.iter().zip(&actual.subcommands) {
        assert_canonical_command(
            expected_child,
            actual_child,
            &format!("{path} {}", expected_child.app_name),
        );
    }
}
