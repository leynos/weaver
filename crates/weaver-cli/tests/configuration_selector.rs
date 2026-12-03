//! Binary-level regression tests for the required explicit configuration
//! selector contract introduced by `OrthoConfig` v0.12.0.
//!
//! Each case writes a valid automatic XDG candidate and then supplies a broken
//! `--config-path`. The binary must exit non-zero and name the explicit path,
//! proving that discovery does not fall back to the automatic candidate.

use std::path::Path;

use assert_cmd::cargo::cargo_bin_cmd;
use cap_std::fs::Dir;
use predicates::str::contains;
use rstest::{fixture, rstest};
use tempfile::TempDir;

/// Valid automatic candidate written beneath the isolated XDG directory.
///
/// The capability override gives the control case an observable effect: if the
/// binary ignored this file, the emitted capability matrix would stay empty.
const AMBIENT_CONFIG: &str = concat!(
    "locale = \"fr-FR\"\n",
    "\n",
    "[[capability_overrides]]\n",
    "language = \"Rust\"\n",
    "capability = \"observe.rename\"\n",
    "directive = \"force\"\n",
);

/// Shape of the broken explicit selector used by one test case.
#[derive(Clone, Copy, Debug)]
enum SelectorKind {
    /// The selector names a file that does not exist.
    Missing,
    /// The selector names a file that is not valid TOML.
    Malformed,
    /// The selector names a file whose `extends` parent is missing.
    MissingExtends,
    /// The selector names a file in a format the build has disabled.
    DisabledFormat,
}

impl SelectorKind {
    /// Returns the selector filename for this case.
    const fn file_name(self) -> &'static str {
        match self {
            Self::Missing => "missing-selector.toml",
            Self::Malformed => "malformed-selector.toml",
            Self::MissingExtends => "extends-selector.toml",
            Self::DisabledFormat => "disabled-format.yaml",
        }
    }
}

/// Creates an isolated home and XDG environment plus the `weaver` command.
///
/// The XDG directory contains a valid automatic candidate, so a fallback would
/// load successfully and the test could not pass by accident.
#[fixture]
fn isolated_environment() -> Result<(TempDir, assert_cmd::Command), String> {
    let temp_dir =
        TempDir::new().map_err(|error| format!("create temporary directory: {error}"))?;
    let xdg_root = temp_dir.path().join("xdg-config");
    write_ambient_configuration(&xdg_root)?;
    let mut command = cargo_bin_cmd!("weaver");
    command
        .env_clear()
        .env("HOME", temp_dir.path())
        .env("XDG_CONFIG_HOME", &xdg_root)
        .env("XDG_CACHE_HOME", temp_dir.path().join("xdg-cache"));
    Ok((temp_dir, command))
}

/// Writes a valid `weaver/config.toml` beneath `xdg_root`.
fn write_ambient_configuration(xdg_root: &Path) -> Result<(), String> {
    let parent = xdg_root
        .parent()
        .ok_or_else(|| format!("XDG root has no parent: {}", xdg_root.display()))?;
    let leaf = xdg_root
        .file_name()
        .ok_or_else(|| format!("XDG root has no filename: {}", xdg_root.display()))?;
    let parent_dir = Dir::open_ambient_dir(parent, cap_std::ambient_authority())
        .map_err(|error| format!("open XDG parent: {error}"))?;
    parent_dir
        .create_dir_all(leaf)
        .map_err(|error| format!("create XDG root: {error}"))?;
    let xdg_dir = parent_dir
        .open_dir(leaf)
        .map_err(|error| format!("open XDG root: {error}"))?;
    xdg_dir
        .create_dir_all("weaver")
        .map_err(|error| format!("create weaver config directory: {error}"))?;
    let weaver_dir = xdg_dir
        .open_dir("weaver")
        .map_err(|error| format!("open weaver config directory: {error}"))?;
    weaver_dir
        .write("config.toml", AMBIENT_CONFIG.as_bytes())
        .map_err(|error| format!("write ambient configuration: {error}"))
}

/// Writes the broken selector file for `kind`, leaving `Missing` absent.
fn write_broken_selector(kind: SelectorKind, path: &Path) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("selector has no parent: {}", path.display()))?;
    let name = path
        .file_name()
        .ok_or_else(|| format!("selector has no filename: {}", path.display()))?;
    let directory = Dir::open_ambient_dir(parent, cap_std::ambient_authority())
        .map_err(|error| format!("open selector directory: {error}"))?;
    let contents = match kind {
        SelectorKind::Missing => return Ok(()),
        SelectorKind::Malformed => "daemon_socket = { transport = \"tcp\" host = \"127.0.0.1\" }\n",
        SelectorKind::MissingExtends => "extends = \"absent-parent.toml\"\n",
        SelectorKind::DisabledFormat => "locale: fr-FR\n",
    };
    directory
        .write(name, contents.as_bytes())
        .map_err(|error| format!("write broken selector: {error}"))
}

#[rstest]
#[case::missing(SelectorKind::Missing)]
#[case::malformed(SelectorKind::Malformed)]
#[case::missing_extends(SelectorKind::MissingExtends)]
#[case::disabled_format(SelectorKind::DisabledFormat)]
fn broken_explicit_selector_fails_beside_a_valid_automatic_candidate(
    isolated_environment: Result<(TempDir, assert_cmd::Command), String>,
    #[case] kind: SelectorKind,
) -> Result<(), String> {
    let (temp_dir, mut command) = isolated_environment?;
    let selector = temp_dir.path().join(kind.file_name());
    write_broken_selector(kind, &selector)?;

    command
        .arg("--config-path")
        .arg(&selector)
        .arg("--capabilities")
        .assert()
        .failure()
        .stderr(contains(selector.display().to_string()));

    Ok(())
}

#[rstest]
fn valid_automatic_candidate_succeeds_without_an_explicit_selector(
    isolated_environment: Result<(TempDir, assert_cmd::Command), String>,
) -> Result<(), String> {
    let (_temp_dir, mut command) = isolated_environment?;

    command
        .arg("--capabilities")
        .assert()
        .success()
        .stdout(contains("observe.rename"))
        .stdout(contains("force"));

    Ok(())
}
