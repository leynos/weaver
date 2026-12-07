//! Handler for the `observe graph-slice` command and its dispatch entry point.
//!
//! `handle` is the composition root: it wires the production
//! `FileSourceAdapter` and `FusionBackendAdapter` into `handle_with_adapters`,
//! which owns the slice policy. The router's workspace boundary reaches the
//! source adapter, so a client URI can only read a workspace file.
//!
//! Submodules: `adapter` (ports and `SourceError`), `budget` (budgets and
//! spillover), `file_adapter` (filesystem source), `fusion_adapter` (backend
//! registry), `status` (exit status and refusals), `trace` (tracing events).

use std::{collections::BTreeMap, io::Write, path::Path};

mod adapter;
mod budget;
mod file_adapter;
mod fusion_adapter;
mod status;
mod trace;

use weaver_cards::{
    CardExtractionError,
    CardExtractionInput,
    DetailLevel,
    GraphSliceRequest,
    GraphSliceResponse,
    SymbolCard,
    TreeSitterCardExtractor,
    graph_slice::{SliceConstraints, SliceEntry, SliceRefusalReason},
};

use self::{
    adapter::{BackendAdapter, ResolvedSource, SourceAdapter},
    budget::apply_card_budget,
    file_adapter::FileSourceAdapter,
    fusion_adapter::FusionBackendAdapter,
    status::{GRAPH_SLICE_SCHEMA_VERSION, exit_status, refusal},
    trace::{
        log_discovery_capped,
        log_enrichment_completed,
        log_enrichment_skipped,
        log_request_received,
    },
};
use super::enrich::EnrichmentOutcome;
use crate::{
    backends::FusionBackends,
    dispatch::{
        errors::DispatchError,
        request::CommandRequest,
        response::ResponseWriter,
        router::DispatchResult,
        workspace::WorkspaceBoundary,
    },
    semantic_provider::SemanticBackendProvider,
};

/// Upper bound on same-file positions probed while discovering sibling cards.
const MAX_SAME_FILE_DISCOVERY_POSITIONS: usize = 256;

/// Renders the final path component, falling back to a placeholder when it is
/// absent or not valid UTF-8.
fn display_filename(path: &Path) -> &str {
    path.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("<unknown>")
}

/// Handles the `observe graph-slice` command and serializes a deterministic same-file response.
///
/// The source URI must resolve to a canonical path inside `workspace_root`.
/// Symlinks and `..` components are resolved before the boundary check, so a
/// URI cannot reach a file outside the workspace through a link planted within
/// it.
///
/// # Errors
/// Returns a [`DispatchError`] if the request arguments are malformed, the
/// source path escapes the workspace boundary, or the response cannot be
/// serialized.
pub fn handle<W: Write>(
    request: &CommandRequest,
    writer: &mut ResponseWriter<W>,
    backends: &mut FusionBackends<SemanticBackendProvider>,
    workspace: &WorkspaceBoundary,
) -> Result<DispatchResult, DispatchError> {
    handle_with_adapters(
        request,
        writer,
        &FileSourceAdapter::new(workspace),
        &mut FusionBackendAdapter::new(backends),
    )
}

/// Runs the handler against injected source and backend ports.
///
/// This is the composition seam for the handler. Production dispatch reaches it
/// through [`handle`], which supplies the filesystem and fused-backend
/// adapters; tests supply stubs so the slice policy can be exercised without
/// touching a real file or backend.
///
/// # Errors
///
/// Returns a [`DispatchError`] when the request arguments are malformed, the
/// source adapter cannot resolve or read the requested URI, or the response
/// cannot be serialized. The adapter's source error is converted at this
/// boundary, so the orchestration below never names an infrastructure error
/// type.
fn handle_with_adapters<W, S, B>(
    request: &CommandRequest,
    writer: &mut ResponseWriter<W>,
    source_adapter: &S,
    backend_adapter: &mut B,
) -> Result<DispatchResult, DispatchError>
where
    W: Write,
    S: SourceAdapter,
    B: BackendAdapter,
{
    let slice_request = GraphSliceRequest::parse(&request.arguments)
        .map_err(|error| DispatchError::invalid_arguments(error.to_string()))?;
    let source = source_adapter.resolve_source(slice_request.uri())?;
    let response = build_response(&slice_request, &source, backend_adapter)?;

    let status = exit_status(&response);
    let json = serde_json::to_string(&response)?;
    writer.write_stdout(json)?;
    Ok(DispatchResult::with_status(status))
}
/// Orchestrates the full graph-slice response for a validated `file://` URI.
///
/// **Execution order:** extracts the entry card, optionally enriches it via LSP, discovers
/// sibling symbols via [`discover_same_file_cards`], applies the card budget via
/// [`apply_card_budget`], enriches surviving sibling cards, and returns a
/// [`GraphSliceResponse::Success`].
///
/// **Error contract:** returns `Ok(GraphSliceResponse::Refusal { … })` for client-attributable
/// extraction errors; returns `Err(DispatchError)` only for unexpected internal failures.
///
/// The span attributes the count-only budget and discovery events to one request.
#[tracing::instrument(
    level = "debug",
    skip_all,
    fields(uri = %request.uri(), line = request.line(), column = request.column())
)]
fn build_response<B: BackendAdapter>(
    request: &GraphSliceRequest,
    source: &ResolvedSource,
    backend: &mut B,
) -> Result<GraphSliceResponse, DispatchError> {
    log_request_received(request);
    let extractor = backend.card_extractor();
    let mut entry_card = match extractor.extract(CardExtractionInput {
        path: &source.path,
        source: &source.content,
        line: request.line(),
        column: request.column(),
        detail: request.entry_detail(),
    }) {
        Ok(card) => card,
        Err(error) => return map_extraction_error(error),
    };
    enrich_card_if_requested(
        backend,
        &mut entry_card,
        request.entry_detail(),
        &source.content,
    );
    let entry_symbol_id = entry_card.symbol.symbol_id.clone();
    let (sibling_cards, discovery_capped) =
        discover_same_file_cards(request, source, &entry_symbol_id, backend)?;
    let (mut cards, spillover) = apply_card_budget(
        entry_card,
        &sibling_cards,
        request.budget().max_cards(),
        discovery_capped,
    );
    // Enrich only the cards that survive budget truncation (entry card is already enriched).
    for card in cards.iter_mut().skip(1) {
        enrich_card_if_requested(backend, card, request.node_detail(), &source.content);
    }

    Ok(GraphSliceResponse::Success {
        schema_version: String::from(GRAPH_SLICE_SCHEMA_VERSION),
        slice_version: 1,
        entry: SliceEntry {
            symbol_id: entry_symbol_id,
        },
        constraints: SliceConstraints {
            depth: request.depth(),
            direction: request.direction(),
            edge_types: request.edge_types().to_vec(),
            min_confidence: request.min_confidence(),
            budget: *request.budget(),
            entry_detail: request.entry_detail(),
            node_detail: request.node_detail(),
        },
        cards,
        edges: Vec::new(),
        spillover,
    })
}
/// Extracts sibling `SymbolCard` values from the same source file, bounded by the discovery cap.
fn discover_same_file_cards<B: BackendAdapter>(
    request: &GraphSliceRequest,
    source: &ResolvedSource,
    entry_symbol_id: &str,
    backend: &B,
) -> Result<(Vec<SymbolCard>, bool), DispatchError> {
    let extractor = backend.card_extractor();
    let mut cards = BTreeMap::new();
    let (candidate_positions, discovery_capped) = candidate_positions(&source.content);
    if discovery_capped {
        log_discovery_capped(&source.path, &source.content);
    }
    for (line, column) in candidate_positions {
        if (line, column) == (request.line(), request.column()) {
            continue;
        }
        let Some(card) =
            extract_same_file_card(&extractor, source, (line, column), request.node_detail())?
        else {
            continue;
        };
        if card.symbol.symbol_id == entry_symbol_id {
            continue;
        }
        cards.entry(card.symbol.symbol_id.clone()).or_insert(card);
    }
    let mut ordered_cards = cards.into_values().collect::<Vec<_>>();
    ordered_cards.sort_by(stable_card_order);
    Ok((ordered_cards, discovery_capped))
}

/// Attempts to extract one `SymbolCard` at `position`, returning `None` for benign misses.
fn extract_same_file_card(
    extractor: &TreeSitterCardExtractor,
    source: &ResolvedSource,
    position: (u32, u32),
    detail: DetailLevel,
) -> Result<Option<SymbolCard>, DispatchError> {
    let (line, column) = position;
    match extractor.extract(CardExtractionInput {
        path: &source.path,
        source: &source.content,
        line,
        column,
        detail,
    }) {
        Ok(card) => Ok(Some(card)),
        Err(
            CardExtractionError::NoSymbolAtPosition { .. }
            | CardExtractionError::UnsupportedLanguage { .. },
        ) => Ok(None),
        Err(error @ CardExtractionError::PositionOutOfRange { .. }) => {
            Err(DispatchError::internal(format!(
                "computed position {line}:{column} should be valid during same-file slice \
                 discovery: {error}"
            )))
        }
        Err(CardExtractionError::InvalidPath { path }) => Err(DispatchError::internal(format!(
            "Tree-sitter extractor requires an absolute path: {}",
            display_filename(&path)
        ))),
        Err(CardExtractionError::Parse { language, message }) => Err(DispatchError::internal(
            format!("Tree-sitter parse failed for {language}: {message}"),
        )),
    }
}
/// Yields `(line, column)` pairs for each non-blank line, capped at discovery limit.
fn candidate_positions(source: &str) -> (Vec<(u32, u32)>, bool) {
    let mut positions = source
        .lines()
        .enumerate()
        .filter_map(|(index, line)| {
            // The 1-based line number is only representable while the index
            // fits in `u32`; later lines are skipped rather than truncated.
            let line_number = u32::try_from(index).ok()?.checked_add(1)?;
            first_non_whitespace_column(line).map(|column| (line_number, column))
        })
        // Bound extraction work until later symbol-table discovery milestones.
        .take(MAX_SAME_FILE_DISCOVERY_POSITIONS + 1)
        .collect::<Vec<_>>();
    let discovery_capped = positions.len() > MAX_SAME_FILE_DISCOVERY_POSITIONS;
    positions.truncate(MAX_SAME_FILE_DISCOVERY_POSITIONS);
    (positions, discovery_capped)
}
/// Returns the 1-based character column of the first non-whitespace character in `line`, or `None`
/// if the line is blank.
fn first_non_whitespace_column(line: &str) -> Option<u32> {
    let index = line.chars().position(|ch| !ch.is_whitespace())?;
    u32::try_from(index).ok()?.checked_add(1)
}
/// Defines a deterministic total order over `SymbolCard` values for reproducible slice output.
///
/// The symbol ID is the final tie-breaker, so cards that share every display
/// and location key still sort canonically rather than retaining input order.
fn stable_card_order(left: &SymbolCard, right: &SymbolCard) -> std::cmp::Ordering {
    let left_ref = &left.symbol.symbol_ref;
    let right_ref = &right.symbol.symbol_ref;
    (
        left_ref.container.as_deref().unwrap_or_default(),
        left_ref.name.as_str(),
        left_ref.kind,
        left_ref.range.start.line,
        left_ref.range.start.column,
        left_ref.range.end.line,
        left_ref.range.end.column,
        left.symbol.symbol_id.as_str(),
    )
        .cmp(&(
            right_ref.container.as_deref().unwrap_or_default(),
            right_ref.name.as_str(),
            right_ref.kind,
            right_ref.range.start.line,
            right_ref.range.start.column,
            right_ref.range.end.line,
            right_ref.range.end.column,
            right.symbol.symbol_id.as_str(),
        ))
}
/// Applies LSP semantic enrichment to `card` when `detail` is at least `Semantic`.
///
/// The detail threshold and provenance normalization are slice policy and stay
/// here; the backend adapter only performs the LSP attempt. Enrichment is
/// **best-effort**: if the LSP backend is unavailable or returns no hover
/// information, the card is left unchanged and the function returns normally.
/// Callers must not rely on enrichment having occurred; use the card's
/// `provenance.sources` field to confirm which providers contributed.
///
/// On successful enrichment, `normalize_lsp_provenance` is called to remove
/// degraded tree-sitter entries and ensure `lsp_hover` appears in sources.
fn enrich_card_if_requested<B: BackendAdapter>(
    backend: &mut B,
    card: &mut SymbolCard,
    detail: DetailLevel,
    source: &str,
) {
    if detail < DetailLevel::Semantic {
        log_enrichment_skipped(&card.symbol.symbol_id);
        return;
    }
    let outcome = backend.try_enrich_card(card, source);
    if outcome == EnrichmentOutcome::Enriched {
        normalize_lsp_provenance(card);
    }
    log_enrichment_completed(&card.symbol.symbol_id, outcome);
}
/// Replaces degraded Tree-sitter provenance entries with `lsp_hover` after successful enrichment.
fn normalize_lsp_provenance(card: &mut SymbolCard) {
    card.provenance
        .sources
        .retain(|source_name| source_name != "tree_sitter_degraded_semantic");
    if !card
        .provenance
        .sources
        .iter()
        .any(|source_name| source_name == "lsp_hover")
    {
        card.provenance.sources.push(String::from("lsp_hover"));
    }
}
/// Converts a `CardExtractionError` into either a structured `GraphSliceResponse::Refusal` or a
/// `DispatchError`.
fn map_extraction_error(error: CardExtractionError) -> Result<GraphSliceResponse, DispatchError> {
    match error {
        CardExtractionError::UnsupportedLanguage { path } => Ok(refusal(
            SliceRefusalReason::UnsupportedLanguage,
            format!(
                "observe graph-slice: unsupported language for '{}'",
                display_filename(&path)
            ),
        )),
        CardExtractionError::InvalidPath { path } => Err(DispatchError::internal(format!(
            "Tree-sitter extractor requires an absolute path: {}",
            display_filename(&path)
        ))),
        CardExtractionError::NoSymbolAtPosition { line, column } => Ok(refusal(
            SliceRefusalReason::NoSymbolAtPosition,
            format!("observe graph-slice: no symbol found at {line}:{column}"),
        )),
        CardExtractionError::PositionOutOfRange { line, column } => Ok(refusal(
            SliceRefusalReason::PositionOutOfRange,
            format!(
                "observe graph-slice: position {line}:{column} is outside the bounds of the file"
            ),
        )),
        CardExtractionError::Parse { language, message } => Err(DispatchError::internal(format!(
            "Tree-sitter parse failed for {language}: {message}"
        ))),
    }
}
#[cfg(test)]
#[path = "../graph_slice_file_adapter_tests.rs"]
mod file_adapter_tests;
#[cfg(test)]
#[path = "../graph_slice_orchestration_tests.rs"]
mod orchestration_tests;
#[cfg(test)]
#[path = "../graph_slice_tests.rs"]
mod tests;
