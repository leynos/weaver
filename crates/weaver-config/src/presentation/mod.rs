//! Presentation settings for the human renderer.
//!
//! These settings are separate from [`crate::Config`] for two reasons. First,
//! `Config` is the daemon's shared schema: a field added there is forwarded to
//! `weaverd`, and a bad presentation value would stop `weaver daemon start`
//! from working at all. Second, the renderer's settings are only read when
//! human output is selected for one operation, so loading them eagerly would
//! make `weaver --capabilities` fail on a mistyped value.
//!
//! [`PresentationConfig`] shares `Config`'s prefix (`WEAVER_`), its discovery
//! order, and its file names, so a user configures both from one `weaver.toml`.
//! Its derived command-line flags are suppressed with `skip_cli`: the CLI owns
//! presentation flags, because they must appear after the command domain
//! rather than before it, and a flag the derived parser also accepted would
//! make the ordering rule ambiguous.
//!
//! ```toml
//! plain = true
//! width = 100
//! color = "auto"
//! ```
//!
//! The equivalent environment variables are `WEAVER_PLAIN`, `WEAVER_WIDTH`,
//! and `WEAVER_COLOR`.

mod boolean;
mod color;
mod columns;

use std::sync::Arc;

use ortho_config::{
    EnvSource,
    MergeLayer,
    MergeProvenance,
    OrthoConfig,
    OrthoError,
    ScanEnvSource,
    serde_json::Value,
};
use serde::{Deserialize, Serialize};

use self::{
    boolean::{ACCEPTED_BOOL_VALUES, parse_boolean_value},
    color::{ACCEPTED_COLOR_VALUES, parse_color_value},
    columns::ACCEPTED_WIDTH_VALUES,
};
pub use self::{
    boolean::{BooleanSettingError, parse_boolean_setting},
    color::{ColorChoice, ColorChoiceError},
    columns::{MAX_OUTPUT_COLUMNS, MIN_OUTPUT_COLUMNS, OutputColumns, OutputColumnsError},
};

/// Prefix of the environment variables that carry presentation settings.
const ENV_PREFIX: &str = "WEAVER_";

/// Failure loading or validating presentation settings.
///
/// Every layer is validated before merging, so an invalid value is reported
/// with the setting it names, the values it accepts, and the layer or file
/// that supplied it, even when a higher layer would have overridden it.
#[derive(Debug, thiserror::Error)]
pub enum PresentationError {
    /// A file or environment layer supplied a value the setting rejects.
    #[error("invalid value for {setting} in {origin}: expected {accepted}, got '{value}'")]
    InvalidSetting {
        /// Setting key as written in a file, such as `plain` or `width`.
        setting: &'static str,
        /// Rejected value rendered for display.
        value: String,
        /// Accepted values or range, in words.
        accepted: &'static str,
        /// Layer or file that supplied the value.
        origin: String,
    },
    /// `OrthoConfig` could not compose or merge the layers.
    #[error("{0}")]
    Composition(Arc<OrthoError>),
}

/// Presentation settings resolved from defaults, files, environment, and the
/// command line.
///
/// Each field is added by the milestone that first reads it, so no setting
/// exists before a consumer can honour it.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize, OrthoConfig)]
#[serde(default)]
#[ortho_config(
    prefix = "WEAVER",
    discovery(
        app_name = "weaver",
        config_file_name = "config.toml",
        dotfile_name = ".weaver.toml",
        project_file_name = "weaver.toml",
        config_cli_long = "config-path",
        config_cli_visible = true
    )
)]
pub struct PresentationConfig {
    /// Suppresses every kind of styling, decoration, and paging.
    ///
    /// A screen reader reads the plain form best, and plain output is also the
    /// most robust when piped, so this setting wins over colour, glyphs, and
    /// width selection once those settings exist.
    #[serde(default, deserialize_with = "boolean::deserialize_boolean_setting")]
    #[ortho_config(skip_cli, default = false)]
    pub plain: bool,
    /// Fixes the render width in terminal columns.
    ///
    /// When absent, the width is decided from the terminal or `COLUMNS`, and
    /// output is unbounded when redirected or in plain mode. Accepted values
    /// are 20 to 65,535.
    #[ortho_config(skip_cli)]
    pub width: Option<OutputColumns>,
    /// When colour is used for human output.
    ///
    /// `auto` follows the terminal, `NO_COLOR`, and `TERM`; `never` disables
    /// colour; `always` only forces colour when given on the command line. A
    /// file or environment layer's `always` behaves as `auto`, because a file
    /// may come from an untrusted repository (D4).
    #[serde(default)]
    #[ortho_config(skip_cli, default = ColorChoice::Auto)]
    pub color: ColorChoice,
}

/// Command-line presentation values supplied above every other layer.
///
/// An absent value is no override; a supplied value wins over the file and
/// environment layers.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
pub struct PresentationOverrides {
    /// Overrides `plain` when supplied.
    pub plain: Option<bool>,
    /// Overrides `width` when supplied.
    pub width: Option<OutputColumns>,
    /// Overrides `color` when supplied.
    pub color: Option<ColorChoice>,
}

impl PresentationConfig {
    /// Loads presentation settings from defaults, discovered files, the
    /// supplied environment, and command-line overrides.
    ///
    /// `arguments` carries the program name and any `--config-path`, exactly as
    /// the shared configuration loader receives them. Settings are validated
    /// against every file and environment layer before merging, so a bad value
    /// in a lower layer is an error even when a higher layer overrides it.
    ///
    /// # Errors
    ///
    /// Returns [`PresentationError::InvalidSetting`] when a file or environment
    /// layer supplies a value the setting rejects, and
    /// [`PresentationError::Composition`] when the layers cannot be composed or
    /// merged.
    pub fn load_layered<I, T, E>(
        arguments: I,
        environment: Arc<E>,
        overrides: &PresentationOverrides,
    ) -> Result<Self, PresentationError>
    where
        I: IntoIterator<Item = T>,
        T: Into<std::ffi::OsString> + Clone,
        E: EnvSource + ScanEnvSource + 'static,
    {
        let composition = Self::compose_layers_from_iter_with_env(arguments, environment);
        let program = composition.program_label().map(str::to_owned);
        let (layers, errors) = composition.into_parts();
        if let Some(error) = OrthoError::try_aggregate(errors) {
            return Err(PresentationError::Composition(Arc::new(error)));
        }
        validate_layers(&layers)?;
        let mut config = Self::merge_from_layers_with_program(layers, program.as_deref())
            .map_err(PresentationError::Composition)?;
        config.apply_overrides(overrides);
        Ok(config)
    }

    /// Applies command-line overrides above the loaded layers.
    pub const fn apply_overrides(&mut self, overrides: &PresentationOverrides) {
        if let Some(plain) = overrides.plain {
            self.plain = plain;
        }
        if let Some(width) = overrides.width {
            self.width = Some(width);
        }
        if let Some(color) = overrides.color {
            self.color = color;
        }
    }

    /// Returns whether plain output was selected.
    #[must_use]
    pub const fn is_plain(&self) -> bool { self.plain }

    /// Returns the explicit output width, when one was supplied.
    #[must_use]
    pub const fn width(&self) -> Option<OutputColumns> { self.width }

    /// Returns the selected colour choice.
    #[must_use]
    pub const fn color(&self) -> ColorChoice { self.color }
}

/// Validates every file, profile, and environment layer before merging.
fn validate_layers(layers: &[MergeLayer<'_>]) -> Result<(), PresentationError> {
    for layer in layers {
        validate_layer(layer)?;
    }
    Ok(())
}

/// Validates the presentation keys carried by one merge layer.
fn validate_layer(layer: &MergeLayer<'_>) -> Result<(), PresentationError> {
    let (MergeProvenance::File | MergeProvenance::Profile | MergeProvenance::Environment) =
        layer.provenance()
    else {
        return Ok(());
    };
    let Some(object) = layer.value().as_object() else {
        return Ok(());
    };
    if let Some(value) = object.get("plain")
        && parse_boolean_value(value).is_none()
    {
        return Err(invalid_setting(layer, "plain", ACCEPTED_BOOL_VALUES, value));
    }
    if let Some(value) = object.get("width")
        && parse_width_value(value).is_none()
    {
        return Err(invalid_setting(
            layer,
            "width",
            ACCEPTED_WIDTH_VALUES,
            value,
        ));
    }
    if let Some(value) = object.get("color")
        && parse_color_value(value).is_none()
    {
        return Err(invalid_setting(
            layer,
            "color",
            ACCEPTED_COLOR_VALUES,
            value,
        ));
    }
    Ok(())
}

/// Builds an invalid-setting error naming `layer` and `setting`.
fn invalid_setting(
    layer: &MergeLayer<'_>,
    setting: &'static str,
    accepted: &'static str,
    value: &Value,
) -> PresentationError {
    PresentationError::InvalidSetting {
        setting,
        value: render_value(value),
        accepted,
        origin: describe_layer(layer, setting),
    }
}

/// Describes the layer that supplied `setting`, naming the file or variable.
fn describe_layer(layer: &MergeLayer<'_>, setting: &str) -> String {
    match layer.provenance() {
        MergeProvenance::File => describe_file("configuration file", layer.path()),
        MergeProvenance::Profile => describe_file("profile", layer.path()),
        MergeProvenance::Environment => {
            format!(
                "environment variable {ENV_PREFIX}{}",
                setting.to_ascii_uppercase()
            )
        }
        MergeProvenance::Defaults => String::from("the defaults layer"),
        MergeProvenance::Cli => format!("command-line flag --{setting}"),
        // `MergeProvenance` is non-exhaustive; an unknown future layer is
        // named generically rather than silently attributed to another one.
        _ => String::from("an unrecognised configuration layer"),
    }
}

/// Formats a file layer description, appending the path when one is known.
fn describe_file(kind: &str, path: Option<&camino::Utf8Path>) -> String {
    path.map_or_else(|| String::from(kind), |known| format!("{kind} '{known}'"))
}

/// Renders a rejected JSON value for an error message.
fn render_value(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// Parses a JSON layer value as an output width.
fn parse_width_value(value: &Value) -> Option<OutputColumns> {
    match value {
        Value::Number(number) => {
            let parsed = number.as_u64()?;
            let columns = u16::try_from(parsed).ok()?;
            OutputColumns::new(columns).ok()
        }
        Value::String(text) => text.parse::<OutputColumns>().ok(),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    //! Unit tests for layer validation helpers.

    use std::borrow::Cow;

    use ortho_config::serde_json::json;

    use super::*;

    #[test]
    fn width_values_parse_from_numbers_and_strings_but_not_other_types() {
        assert_eq!(
            parse_width_value(&json!(100)).map(OutputColumns::get),
            Some(100)
        );
        assert_eq!(
            parse_width_value(&json!("100")).map(OutputColumns::get),
            Some(100)
        );
        assert!(parse_width_value(&json!(19)).is_none());
        assert!(parse_width_value(&json!(70_000)).is_none());
        assert!(parse_width_value(&json!(-1)).is_none());
        assert!(parse_width_value(&json!(true)).is_none());
        assert!(parse_width_value(&json!(null)).is_none());
    }

    #[test]
    fn render_value_shows_strings_without_quotes_and_other_types_as_json() {
        assert_eq!(render_value(&json!("5")), "5");
        assert_eq!(render_value(&json!(5)), "5");
        assert_eq!(render_value(&json!(true)), "true");
    }

    #[test]
    fn describe_file_appends_a_known_path() {
        assert_eq!(
            describe_file("configuration file", None),
            "configuration file"
        );
        let path = camino::Utf8Path::new("/tmp/weaver.toml");
        assert_eq!(
            describe_file("configuration file", Some(path)),
            "configuration file '/tmp/weaver.toml'"
        );
    }

    #[test]
    fn boolean_and_width_layers_are_checked_for_rejected_values() {
        let layer = MergeLayer::environment(Cow::Owned(json!({"plain": "maybe"})));
        let error = validate_layer(&layer).expect_err("invalid plain must fail");
        let message = error.to_string();
        assert!(message.contains("plain"));
        assert!(message.contains("WEAVER_PLAIN"));
        assert!(message.contains("true, false, 1, or 0"));

        let width_layer = MergeLayer::file(
            Cow::Owned(json!({"width": 5})),
            Some(camino::Utf8PathBuf::from("/tmp/weaver.toml")),
        );
        let width_message = validate_layer(&width_layer)
            .expect_err("invalid width must fail")
            .to_string();
        assert!(width_message.contains("/tmp/weaver.toml"));
        assert!(width_message.contains("width"));
        assert!(width_message.contains("20 and 65535"));
    }

    #[test]
    fn valid_layers_and_non_presentation_layers_are_accepted() {
        let layer = MergeLayer::environment(Cow::Owned(json!({
            "plain": 1,
            "width": 80,
            "daemon_socket": "tcp://localhost:1"
        })));
        assert!(validate_layer(&layer).is_ok());

        let defaults = MergeLayer::defaults(Cow::Owned(json!({"plain": "maybe"})));
        assert!(
            validate_layer(&defaults).is_ok(),
            "defaults are produced by typed Rust, not validated as user input"
        );
    }
}
