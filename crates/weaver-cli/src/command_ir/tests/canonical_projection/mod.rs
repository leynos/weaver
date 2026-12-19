//! Independent canonical contract tests for the recursive command projection.

mod fixtures;

use ortho_config::docs::DocMetadata;

use self::fixtures::canonical_projection;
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

    assert_metadata_value_omits_optional_slots(&value, "weaver");
}

/// Recursively asserts that undeclared optional metadata is absent from the
/// serialized command tree, rather than present as a `null` key. Only
/// `weaver definitions get` declares a renderer.
fn assert_metadata_value_omits_optional_slots(value: &serde_json::Value, path: &str) {
    let object = value
        .as_object()
        .expect("each command node should serialize as an object");
    let app_name = object
        .get("app_name")
        .and_then(serde_json::Value::as_str)
        .unwrap_or(path);
    if app_name == "definitions get" {
        assert_human_renderer_on_wire(object, app_name);
    } else {
        assert!(
            !object.contains_key("renderer"),
            "renderer should be omitted on {app_name}"
        );
    }
    assert!(
        !object.contains_key("output"),
        "output should be omitted on {path}"
    );
    assert_fields_omit_profile_field(object, app_name);
    assert_subcommands_omit_optional_slots(object, app_name);
}

/// Asserts the serialized renderer block at `definitions get` names the human
/// record and leaves the machine record undeclared.
fn assert_human_renderer_on_wire(object: &serde_json::Map<String, serde_json::Value>, path: &str) {
    let Some(renderer) = object
        .get("renderer")
        .and_then(serde_json::Value::as_object)
    else {
        panic!("renderer should be an object on {path}");
    };
    assert!(
        renderer
            .get("human")
            .is_some_and(serde_json::Value::is_object),
        "renderer.human should be a record on {path}"
    );
    assert!(
        renderer
            .get("machine")
            .is_some_and(serde_json::Value::is_null),
        "renderer.machine should be null on {path}"
    );
}

/// Asserts that every serialized field omits the undeclared `profile_field`.
fn assert_fields_omit_profile_field(
    object: &serde_json::Map<String, serde_json::Value>,
    path: &str,
) {
    let Some(fields) = object.get("fields").and_then(serde_json::Value::as_array) else {
        return;
    };
    for field_value in fields {
        let field = field_value
            .as_object()
            .expect("each field should serialize as an object");
        assert!(
            !field.contains_key("profile_field"),
            "profile_field should be omitted on {path}"
        );
    }
}

/// Recurses into every serialized subcommand.
fn assert_subcommands_omit_optional_slots(
    object: &serde_json::Map<String, serde_json::Value>,
    path: &str,
) {
    let Some(subcommands) = object
        .get("subcommands")
        .and_then(serde_json::Value::as_array)
    else {
        return;
    };
    for subcommand in subcommands {
        let name = subcommand
            .get("app_name")
            .and_then(serde_json::Value::as_str)
            .unwrap_or(path);
        assert_metadata_value_omits_optional_slots(subcommand, name);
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
