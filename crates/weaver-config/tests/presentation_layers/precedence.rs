//! Width and boolean precedence cases, including D21 lower-layer errors.

use std::sync::Arc;

use ortho_config::MapEnv;
use rstest::rstest;
use tempfile::TempDir;
use weaver_config::{OutputColumns, PresentationConfig, PresentationOverrides};

use super::helpers::{load_with_env, write_file};

/// The file layer accepts every documented boolean spelling.
#[rstest]
#[case::true_word("true", true)]
#[case::false_word("false", false)]
#[case::one("1", true)]
#[case::zero("0", false)]
#[case::quoted_one("\"1\"", true)]
#[case::quoted_zero("\"0\"", false)]
fn plain_accepts_all_boolean_spellings_in_a_file(#[case] raw: &str, #[case] expected: bool) {
    let directory = TempDir::new().expect("temporary directory");
    let path = directory.path().join("weaver.toml");
    write_file(&path, &format!("plain = {raw}\n")).expect("write fixture file");

    let arguments = [
        String::from("weaver"),
        String::from("--config-path"),
        path.display().to_string(),
    ];
    let config = load_with_env(arguments, Arc::new(MapEnv::new()))
        .expect("every documented spelling is accepted");

    assert_eq!(config.is_plain(), expected, "plain = {raw}");
}

/// The environment layer accepts the same boolean spellings.
#[rstest]
#[case::one("1", true)]
#[case::zero("0", false)]
fn plain_accepts_digit_spellings_in_the_environment(#[case] raw: &str, #[case] expected: bool) {
    let env = Arc::new(MapEnv::new().with_var("WEAVER_PLAIN", raw));
    let config = load_with_env(["weaver"], env).expect("digit spellings are accepted");
    assert_eq!(config.is_plain(), expected, "WEAVER_PLAIN={raw}");
}

/// The width comes from the environment when no file or override supplies it.
#[test]
fn width_reads_the_environment() {
    let env = Arc::new(MapEnv::new().with_var("WEAVER_WIDTH", "100"));
    let config = load_with_env(["weaver"], env).expect("width loads from the environment");
    assert_eq!(config.width().map(OutputColumns::get), Some(100));
}

/// The width comes from a configuration file as a number or a string.
#[rstest]
#[case::number("width = 100\n", 100)]
#[case::string("width = \"100\"\n", 100)]
fn width_reads_the_file(#[case] contents: &str, #[case] expected: u16) {
    let directory = TempDir::new().expect("temporary directory");
    let path = directory.path().join("weaver.toml");
    write_file(&path, contents).expect("write fixture file");

    let arguments = [
        String::from("weaver"),
        String::from("--config-path"),
        path.display().to_string(),
    ];
    let config =
        load_with_env(arguments, Arc::new(MapEnv::new())).expect("width loads from the file");
    assert_eq!(config.width().map(OutputColumns::get), Some(expected));
}

/// The environment wins over the file for width, and an override wins over both.
#[test]
fn width_follows_layer_precedence() {
    let directory = TempDir::new().expect("temporary directory");
    let path = directory.path().join("weaver.toml");
    write_file(&path, "width = 40\n").expect("write fixture file");
    let arguments = [
        String::from("weaver"),
        String::from("--config-path"),
        path.display().to_string(),
    ];

    let from_env = load_with_env(
        arguments.clone(),
        Arc::new(MapEnv::new().with_var("WEAVER_WIDTH", "60")),
    )
    .expect("layers compose");
    assert_eq!(from_env.width().map(OutputColumns::get), Some(60));

    let override_width = "80".parse().expect("valid override width");
    let overrides = PresentationOverrides {
        plain: Some(false),
        no_pager: None,
        width: Some(override_width),
        color: None,
    };
    let from_override = PresentationConfig::load_layered(
        arguments,
        Arc::new(MapEnv::new().with_var("WEAVER_WIDTH", "60")),
        &overrides,
    )
    .expect("override wins");
    assert_eq!(from_override.width().map(OutputColumns::get), Some(80));
}

/// Every presence subset of file, environment, and override resolves in
/// order, including both polarities of `plain` and `width`.
type LayerCase = (bool, bool, bool, bool, bool, Option<u16>, bool);

#[rstest]
#[case::defaults((false, false, false, false, false, None, false))]
#[case::file_plain((true, false, false, false, true, None, true))]
#[case::env_plain((false, true, false, false, false, Some(50), false))]
#[case::all_plain((true, true, false, false, true, Some(60), true))]
#[case::override_plain((false, false, true, true, false, Some(80), false))]
#[case::file_and_override((true, false, true, false, false, Some(80), false))]
#[case::env_and_override((false, true, true, false, false, Some(50), true))]
#[case::all_three((true, true, true, false, true, Some(60), false))]
fn layer_presence_subsets_resolve_in_order(#[case] case: LayerCase) {
    let (file, environment, has_override, file_plain, env_plain, env_width, override_plain) = case;
    let directory = TempDir::new().expect("temporary directory");
    let path = directory.path().join("weaver.toml");
    let contents = if file {
        format!("plain = {file_plain}\nwidth = 40\n")
    } else {
        String::new()
    };
    write_file(&path, &contents).expect("write fixture file");

    let mut env = MapEnv::new();
    if environment {
        env = env.with_var("WEAVER_PLAIN", if env_plain { "true" } else { "false" });
        if let Some(width) = env_width {
            env = env.with_var("WEAVER_WIDTH", width.to_string());
        }
    }
    let overrides = if has_override {
        PresentationOverrides {
            plain: Some(override_plain),
            no_pager: None,
            width: Some("80".parse().expect("valid override width")),
            color: None,
        }
    } else {
        PresentationOverrides::default()
    };
    let arguments = [
        String::from("weaver"),
        String::from("--config-path"),
        path.display().to_string(),
    ];
    let config = PresentationConfig::load_layered(arguments, Arc::new(env), &overrides)
        .expect("layers compose");

    let expected_plain = if has_override {
        override_plain
    } else if environment {
        env_plain
    } else {
        file && file_plain
    };
    let expected_width = if has_override {
        Some(80)
    } else if env_width.is_some() {
        env_width
    } else if file {
        Some(40)
    } else {
        None
    };
    assert_eq!(config.is_plain(), expected_plain, "plain");
    assert_eq!(
        config.width().map(OutputColumns::get),
        expected_width,
        "width"
    );
}

/// An invalid value in a lower layer is reported even when a higher layer
/// overrides it (D21).
#[rstest]
#[case::file_invalid("plain = \"maybe\"\n", "plain", "configuration file")]
#[case::file_no_pager_invalid("no_pager = \"maybe\"\n", "no_pager", "configuration file")]
#[case::file_width_invalid("width = 5\n", "width", "configuration file")]
fn invalid_lower_file_layer_is_reported_even_when_overridden(
    #[case] contents: &str,
    #[case] setting: &str,
    #[case] source_fragment: &str,
) {
    let directory = TempDir::new().expect("temporary directory");
    let path = directory.path().join("weaver.toml");
    write_file(&path, contents).expect("write fixture file");
    let arguments = [
        String::from("weaver"),
        String::from("--config-path"),
        path.display().to_string(),
    ];
    let mut env = MapEnv::new();
    env = env.with_var("WEAVER_PLAIN", "false");
    let overrides = PresentationOverrides {
        plain: Some(false),
        no_pager: None,
        width: Some("80".parse().expect("valid override width")),
        color: None,
    };
    let error = PresentationConfig::load_layered(arguments, Arc::new(env), &overrides)
        .expect_err("D21 rejects an invalid lower layer");
    let message = error.to_string();
    assert!(
        message.contains(setting),
        "names setting {setting}: {message}"
    );
    assert!(
        message.contains(source_fragment),
        "names layer {source_fragment}: {message}"
    );
    assert!(
        message.contains(&path.display().to_string()),
        "names the configuration file: {message}"
    );
}

/// An invalid environment value is reported with the variable name even when
/// an override supplies a valid one.
#[rstest]
#[case::plain("WEAVER_PLAIN", "maybe", "plain")]
#[case::no_pager("WEAVER_NO_PAGER", "maybe", "no_pager")]
#[case::width("WEAVER_WIDTH", "5", "width")]
fn invalid_environment_layer_is_reported_with_provenance(
    #[case] variable: &str,
    #[case] value: &str,
    #[case] setting: &str,
) {
    let directory = TempDir::new().expect("temporary directory");
    let path = directory.path().join("empty.toml");
    write_file(&path, "").expect("write fixture file");
    let arguments = [
        String::from("weaver"),
        String::from("--config-path"),
        path.display().to_string(),
    ];
    let overrides = PresentationOverrides {
        plain: Some(false),
        no_pager: None,
        width: Some("80".parse().expect("valid override width")),
        color: None,
    };
    let error = PresentationConfig::load_layered(
        arguments,
        Arc::new(MapEnv::new().with_var(variable, value)),
        &overrides,
    )
    .expect_err("invalid environment layer must fail");
    let message = error.to_string();
    assert!(message.contains(setting), "names setting: {message}");
    assert!(
        message.contains(variable),
        "names environment variable {variable}: {message}"
    );
}

/// The width setting rejects values outside the documented range from every
/// layer, naming the accepted range.
#[test]
fn invalid_width_names_the_accepted_range() {
    let directory = TempDir::new().expect("temporary directory");
    let path = directory.path().join("weaver.toml");
    write_file(&path, "width = 5\n").expect("write fixture file");
    let arguments = [
        String::from("weaver"),
        String::from("--config-path"),
        path.display().to_string(),
    ];
    let error = load_with_env(arguments, Arc::new(MapEnv::new())).expect_err("width 5 is rejected");
    let message = error.to_string();
    assert!(
        message.contains("20") && message.contains("65535"),
        "accepted range stated: {message}"
    );
}

/// The derived parser must not claim `--width` either.
#[test]
fn the_derived_parser_does_not_accept_width() {
    let env = Arc::new(MapEnv::new());
    let result = load_with_env(["weaver", "--width", "100"], env);
    assert!(
        result.is_err(),
        "skip_cli must keep --width out of the derived parser"
    );
}
