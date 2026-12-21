//! Shared rendering helpers for the property and witness suites.

use std::{collections::HashMap, path::PathBuf};

use super::{
    super::{RenderRequest, render},
    strategies::{CasePolicy, Materialised, StaticSources},
};
use crate::{output::models::DefinitionLocation, presentation::Policy};

/// Returns an empty source provider.
pub(super) fn empty_sources() -> StaticSources {
    StaticSources {
        files: HashMap::new(),
    }
}

/// Builds a decorated policy with the given width and glyph choice.
pub(super) fn decorated(width: Option<usize>, unicode: bool) -> Policy {
    case_policy(false, unicode, width, false).to_policy()
}

/// Builds a plain policy with the given width.
pub(super) fn plain(width: Option<usize>) -> Policy {
    case_policy(true, false, width, false).to_policy()
}

/// Builds a decorated, styled policy with the given width and glyph choice.
pub(super) fn styled_decorated(width: Option<usize>, unicode: bool) -> Policy {
    case_policy(false, unicode, width, true).to_policy()
}

/// Builds a generated case policy.
const fn case_policy(plain: bool, unicode: bool, width: Option<usize>, styled: bool) -> CasePolicy {
    CasePolicy {
        plain,
        unicode,
        width,
        styled,
    }
}

/// Renders a materialised case under `policy`.
pub(super) fn render_materialised(materialised: &Materialised, policy: CasePolicy) -> String {
    let localizer =
        crate::localizer::try_build_localizer().expect("the embedded catalogue must parse");
    let request = RenderRequest {
        policy: policy.to_policy(),
        localizer: &localizer,
        sources: &materialised.sources,
    };
    render(&materialised.definitions, &request)
}

/// One definition to render against an optional source text.
#[derive(Clone, Copy)]
pub(super) struct SingleCase<'a> {
    /// Resolved path of the source file.
    pub(super) path: &'a str,
    /// Source text, or `None` for a missing file.
    pub(super) source: Option<&'a str>,
    /// 1-indexed line number.
    pub(super) line: u32,
    /// 1-indexed column number.
    pub(super) column: u32,
}

impl<'a> SingleCase<'a> {
    /// Builds a case from its path, source, and position.
    pub(super) const fn new(
        path: &'a str,
        source: Option<&'a str>,
        line: u32,
        column: u32,
    ) -> Self {
        Self {
            path,
            source,
            line,
            column,
        }
    }
}

/// Renders one definition against an optional source text.
pub(super) fn render_one(case: SingleCase<'_>, policy: Policy) -> String {
    let mut files = HashMap::new();
    if let Some(text) = case.source {
        files.insert(PathBuf::from(case.path), Ok(text.to_owned()));
    }
    let sources = StaticSources { files };
    let definitions = [DefinitionLocation {
        uri: format!("file://{}", case.path),
        line: case.line,
        column: case.column,
    }];
    let localizer =
        crate::localizer::try_build_localizer().expect("the embedded catalogue must parse");
    let request = RenderRequest {
        policy,
        localizer: &localizer,
        sources: &sources,
    };
    render(&definitions, &request)
}
