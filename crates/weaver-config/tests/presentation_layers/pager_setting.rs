//! Paging-disable setting cases for `no_pager`.

use std::sync::Arc;

use ortho_config::MapEnv;
use rstest::rstest;
use tempfile::TempDir;
use weaver_config::{PresentationConfig, PresentationOverrides};

use super::helpers::{load_with_env, write_file};

/// Builds `--config-path` arguments for `path`.
fn file_arguments(path: &std::path::Path) -> [String; 3] {
    [
        String::from("weaver"),
        String::from("--config-path"),
        path.display().to_string(),
    ]
}

#[test]
fn no_pager_defaults_to_false() {
    let isolation = TempDir::new().expect("temporary directory");
    let env = Arc::new(MapEnv::new().with_current_dir(isolation.path()));
    let config = load_with_env(["weaver"], env).expect("defaults load");
    assert!(!config.is_no_pager());
}

#[rstest]
#[case::true_word("true", true)]
#[case::false_word("false", false)]
#[case::one("1", true)]
#[case::zero("0", false)]
fn no_pager_reads_the_environment(#[case] raw: &str, #[case] expected: bool) {
    let isolation = TempDir::new().expect("temporary directory");
    let env = Arc::new(
        MapEnv::new()
            .with_current_dir(isolation.path())
            .with_var("WEAVER_NO_PAGER", raw),
    );
    let config = load_with_env(["weaver"], env).expect("no_pager loads from the environment");
    assert_eq!(config.is_no_pager(), expected, "WEAVER_NO_PAGER={raw}");
}

#[rstest]
#[case::true_word("no_pager = true\n", true)]
#[case::false_word("no_pager = false\n", false)]
#[case::quoted_one("no_pager = \"1\"\n", true)]
#[case::quoted_zero("no_pager = \"0\"\n", false)]
fn no_pager_reads_the_file(#[case] contents: &str, #[case] expected: bool) {
    let directory = TempDir::new().expect("temporary directory");
    let path = directory.path().join("weaver.toml");
    write_file(&path, contents).expect("write fixture file");
    let config = load_with_env(file_arguments(&path), Arc::new(MapEnv::new()))
        .expect("no_pager loads from the file");
    assert_eq!(config.is_no_pager(), expected, "file {contents:?}");
}

#[test]
fn override_wins_over_file_and_environment_for_no_pager() {
    let directory = TempDir::new().expect("temporary directory");
    let path = directory.path().join("weaver.toml");
    write_file(&path, "no_pager = false\n").expect("write fixture file");
    let env = Arc::new(MapEnv::new().with_var("WEAVER_NO_PAGER", "0"));
    let overrides = PresentationOverrides {
        plain: None,
        no_pager: Some(true),
        width: None,
        color: None,
    };
    let config = PresentationConfig::load_layered(file_arguments(&path), env, &overrides)
        .expect("override wins");
    assert!(config.is_no_pager());

    let disabling = PresentationOverrides {
        plain: None,
        no_pager: Some(false),
        width: None,
        color: None,
    };
    let file_enabled = directory.path().join("enabled.toml");
    write_file(&file_enabled, "no_pager = true\n").expect("write fixture file");
    let disabled = PresentationConfig::load_layered(
        file_arguments(&file_enabled),
        Arc::new(MapEnv::new()),
        &disabling,
    )
    .expect("false override wins");
    assert!(!disabled.is_no_pager());
}

#[test]
fn the_derived_parser_does_not_accept_no_pager() {
    let isolation = TempDir::new().expect("temporary directory");
    let env = Arc::new(MapEnv::new().with_current_dir(isolation.path()));
    let result = load_with_env(["weaver", "--no-pager"], env);
    assert!(
        result.is_err(),
        "skip_cli must keep --no-pager out of the derived parser"
    );
}
