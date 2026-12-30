//! Layer-precedence tests for [`PresentationConfig`].
//!
//! Each case builds its own `MapEnv` and its own configuration file, so no test
//! reads the host's environment or working directory. Tests without an explicit
//! selector pin `MapEnv::with_current_dir` to an empty temporary directory, so an
//! ambient `weaver.toml` in the process working directory cannot change what
//! they load. Sibling modules cover colour, paging, and precedence cases.

mod colour;
mod helpers;
mod pager_setting;
mod precedence;

use std::sync::Arc;

use helpers::{create_dir, load_with_env, selector_arguments, write_ambient_candidate, write_file};
use ortho_config::MapEnv;
use rstest::rstest;
use tempfile::TempDir;

/// An existing empty explicit selector selects nothing and does not fall back
/// to an ambient automatic candidate that enables plain output.
#[test]
fn empty_explicit_selector_does_not_fall_back_to_the_ambient_candidate() {
    let directory = TempDir::new().expect("temporary directory");
    let xdg_root = directory.path().join("xdg-config");
    create_dir(&xdg_root).expect("create fixture directory");
    write_ambient_candidate(&xdg_root).expect("write ambient candidate");
    let explicit = directory.path().join("empty.toml");
    write_file(&explicit, "").expect("write fixture file");

    let env = Arc::new(MapEnv::new().with_var("XDG_CONFIG_HOME", xdg_root.as_os_str()));
    let arguments = selector_arguments(&explicit, false);
    let config = load_with_env(arguments, env).expect("an existing empty explicit selector loads");

    assert!(
        !config.is_plain(),
        "the ambient candidate must not be consulted beside an explicit selector"
    );
}

/// A broken explicit selector fails and names the explicit path rather than
/// falling back to the valid ambient candidate; both spellings are exercised.
#[rstest]
#[case::separated(false)]
#[case::attached(true)]
fn broken_explicit_selector_names_the_path_without_fallback(#[case] attached: bool) {
    let directory = TempDir::new().expect("temporary directory");
    let xdg_root = directory.path().join("xdg-config");
    create_dir(&xdg_root).expect("create fixture directory");
    write_ambient_candidate(&xdg_root).expect("write ambient candidate");
    let explicit = directory.path().join("broken.toml");
    write_file(&explicit, "plain = \"maybe\"\n").expect("write fixture file");

    let env = Arc::new(MapEnv::new().with_var("XDG_CONFIG_HOME", xdg_root.as_os_str()));
    let arguments = selector_arguments(&explicit, attached);
    let error = load_with_env(arguments, env).expect_err("a broken explicit selector must fail");
    let message = error.to_string();

    assert!(
        message.contains(&explicit.display().to_string()),
        "error must name the explicit selector path: {message}"
    );
    assert!(
        message.contains("plain"),
        "error must name the offending setting: {message}"
    );
}

/// An invalid environment value names the setting and the environment layer.
#[test]
fn invalid_environment_value_names_the_setting_and_layer() {
    let directory = TempDir::new().expect("temporary directory");
    let explicit = directory.path().join("empty.toml");
    write_file(&explicit, "").expect("write fixture file");
    let env = Arc::new(MapEnv::new().with_var("WEAVER_PLAIN", "maybe"));

    let arguments = selector_arguments(&explicit, false);
    let error = load_with_env(arguments, env).expect_err("an invalid boolean must fail");
    let message = error.to_string();

    assert!(
        message.contains("plain") && message.contains("WEAVER_PLAIN"),
        "error must name the setting and environment variable: {message}"
    );
}

/// Supplies `plain` from the environment and no file.
#[rstest]
#[case::environment_wins_over_default("true", true)]
#[case::environment_can_disable("false", false)]
fn plain_reads_the_environment(#[case] value: &str, #[case] expected: bool) {
    let isolation = TempDir::new().expect("temporary directory");
    let env = Arc::new(
        MapEnv::new()
            .with_current_dir(isolation.path())
            .with_var("WEAVER_PLAIN", value),
    );

    let config = load_with_env(["weaver"], env)
        .expect("the presentation settings load from the environment");

    assert_eq!(config.is_plain(), expected);
}

/// Supplies `plain` from a configuration file.
#[rstest]
#[case::file_enables("plain = true\n", true)]
#[case::file_disables("plain = false\n", false)]
fn plain_reads_the_file(#[case] contents: &str, #[case] expected: bool) {
    let directory = TempDir::new().expect("temporary directory");
    let path = directory.path().join("weaver.toml");
    write_file(&path, contents).expect("write fixture file");

    let arguments = [
        String::from("weaver"),
        String::from("--config-path"),
        path.display().to_string(),
    ];
    let env = Arc::new(MapEnv::new());
    let config =
        load_with_env(arguments, env).expect("the presentation settings load from the file");

    assert_eq!(config.is_plain(), expected, "file {contents:?}");
}

/// A default of plain output being off when nothing supplies it.
#[test]
fn plain_defaults_to_off() {
    let isolation = TempDir::new().expect("temporary directory");
    let env = Arc::new(MapEnv::new().with_current_dir(isolation.path()));
    let config =
        load_with_env(["weaver"], env).expect("the presentation settings load from defaults");
    assert!(!config.is_plain());
}

/// The environment wins over the file, as the documented precedence requires.
#[test]
fn environment_wins_over_the_file() {
    let directory = TempDir::new().expect("temporary directory");
    let path = directory.path().join("weaver.toml");
    write_file(&path, "plain = false\n").expect("write fixture file");

    let arguments = [
        String::from("weaver"),
        String::from("--config-path"),
        path.display().to_string(),
    ];
    let env = Arc::new(MapEnv::new().with_var("WEAVER_PLAIN", "true"));
    let config = load_with_env(arguments, env).expect("both layers compose");

    assert!(config.is_plain(), "the environment must override the file");
}

/// The derived parser must not claim `--plain`: the CLI owns that flag.
#[test]
fn the_derived_parser_does_not_accept_plain() {
    let isolation = TempDir::new().expect("temporary directory");
    let env = Arc::new(MapEnv::new().with_current_dir(isolation.path()));
    let result = load_with_env(["weaver", "--plain"], env);
    assert!(
        result.is_err(),
        "skip_cli must keep the flag out of the derived parser"
    );
}
