//! Backend-backed adapter for `observe graph-slice`.
//!
//! `FusionBackendAdapter` is the only place in the handler that operates on
//! `FusionBackends` and the daemon's `SemanticBackendProvider`; the composition
//! root `handle` only accepts the registry and hands it to this adapter. The
//! adapter exposes a cloned extractor handle and best-effort LSP enrichment;
//! the orchestration decides when either is needed.

use weaver_cards::{SymbolCard, TreeSitterCardExtractor};

use super::adapter::BackendAdapter;
use crate::{
    backends::FusionBackends,
    dispatch::observe::enrich::{self, EnrichmentOutcome},
    semantic_provider::SemanticBackendProvider,
};

/// Adapts the daemon's fused backend registry to the slice backend port.
pub(super) struct FusionBackendAdapter<'a> {
    /// Registry that provisions the extractor and the LSP host.
    backends: &'a mut FusionBackends<SemanticBackendProvider>,
}

impl<'a> FusionBackendAdapter<'a> {
    /// Wraps the daemon backend registry for one handler invocation.
    #[must_use]
    pub(super) const fn new(backends: &'a mut FusionBackends<SemanticBackendProvider>) -> Self {
        Self { backends }
    }
}

impl BackendAdapter for FusionBackendAdapter<'_> {
    fn card_extractor(&self) -> TreeSitterCardExtractor {
        self.backends.provider().card_extractor().clone()
    }

    fn try_enrich_card(&mut self, card: &mut SymbolCard, source: &str) -> EnrichmentOutcome {
        enrich::try_lsp_enrichment(card, source, self.backends)
    }
}
