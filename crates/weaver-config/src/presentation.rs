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
//! Its derived command-line flag is suppressed with `skip_cli`: the CLI owns
//! `--plain`, because a presentation flag must appear after the command domain
//! rather than before it, and a flag the derived parser also accepted would
//! make the ordering rule ambiguous.
//!
//! ```toml
//! plain = true
//! ```
//!
//! The equivalent environment variable is `WEAVER_PLAIN`.

use ortho_config::OrthoConfig;
use serde::{Deserialize, Serialize};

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
    #[ortho_config(skip_cli, default = false)]
    pub plain: bool,
}

impl PresentationConfig {
    /// Loads presentation settings from defaults, files, the environment, and
    /// the supplied arguments.
    ///
    /// `arguments` carries the program name and any `--config-path`, exactly as
    /// the shared configuration loader receives them. The `--plain` flag is not
    /// read here; the CLI merges it as a higher layer.
    ///
    /// # Errors
    ///
    /// Returns an [`ortho_config::OrthoError`] when a source cannot be read or a
    /// value fails validation.
    pub fn load_from_arguments<I, T>(arguments: I) -> ortho_config::OrthoResult<Self>
    where
        I: IntoIterator<Item = T>,
        T: Into<std::ffi::OsString> + Clone,
    {
        Self::load_from_iter(arguments)
    }

    /// Returns whether plain output was selected.
    #[must_use]
    pub const fn is_plain(&self) -> bool { self.plain }
}
