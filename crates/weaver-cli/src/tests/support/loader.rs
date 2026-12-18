//! Fixed-configuration and pseudo-locale test doubles for the CLI harness.

use std::{ffi::OsString, sync::Arc};

use anyhow::Result;
use weaver_config::{Config, PresentationConfig, PresentationOverrides};

use crate::{AppError, ConfigLoader};

/// A config loader that returns a fixed configuration for tests.
pub(crate) struct StaticConfigLoader {
    /// Fixed shared configuration returned by [`ConfigLoader::load`].
    config: Config,
    /// Isolated environment the presentation layers read.
    presentation_env: Arc<ortho_config::MapEnv>,
}

impl StaticConfigLoader {
    /// Builds a loader returning `config` and loading presentation layers from
    /// `presentation_env`.
    pub(crate) fn new(config: Config, presentation_env: Arc<ortho_config::MapEnv>) -> Self {
        Self {
            config,
            presentation_env,
        }
    }
}

impl ConfigLoader for StaticConfigLoader {
    fn load(&self, _args: &[OsString]) -> Result<Config, AppError> { Ok(self.config.clone()) }

    fn load_presentation(
        &self,
        args: &[OsString],
        overrides: PresentationOverrides,
    ) -> Result<PresentationConfig, AppError> {
        PresentationConfig::load_layered(
            args.iter().cloned(),
            Arc::clone(&self.presentation_env),
            &overrides,
        )
        .map_err(AppError::LoadPresentation)
    }
}

/// A localizer that rewrites every message identifier, proving translation
/// reaches renderer prose without touching protocol values.
pub(crate) struct PseudoLocalizer;

impl ortho_config::Localizer for PseudoLocalizer {
    fn lookup(
        &self,
        id: &str,
        _args: Option<&ortho_config::LocalizationArgs<'_>>,
    ) -> Option<String> {
        Some(format!("translated:{id}"))
    }
}
