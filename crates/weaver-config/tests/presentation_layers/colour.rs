//! Colour-choice precedence, provenance, and override cases (D4, D21).

use std::sync::Arc;

use ortho_config::MapEnv;
use rstest::rstest;
use tempfile::TempDir;
use weaver_config::{ColorChoice, PresentationConfig, PresentationOverrides};

use super::helpers::{load_with_env, write_file};

/// Builds `--config-path` arguments for `path`.
fn file_arguments(path: &std::path::Path) -> [String; 3] {
    [
        String::from("weaver"),
        String::from("--config-path"),
        path.display().to_string(),
    ]
}

/// The colour default is `auto` when no layer supplies a value.
#[test]
fn color_defaults_to_auto() {
    let isolation = TempDir::new().expect("temporary directory");
    let env = Arc::new(MapEnv::new().with_current_dir(isolation.path()));
    let config = load_with_env(["weaver"], env).expect("defaults load");
    assert_eq!(config.color(), ColorChoice::Auto);
}

/// Every documented spelling is accepted from the environment in any case.
#[rstest]
#[case::auto("auto", ColorChoice::Auto)]
#[case::always("always", ColorChoice::Always)]
#[case::never("never", ColorChoice::Never)]
#[case::upper_case("NEVER", ColorChoice::Never)]
fn color_reads_the_environment(#[case] raw: &str, #[case] expected: ColorChoice) {
    let isolation = TempDir::new().expect("temporary directory");
    let env = Arc::new(
        MapEnv::new()
            .with_current_dir(isolation.path())
            .with_var("WEAVER_COLOR", raw),
    );
    let config = load_with_env(["weaver"], env).expect("colour loads from the environment");
    assert_eq!(config.color(), expected, "WEAVER_COLOR={raw}");
}

/// Every documented spelling is accepted from a configuration file.
#[rstest]
#[case::auto("color = \"auto\"\n", ColorChoice::Auto)]
#[case::always("color = \"always\"\n", ColorChoice::Always)]
#[case::never("color = \"never\"\n", ColorChoice::Never)]
fn color_reads_the_file(#[case] contents: &str, #[case] expected: ColorChoice) {
    let directory = TempDir::new().expect("temporary directory");
    let path = directory.path().join("weaver.toml");
    write_file(&path, contents).expect("write fixture file");
    let config = load_with_env(file_arguments(&path), Arc::new(MapEnv::new()))
        .expect("colour loads from the file");
    assert_eq!(config.color(), expected, "file {contents:?}");
}

/// The environment wins over a file value.
#[test]
fn environment_wins_over_the_file_for_color() {
    let directory = TempDir::new().expect("temporary directory");
    let path = directory.path().join("weaver.toml");
    write_file(&path, "color = \"never\"\n").expect("write fixture file");
    let env = Arc::new(MapEnv::new().with_var("WEAVER_COLOR", "always"));
    let config = load_with_env(file_arguments(&path), env).expect("both layers compose");
    assert_eq!(config.color(), ColorChoice::Always);
}

/// A command-line override wins over both a file and the environment.
#[test]
fn override_wins_over_file_and_environment_for_color() {
    let directory = TempDir::new().expect("temporary directory");
    let path = directory.path().join("weaver.toml");
    write_file(&path, "color = \"always\"\n").expect("write fixture file");
    let env = Arc::new(MapEnv::new().with_var("WEAVER_COLOR", "auto"));
    let overrides = PresentationOverrides {
        plain: None,
        no_pager: None,
        width: None,
        color: Some(ColorChoice::Never),
    };
    let config = PresentationConfig::load_layered(file_arguments(&path), env, &overrides)
        .expect("override wins");
    assert_eq!(config.color(), ColorChoice::Never);
}

/// The layer's value survives verbatim, including `always`; the policy, not
/// the configuration, decides that a lower-layer `always` behaves as `auto`.
#[rstest]
#[case::file("color = \"always\"\n", None, ColorChoice::Always)]
#[case::environment("", Some("always"), ColorChoice::Always)]
fn lower_layer_always_is_preserved_for_the_policy(
    #[case] contents: &str,
    #[case] env_value: Option<&str>,
    #[case] expected: ColorChoice,
) {
    let directory = TempDir::new().expect("temporary directory");
    let path = directory.path().join("weaver.toml");
    write_file(&path, contents).expect("write fixture file");
    let mut env = MapEnv::new();
    if let Some(value) = env_value {
        env = env.with_var("WEAVER_COLOR", value);
    }
    let config = load_with_env(file_arguments(&path), Arc::new(env)).expect("layers compose");
    assert_eq!(config.color(), expected);
}

/// An invalid value in a lower file layer is reported even when a higher
/// override supplies a valid one (D21).
#[test]
fn invalid_color_in_a_file_is_reported_even_when_overridden() {
    let directory = TempDir::new().expect("temporary directory");
    let path = directory.path().join("weaver.toml");
    write_file(&path, "color = \"sometimes\"\n").expect("write fixture file");
    let overrides = PresentationOverrides {
        plain: None,
        no_pager: None,
        width: None,
        color: Some(ColorChoice::Never),
    };
    let error = PresentationConfig::load_layered(
        file_arguments(&path),
        Arc::new(MapEnv::new()),
        &overrides,
    )
    .expect_err("D21 rejects an invalid lower layer");
    let message = error.to_string();
    assert!(message.contains("color"), "names setting: {message}");
    assert!(
        message.contains(&path.display().to_string()),
        "names the configuration file: {message}"
    );
    assert!(
        message.contains("auto, always, or never"),
        "states accepted values: {message}"
    );
}

/// An invalid `WEAVER_COLOR` names the variable and the accepted values.
#[test]
fn invalid_color_in_the_environment_names_the_variable() {
    let isolation = TempDir::new().expect("temporary directory");
    let env = Arc::new(
        MapEnv::new()
            .with_current_dir(isolation.path())
            .with_var("WEAVER_COLOR", "yes"),
    );
    let error = load_with_env(["weaver"], env).expect_err("invalid colour must fail");
    let message = error.to_string();
    assert!(message.contains("color"), "names setting: {message}");
    assert!(
        message.contains("WEAVER_COLOR"),
        "names environment variable: {message}"
    );
    assert!(
        message.contains("auto, always, or never"),
        "states accepted values: {message}"
    );
}

/// The derived parser must not claim `--color`: the CLI owns that flag.
#[test]
fn the_derived_parser_does_not_accept_color() {
    let isolation = TempDir::new().expect("temporary directory");
    let env = Arc::new(MapEnv::new().with_current_dir(isolation.path()));
    let result = load_with_env(["weaver", "--color", "always"], env);
    assert!(
        result.is_err(),
        "skip_cli must keep --color out of the derived parser"
    );
}
