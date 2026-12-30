//! Shared fixtures for the definitions renderer tests.
//!
//! Provides `RecordingSources`, a `SourceProvider` double that records every
//! path the renderer reads, together with builders for policies, definition
//! payloads, and rendering requests. `tests/mod.rs` and its sibling test
//! modules consume these helpers so each test states only its own scenario.

use std::{
    cell::RefCell,
    collections::HashMap,
    path::{Path, PathBuf},
};

use super::super::{
    RenderRequest,
    compose,
    source::{SourceProvider, Unavailable},
};
use crate::{
    output::{document::Document, models::DefinitionLocation},
    presentation::{Policy, ProgressMode, Width},
};

/// A source provider returning fixed text and recording every read.
pub(in crate::output::definitions) struct RecordingSources {
    /// Contents keyed by resolved source path.
    files: HashMap<PathBuf, Result<String, Unavailable>>,
    /// Paths read, in call order.
    reads: RefCell<Vec<PathBuf>>,
}

impl RecordingSources {
    /// Builds a provider from path/content pairs.
    pub(in crate::output::definitions) fn new(
        entries: &[(&str, Result<&str, Unavailable>)],
    ) -> Self {
        let files = entries
            .iter()
            .map(|(path, content)| (PathBuf::from(path), content.map(str::to_owned)))
            .collect();
        Self {
            files,
            reads: RefCell::new(Vec::new()),
        }
    }

    /// Returns the recorded reads.
    pub(in crate::output::definitions) fn reads(&self) -> Vec<PathBuf> {
        self.reads.borrow().clone()
    }
}

impl SourceProvider for RecordingSources {
    fn read(&self, path: &Path) -> Result<String, Unavailable> {
        self.reads.borrow_mut().push(path.to_path_buf());
        self.files
            .get(path)
            .cloned()
            .unwrap_or(Err(Unavailable::Unreadable))
    }
}

/// Builds an unstyled policy with no paging decisions yet.
pub(in crate::output::definitions) fn policy(
    plain: bool,
    unicode: bool,
    width: Option<u16>,
) -> Policy {
    Policy {
        plain,
        unicode,
        width: width.map_or(Width::Unbounded, Width::Bounded),
        styled: false,
        progress: ProgressMode::None,
        may_page: false,
    }
}

/// Renders `definitions` through the embedded English catalogue.
///
/// The fallback text lives in the same catalogue, so using the real
/// `FluentLocalizer` keeps the expected strings and the interpolated
/// placeholders (`{$count}`, `{$index}`) in agreement.
pub(in crate::output::definitions) fn render_with(
    definitions: &[DefinitionLocation],
    policy: Policy,
    sources: &RecordingSources,
) -> String {
    render_document(definitions, policy, sources).into_paint(policy.styled)
}

/// Composes `definitions` into the unpainted document for resource checks.
pub(in crate::output::definitions) fn render_document(
    definitions: &[DefinitionLocation],
    policy: Policy,
    sources: &RecordingSources,
) -> Document {
    let localizer =
        crate::localizer::try_build_localizer().expect("the embedded catalogue must parse");
    let request = RenderRequest {
        policy,
        localizer: &localizer,
        sources,
    };
    compose(definitions, &request)
}

/// Builds a definition location.
pub(in crate::output::definitions) fn definition(
    uri: &str,
    line: u32,
    column: u32,
) -> DefinitionLocation {
    DefinitionLocation {
        uri: uri.to_owned(),
        line,
        column,
    }
}

/// The example file whose context the `ExecPlan`'s wide and plain examples use.
fn config_source() -> String {
    let mut lines: Vec<String> = (1..=39).map(|number| format!("// line {number}")).collect();
    lines.extend(
        [
            "/// Loads settings.",
            "#[must_use]",
            "pub fn load() -> Settings {",
            "    Settings::default()",
            "}",
        ]
        .map(String::from),
    );
    let mut text = lines.join("\n");
    text.push('\n');
    text
}

/// A small second source file with the target on line 7.
const LEGACY_SOURCE: &str = concat!(
    "// 1\n// 2\n// 3\n// 4\nfn legacy() {\n    call();\n    result\n}\n",
    "// 9\n// 10\n// 11\n// 12\n"
);

/// The two definitions shared by the layout examples.
pub(in crate::output::definitions) fn plan_definitions() -> Vec<DefinitionLocation> {
    vec![
        definition("file:///work/src/settings/config.rs", 42, 8),
        definition("file:///work/src/settings/legacy.rs", 7, 5),
    ]
}

/// Sources for the two example files.
pub(in crate::output::definitions) fn plan_sources() -> RecordingSources {
    RecordingSources::new(&[
        ("/work/src/settings/config.rs", Ok(&config_source())),
        ("/work/src/settings/legacy.rs", Ok(LEGACY_SOURCE)),
    ])
}

/// The first example definition, for tests that need a single entry.
pub(in crate::output::definitions) fn first_definition() -> Vec<DefinitionLocation> {
    let mut definitions = plan_definitions();
    definitions.truncate(1);
    definitions
}
