//! Rendering of collected definitions payloads into deliverable documents.
//!
//! The response reader only collects the definitions payload; this module turns
//! it into a deliverable document and records a malformed-payload notice on
//! the document for delivery to write before standard output. Rendering
//! performs no stream I/O, so the reader stays free of rendering calls and the
//! reader never writes the malformed notice itself.

use super::{DefinitionsRenderer, OutputMode, OutputSettings};
use crate::{
    OutputContext,
    output::{delivery::CollectedDocument, messages::Message, text::StreamNeutralizer},
    render_human_output,
};

/// The result of rendering a collected definitions payload.
pub(crate) enum RenderedDefinitions {
    /// The payload parsed and rendered through the definitions renderer.
    Structured(String),
    /// The payload did not parse; callers report the notice and use this text.
    Fallback(String),
}

/// Renders a collected definitions payload without performing any side effects.
///
/// An unrecognized payload falls through to the shared human renderer, then to
/// neutralized text. The caller decides how to report the fallback; this
/// function only computes the document text.
pub(crate) fn render_definitions(
    context: &OutputContext,
    renderer: &DefinitionsRenderer<'_>,
    data: &str,
) -> RenderedDefinitions {
    if let Some(definitions) = crate::output::models::parse_definitions(data) {
        let request = crate::output::definitions::RenderRequest {
            policy: renderer.policy,
            localizer: renderer.localizer,
            sources: renderer.sources,
        };
        return RenderedDefinitions::Structured(crate::output::definitions::render(
            &definitions,
            &request,
        ));
    }
    let fallback = render_human_output(context, data).unwrap_or_else(|| neutralize_payload(data));
    RenderedDefinitions::Fallback(fallback)
}

/// Renders a collected definitions payload into a document and its notice.
///
/// Returns `None` when the mode does not collect definitions output or no
/// payload was collected (an empty or overflowed response). A malformed
/// payload is reported as `payload_notice` on the document for delivery to
/// write; this function performs no stream I/O.
pub(crate) fn collected_document(
    settings: OutputSettings<'_>,
    payload: Option<String>,
    rows: Option<u16>,
) -> Option<CollectedDocument> {
    let OutputMode::Definitions(renderer) = settings.mode else {
        return None;
    };
    let payload_text = payload?;
    let (text, payload_notice) = match render_definitions(settings.context, renderer, &payload_text)
    {
        RenderedDefinitions::Structured(text) => (text, None),
        RenderedDefinitions::Fallback(text) => (text, Some(Message::PayloadMalformed)),
    };
    Some(CollectedDocument {
        text,
        may_page: renderer.policy.may_page,
        rows,
        payload_notice,
    })
}

/// Neutralizes a forwarded payload as a complete stream.
fn neutralize_payload(data: &str) -> String { StreamNeutralizer::neutralize(data) }
