//! Width and boolean precedence cases, including D21 lower-layer errors.

use std::sync::Arc;

use ortho_config::MapEnv;
use rstest::rstest;
use tempfile::TempDir;
use weaver_config::{OutputColumns, PresentationConfig, PresentationOverrides};

use super::helpers::{load_with_env, write_file};

/// One boolean spelling accepted by the file layer.
struct BoolSpelling {
    /// The raw `plain` value written to the file.
    raw: &'static str,
    /// The resolved plain mode expected for that spelling.
    expected: bool,
}

/// One width spelling accepted by the file layer.
struct WidthSpelling {
    /// The complete file contents.
    contents: &'static str,
    /// The resolved width expected for those contents.
    expected: u16,
}

/// One invalid lower-layer file case.
struct InvalidFileCase {
    /// The file contents containing the invalid value.
    contents: &'static str,
    /// The setting name the error must mention.
    setting: &'static str,
    /// The layer name the error must mention.
    source_fragment: &'static str,
}

/// One invalid environment-layer case.
struct InvalidEnvironmentCase {
    /// The environment variable carrying the invalid value.
    variable: &'static str,
    /// The invalid value assigned to the variable.
    value: &'static str,
    /// The setting name the error must mention.
    setting: &'static str,
}

/// Builds the CLI arguments selecting `path` through `--config-path`.
fn path_arguments(path: &std::path::Path) -> [String; 3] {
    [
        String::from("weaver"),
        String::from("--config-path"),
        path.display().to_string(),
    ]
}

/// Loads a presentation configuration from `path` with `env`.
fn load_path_with_env(
    path: &std::path::Path,
    env: MapEnv,
) -> Result<PresentationConfig, weaver_config::PresentationError> {
    load_with_env(path_arguments(path), Arc::new(env))
}

/// Builds overrides that supply valid values for every presentation setting.
fn valid_overrides() -> PresentationOverrides {
    PresentationOverrides {
        plain: Some(false),
        no_pager: Some(false),
        width: Some(override_width()),
        color: None,
    }
}

/// Returns the fixed override width used by the invalid-layer cases.
fn override_width() -> OutputColumns {
    let Ok(width) = "80".parse() else {
        panic!("the fixture override width must parse");
    };
    width
}

/// The file layer accepts every documented boolean spelling.
#[rstest]
#[case::true_word(BoolSpelling { raw: "true", expected: true })]
#[case::false_word(BoolSpelling { raw: "false", expected: false })]
#[case::one(BoolSpelling { raw: "1", expected: true })]
#[case::zero(BoolSpelling { raw: "0", expected: false })]
#[case::quoted_one(BoolSpelling { raw: "\"1\"", expected: true })]
#[case::quoted_zero(BoolSpelling { raw: "\"0\"", expected: false })]
fn plain_accepts_all_boolean_spellings_in_a_file(#[case] spelling: BoolSpelling) {
    let directory = TempDir::new().expect("temporary directory");
    let path = directory.path().join("weaver.toml");
    write_file(&path, &format!("plain = {}\n", spelling.raw)).expect("write fixture file");

    let config =
        load_path_with_env(&path, MapEnv::new()).expect("every documented spelling is accepted");

    assert_eq!(
        config.is_plain(),
        spelling.expected,
        "plain = {}",
        spelling.raw
    );
}

/// The environment layer accepts the same boolean spellings.
#[rstest]
#[case::one("1", true)]
#[case::zero("0", false)]
fn plain_accepts_digit_spellings_in_the_environment(#[case] raw: &str, #[case] expected: bool) {
    let isolation = TempDir::new().expect("temporary directory");
    let env = Arc::new(
        MapEnv::new()
            .with_current_dir(isolation.path())
            .with_var("WEAVER_PLAIN", raw),
    );
    let config = load_with_env(["weaver"], env).expect("digit spellings are accepted");
    assert_eq!(config.is_plain(), expected, "WEAVER_PLAIN={raw}");
}

/// The width comes from the environment when no file or override supplies it.
#[test]
fn width_reads_the_environment() {
    let isolation = TempDir::new().expect("temporary directory");
    let env = Arc::new(
        MapEnv::new()
            .with_current_dir(isolation.path())
            .with_var("WEAVER_WIDTH", "100"),
    );
    let config = load_with_env(["weaver"], env).expect("width loads from the environment");
    assert_eq!(config.width().map(OutputColumns::get), Some(100));
}

/// The width comes from a configuration file as a number or a string.
#[rstest]
#[case::number(WidthSpelling { contents: "width = 100\n", expected: 100 })]
#[case::string(WidthSpelling { contents: "width = \"100\"\n", expected: 100 })]
fn width_reads_the_file(#[case] spelling: WidthSpelling) {
    let directory = TempDir::new().expect("temporary directory");
    let path = directory.path().join("weaver.toml");
    write_file(&path, spelling.contents).expect("write fixture file");

    let config = load_path_with_env(&path, MapEnv::new()).expect("width loads from the file");
    assert_eq!(
        config.width().map(OutputColumns::get),
        Some(spelling.expected)
    );
}

/// The environment wins over the file for width, and an override wins over both.
#[test]
fn width_follows_layer_precedence() {
    let directory = TempDir::new().expect("temporary directory");
    let path = directory.path().join("weaver.toml");
    write_file(&path, "width = 40\n").expect("write fixture file");
    let arguments = path_arguments(&path);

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
    let directory = TempDir::new().expect("temporary directory");
    let path = directory.path().join("weaver.toml");
    write_file(&path, &layer_file_contents(case)).expect("write fixture file");

    let config = PresentationConfig::load_layered(
        path_arguments(&path),
        Arc::new(layer_environment(case)),
        &layer_overrides(case),
    )
    .expect("layers compose");

    assert_eq!(config.is_plain(), expected_plain(case), "plain");
    assert_eq!(
        config.width().map(OutputColumns::get),
        expected_width(case),
        "width"
    );
}

/// Builds the configuration file contents for one layer case.
fn layer_file_contents(case: LayerCase) -> String {
    let (file, _, _, file_plain, ..) = case;
    if file {
        format!("plain = {file_plain}\nwidth = 40\n")
    } else {
        String::new()
    }
}

/// Builds the environment variables for one layer case.
fn layer_environment(case: LayerCase) -> MapEnv {
    let (_, environment, _, _, env_plain, env_width, _) = case;
    if !environment {
        return MapEnv::new();
    }
    let mut env = MapEnv::new().with_var("WEAVER_PLAIN", if env_plain { "true" } else { "false" });
    if let Some(width) = env_width {
        env = env.with_var("WEAVER_WIDTH", width.to_string());
    }
    env
}

/// Builds the command-line overrides for one layer case.
fn layer_overrides(case: LayerCase) -> PresentationOverrides {
    let (_, _, has_override, _, _, _, override_plain) = case;
    if has_override {
        PresentationOverrides {
            plain: Some(override_plain),
            no_pager: None,
            width: Some(override_width()),
            color: None,
        }
    } else {
        PresentationOverrides::default()
    }
}

/// Returns the expected plain mode for one layer case.
const fn expected_plain(case: LayerCase) -> bool {
    let (file, environment, has_override, file_plain, env_plain, _, override_plain) = case;
    if has_override {
        override_plain
    } else if environment {
        env_plain
    } else {
        file && file_plain
    }
}

/// Returns the expected width for one layer case.
const fn expected_width(case: LayerCase) -> Option<u16> {
    let (file, _, has_override, _, _, env_width, _) = case;
    if has_override {
        Some(80)
    } else if env_width.is_some() {
        env_width
    } else if file {
        Some(40)
    } else {
        None
    }
}

/// An invalid value in a lower layer is reported even when a higher layer
/// overrides it (D21).
#[rstest]
#[case::file_invalid(InvalidFileCase {
    contents: "plain = \"maybe\"\n",
    setting: "plain",
    source_fragment: "configuration file",
})]
#[case::file_no_pager_invalid(InvalidFileCase {
    contents: "no_pager = \"maybe\"\n",
    setting: "no_pager",
    source_fragment: "configuration file",
})]
#[case::file_width_invalid(InvalidFileCase {
    contents: "width = 5\n",
    setting: "width",
    source_fragment: "configuration file",
})]
fn invalid_lower_file_layer_is_reported_even_when_overridden(#[case] case: InvalidFileCase) {
    let directory = TempDir::new().expect("temporary directory");
    let path = directory.path().join("weaver.toml");
    write_file(&path, case.contents).expect("write fixture file");
    let arguments = path_arguments(&path);
    let env = MapEnv::new().with_var("WEAVER_PLAIN", "false");
    let overrides = valid_overrides();
    let error = PresentationConfig::load_layered(arguments, Arc::new(env), &overrides)
        .expect_err("D21 rejects an invalid lower layer");
    let message = error.to_string();
    let setting = case.setting;
    assert!(
        message.contains(setting),
        "names setting {setting}: {message}"
    );
    let source_fragment = case.source_fragment;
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
#[case::plain(InvalidEnvironmentCase {
    variable: "WEAVER_PLAIN",
    value: "maybe",
    setting: "plain",
})]
#[case::no_pager(InvalidEnvironmentCase {
    variable: "WEAVER_NO_PAGER",
    value: "maybe",
    setting: "no_pager",
})]
#[case::width(InvalidEnvironmentCase {
    variable: "WEAVER_WIDTH",
    value: "5",
    setting: "width",
})]
fn invalid_environment_layer_is_reported_with_provenance(#[case] case: InvalidEnvironmentCase) {
    let directory = TempDir::new().expect("temporary directory");
    let path = directory.path().join("empty.toml");
    write_file(&path, "").expect("write fixture file");
    let arguments = path_arguments(&path);
    let env = MapEnv::new().with_var(case.variable, case.value);
    let error = PresentationConfig::load_layered(arguments, Arc::new(env), &valid_overrides())
        .expect_err("invalid environment layer must fail");
    let message = error.to_string();
    let setting = case.setting;
    let variable = case.variable;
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
