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
//! no_pager = true
//! width = 100
//! color = "auto"
//! ```
//!
//! The equivalent environment variables are `WEAVER_PLAIN`, `WEAVER_NO_PAGER`,
//! `WEAVER_WIDTH`, and `WEAVER_COLOR`.

mod boolean;
mod color;
mod columns;
mod validate;

use std::sync::Arc;

use ortho_config::{EnvSource, OrthoConfig, OrthoError, ScanEnvSource};
use serde::{Deserialize, Serialize};

use self::validate::validate_layers;
pub use self::{
    boolean::{BooleanSettingError, parse_boolean_setting},
    color::{ColorChoice, ColorChoiceError, ColorChoiceParser},
    columns::{MAX_OUTPUT_COLUMNS, MIN_OUTPUT_COLUMNS, OutputColumns, OutputColumnsError},
};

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
    /// most robust when piped, so this setting wins over colour and glyphs and
    /// switches off automatic width selection; an explicit `width` still
    /// applies.
    #[serde(default, deserialize_with = "boolean::deserialize_boolean_setting")]
    #[ortho_config(skip_cli, default = false)]
    pub plain: bool,
    /// Disables paging for human output.
    ///
    /// Paging also requires terminals on standard input, output, and error, so
    /// this setting only removes the pager; it never causes paging outside a
    /// terminal.
    #[serde(default, deserialize_with = "boolean::deserialize_boolean_setting")]
    #[ortho_config(skip_cli, default = false)]
    pub no_pager: bool,
    /// Fixes the render width in terminal columns.
    ///
    /// When absent, automatic width selection derives a bound from the
    /// terminal or `COLUMNS`, and yields unbounded output when redirected or
    /// in plain mode. An explicit width is honoured in every mode, including
    /// plain mode. Accepted values are 20 to 65,535.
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
    /// Overrides `no_pager` when supplied.
    pub no_pager: Option<bool>,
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
        if let Some(no_pager) = overrides.no_pager {
            self.no_pager = no_pager;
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

    /// Returns whether paging was disabled.
    #[must_use]
    pub const fn is_no_pager(&self) -> bool { self.no_pager }

    /// Returns the explicit output width, when one was supplied.
    #[must_use]
    pub const fn width(&self) -> Option<OutputColumns> { self.width }

    /// Returns the selected colour choice.
    #[must_use]
    pub const fn color(&self) -> ColorChoice { self.color }
}
