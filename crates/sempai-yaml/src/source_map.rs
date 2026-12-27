//! Translate locations from the only YAML parse into checked source byte ranges.

use sempai_core::SourceSpan;
use serde_saphyr::Location;

use crate::parser::bounds::checked_end;

/// Source identity and validated document extent shared by all rule locations.
pub(crate) struct SourceMap {
    /// URI copied only when a diagnostic or model needs an owned location.
    source_uri: Option<String>,
    /// Exclusive upper bound, in bytes.
    end: u32,
}

impl SourceMap {
    /// Retains only the source identity and size after admission.
    pub(crate) fn new(end: u32, uri: Option<&str>) -> Self {
        Self {
            source_uri: uri.map(ToOwned::to_owned),
            end,
        }
    }

    /// The entire input remains available as a fallback for missing fields.
    pub(crate) fn root_span(&self) -> SourceSpan {
        SourceSpan::new(0, self.end, self.source_uri.clone())
    }

    /// Extend the semantic parser's opening token to the closing mark when
    /// available. The location traversal never replaces a rule's own start.
    pub(crate) fn rule_location(&self, location: Location, end: Option<u32>) -> Option<SourceSpan> {
        let start = u32::try_from(location.span().byte_offset()?).ok()?;
        let Some(length) = end.and_then(|byte| byte.checked_sub(start)) else {
            return self.span_from_location(Some(location));
        };
        Some(SourceSpan::new(
            start,
            checked_end(start, length, self.end)?,
            self.source_uri.clone(),
        ))
    }

    /// Rejects inconsistent parser offsets before constructing a public span.
    pub(crate) fn span_from_location(&self, location: Option<Location>) -> Option<SourceSpan> {
        let position = location?;
        let span = position.span();
        let start = u32::try_from(span.byte_offset()?).ok()?;
        let len = u32::try_from(span.byte_len().unwrap_or(1)).ok()?;
        let end = checked_end(start, len, self.end)?;
        Some(SourceSpan::new(start, end, self.source_uri.clone()))
    }
}
