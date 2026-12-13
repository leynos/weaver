//! Property tests for same-file card deduplication in `observe graph-slice`.

use std::collections::HashSet;

use camino::Utf8PathBuf;
use proptest::prelude::*;
use tempfile::TempDir;
use url::Url;
use weaver_cards::{CardExtractionInput, DetailLevel, GraphSliceRequest};

use super::{
    super::{
        adapter::ResolvedSource,
        discover_same_file_cards,
        fusion_adapter::FusionBackendAdapter,
    },
    support::{backends_fixture, detail_value, dispatch_payload, make_request, write_source},
};

/// Renders `count` functions whose bodies span several lines, so discovery
/// reaches the same symbol from more than one candidate position.
fn render_multiline_functions(count: usize) -> String {
    (0..count).fold(String::new(), |mut source, index| {
        let index_text = index.to_string();
        source.push_str("fn item_");
        source.push_str(&index_text);
        source.push_str("() -> usize {\n    ");
        source.push_str(&index_text);
        source.push_str("\n}\n");
        source
    })
}

/// Writes `source` into `temp_dir` and returns its path and `file://` URI.
fn written_source(
    temp_dir: &TempDir,
    filename: &str,
    source: &str,
) -> Result<(Utf8PathBuf, String), TestCaseError> {
    let path = write_source(temp_dir, filename, source).map_err(TestCaseError::fail)?;
    let uri = Url::from_file_path(&path)
        .map(|uri| uri.to_string())
        .map_err(|()| TestCaseError::fail("file uri"))?;
    Ok((path, uri))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    /// The handler must not repeat a `symbol_id` in one same-file slice.
    ///
    /// Each generated function spans several non-blank lines, so discovery
    /// reaches it from multiple candidate positions. Without deduplication the
    /// response would hold several cards for one symbol, failing both the count
    /// and uniqueness assertions.
    #[test]
    fn handler_never_returns_duplicate_symbol_ids(function_count in 2_usize..=20) {
        let (mut backends, temp_dir) = backends_fixture().map_err(TestCaseError::fail)?;
        let source = render_multiline_functions(function_count);
        let (_, uri) = written_source(&temp_dir, "generated.rs", &source)?;
        let request = make_request(&[
            "--uri",
            &uri,
            "--position",
            "1:4",
            "--max-cards",
            "64",
            "--entry-detail",
            detail_value(DetailLevel::Structure),
            "--node-detail",
            detail_value(DetailLevel::Structure),
        ])
        .map_err(TestCaseError::fail)?;

        let (status, payload) = dispatch_payload(&request, &mut backends, temp_dir.path())
            .map_err(TestCaseError::fail)?;

        prop_assert_eq!(status, 0, "expected success exit status");
        prop_assert_eq!(
            payload.get("status").and_then(|value| value.as_str()),
            Some("success")
        );
        prop_assert_eq!(
            payload.get("schema_version").and_then(|value| value.as_str()),
            Some("graph_slice.v1")
        );
        let cards = payload
            .get("cards")
            .and_then(|value| value.as_array())
            .ok_or_else(|| TestCaseError::fail("cards array"))?;
        let symbol_ids = cards
            .iter()
            .map(|card| {
                card.get("symbol")
                    .and_then(|symbol| symbol.get("symbol_id"))
                    .and_then(|id| id.as_str())
                    .ok_or_else(|| TestCaseError::fail("card should include symbol.symbol_id"))
            })
            .collect::<Result<HashSet<_>, _>>()?;

        prop_assert_eq!(cards.len(), function_count);
        prop_assert_eq!(symbol_ids.len(), cards.len());
    }

    /// Discovery must deduplicate by `symbol_id` before cards reach the budget.
    #[test]
    fn discover_same_file_cards_never_returns_duplicate_symbol_ids(
        function_count in 2_usize..=20,
    ) {
        let (mut backends, temp_dir) = backends_fixture().map_err(TestCaseError::fail)?;
        let source = render_multiline_functions(function_count);
        let (path, uri) = written_source(&temp_dir, "direct.rs", &source)?;
        let request = GraphSliceRequest::parse(&[
            String::from("--uri"),
            uri,
            String::from("--position"),
            String::from("1:4"),
            String::from("--node-detail"),
            String::from("structure"),
        ])
        .map_err(|error| TestCaseError::fail(error.to_string()))?;

        let extractor = backends.provider().card_extractor().clone();
        let declaration = extractor
            .extract(CardExtractionInput {
                path: path.as_std_path(),
                source: &source,
                line: 1,
                column: 1,
                detail: DetailLevel::Structure,
            })
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let body = extractor
            .extract(CardExtractionInput {
                path: path.as_std_path(),
                source: &source,
                line: 2,
                column: 5,
                detail: DetailLevel::Structure,
            })
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        // Deduplication is only exercised if both positions reach one symbol.
        prop_assert_eq!(declaration.symbol.symbol_id, body.symbol.symbol_id);

        let resolved = ResolvedSource {
            path: path.as_std_path().to_path_buf(),
            content: source,
        };
        let adapter = FusionBackendAdapter::new(&mut backends);
        let (cards, _discovery_capped) = discover_same_file_cards(&request, &resolved, "", &adapter)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let symbol_ids = cards
            .iter()
            .map(|card| card.symbol.symbol_id.as_str())
            .collect::<HashSet<_>>();

        prop_assert_eq!(cards.len(), function_count);
        prop_assert_eq!(symbol_ids.len(), cards.len());
    }
}
