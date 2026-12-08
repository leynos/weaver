//! Stub-adapter tests for the `observe graph-slice` orchestration policy.
//!
//! The handler's policy — extract the entry card, discover siblings, apply the
//! budget, and enrich only the cards the response keeps — is exercised here
//! through the `SourceAdapter` and `BackendAdapter` ports. A stub source serves
//! in-memory text and a stub backend records enrichment requests, so a failure
//! names an orchestration rule rather than filesystem or backend behaviour.

use std::path::PathBuf;

use serde_json::Value;
use weaver_cards::{SymbolCard, TreeSitterCardExtractor};

use super::{
    adapter::{BackendAdapter, ResolvedSource, SourceAdapter, SourceError},
    handle_with_adapters,
    tests::support::response_payload,
};
use crate::dispatch::{
    errors::DispatchError,
    observe::enrich::EnrichmentOutcome,
    request::CommandRequest,
    response::ResponseWriter,
};

/// A source port that serves one preconfigured resolution result.
struct StubSource {
    /// Result returned for every `resolve_source` call.
    result: Result<ResolvedSource, SourceError>,
}

impl SourceAdapter for StubSource {
    fn resolve_source(&self, _uri: &str) -> Result<ResolvedSource, SourceError> {
        self.result.clone()
    }
}

/// A backend port with a real extractor and a record of enrichment calls.
struct StubBackend {
    /// Extractor used for Tree-sitter parsing of the in-memory source.
    extractor: TreeSitterCardExtractor,
    /// Outcome reported for every enrichment attempt.
    outcome: EnrichmentOutcome,
    /// Symbol IDs passed to `try_enrich_card`, in call order.
    enriched_symbols: Vec<String>,
}

impl StubBackend {
    /// Builds a stub backend reporting `outcome` from every enrichment attempt.
    fn new(outcome: EnrichmentOutcome) -> Self {
        Self {
            extractor: TreeSitterCardExtractor::new(),
            outcome,
            enriched_symbols: Vec::new(),
        }
    }
}

impl BackendAdapter for StubBackend {
    fn card_extractor(&self) -> TreeSitterCardExtractor { self.extractor.clone() }

    fn try_enrich_card(&mut self, card: &mut SymbolCard, _source: &str) -> EnrichmentOutcome {
        self.enriched_symbols.push(card.symbol.symbol_id.clone());
        self.outcome
    }
}

/// Builds a graph-slice request for `uri` with `arguments` appended.
fn request(uri: &str, arguments: &[&str]) -> Result<CommandRequest, String> {
    let mut all_arguments = vec!["--uri", uri];
    all_arguments.extend_from_slice(arguments);
    let payload = serde_json::json!({
        "command": {"domain": "observe", "operation": "graph-slice"},
        "arguments": all_arguments,
    });
    let json =
        serde_json::to_vec(&payload).map_err(|error| format!("serialise request: {error}"))?;
    CommandRequest::parse(&json).map_err(|error| format!("parse request: {error}"))
}

/// In-memory source text holding two top-level Rust functions.
fn two_function_source() -> ResolvedSource {
    ResolvedSource {
        path: PathBuf::from("/virtual/slice.rs"),
        content: String::from("fn alpha() {}\n\nfn beta() {}\n"),
    }
}

/// Runs the handler with stub adapters, returning the payload it wrote.
fn dispatch_success(
    source: &StubSource,
    backend: &mut StubBackend,
    request: &CommandRequest,
) -> Result<(i32, Value), String> {
    let mut output = Vec::new();
    let mut writer = ResponseWriter::new(&mut output);
    let result = handle_with_adapters(request, &mut writer, source, backend)
        .map_err(|error| format!("dispatch: {error}"))?;
    response_payload(output).map(|payload| (result.status, payload))
}

/// Returns the `sources` array of the card at `index`, if present.
fn card_sources(payload: &Value, index: usize) -> Option<&Vec<Value>> {
    payload
        .get("cards")
        .and_then(Value::as_array)
        .and_then(|cards| cards.get(index))
        .and_then(|card| card.get("provenance"))
        .and_then(|provenance| provenance.get("sources"))
        .and_then(Value::as_array)
}

#[test]
fn orchestrates_extraction_discovery_and_enrichment_without_infrastructure() {
    let source = StubSource {
        result: Ok(two_function_source()),
    };
    let request = request(
        "file:///virtual/slice.rs",
        &[
            "--position",
            "1:4",
            "--entry-detail",
            "semantic",
            "--node-detail",
            "semantic",
        ],
    )
    .expect("build request");
    let mut backend = StubBackend::new(EnrichmentOutcome::Enriched);

    let (status, payload) = dispatch_success(&source, &mut backend, &request).expect("dispatch");

    assert_eq!(status, 0, "expected a success status");
    assert_eq!(
        payload.get("status").and_then(Value::as_str),
        Some("success"),
        "expected a success payload"
    );
    assert_eq!(
        payload.get("cards").and_then(Value::as_array).map(Vec::len),
        Some(2),
        "expected the entry card and one sibling"
    );
    assert_eq!(
        backend.enriched_symbols.len(),
        2,
        "the entry card and the surviving sibling should both be enriched"
    );
    let sources = card_sources(&payload, 0).expect("entry card provenance sources");
    assert!(
        sources.iter().any(|source_name| source_name == "lsp_hover"),
        "successful enrichment should advertise lsp_hover provenance"
    );
}

#[test]
fn structure_detail_skips_enrichment_entirely() {
    let source = StubSource {
        result: Ok(two_function_source()),
    };
    let request = request(
        "file:///virtual/slice.rs",
        &[
            "--position",
            "1:4",
            "--entry-detail",
            "structure",
            "--node-detail",
            "structure",
        ],
    )
    .expect("build request");
    let mut backend = StubBackend::new(EnrichmentOutcome::Enriched);

    let (status, payload) = dispatch_success(&source, &mut backend, &request).expect("dispatch");

    assert_eq!(status, 0, "expected a success status");
    assert!(
        backend.enriched_symbols.is_empty(),
        "detail below semantic must not reach the backend adapter"
    );
    let sources = card_sources(&payload, 0).expect("entry card provenance sources");
    assert!(
        !sources.iter().any(|source_name| source_name == "lsp_hover"),
        "un-enriched cards must not claim lsp_hover provenance"
    );
}

#[test]
fn degraded_enrichment_does_not_claim_lsp_provenance() {
    let source = StubSource {
        result: Ok(two_function_source()),
    };
    let request = request(
        "file:///virtual/slice.rs",
        &[
            "--position",
            "1:4",
            "--entry-detail",
            "semantic",
            "--node-detail",
            "semantic",
        ],
    )
    .expect("build request");
    let mut backend = StubBackend::new(EnrichmentOutcome::Degraded);

    let (status, payload) = dispatch_success(&source, &mut backend, &request).expect("dispatch");

    assert_eq!(status, 0, "expected a success status");
    assert_eq!(
        backend.enriched_symbols.len(),
        2,
        "a degraded attempt is still an attempt"
    );
    let sources = card_sources(&payload, 0).expect("entry card provenance sources");
    assert!(
        !sources.iter().any(|source_name| source_name == "lsp_hover"),
        "degraded enrichment must not claim lsp_hover provenance"
    );
}

#[test]
fn source_errors_cross_the_boundary_as_invalid_arguments() {
    let source = StubSource {
        result: Err(SourceError::UnsupportedScheme(String::from("https"))),
    };
    let request =
        request("https://example.com/main.rs", &["--position", "1:1"]).expect("build request");
    let mut backend = StubBackend::new(EnrichmentOutcome::Degraded);
    let mut output = Vec::new();
    let mut writer = ResponseWriter::new(&mut output);

    match handle_with_adapters(&request, &mut writer, &source, &mut backend) {
        Err(DispatchError::InvalidArguments { message }) => {
            assert!(
                message.contains("expected a file URI"),
                "expected the scheme refusal to survive the boundary, got: {message}"
            );
        }
        Err(other) => panic!("expected InvalidArguments, got {other:?}"),
        Ok(_) => panic!("a source failure must abort dispatch"),
    }
    assert!(
        output.is_empty(),
        "a refused request must not write a response"
    );
    assert!(
        backend.enriched_symbols.is_empty(),
        "a source failure must not reach the backend adapter"
    );
}
