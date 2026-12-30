//! Human-readable output rendering for daemon responses.
//!
//! Parses JSON payloads for location- and diagnostic-bearing responses and
//! renders them with source context; JSON output stays unchanged. Primitives
//! live in `text`, `document`, `messages`, `render`, `definitions`, `delivery`.
//!
//! # Foreign text
//!
//! Human output carries foreign text: source lines, paths, daemon messages, and
//! error reasons. `text::neutralize` is the only route by which such text may
//! reach a human sink, and `document::Document` is the only container a
//! renderer may paint. Other modules in this crate must not escape, strip, or
//! pass through characters themselves.

pub(crate) mod definitions;
pub(crate) mod delivery;
pub(crate) mod document;
pub(crate) mod messages;
pub(crate) mod models;
pub(crate) mod render;
pub(crate) mod source;
pub(crate) mod text;

use weaver_daemon_types::UnknownOperationDetails;

#[cfg(test)]
pub(crate) use self::models::UNKNOWN_OPERATION_TYPE;
pub use crate::cli::OutputFormat;
use crate::output::{
    document::{Document, Role},
    models::{
        CapabilityResolution,
        DefinitionLocation,
        DiagnosticItem,
        DiagnosticsResponse,
        ReferenceResponse,
        VerificationFailure,
        parse_capability_resolution,
        parse_definitions,
        parse_unknown_operation,
        parse_verification_failures,
    },
    source::{SourceLocation, SourcePosition, extract_uri_argument, from_path_or_uri, from_uri},
    text::SafeText,
};

/// Output format after resolving `auto` based on TTY detection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ResolvedOutputFormat {
    /// Human-readable output with source context.
    Human,
    /// Raw JSON payloads.
    Json,
}

impl OutputFormat {
    /// Resolves the output format based on whether stdout is a terminal.
    #[must_use]
    pub(crate) const fn resolve(self, stdout_is_terminal: bool) -> ResolvedOutputFormat {
        match self {
            Self::Auto => {
                if stdout_is_terminal {
                    ResolvedOutputFormat::Human
                } else {
                    ResolvedOutputFormat::Json
                }
            }
            Self::Human => ResolvedOutputFormat::Human,
            Self::Json => ResolvedOutputFormat::Json,
        }
    }
}

/// Context about the command whose output is being rendered.
#[derive(Clone, Debug)]
pub(crate) struct OutputContext {
    /// The command domain (for example `observe`).
    pub(crate) domain: String,
    /// The operation within the domain.
    pub(crate) operation: String,
    /// Raw CLI arguments supplied to the command.
    pub(crate) arguments: Vec<String>,
}

impl OutputContext {
    /// Creates a new output context from command metadata.
    #[must_use]
    pub(crate) fn new(
        domain: impl Into<String>,
        operation: impl Into<String>,
        arguments: Vec<String>,
    ) -> Self {
        Self {
            domain: domain.into(),
            operation: operation.into(),
            arguments,
        }
    }
}

/// Attempts to render human-readable output for known response payloads.
///
/// Returns `Some(rendered)` when the payload matches a known schema, otherwise
/// returns `None` to indicate the raw payload should be forwarded.
///
/// This is crate-private because the rendering contract is an implementation
/// detail of the CLI runtime: the end-to-end suites exercise the compiled
/// binary against a fake daemon rather than calling the renderer directly.
#[must_use]
pub(crate) fn render_human_output(context: &OutputContext, data: &str) -> Option<String> {
    let trimmed = data.trim();
    if trimmed.is_empty() {
        return None;
    }

    if let Some(unknown_operation) = parse_unknown_operation(trimmed) {
        return Some(render_unknown_operation(unknown_operation.details));
    }

    let domain = context.domain.to_ascii_lowercase();
    let operation = context.operation.to_ascii_lowercase();

    match (domain.as_str(), operation.as_str()) {
        ("observe", "get-definition") => parse_definitions(trimmed).map(render_definitions),
        ("observe", "find-references") => serde_json::from_str::<ReferenceResponse>(trimmed)
            .ok()
            .map(render_references),
        ("verify", "diagnostics") => serde_json::from_str::<DiagnosticsResponse>(trimmed)
            .ok()
            .map(|response| render_diagnostics(response, context)),
        ("act", _) => parse_capability_resolution(trimmed)
            .map(render_capability_resolution)
            .or_else(|| parse_verification_failures(trimmed).map(render_verification_failures)),
        _ => None,
    }
}

/// Accessors that project a typed item into location fields.
struct LocationItemAccessors<FUri, FLine, FColumn> {
    /// Produces the document URI for an item.
    uri: FUri,
    /// Produces the 1-indexed line for an item.
    line: FLine,
    /// Produces the 1-indexed column for an item.
    column: FColumn,
}

/// Labels applied when rendering a list of locations.
struct LocationRenderOptions {
    /// Message returned when the item list is empty.
    empty_message: &'static str,
    /// Label attached to every rendered location.
    label: &'static str,
}

/// Renders typed items as source locations using the supplied accessors.
fn render_location_items<T, FUri, FLine, FColumn>(
    items: Vec<T>,
    options: &LocationRenderOptions,
    accessors: &LocationItemAccessors<FUri, FLine, FColumn>,
) -> String
where
    FUri: Fn(&T) -> String,
    FLine: Fn(&T) -> u32,
    FColumn: Fn(&T) -> u32,
{
    if items.is_empty() {
        return String::from(options.empty_message);
    }
    let locations: Vec<SourceLocation> = items
        .into_iter()
        .map(|item| {
            let uri = (accessors.uri)(&item);
            from_uri(
                &uri,
                Some((accessors.line)(&item)),
                Some((accessors.column)(&item)),
                options.label,
            )
        })
        .collect();
    render::render_locations(&locations)
}

/// Renders definition locations with the supplied labels.
fn render_definition_locations(
    items: Vec<DefinitionLocation>,
    options: &LocationRenderOptions,
) -> String {
    render_location_items(
        items,
        options,
        &LocationItemAccessors {
            uri: |item: &DefinitionLocation| item.uri.clone(),
            line: |item: &DefinitionLocation| item.line,
            column: |item: &DefinitionLocation| item.column,
        },
    )
}

/// Renders definition locations for the `observe get-definition` command.
fn render_definitions(definitions: Vec<DefinitionLocation>) -> String {
    render_definition_locations(
        definitions,
        &LocationRenderOptions {
            empty_message: "no definitions found\n",
            label: "definition",
        },
    )
}

/// Renders reference locations for the `observe find-references` command.
fn render_references(response: ReferenceResponse) -> String {
    render_definition_locations(
        response.references,
        &LocationRenderOptions {
            empty_message: "no references found\n",
            label: "reference",
        },
    )
}

/// Renders diagnostics, falling back to the `--uri` argument when an entry
/// omits its source.
fn render_diagnostics(response: DiagnosticsResponse, context: &OutputContext) -> String {
    if response.diagnostics.is_empty() {
        return String::from("no diagnostics reported\n");
    }
    let fallback_uri = extract_uri_argument(&context.arguments);
    let locations: Vec<SourceLocation> = response
        .diagnostics
        .into_iter()
        .map(|diagnostic| diagnostic_to_location(diagnostic, fallback_uri.as_deref()))
        .collect();
    render::render_locations(&locations)
}

/// Renders verification failures reported by the safety harness.
fn render_verification_failures(failures: Vec<VerificationFailure>) -> String {
    if failures.is_empty() {
        return String::from("no verification failures reported\n");
    }
    let locations: Vec<SourceLocation> = failures
        .into_iter()
        .map(verification_failure_to_location)
        .collect();
    render::render_locations(&locations)
}

/// Renders a capability-resolution payload as human-readable lines.
///
/// Every daemon-supplied value is pushed as its own [`SafeText`], so a
/// provider name or refusal reason cannot inject a control sequence into the
/// operator's terminal, and no `format!` can join foreign text with literal
/// syntax by accident.
fn render_capability_resolution(resolution: CapabilityResolution) -> String {
    let details = resolution.details;
    let language = details.language.as_deref().unwrap_or("unknown");

    let mut document = Document::default();
    document.push_text(Role::Plain, SafeText::literal(details.capability));
    document.push_text(Role::Plain, SafeText::literal(" "));
    document.push_text(Role::Plain, SafeText::literal(details.selection_mode));
    document.push_text(Role::Plain, SafeText::literal(" for "));
    document.push_text(Role::Plain, SafeText::literal(language));
    document.push_text(Role::Plain, SafeText::literal(": "));
    match details.selected_provider.as_deref() {
        Some(provider) => {
            document.push_text(Role::Plain, SafeText::literal("selected "));
            document.push_text(Role::Plain, SafeText::literal(provider));
        }
        None => document.push_text(Role::Plain, SafeText::literal("refused")),
    }
    document.push_text(Role::Plain, SafeText::literal(" ("));
    document.push_text(Role::Plain, SafeText::literal(details.outcome));
    if let Some(reason) = details.refusal_reason.as_deref() {
        document.push_text(Role::Plain, SafeText::literal(" ("));
        document.push_text(Role::Plain, SafeText::literal(reason));
        document.push_text(Role::Plain, SafeText::literal(")"));
    }
    document.push_text(Role::Plain, SafeText::literal(")"));
    document.end_line();

    if let Some(provider) = details.requested_provider.as_deref() {
        document.push_text(Role::Plain, SafeText::literal("requested provider: "));
        document.push_text(Role::Plain, SafeText::literal(provider));
        document.end_line();
    }

    for candidate in details.candidates {
        document.push_text(
            Role::Plain,
            SafeText::literal(if candidate.accepted {
                "candidate accepted: "
            } else {
                "candidate rejected: "
            }),
        );
        document.push_text(Role::Plain, SafeText::literal(candidate.provider));
        document.push_text(Role::Plain, SafeText::literal(" ("));
        document.push_text(Role::Plain, SafeText::literal(candidate.reason));
        document.push_text(Role::Plain, SafeText::literal(")"));
        document.end_line();
    }

    document.paint(false)
}

/// Renders an unknown-operation error with the operations the domain accepts.
///
/// The domain, operation, and every known operation name are neutralized:
/// all of them arrive from the daemon.
fn render_unknown_operation(details: UnknownOperationDetails) -> String {
    let mut document = Document::default();
    document.push_text(Role::Plain, SafeText::literal("error: unknown operation '"));
    document.push_text(Role::Plain, SafeText::literal(details.operation));
    document.push_text(Role::Plain, SafeText::literal("' for domain '"));
    document.push_text(Role::Plain, SafeText::literal(details.domain));
    document.push_text(Role::Plain, SafeText::literal("'"));
    document.end_line();
    document.end_line();
    document.push_text(Role::Plain, SafeText::literal("Available operations:"));
    document.end_line();
    for known in details.known_operations {
        document.push_text(Role::Plain, SafeText::literal("  "));
        document.push_text(Role::Plain, SafeText::literal(known));
        document.end_line();
    }
    document.paint(false)
}

/// Converts a diagnostic entry into a renderable source location.
fn diagnostic_to_location(
    diagnostic: DiagnosticItem,
    fallback_uri: Option<&str>,
) -> SourceLocation {
    let label = if diagnostic.message.is_empty() {
        String::from("diagnostic")
    } else {
        diagnostic.message
    };

    if let Some(uri) = diagnostic.uri.as_deref().or(fallback_uri) {
        from_uri(uri, Some(diagnostic.line), Some(diagnostic.column), label)
    } else {
        SourceLocation::unresolved(
            String::from("<unknown source>"),
            SourcePosition::new(Some(diagnostic.line), Some(diagnostic.column)),
            label,
            String::from("missing URI for diagnostic"),
        )
    }
}

/// Converts a verification failure into a renderable source location.
fn verification_failure_to_location(failure: VerificationFailure) -> SourceLocation {
    let label = if let Some(phase) = failure.phase.as_deref() {
        format!("{phase}: {}", failure.message)
    } else {
        failure.message
    };

    match failure.location {
        Some(location) => from_path_or_uri(&location, failure.line, failure.column, label),
        None => SourceLocation::unresolved(
            String::from("<unknown source>"),
            SourcePosition::new(failure.line, failure.column),
            label,
            String::from("missing file path for verification failure"),
        ),
    }
}

/// Everything the daemon-command path needs to render its output.
///
/// One struct rather than four parameters keeps every function in the path at
/// or under the four-parameter limit, and groups the render inputs so a caller
/// cannot pass the wrong localizer to the wrong layer.
pub(crate) struct RenderPlan<'a, L> {
    /// The resolved output format.
    pub(crate) format: ResolvedOutputFormat,
    /// Resolves the renderer's prose.
    pub(crate) localizer: &'a dyn ortho_config::Localizer,
    /// Loads the presentation settings that select the layout.
    pub(crate) loader: &'a L,
    /// The configuration arguments the loader reads `--config-path` from.
    pub(crate) config_arguments: &'a [std::ffi::OsString],
}

/// Reports whether this domain and operation are the `definitions get` work.
///
/// The legacy `observe get-definition` spelling reaches the same daemon
/// operation, so it selects the same renderer; that is the plan's D1.
pub(crate) const fn is_definitions_operation(domain: &str, operation: &str) -> bool {
    domain.eq_ignore_ascii_case("observe") && operation.eq_ignore_ascii_case("get-definition")
        || domain.eq_ignore_ascii_case("definitions") && operation.eq_ignore_ascii_case("get")
}

#[cfg(test)]
mod tests;
