//! Parser entrypoints and rule construction logic.

pub(crate) mod bounds;
mod builders;
mod locations;

use bounds::{DEPTH_LIMIT, SOURCE_LIMIT, admitted_size};
use sempai_core::{DiagnosticCode, DiagnosticReport, SourceSpan};

use self::builders::{build_extract_rule, build_join_rule, build_search_rule, build_taint_rule};
use crate::{
    model::{Rule, RuleFile, RuleMode},
    raw::{RawRule, RawRuleFile, parse_mode, parse_severity, schema_error},
    source_map::SourceMap,
};

/// Both the semantic parser and the location cursor stop at this event count.
pub(super) const EVENT_LIMIT: usize = 500_000;

#[cfg(test)]
mod budget_tests;

/// The semantic decoder and its tests share the same explicit native limits.
fn parser_options() -> serde_saphyr::Options {
    serde_saphyr::options! {
        budget: serde_saphyr::budget! {
            max_depth: DEPTH_LIMIT,
            flow_nesting_limit: DEPTH_LIMIT,
            max_documents: 1,
            max_events: EVENT_LIMIT,
            max_nodes: 250_000,
            max_total_scalar_bytes: SOURCE_LIMIT,
            max_anchors: 1024,
            max_aliases: 4096,
            max_recorded_anchor_events: 50_000,
            max_recorded_anchor_bytes: SOURCE_LIMIT,
        },
    }
}

/// Parses a Semgrep-compatible YAML rule file.
///
/// # Errors
///
/// Returns a structured [`DiagnosticReport`] when the YAML text is malformed
/// or the deserialized shape does not match the supported rule schema.
pub fn parse_rule_file(yaml: &str, source_uri: Option<&str>) -> Result<RuleFile, DiagnosticReport> {
    let size = admitted_size(yaml.len()).ok_or_else(|| {
        DiagnosticReport::parser_error(
            DiagnosticCode::ESempaiYamlParse,
            format!("YAML source exceeds {SOURCE_LIMIT} bytes"),
            Some(SourceSpan::new(0, 0, source_uri.map(ToOwned::to_owned))),
            vec![],
        )
    })?;
    let source_map = SourceMap::new(size, source_uri);
    let raw: RawRuleFile = serde_saphyr::from_str_with_options(yaml, parser_options())
        .map_err(|error| diagnostic_from_serde(&error, &source_map))?;
    let sequence_span = source_map.span_from_location(Some(raw.rules.referenced));
    let mut ends = locations::mapping_ends(yaml);
    let rules = raw
        .rules
        .value
        .into_iter()
        .map(|rule| {
            let span = source_map
                .rule_location(
                    rule.referenced,
                    match ends.next() {
                        Some(Ok(end)) => Some(end),
                        // Location enrichment is optional after successful schema
                        // decoding. An explicit cursor failure terminates enrichment
                        // and retains the semantic parser's spans for this rule.
                        Some(Err(_)) | None => None,
                    },
                )
                .or_else(|| sequence_span.clone())
                .unwrap_or_else(|| source_map.root_span());
            build_rule(rule.value, span, &source_map)
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(RuleFile::new(rules))
}

/// Checks if the raw rule contains search or legacy search fields.
const fn has_search_or_legacy_fields(raw: &RawRule) -> bool {
    raw.pattern.is_some()
        || raw.pattern_regex.is_some()
        || raw.patterns.is_some()
        || raw.pattern_either.is_some()
        || raw.match_formula.is_some()
        || raw.project_depends_on.is_some()
}

/// Checks if the raw rule contains extract fields.
const fn has_extract_fields(raw: &RawRule) -> bool {
    raw.extract.is_some() || raw.dest_language.is_some()
}

/// Checks if the raw rule contains join fields.
const fn has_join_fields(raw: &RawRule) -> bool { raw.join.is_some() }

/// Checks if the raw rule contains taint fields (new or legacy).
const fn has_taint_fields(raw: &RawRule) -> bool {
    raw.taint.is_some()
        || raw.pattern_sources.is_some()
        || raw.pattern_sanitizers.is_some()
        || raw.pattern_sinks.is_some()
}

/// Checks if the raw rule contains legacy search fields (pattern, pattern-regex, patterns,
/// pattern-either). Does not include the `match` field, which is the modern search syntax.
const fn has_legacy_search_fields(raw: &RawRule) -> bool {
    raw.pattern.is_some()
        || raw.pattern_regex.is_some()
        || raw.patterns.is_some()
        || raw.pattern_either.is_some()
}

/// Type alias for a validation check: a predicate and its associated error label.
type ValidationCheck = (fn(&RawRule) -> bool, &'static str);

/// Collects the labels from `checks` whose predicate returns `true` for `raw`.
fn collect_unexpected(raw: &RawRule, checks: &[ValidationCheck]) -> Vec<&'static str> {
    checks
        .iter()
        .filter_map(|(pred, label)| pred(raw).then_some(*label))
        .collect()
}

/// Validates that the rule only contains principal keys allowed for the given mode.
///
/// This prevents silently ignoring principal family fields that don't match the mode,
/// for example a search rule with `taint` or an extract rule with `join`.
fn validate_principal_family(
    raw: &RawRule,
    mode: &RuleMode,
    span: Option<&SourceSpan>,
) -> Result<(), DiagnosticReport> {
    let unexpected = match mode {
        RuleMode::Search => collect_unexpected(
            raw,
            &[
                (
                    has_extract_fields as fn(&RawRule) -> bool,
                    "`extract` or `dest-language`",
                ),
                (has_join_fields, "`join`"),
                (has_taint_fields, "`taint` or legacy taint fields"),
            ],
        ),
        RuleMode::Extract => collect_unexpected(
            raw,
            &[
                (has_join_fields as fn(&RawRule) -> bool, "`join`"),
                (has_taint_fields, "`taint` or legacy taint fields"),
            ],
        ),
        RuleMode::Join => collect_unexpected(
            raw,
            &[
                (
                    has_search_or_legacy_fields as fn(&RawRule) -> bool,
                    "`match` or legacy search keys",
                ),
                (has_extract_fields, "`extract` or `dest-language`"),
                (has_taint_fields, "`taint` or legacy taint fields"),
            ],
        ),
        RuleMode::Taint => collect_unexpected(
            raw,
            &[
                (
                    has_legacy_search_fields as fn(&RawRule) -> bool,
                    "legacy search keys",
                ),
                (has_extract_fields, "`extract` or `dest-language`"),
                (has_join_fields, "`join`"),
            ],
        ),
        // Skip validation for unknown modes - we don't know what fields they should have
        RuleMode::Other(_) => return Ok(()),
    };

    if !unexpected.is_empty() {
        let fields = unexpected.join(", ");
        return Err(schema_error(
            format!("{mode} mode rule contains unexpected principal fields: {fields}"),
            span.cloned(),
            "remove principal fields that do not match the rule mode",
        ));
    }

    Ok(())
}

/// Helper to require a field and extract its value.
fn require<T: Clone>(
    value: Option<serde_saphyr::Spanned<T>>,
    field: &str,
    fallback_span: Option<SourceSpan>,
    note: &str,
) -> Result<T, DiagnosticReport> {
    value.map(|spanned| spanned.value).ok_or_else(|| {
        schema_error(
            format!("missing required field `{field}`"),
            fallback_span,
            note,
        )
    })
}

/// Converts one deserialized rule into its validated form.
fn build_rule(
    raw: RawRule,
    span: SourceSpan,
    source_map: &SourceMap,
) -> Result<Rule, DiagnosticReport> {
    let rule_span = Some(span);
    let id = require(
        raw.id.clone(),
        "id",
        rule_span.clone(),
        "add a stable rule id",
    )?;
    let mode = parse_mode(raw.mode.as_ref().map(|mode| mode.value.as_str()));
    let mode_span = raw
        .mode
        .as_ref()
        .and_then(|mode_field| source_map.span_from_location(Some(mode_field.referenced)));
    let min_version = raw.min_version.clone().map(|value| value.value);
    let max_version = raw.max_version.clone().map(|value| value.value);

    // Validate that only the correct principal family is present for the chosen mode
    validate_principal_family(&raw, &mode, rule_span.as_ref())?;

    let principal = match &mode {
        // Unknown modes are preserved for forward compatibility and treated as search-like
        RuleMode::Search | RuleMode::Other(_) => {
            build_search_rule(&raw, rule_span.clone(), source_map)?
        }
        RuleMode::Extract => build_extract_rule(&raw, rule_span.as_ref())?,
        RuleMode::Join => build_join_rule(&raw, rule_span.clone())?,
        RuleMode::Taint => build_taint_rule(&raw, rule_span.clone())?,
    };

    let languages = raw
        .languages
        .map_or_else(Default::default, |value| value.value);
    let message = raw.message.map(|value| value.value);
    let severity = raw
        .severity
        .as_ref()
        .map(|value| parse_severity(value, rule_span.as_ref()))
        .transpose()?;

    Ok(Rule {
        id,
        mode,
        span: rule_span,
        mode_span,
        message,
        languages,
        severity,
        min_version,
        max_version,
        principal,
    })
}

/// Converts a `serde_saphyr` failure into a report, resolving the error's
/// location through `source_map` and classifying it as a schema violation or a
/// YAML syntax fault so the two get distinct diagnostic codes.
fn diagnostic_from_serde(error: &serde_saphyr::Error, source_map: &SourceMap) -> DiagnosticReport {
    let span = source_map
        .span_from_location(error.location())
        .or_else(|| Some(source_map.root_span()));
    let code = if is_schema_error(error) {
        DiagnosticCode::ESempaiSchemaInvalid
    } else {
        DiagnosticCode::ESempaiYamlParse
    };
    DiagnosticReport::parser_error(code, error.to_string(), span, vec![])
}

/// Reports whether the failure is the document contradicting the rule schema
/// rather than the YAML being unparsable, which selects the diagnostic code.
const fn is_schema_error(error: &serde_saphyr::Error) -> bool {
    matches!(
        error,
        serde_saphyr::Error::SerdeInvalidType { .. }
            | serde_saphyr::Error::SerdeInvalidValue { .. }
            | serde_saphyr::Error::SerdeUnknownVariant { .. }
            | serde_saphyr::Error::SerdeUnknownField { .. }
            | serde_saphyr::Error::SerdeMissingField { .. }
            | serde_saphyr::Error::DuplicateMappingKey { .. }
    )
}
