//! Input strategies and materialisation for the renderer property tests.
//!
//! Generators emit hostile and awkward text directly rather than filtering it
//! with `prop_assume!`, so every generated case is meaningful: escapes, C1
//! controls, bidirectional and tag characters, tabs, wide and combining
//! scalars, empty files, out-of-range positions, and long paths.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use proptest::prelude::*;

use super::checkers::{Expected, ExpectedEntry};
use crate::{
    output::{
        definitions::source::{SourceProvider, Unavailable},
        models::DefinitionLocation,
        text::neutralize,
    },
    presentation::{Policy, ProgressMode, Width},
};

/// A generated URI and how the renderer should see it.
#[derive(Clone, Debug)]
pub(super) enum Uri {
    /// A file URI whose path resolves to `path`.
    File(String),
    /// A raw string that resolves to no path and is displayed as text.
    Unresolved(String),
}

impl Uri {
    /// Returns the raw URI string placed in the payload.
    fn raw(&self) -> String {
        match self {
            Self::File(path) => format!("file://{path}"),
            Self::Unresolved(text) => text.clone(),
        }
    }
}

/// The source outcome chosen for one definition's file.
#[derive(Clone, Debug)]
pub(super) enum SourceChoice {
    /// Readable text.
    Text(String),
    /// The file does not exist.
    Missing,
    /// The file is not valid UTF-8.
    NotUtf8,
    /// The file exceeds the read cap.
    TooLarge,
    /// The path is not a regular file.
    NotRegular,
}

impl SourceChoice {
    /// Returns the provider result this choice stands for.
    fn result(&self) -> Result<String, Unavailable> {
        match self {
            Self::Text(text) => Ok(text.clone()),
            Self::Missing => Err(Unavailable::Unreadable),
            Self::NotUtf8 => Err(Unavailable::NotUtf8),
            Self::TooLarge => Err(Unavailable::TooLarge),
            Self::NotRegular => Err(Unavailable::NotRegular),
        }
    }
}

/// One generated definition.
#[derive(Clone, Debug)]
pub(super) struct CaseDef {
    /// Its URI.
    pub(super) uri: Uri,
    /// 1-indexed line, including zero and out-of-range values.
    pub(super) line: u32,
    /// 1-indexed column, including zero and past-the-end values.
    pub(super) column: u32,
    /// The source outcome for a resolvable path.
    pub(super) source: SourceChoice,
}

/// The presentation policy of one generated case.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct CasePolicy {
    /// Plain layout selected.
    pub(super) plain: bool,
    /// Unicode glyphs selected.
    pub(super) unicode: bool,
    /// Column bound, or `None` for unbounded output.
    pub(super) width: Option<usize>,
    /// SGR styling selected.
    pub(super) styled: bool,
}

impl CasePolicy {
    /// Converts to the production policy type.
    ///
    /// # Panics
    ///
    /// Panics if a generated width lies outside the accepted range; the
    /// strategy never produces one.
    pub(super) fn to_policy(self) -> Policy {
        let width = self.width.map_or(Width::Unbounded, |columns| {
            Width::Bounded(u16::try_from(columns).expect("generated width fits in u16"))
        });
        Policy {
            plain: self.plain,
            unicode: self.unicode,
            width,
            styled: !self.plain && self.styled,
            progress: ProgressMode::None,
            may_page: false,
        }
    }
}

/// A source provider backed by a generated map.
pub(super) struct StaticSources {
    /// Text or failure per path.
    pub(super) files: HashMap<PathBuf, Result<String, Unavailable>>,
}

impl SourceProvider for StaticSources {
    fn read(&self, path: &Path) -> Result<String, Unavailable> {
        self.files
            .get(path)
            .cloned()
            .unwrap_or(Err(Unavailable::Unreadable))
    }
}

/// Materialised definitions, sources, and independent expectations.
pub(super) struct Materialised {
    /// Payload for the renderer.
    pub(super) definitions: Vec<DefinitionLocation>,
    /// Provider backing the renderer.
    pub(super) sources: StaticSources,
    /// Independent expectations for the checkers.
    pub(super) expected: Expected,
    /// The generated definitions, retained for context expectations.
    pub(super) case: Vec<CaseDef>,
}

/// Generates one hostile or awkward scalar.
fn foreign_char() -> impl Strategy<Value = char> {
    prop_oneof![
        Just('\u{1b}'),
        Just('\u{7f}'),
        Just('\u{9b}'),
        Just('\u{80}'),
        prop::char::range('\u{202a}', '\u{202e}'),
        prop::char::range('\u{2066}', '\u{2069}'),
        Just('\u{e0001}'),
        Just('\u{e0020}'),
        Just('\u{e007f}'),
        Just('\t'),
        Just('界'),
        Just('😀'),
        Just('\u{301}'),
        Just('\u{200d}'),
        prop::char::range('a', 'z'),
    ]
}

/// Generates a string of up to ten scalars.
fn line_text() -> impl Strategy<Value = String> {
    prop::collection::vec(foreign_char(), 0..=10).prop_map(|chars| chars.into_iter().collect())
}

/// Generates source text, including the empty file.
fn source_text() -> impl Strategy<Value = String> {
    prop::collection::vec(line_text(), 0..=6).prop_map(|lines| lines.join("\n"))
}

/// Generates a short ASCII path segment.
fn short_segment() -> impl Strategy<Value = String> { "[a-z][a-z0-9_]{0,8}".prop_map(String::from) }

/// Generates a resolved file path, including a very long one.
fn path_text() -> impl Strategy<Value = String> {
    prop_oneof![
        Just(String::from("/work/src/main.rs")),
        Just(String::from(
            "/work/a/very/long/path/that/keeps/going/and/going/until/it/overflows/any/narrow/\
             terminal/file.rs"
        )),
        prop::collection::vec(short_segment(), 1..=4)
            .prop_map(|parts| format!("/work/{}", parts.join("/"))),
    ]
}

/// Generates a URI that either resolves or displays hostile text.
fn uri_strategy() -> impl Strategy<Value = Uri> {
    prop_oneof![
        path_text().prop_map(Uri::File),
        line_text().prop_map(|text| Uri::Unresolved(format!("untitled:{text}"))),
        line_text().prop_map(|text| Uri::Unresolved(format!("not a uri {text}"))),
    ]
}

/// Generates a source outcome.
fn source_choice() -> impl Strategy<Value = SourceChoice> {
    prop_oneof![
        3 => source_text().prop_map(SourceChoice::Text),
        1 => Just(SourceChoice::Missing),
        1 => Just(SourceChoice::NotUtf8),
        1 => Just(SourceChoice::TooLarge),
        1 => Just(SourceChoice::NotRegular),
    ]
}

/// Generates one definition.
fn definition_strategy() -> impl Strategy<Value = CaseDef> {
    (uri_strategy(), 0u32..=8, 0u32..=12, source_choice()).prop_map(
        |(uri, line, column, source)| CaseDef {
            uri,
            line,
            column,
            source,
        },
    )
}

/// Generates a policy, stressing narrow widths and unbounded output.
fn policy_strategy() -> impl Strategy<Value = CasePolicy> {
    (
        any::<bool>(),
        any::<bool>(),
        prop::option::weighted(0.5, 20usize..=120),
        any::<bool>(),
    )
        .prop_map(|(plain, unicode, width, styled)| CasePolicy {
            plain,
            unicode,
            width,
            styled,
        })
}

/// Generates a complete policy, payload, and source map.
pub(super) fn case_strategy() -> impl Strategy<Value = (CasePolicy, Vec<CaseDef>)> {
    (
        policy_strategy(),
        prop::collection::vec(definition_strategy(), 0..=4),
    )
}

/// Materialises a generated case into renderer inputs and expectations.
pub(super) fn materialise(policy: CasePolicy, case: Vec<CaseDef>) -> Materialised {
    let mut files: HashMap<PathBuf, Result<String, Unavailable>> = HashMap::new();
    let mut definitions = Vec::with_capacity(case.len());
    let mut entries = Vec::with_capacity(case.len());
    for definition in &case {
        let display = match &definition.uri {
            Uri::File(raw) => {
                let file = PathBuf::from(raw);
                files
                    .entry(file.clone())
                    .or_insert_with(|| definition.source.result());
                file.display().to_string()
            }
            Uri::Unresolved(text) => text.clone(),
        };
        definitions.push(DefinitionLocation {
            uri: definition.uri.raw(),
            line: definition.line,
            column: definition.column,
        });
        entries.push(ExpectedEntry {
            display: neutralize(&display).as_str().to_owned(),
            line: definition.line,
            column: definition.column,
        });
    }
    Materialised {
        definitions,
        sources: StaticSources { files },
        expected: Expected {
            plain: policy.plain,
            width: policy.width,
            entries,
        },
        case,
    }
}

/// Builds expected plain context lines and the count of note entries.
///
/// Each readable definition contributes its exact unbounded plain source
/// lines; unavailable, missing, empty, and out-of-range entries contribute a
/// note instead.
pub(super) fn expected_plain_context(materialised: &Materialised) -> (Vec<Vec<String>>, usize) {
    let mut blocks = Vec::new();
    let mut notes = 0usize;
    for definition in &materialised.case {
        let source = match &definition.uri {
            Uri::File(path) => materialised.sources.read(Path::new(path)).ok(),
            Uri::Unresolved(_) => None,
        };
        let Some(text) = source else {
            notes += 1;
            continue;
        };
        let total = u32::try_from(text.lines().count()).unwrap_or(u32::MAX);
        if definition.line == 0 || definition.line > total {
            notes += 1;
            continue;
        }
        let start = definition.line.saturating_sub(2).max(1);
        let end = definition.line.saturating_add(2).min(total);
        let mut lines = Vec::new();
        let count = end.saturating_sub(start).saturating_add(1);
        for offset in 0..count {
            let number = start.saturating_add(offset);
            let index = usize::try_from(number.saturating_sub(1)).unwrap_or(usize::MAX);
            let source_line = text.lines().nth(index).unwrap_or_default();
            let marker = if number == definition.line {
                " (definition)"
            } else {
                ""
            };
            lines.push(format!(
                "Source line {number}{marker}: {}",
                neutralize(source_line).as_str()
            ));
        }
        blocks.push(lines);
    }
    (blocks, notes)
}

/// A generated single-line caret case.
#[derive(Clone, Debug)]
pub(super) struct CaretCase {
    /// The source line text, without a trailing newline.
    pub(super) line: String,
    /// 1-indexed column, including zero and past-the-end values.
    pub(super) column: u32,
    /// Column bound, or `None` for unbounded output.
    pub(super) width: Option<usize>,
    /// Unicode glyphs selected.
    pub(super) unicode: bool,
}

/// Generates a single-line source with a target column and policy.
pub(super) fn caret_strategy() -> impl Strategy<Value = CaretCase> {
    (
        prop::collection::vec(foreign_char(), 0..=12).prop_map(|chars| chars.into_iter().collect()),
        0u32..=16,
        prop::option::weighted(0.5, 20usize..=40),
        any::<bool>(),
    )
        .prop_map(|(line, column, width, unicode)| CaretCase {
            line,
            column,
            width,
            unicode,
        })
}

/// Converts a caret case into its production policy.
pub(super) fn caret_policy(case: &CaretCase) -> Policy {
    let width = case.width.map_or(Width::Unbounded, |columns| {
        Width::Bounded(u16::try_from(columns).expect("generated width fits in u16"))
    });
    Policy {
        plain: false,
        unicode: case.unicode,
        width,
        styled: false,
        progress: ProgressMode::None,
        may_page: false,
    }
}
