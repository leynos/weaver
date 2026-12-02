//! Regression tests for `OrthoConfig` v0.12.0 source-discovery and environment
//! merging contracts exercised through the public `weaver-config` boundary.
//!
//! The v0.12.0 release makes a non-empty explicit configuration selector a
//! required candidate, deep-merges sibling environment keys under one object,
//! rejects scalar/object conflicts, and bounds `extends` chains. These tests
//! pin each contract so an adapter regression fails visibly.

#![cfg(feature = "cli")]

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    sync::Arc,
};

use cap_std::fs::Dir;
use googletest::prelude::*;
use ortho_config::{
    MAX_EXTENDS_DEPTH,
    MapEnv,
    MergeComposer,
    OrthoConfig,
    OrthoResult,
    SharedEnvSource,
    SharedScanEnvSource,
};
use pretty_assertions::assert_eq;
use rstest::{fixture, rstest};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tempfile::TempDir;
use weaver_config::{Config, SocketEndpoint};

const CONFIG_FILE_NAME: &str = "config.toml";
const CONFIG_PATH_ENV: &str = "WEAVER_CONFIG_PATH";

/// Creates the temporary directory one test owns. Returning `Result` lets the
/// test propagate a setup failure with `?` instead of panicking.
#[fixture]
fn temporary_directory() -> Result<TempDir, String> {
    TempDir::new().map_err(|error| format!("create temporary directory: {error}"))
}

/// Loads configuration with one injected environment backing both discovery
/// and merging, so the test never reads or writes process state.
fn load_with_environment(
    environment: MapEnv,
    arguments: impl IntoIterator<Item = OsString>,
) -> OrthoResult<Config> {
    let shared = Arc::new(environment);
    let discovery: SharedEnvSource = shared.clone();
    let merge: SharedScanEnvSource = shared;
    Config::load_from_iter_with_sources(arguments, discovery, merge)
}

/// Loads the configuration file at `path` through an empty injected
/// environment, so only the explicit selector and the file chain contribute.
fn load_path(path: &Path) -> Result<Config, String> {
    let arguments = [
        OsString::from("weaver"),
        OsString::from("--config-path"),
        path.as_os_str().to_owned(),
    ];
    load_with_environment(MapEnv::new(), arguments).map_err(|error| error.to_string())
}

/// Writes an empty configuration file and returns its path, so discovery has a
/// valid required selector and cannot fall through to host candidates.
fn write_empty_config(root: &TempDir) -> Result<PathBuf, String> {
    let directory = Dir::open_ambient_dir(root.path(), cap_std::ambient_authority())
        .map_err(|error| format!("open temporary configuration directory: {error}"))?;
    directory
        .write(CONFIG_FILE_NAME, b"")
        .map_err(|error| format!("write empty configuration file: {error}"))?;
    Ok(root.path().join(CONFIG_FILE_NAME))
}

/// Writes a distinguishable `weaver/config.toml` beneath `root`, so an
/// automatic discovery candidate would resolve the French locale if the
/// explicit selector were allowed to fall back.
fn write_ambient_configuration(root: &TempDir) -> Result<(), String> {
    let directory = Dir::open_ambient_dir(root.path(), cap_std::ambient_authority())
        .map_err(|error| format!("open ambient configuration directory: {error}"))?;
    directory
        .create_dir_all("weaver")
        .map_err(|error| format!("create ambient configuration directory: {error}"))?;
    let weaver_directory = directory
        .open_dir("weaver")
        .map_err(|error| format!("open ambient weaver directory: {error}"))?;
    weaver_directory
        .write(CONFIG_FILE_NAME, b"locale = \"fr-FR\"\n")
        .map_err(|error| format!("write ambient configuration file: {error}"))
}

/// Writes `length` files forming one `extends` chain. Each file except the last
/// extends the next; the last supplies the English (United Kingdom) locale.
fn write_extends_chain(root: &TempDir, length: usize) -> Result<PathBuf, String> {
    let directory = Dir::open_ambient_dir(root.path(), cap_std::ambient_authority())
        .map_err(|error| format!("open temporary configuration directory: {error}"))?;
    for index in 0..length {
        let name = format!("{index:04}.toml");
        let contents = if index + 1 == length {
            String::from("locale = \"en-GB\"\n")
        } else {
            format!("extends = \"{:04}.toml\"\n", index + 1)
        };
        directory
            .write(name.as_str(), contents.as_bytes())
            .map_err(|error| format!("write extends chain file {name}: {error}"))?;
    }
    Ok(root.path().join("0000.toml"))
}

#[rstest]
fn missing_explicit_selector_fails_even_when_an_automatic_candidate_loads(
    temporary_directory: Result<TempDir, String>,
) -> Result<(), String> {
    let ambient = temporary_directory?;
    write_ambient_configuration(&ambient)?;
    let missing = ambient.path().join("missing-selector.toml");
    let environment = MapEnv::new()
        .with_var("XDG_CONFIG_HOME", ambient.path().as_os_str())
        .with_var(CONFIG_PATH_ENV, missing.as_os_str());

    let error = load_with_environment(environment, [OsString::from("weaver")])
        .expect_err("a missing explicit selector must fail the load");
    let message = error.to_string();
    let missing_text = missing.to_string_lossy();

    assert_that!(message.as_str(), contains_substring(missing_text.as_ref()));
    Ok(())
}

#[rstest]
fn empty_explicit_selector_selects_nothing(
    temporary_directory: Result<TempDir, String>,
) -> Result<(), String> {
    let ambient = temporary_directory?;
    write_ambient_configuration(&ambient)?;
    let environment = MapEnv::new()
        .with_var("XDG_CONFIG_HOME", ambient.path().as_os_str())
        .with_var(CONFIG_PATH_ENV, String::new());

    let config = load_with_environment(environment, [OsString::from("weaver")])
        .map_err(|error| error.to_string())?;

    assert_eq!(config.locale().to_string(), "fr-FR");
    Ok(())
}

#[rstest]
fn nested_environment_siblings_merge_under_one_object(
    temporary_directory: Result<TempDir, String>,
) -> Result<(), String> {
    let root = temporary_directory?;
    let config_path = write_empty_config(&root)?;
    let environment = MapEnv::new()
        .with_var(CONFIG_PATH_ENV, config_path.as_os_str())
        .with_var("WEAVER_DAEMON_SOCKET__TRANSPORT", "tcp")
        .with_var("WEAVER_DAEMON_SOCKET__HOST", "127.0.0.1")
        .with_var("WEAVER_DAEMON_SOCKET__PORT", "6400");

    let config = load_with_environment(environment, [OsString::from("weaver")])
        .map_err(|error| error.to_string())?;

    assert_eq!(
        config.daemon_socket(),
        &SocketEndpoint::tcp("127.0.0.1", 6400)
    );
    Ok(())
}

#[rstest]
fn scalar_and_object_environment_keys_conflict(
    temporary_directory: Result<TempDir, String>,
) -> Result<(), String> {
    let root = temporary_directory?;
    let config_path = write_empty_config(&root)?;
    let environment = MapEnv::new()
        .with_var(CONFIG_PATH_ENV, config_path.as_os_str())
        .with_var("WEAVER_DAEMON_SOCKET", "tcp://127.0.0.1:6200")
        .with_var("WEAVER_DAEMON_SOCKET__HOST", "127.0.0.1");

    let error = load_with_environment(environment, [OsString::from("weaver")])
        .expect_err("a scalar parent and nested child must conflict");
    let message = error.to_string();

    assert_that!(message.as_str(), contains_substring("conflicts"));
    Ok(())
}

/// Test-only configuration proving append-vector ordering across layers.
#[derive(Debug, Default, Deserialize, Serialize, OrthoConfig)]
#[serde(default)]
#[ortho_config(prefix = "WEAVER_TEST")]
struct AppendFixture {
    /// Values accumulated from each configuration layer.
    #[ortho_config(merge_strategy = "append")]
    values: Vec<String>,
}

#[rstest]
fn append_vector_layers_keep_lower_layers_first(
    temporary_directory: Result<TempDir, String>,
) -> Result<(), String> {
    let root = temporary_directory?;
    let config_path = write_empty_config(&root)?;
    let directory = Dir::open_ambient_dir(root.path(), cap_std::ambient_authority())
        .map_err(|error| format!("open temporary configuration directory: {error}"))?;
    directory
        .write(CONFIG_FILE_NAME, b"values = [\"file\"]\n")
        .map_err(|error| format!("write append configuration file: {error}"))?;
    let environment = MapEnv::new()
        .with_var("WEAVER_TEST_CONFIG_PATH", config_path.as_os_str())
        .with_var("WEAVER_TEST_VALUES", "env-one,env-two");
    let shared = Arc::new(environment);
    let discovery: SharedEnvSource = shared.clone();
    let merge: SharedScanEnvSource = shared;
    let arguments = [
        OsString::from("fixture"),
        OsString::from("--values"),
        OsString::from("cli-one"),
        OsString::from("--values"),
        OsString::from("cli-two"),
    ];

    let fixture = AppendFixture::load_from_iter_with_sources(arguments, discovery, merge)
        .map_err(|error| error.to_string())?;

    assert_eq!(
        fixture.values,
        vec![
            String::from("file"),
            String::from("env-one"),
            String::from("env-two"),
            String::from("cli-one"),
            String::from("cli-two"),
        ]
    );
    Ok(())
}

#[test]
fn null_in_a_higher_layer_clears_an_append_vector() -> Result<(), String> {
    let mut composer = MergeComposer::with_capacity(3);
    composer.push_defaults(json!({ "values": ["default"] }));
    composer.push_file(json!({ "values": ["file"] }), None);
    composer.push_cli(json!({ "values": null }));

    let fixture =
        AppendFixture::merge_from_layers(composer.layers()).map_err(|error| error.to_string())?;

    if fixture.values.is_empty() {
        Ok(())
    } else {
        let values = fixture.values;
        Err(format!(
            "null must clear the vector, but it kept {values:?}"
        ))
    }
}

#[rstest]
#[case::at_the_limit(MAX_EXTENDS_DEPTH, None)]
#[case::beyond_the_limit(
    MAX_EXTENDS_DEPTH + 1,
    Some("extends chain exceeds the maximum depth")
)]
fn extends_chain_depth_boundary(
    temporary_directory: Result<TempDir, String>,
    #[case] length: usize,
    #[case] expected_error: Option<&str>,
) -> Result<(), String> {
    let root = temporary_directory?;
    let config_path = write_extends_chain(&root, length)?;

    match expected_error {
        None => {
            let config = load_path(&config_path)?;
            assert_eq!(config.locale().to_string(), "en-GB");
        }
        Some(fragment) => {
            let message =
                load_path(&config_path).expect_err("a chain beyond the depth limit must fail");
            assert_that!(message.as_str(), contains_substring(fragment));
        }
    }
    Ok(())
}
