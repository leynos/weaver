//! Layer-precedence tests for [`PresentationConfig`].
//!
//! Each case builds its own `MapEnv` and its own configuration file, so no test
//! reads the host's environment or working directory. The file is passed
//! explicitly through `--config-path`, which is the only way to guarantee which
//! file is loaded without mutating the process.

use std::sync::Arc;

use ortho_config::{MapEnv, OrthoConfig as _};
use rstest::rstest;
use tempfile::TempDir;
use weaver_config::PresentationConfig;

/// Supplies `plain` from the environment and no file.
#[rstest]
#[case::environment_wins_over_default("true", true)]
#[case::environment_can_disable("false", false)]
fn plain_reads_the_environment(#[case] value: &str, #[case] expected: bool) {
    let env = Arc::new(MapEnv::new().with_var("WEAVER_PLAIN", value));

    let config = PresentationConfig::load_from_iter_with_env(["weaver"], env)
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
    write_file(&path, contents);

    let arguments = [
        String::from("weaver"),
        String::from("--config-path"),
        path.display().to_string(),
    ];
    let env = Arc::new(MapEnv::new());
    let config = PresentationConfig::load_from_iter_with_env(arguments, env)
        .expect("the presentation settings load from the file");

    assert_eq!(config.is_plain(), expected, "file {contents:?}");
}

/// A default of plain output being off when nothing supplies it.
#[test]
fn plain_defaults_to_off() {
    let env = Arc::new(MapEnv::new());
    let config = PresentationConfig::load_from_iter_with_env(["weaver"], env)
        .expect("the presentation settings load from defaults");
    assert!(!config.is_plain());
}

/// The environment wins over the file, as the documented precedence requires.
#[test]
fn environment_wins_over_the_file() {
    let directory = TempDir::new().expect("temporary directory");
    let path = directory.path().join("weaver.toml");
    write_file(&path, "plain = false\n");

    let arguments = [
        String::from("weaver"),
        String::from("--config-path"),
        path.display().to_string(),
    ];
    let env = Arc::new(MapEnv::new().with_var("WEAVER_PLAIN", "true"));
    let config =
        PresentationConfig::load_from_iter_with_env(arguments, env).expect("both layers compose");

    assert!(config.is_plain(), "the environment must override the file");
}

/// The derived parser must not claim `--plain`: the CLI owns that flag.
#[test]
fn the_derived_parser_does_not_accept_plain() {
    let env = Arc::new(MapEnv::new());
    let result = PresentationConfig::load_from_iter_with_env(["weaver", "--plain"], env);
    assert!(
        result.is_err(),
        "skip_cli must keep the flag out of the derived parser"
    );
}

/// Writes `contents` to `path` through a capability handle.
fn write_file(path: &std::path::Path, contents: &str) {
    let parent = path.parent().expect("the fixture has a parent");
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .expect("the fixture has a name");
    let directory = cap_std::fs::Dir::open_ambient_dir(parent, cap_std::ambient_authority())
        .expect("open the fixture directory");
    directory
        .write(name, contents)
        .expect("write the fixture file");
}
