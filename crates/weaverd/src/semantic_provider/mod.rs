//! Semantic backend provider managing the LSP host.
//!
//! This module provides a `BackendProvider` implementation that manages the
//! `LspHost` for semantic operations like definition lookup and reference
//! finding. The provider lazily initializes the LSP host when the semantic
//! backend is first requested.

use std::{fmt, sync::Mutex};

use tracing::debug;
use weaver_cards::TreeSitterCardExtractor;
use weaver_config::{CapabilityMatrix, Config};
use weaver_lsp_host::{Language, LspHost, adapter::ProcessLanguageServer};

use crate::backends::{BackendKind, BackendProvider, BackendStartupError};

/// Tracing target for semantic backend diagnostics.
const BACKEND_TARGET: &str = concat!(env!("CARGO_PKG_NAME"), "::backends::semantic");

/// Error returned when the LSP host mutex is poisoned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LspHostPoisonedError;

impl fmt::Display for LspHostPoisonedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "LSP host mutex poisoned")
    }
}

impl std::error::Error for LspHostPoisonedError {}

/// Backend provider that manages the LSP host for semantic operations.
///
/// The provider lazily creates the `LspHost` when the `Semantic` backend is
/// first requested, using the capability matrix from configuration to apply
/// capability overrides.
pub struct SemanticBackendProvider {
    /// Capability overrides applied when the LSP host is created.
    capability_matrix: CapabilityMatrix,
    /// Tree-sitter extractor shared with card requests.
    card_extractor: TreeSitterCardExtractor,
    /// Lazily initialised LSP host, guarded because starts may race.
    lsp_host: Mutex<Option<LspHost>>,
}

impl fmt::Debug for SemanticBackendProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let host_status = self.lsp_host.lock().map_or("poisoned", |guard| {
            if guard.is_some() {
                "initialized"
            } else {
                "not initialized"
            }
        });
        f.debug_struct("SemanticBackendProvider")
            .field("capability_matrix", &self.capability_matrix)
            .field("card_extractor", &self.card_extractor)
            .field("lsp_host", &host_status)
            .finish()
    }
}

impl SemanticBackendProvider {
    /// Creates a new provider with the given capability matrix.
    ///
    /// # Panics
    ///
    /// Panics if `card_cache_capacity` is zero.
    #[must_use]
    pub fn new(capability_matrix: CapabilityMatrix, card_cache_capacity: usize) -> Self {
        Self {
            capability_matrix,
            card_extractor: TreeSitterCardExtractor::with_cache_capacity(card_cache_capacity),
            lsp_host: Mutex::new(None),
        }
    }

    /// Supplies a test host whose registered adapters survive semantic startup.
    ///
    /// For example, an empty `LspHost::new(CapabilityMatrix::default())`
    /// exercises degradation without launching any language servers.
    ///
    /// # Errors
    /// Returns an error if the host mutex is poisoned.
    ///
    /// # Panics
    /// Panics if `card_cache_capacity` is zero.
    #[cfg(any(test, feature = "test-support"))]
    #[doc(hidden)]
    pub fn with_lsp_host_for_tests(
        capability_matrix: CapabilityMatrix,
        lsp_host: LspHost,
        card_cache_capacity: usize,
    ) -> Result<Self, LspHostPoisonedError> {
        let provider = Self::new(capability_matrix, card_cache_capacity);
        let mut guard = provider.lsp_host.lock().map_err(|_| LspHostPoisonedError)?;
        *guard = Some(lsp_host);
        drop(guard);
        Ok(provider)
    }

    /// Returns the shared Tree-sitter card extractor.
    #[must_use]
    pub const fn card_extractor(&self) -> &TreeSitterCardExtractor { &self.card_extractor }

    /// Executes a closure with a reference to the initialized LSP host.
    ///
    /// Returns `Ok(None)` if the host has not been started, or
    /// `Err(LspHostPoisonedError)` if the lock is poisoned.
    ///
    /// # Errors
    ///
    /// Returns `LspHostPoisonedError` if the mutex is poisoned.
    ///
    /// # Example
    ///
    /// ```ignore
    /// provider.with_lsp_host(|host| {
    ///     host.goto_definition(language, params)
    /// })?;
    /// ```
    pub fn with_lsp_host<F, R>(&self, f: F) -> Result<Option<R>, LspHostPoisonedError>
    where
        F: FnOnce(&LspHost) -> R,
    {
        let guard = self.lsp_host.lock().map_err(|_| LspHostPoisonedError)?;
        Ok(guard.as_ref().map(f))
    }

    /// Executes a closure with a mutable reference to the initialized LSP host.
    ///
    /// Returns `Ok(None)` if the host has not been started, or
    /// `Err(LspHostPoisonedError)` if the lock is poisoned.
    ///
    /// # Errors
    ///
    /// Returns `LspHostPoisonedError` if the mutex is poisoned.
    pub fn with_lsp_host_mut<F, R>(&self, f: F) -> Result<Option<R>, LspHostPoisonedError>
    where
        F: FnOnce(&mut LspHost) -> R,
    {
        let mut guard = self.lsp_host.lock().map_err(|_| LspHostPoisonedError)?;
        Ok(guard.as_mut().map(f))
    }

    /// Returns whether the LSP host has been initialized.
    ///
    /// # Errors
    ///
    /// Returns `LspHostPoisonedError` if the mutex is poisoned.
    pub fn is_initialized(&self) -> Result<bool, LspHostPoisonedError> {
        let guard = self.lsp_host.lock().map_err(|_| LspHostPoisonedError)?;
        Ok(guard.is_some())
    }
}

/// Languages for which process-based adapters are registered.
const SUPPORTED_LANGUAGES: [Language; 3] = [Language::Rust, Language::Python, Language::TypeScript];

/// Creates and configures an LSP host with process-based adapters.
fn create_lsp_host(capability_matrix: &CapabilityMatrix) -> Result<LspHost, BackendStartupError> {
    debug!(
        target: BACKEND_TARGET,
        "initializing LSP host with process-based language server adapters"
    );
    let mut host = LspHost::new(capability_matrix.clone());

    // Register process-based adapters that spawn real language servers.
    for language in SUPPORTED_LANGUAGES {
        debug!(
            target: BACKEND_TARGET,
            %language,
            "registering process-based language server adapter"
        );
        host.register_language(language, Box::new(ProcessLanguageServer::new(language)))
            .map_err(|e| {
                BackendStartupError::new(
                    BackendKind::Semantic,
                    format!("failed to register {language} server: {e}"),
                )
            })?;
    }

    Ok(host)
}

impl BackendProvider for SemanticBackendProvider {
    fn start_backend(
        &self,
        kind: BackendKind,
        _config: &Config,
    ) -> Result<(), BackendStartupError> {
        match kind {
            BackendKind::Semantic => {
                let mut guard = self
                    .lsp_host
                    .lock()
                    .map_err(|_| BackendStartupError::new(kind, "lock poisoned"))?;

                if guard.is_none() {
                    *guard = Some(create_lsp_host(&self.capability_matrix)?);
                }
                Ok(())
            }
            BackendKind::Syntactic | BackendKind::Relational => {
                // Other backends not yet implemented; log and succeed to allow
                // partial functionality
                tracing::warn!(
                    target: BACKEND_TARGET,
                    backend = %kind,
                    "backend start requested but not yet implemented"
                );
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    //! Unit tests for semantic provider configuration and backend provider.

    use rstest::{fixture, rstest};
    use weaver_config::SocketEndpoint;

    use super::*;

    #[fixture]
    fn config() -> Config {
        Config {
            daemon_socket: SocketEndpoint::unix("/tmp/weaver-test/socket.sock"),
            ..Config::default()
        }
    }

    #[fixture]
    fn provider() -> SemanticBackendProvider {
        SemanticBackendProvider::new(
            CapabilityMatrix::default(),
            weaver_cards::DEFAULT_CACHE_CAPACITY,
        )
    }

    #[rstest]
    fn creates_lsp_host_on_semantic_start(provider: SemanticBackendProvider, config: Config) {
        provider
            .start_backend(BackendKind::Semantic, &config)
            .expect("start backend");

        assert!(
            provider.is_initialized().expect("lock not poisoned"),
            "LSP host should be created after starting semantic backend"
        );
    }

    #[rstest]
    fn semantic_start_preserves_empty_snapshot_host(config: Config) {
        let provider = SemanticBackendProvider::with_lsp_host_for_tests(
            CapabilityMatrix::default(),
            LspHost::new(CapabilityMatrix::default()),
            weaver_cards::DEFAULT_CACHE_CAPACITY,
        )
        .expect("install empty host");
        provider
            .start_backend(BackendKind::Semantic, &config)
            .expect("start semantic backend");
        let result = provider
            .with_lsp_host_mut(|host| host.initialize(Language::Python))
            .expect("access snapshot host");
        assert!(
            matches!(
                result,
                Some(Err(weaver_lsp_host::LspHostError::UnknownLanguage { .. }))
            ),
            "semantic startup must leave Python unregistered"
        );
    }

    #[rstest]
    fn semantic_start_is_idempotent(provider: SemanticBackendProvider, config: Config) {
        provider
            .start_backend(BackendKind::Semantic, &config)
            .expect("first start");
        provider
            .start_backend(BackendKind::Semantic, &config)
            .expect("second start");

        assert!(provider.is_initialized().expect("lock not poisoned"));
    }

    #[rstest]
    fn syntactic_backend_succeeds_with_warning(provider: SemanticBackendProvider, config: Config) {
        // Should succeed even though not implemented
        provider
            .start_backend(BackendKind::Syntactic, &config)
            .expect("syntactic start");
    }
}
