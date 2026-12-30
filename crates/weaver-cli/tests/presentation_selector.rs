//! Binary-level regression tests for presentation setting selection.
//!
//! Runs the compiled `weaver` binary to check that explicit and automatic
//! selector failures name the path and never fall back to an ambient
//! candidate, complementing the layer tests in `weaver-config`.
//!
//! A broken explicit `--config-path` must fail the presentation load and name
//! the explicit path, rather than falling back to a valid automatic candidate.
//! Both `--config-path` spellings are exercised. Failure happens before any
//! connection attempt, so no daemon is required.

use assert_cmd::cargo::cargo_bin_cmd;
use cap_std::fs::Dir;
use predicates::{prelude::PredicateBooleanExt, str::contains};
use rstest::rstest;
use tempfile::TempDir;

/// Valid ambient automatic candidate: it would enable plain output if used.
const AMBIENT: &str = "plain = true\n";

/// Broken explicit selector: valid TOML, invalid boolean for `plain`.
const BROKEN: &str = "plain = \"maybe\"\n";

/// Writes `contents` to `dir/name` through a capability handle.
fn write_file(dir: &Dir, name: &str, contents: &str) -> Result<(), String> {
    dir.write(name, contents.as_bytes())
        .map_err(|error| format!("write {name}: {error}"))
}

/// Creates an isolated home with a valid automatic candidate under XDG.
fn isolated_home() -> Result<(TempDir, Dir), String> {
    let home = TempDir::new().map_err(|error| format!("create temporary directory: {error}"))?;
    let root = Dir::open_ambient_dir(home.path(), cap_std::ambient_authority())
        .map_err(|error| format!("open temporary directory: {error}"))?;
    root.create_dir_all("xdg-config/weaver")
        .map_err(|error| format!("create XDG directory: {error}"))?;
    let weaver = root
        .open_dir("xdg-config/weaver")
        .map_err(|error| format!("open weaver XDG directory: {error}"))?;
    write_file(&weaver, "config.toml", AMBIENT)?;
    Ok((home, root))
}

/// Runs `definitions get` with the supplied selector spelling and returns the
/// assertion for the broken explicit path.
#[rstest]
#[case::separated(false)]
#[case::attached(true)]
fn broken_explicit_selector_names_the_path_without_fallback(
    #[case] attached: bool,
) -> Result<(), String> {
    let (home, root) = isolated_home()?;
    write_file(&root, "broken.toml", BROKEN)?;
    let selector = home.path().join("broken.toml");
    let selector_text = selector.display().to_string();

    let mut command = cargo_bin_cmd!("weaver");
    command
        .env_clear()
        .env("HOME", home.path())
        .env("XDG_CONFIG_HOME", home.path().join("xdg-config"))
        .env("XDG_CACHE_HOME", home.path().join("xdg-cache"))
        // An unreachable daemon makes a fallback observable: it would print
        // the startup wait message before failing to connect.
        .arg("--daemon-socket")
        .arg("tcp://127.0.0.1:1");
    if attached {
        command.arg(format!("--config-path={selector_text}"));
    } else {
        command.arg("--config-path").arg(&selector);
    }
    command
        .args([
            "--output",
            "human",
            "definitions",
            "get",
            "--uri",
            "file:///nonexistent.rs",
            "--position",
            "1:1",
        ])
        .assert()
        .failure()
        .stderr(contains(selector_text))
        .stderr(contains("Waiting for daemon start").not());

    Ok(())
}
