//! Property tests for the graph-slice workspace-containment invariant.
//!
//! The invariant is: for any client-supplied path expression, either the
//! adapter's `resolve` rejects it, or every byte its `read` returns comes from
//! a file inside the retained workspace. Fixed examples seed the generators but
//! cannot cover the open-ended combination of `..`, missing components,
//! directories, and aliases.

use std::path::{Path, PathBuf};

use proptest::prelude::*;
use tempfile::TempDir;
use url::Url;

use super::{argument_tests::file_uri, support::open_workspace};
use crate::dispatch::{
    observe::graph_slice::{adapter::SourceError, file_adapter::FileSourceAdapter},
    workspace::WorkspaceBoundary,
};

/// A component a generated path expression may contain.
#[derive(Debug, Clone, Copy)]
enum Component {
    /// A readable file at the workspace root.
    Inside,
    /// A directory at the workspace root.
    Nested,
    /// A name that does not exist.
    Missing,
    /// A relative symlink to [`Self::Inside`].
    ToInside,
    /// A symlink to a file outside the workspace.
    ToOutside,
    /// Parent-directory traversal.
    Parent,
    /// The current directory.
    Current,
}

impl Component {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Inside => "inside.txt",
            Self::Nested => "nested",
            Self::Missing => "missing",
            Self::ToInside => "to_inside",
            Self::ToOutside => "to_outside",
            Self::Parent => "..",
            Self::Current => ".",
        }
    }
}

/// Returns the strategy for one path component.
fn component() -> impl Strategy<Value = Component> {
    prop_oneof![
        Just(Component::Inside),
        Just(Component::Nested),
        Just(Component::Missing),
        Just(Component::ToInside),
        Just(Component::ToOutside),
        Just(Component::Parent),
        Just(Component::Current),
    ]
}

/// Builds a relative path expression from `components`.
fn relative_path(components: &[Component]) -> PathBuf {
    components.iter().fold(PathBuf::new(), |path, component| {
        path.join(component.as_str())
    })
}

/// A workspace and an outside directory with distinct, tagged content.
struct ContainmentFixture {
    _base: TempDir,
    workspace_path: PathBuf,
    workspace: WorkspaceBoundary,
}

/// Builds a fixture with readable inside content and a same-named outside file.
fn fixture() -> Result<ContainmentFixture, String> {
    let base = TempDir::new().map_err(|error| format!("temp dir: {error}"))?;
    let workspace_path = base.path().join("ws");
    let outside_path = base.path().join("outside");
    crate::tests::support::fs::create_dir_all(&workspace_path)
        .map_err(|error| format!("create workspace: {error}"))?;
    crate::tests::support::fs::create_dir_all(workspace_path.join("nested"))
        .map_err(|error| format!("create nested: {error}"))?;
    crate::tests::support::fs::create_dir_all(&outside_path)
        .map_err(|error| format!("create outside: {error}"))?;
    crate::tests::support::fs::write(workspace_path.join("inside.txt"), "inside\n")
        .map_err(|error| format!("write inside: {error}"))?;
    crate::tests::support::fs::write(workspace_path.join("nested/inside.txt"), "inside-nested\n")
        .map_err(|error| format!("write nested inside: {error}"))?;
    crate::tests::support::fs::write(outside_path.join("outside.txt"), "outside\n")
        .map_err(|error| format!("write outside: {error}"))?;
    #[cfg(unix)]
    {
        let dir = cap_std::fs::Dir::open_ambient_dir(&workspace_path, cap_std::ambient_authority())
            .map_err(|error| format!("open workspace: {error}"))?;
        dir.symlink("inside.txt", "to_inside")
            .map_err(|error| format!("create inside alias: {error}"))?;
        dir.symlink_contents(outside_path.join("outside.txt"), "to_outside")
            .map_err(|error| format!("create outside alias: {error}"))?;
    }
    let workspace = open_workspace(&workspace_path)?;
    Ok(ContainmentFixture {
        _base: base,
        workspace_path,
        workspace,
    })
}

/// Checks the containment invariant for one generated path expression.
fn check_containment(components: &[Component]) -> Result<(), String> {
    let fixture = fixture()?;
    let adapter = FileSourceAdapter::new(&fixture.workspace);
    let relative = relative_path(components);
    let uri = Url::from_file_path(fixture.workspace_path.join(&relative))
        .map_err(|()| format!("file uri for {relative:?}"))?;

    let resolved = match adapter.resolve(&uri) {
        Ok(resolved) => resolved,
        Err(SourceError::StaleWorkspace { .. } | SourceError::PrefixLoss) => {
            return Err(format!(
                "unexpected internal resolution error for {relative:?}"
            ));
        }
        Err(_) => return Ok(()),
    };

    let canonical_workspace = fixture
        .workspace_path
        .canonicalize()
        .map_err(|error| format!("canonical workspace: {error}"))?;
    // Canonicalise the path the resolver actually used. Re-canonicalising the
    // raw generated expression can differ for URI-normalised components such
    // as a trailing `/.`.
    let canonical_target = resolved.path.canonicalize().ok();
    if canonical_target
        .as_ref()
        .is_some_and(|target| !target.starts_with(&canonical_workspace))
    {
        return Err(format!("accepted an outside target {relative:?}"));
    }
    let expected = canonical_target
        .as_deref()
        .and_then(|target| target.strip_prefix(&canonical_workspace).ok())
        .and_then(|target| {
            if target == Path::new("inside.txt") {
                Some("inside\n")
            } else if target == Path::new("nested/inside.txt") {
                Some("inside-nested\n")
            } else {
                None
            }
        });

    match adapter.read(&resolved) {
        Ok(text) if Some(text.as_str()) == expected => Ok(()),
        Ok(text) => Err(format!("unexpected read content {text:?} for {relative:?}")),
        Err(SourceError::StaleWorkspace { .. } | SourceError::PrefixLoss) => {
            Err(format!("unexpected internal read error for {relative:?}"))
        }
        Err(_) if expected.is_none() => Ok(()),
        Err(error) => Err(format!(
            "expected content for {relative:?} but read failed: {error}"
        )),
    }
}

/// A named regression case: a plain inside file must be read successfully.
#[test]
fn named_inside_path_is_readable() -> Result<(), String> {
    let fixture = fixture()?;
    let adapter = FileSourceAdapter::new(&fixture.workspace);
    let uri = Url::parse(&file_uri(&fixture.workspace_path.join("inside.txt"))?)
        .map_err(|error| format!("parse uri: {error}"))?;

    let resolved = adapter
        .resolve(&uri)
        .map_err(|error| format!("inside path must resolve: {error}"))?;
    let text = adapter
        .read(&resolved)
        .map_err(|error| format!("inside path must be readable: {error}"))?;
    if text != "inside\n" {
        return Err(format!("expected the inside content, got {text:?}"));
    }
    Ok(())
}

/// A named regression case: parent traversal must be rejected.
#[test]
fn named_parent_escape_is_rejected() -> Result<(), String> {
    let fixture = fixture()?;
    let adapter = FileSourceAdapter::new(&fixture.workspace);
    let uri = Url::parse(&file_uri(
        &fixture.workspace_path.join("../outside/outside.txt"),
    )?)
    .map_err(|error| format!("parse uri: {error}"))?;
    match adapter.resolve(&uri) {
        Err(SourceError::StaleWorkspace { .. } | SourceError::PrefixLoss) => Err(String::from(
            "expected an outside-workspace rejection, got an internal error",
        )),
        Err(_) => Ok(()),
        Ok(_) => Err(String::from("parent traversal must be rejected")),
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 32, ..ProptestConfig::default() })]

    #[test]
    fn generated_paths_stay_inside_the_workspace(
        components in prop::collection::vec(component(), 1..6),
    ) {
        match check_containment(&components) {
            Ok(()) => {}
            Err(error) => prop_assert!(false, "{error}"),
        }
    }
}
