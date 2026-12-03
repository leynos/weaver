//! Property tests for the `OrthoConfig` v0.12.0 append, null-reset, and
//! environment-merge invariants at the `weaver-config` boundary.
//!
//! Fixed-example regressions live in `configuration_sources.rs`; these
//! properties generate layer stacks and environment sibling sets so the
//! contracts hold beyond the named witnesses.

#![cfg(feature = "cli")]

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    sync::Arc,
};

use cap_std::fs::Dir;
use ortho_config::{
    MapEnv,
    MergeComposer,
    OrthoConfig,
    OrthoResult,
    SharedEnvSource,
    SharedScanEnvSource,
};
use proptest::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tempfile::TempDir;

const CONFIG_FILE_NAME: &str = "config.toml";
const NESTED_PREFIX: &str = "WEAVER_TEST_NESTED";

/// Test-only configuration proving append-vector ordering across layers.
#[derive(Debug, Default, Deserialize, Serialize, OrthoConfig)]
#[serde(default)]
#[ortho_config(prefix = "WEAVER_TEST")]
struct AppendFixture {
    /// Values accumulated from each configuration layer.
    #[ortho_config(merge_strategy = "append")]
    values: Vec<String>,
}

/// Test-only configuration with one nested object for environment merging.
#[derive(Debug, Default, Deserialize, Serialize, OrthoConfig)]
#[serde(default)]
#[ortho_config(prefix = "WEAVER_TEST_NESTED")]
struct NestedFixture {
    /// Nested settings populated from sibling environment variables.
    #[ortho_config(skip_cli)]
    socket: NestedSocket,
}

/// Nested object with distinguishable sibling fields.
#[derive(Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
struct NestedSocket {
    /// Host component.
    host: String,
    /// Port component.
    port: u16,
    /// Transport component.
    transport: String,
}

/// Writes an empty configuration file so the load has a valid required
/// selector and cannot fall through to host candidates.
fn write_empty_config(root: &TempDir) -> Result<PathBuf, String> {
    let directory = Dir::open_ambient_dir(root.path(), cap_std::ambient_authority())
        .map_err(|error| format!("open property fixture directory: {error}"))?;
    directory
        .write(CONFIG_FILE_NAME, b"")
        .map_err(|error| format!("write property fixture configuration: {error}"))?;
    Ok(root.path().join(CONFIG_FILE_NAME))
}

/// Generates a short vector of lower-case values for one configuration layer.
fn value_layer_strategy() -> impl Strategy<Value = Vec<String>> {
    prop::collection::vec("[a-z]{1,6}", 0..4)
}

/// Generates a value layer that may instead be an explicit null.
fn optional_value_layer_strategy() -> impl Strategy<Value = Option<Vec<String>>> {
    prop_oneof![Just(None), value_layer_strategy().prop_map(Some)]
}

/// Generated subset of the three nested sibling settings.
#[derive(Clone, Debug)]
struct NestedSettings {
    /// Host when selected.
    host: Option<String>,
    /// Port when selected.
    port: Option<u16>,
    /// Transport when selected.
    transport: Option<String>,
}

impl NestedSettings {
    /// Returns the socket the environment should resolve to.
    fn expected_socket(&self) -> NestedSocket {
        NestedSocket {
            host: self.host.clone().unwrap_or_default(),
            port: self.port.unwrap_or_default(),
            transport: self.transport.clone().unwrap_or_default(),
        }
    }
}

/// Generates at least one sibling setting, so every case exercises a merge.
fn nested_settings_strategy() -> impl Strategy<Value = NestedSettings> {
    (
        1_u8..8,
        "[a-z]{1,6}",
        0_u16..10_000,
        prop_oneof![Just("tcp"), Just("unix")],
    )
        .prop_map(|(mask, host, port, transport)| NestedSettings {
            host: (mask & 1 != 0).then_some(host),
            port: (mask & 2 != 0).then_some(port),
            transport: (mask & 4 != 0).then_some(transport.to_owned()),
        })
}

/// Builds the injected environment for one generated sibling set.
fn nested_environment(settings: &NestedSettings, config_path: &Path) -> MapEnv {
    let mut environment = MapEnv::new().with_var(
        format!("{NESTED_PREFIX}_CONFIG_PATH"),
        config_path.as_os_str(),
    );
    if let Some(host) = &settings.host {
        environment = environment.with_var(format!("{NESTED_PREFIX}_SOCKET__HOST"), host);
    }
    if let Some(port) = &settings.port {
        environment =
            environment.with_var(format!("{NESTED_PREFIX}_SOCKET__PORT"), port.to_string());
    }
    if let Some(transport) = &settings.transport {
        environment = environment.with_var(format!("{NESTED_PREFIX}_SOCKET__TRANSPORT"), transport);
    }
    environment
}

/// Loads the nested fixture with one injected environment backing both
/// discovery and merging.
fn load_nested(environment: MapEnv) -> OrthoResult<NestedFixture> {
    let shared = Arc::new(environment);
    let discovery: SharedEnvSource = shared.clone();
    let merge: SharedScanEnvSource = shared;
    NestedFixture::load_from_iter_with_sources([OsString::from("fixture")], discovery, merge)
}

/// Renders one append layer as the JSON object the merger accepts.
fn layer_json(layer: Option<&[String]>) -> Value {
    layer.map_or_else(
        || json!({ "values": null }),
        |values| json!({ "values": values }),
    )
}

proptest! {
    #[test]
    fn generated_append_layers_keep_lower_layers_first(
        defaults in value_layer_strategy(),
        file in value_layer_strategy(),
        environment in value_layer_strategy(),
        cli in value_layer_strategy(),
    ) {
        let mut composer = MergeComposer::with_capacity(4);
        composer.push_defaults(json!({ "values": defaults.clone() }));
        composer.push_file(json!({ "values": file.clone() }), None);
        composer.push_environment(json!({ "values": environment.clone() }));
        composer.push_cli(json!({ "values": cli.clone() }));

        let fixture = AppendFixture::merge_from_layers(composer.layers())
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let expected: Vec<String> = defaults
            .into_iter()
            .chain(file)
            .chain(environment)
            .chain(cli)
            .collect();

        prop_assert_eq!(fixture.values, expected);
    }

    #[test]
    fn generated_null_layers_clear_prior_append_values(
        defaults in optional_value_layer_strategy(),
        file in optional_value_layer_strategy(),
        environment in optional_value_layer_strategy(),
        cli in optional_value_layer_strategy(),
    ) {
        let layers = [defaults, file, environment, cli];
        let mut composer = MergeComposer::with_capacity(4);
        composer.push_defaults(layer_json(layers[0].as_deref()));
        composer.push_file(layer_json(layers[1].as_deref()), None);
        composer.push_environment(layer_json(layers[2].as_deref()));
        composer.push_cli(layer_json(layers[3].as_deref()));

        let fixture = AppendFixture::merge_from_layers(composer.layers())
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let last_null = layers.iter().rposition(Option::is_none);
        let expected: Vec<String> = layers
            .iter()
            .skip(last_null.map_or(0, |index| index + 1))
            .filter_map(Option::as_ref)
            .flatten()
            .cloned()
            .collect();

        prop_assert_eq!(fixture.values, expected);
    }

    #[test]
    fn generated_nested_siblings_merge_under_one_object(
        settings in nested_settings_strategy(),
    ) {
        let root = TempDir::new().map_err(|error| TestCaseError::fail(error.to_string()))?;
        let config_path =
            write_empty_config(&root).map_err(TestCaseError::fail)?;
        let fixture = load_nested(nested_environment(&settings, &config_path))
            .map_err(|error| TestCaseError::fail(error.to_string()))?;

        prop_assert_eq!(fixture.socket, settings.expected_socket());
    }

    #[test]
    fn generated_scalar_parent_and_nested_child_conflict(
        scalar in "[a-z]{1,6}",
        settings in nested_settings_strategy(),
    ) {
        let root = TempDir::new().map_err(|error| TestCaseError::fail(error.to_string()))?;
        let config_path =
            write_empty_config(&root).map_err(TestCaseError::fail)?;
        let environment = nested_environment(&settings, &config_path)
            .with_var(format!("{NESTED_PREFIX}_SOCKET"), scalar);

        let error = load_nested(environment)
            .expect_err("a scalar parent and nested child must conflict");

        prop_assert!(error.to_string().contains("conflicts"));
    }
}
