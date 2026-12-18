//! Shared fixtures for the presentation-layer tests.

use std::sync::Arc;

use ortho_config::MapEnv;
use weaver_config::{PresentationConfig, PresentationOverrides};

/// Writes an ambient automatic candidate that enables plain output.
pub(super) fn write_ambient_candidate(root: &std::path::Path) {
    let directory = cap_std::fs::Dir::open_ambient_dir(root, cap_std::ambient_authority())
        .expect("open ambient XDG root");
    directory
        .create_dir_all("weaver")
        .expect("create ambient weaver directory");
    let weaver_dir = directory.open_dir("weaver").expect("open weaver directory");
    weaver_dir
        .write("config.toml", b"plain = true\n")
        .expect("write ambient candidate");
}

/// Builds arguments selecting `path` with the requested `--config-path`
/// spelling.
pub(super) fn selector_arguments(path: &std::path::Path, attached: bool) -> Vec<String> {
    if attached {
        vec![
            String::from("weaver"),
            format!("--config-path={}", path.display()),
        ]
    } else {
        vec![
            String::from("weaver"),
            String::from("--config-path"),
            path.display().to_string(),
        ]
    }
}

/// Loads presentation settings with no command-line overrides.
pub(super) fn load_with_env<I, T>(
    arguments: I,
    env: Arc<MapEnv>,
) -> Result<PresentationConfig, weaver_config::PresentationError>
where
    I: IntoIterator<Item = T>,
    T: Into<std::ffi::OsString> + Clone,
{
    PresentationConfig::load_layered(arguments, env, &PresentationOverrides::default())
}

/// Creates `path` as a directory through a capability handle.
pub(super) fn create_dir(path: &std::path::Path) {
    let (parent, name) = parent_and_name(path);
    let directory = cap_std::fs::Dir::open_ambient_dir(parent, cap_std::ambient_authority())
        .expect("open parent directory");
    directory
        .create_dir(name)
        .expect("create fixture directory");
}

/// Splits a fixture path into its parent directory and final component.
pub(super) fn parent_and_name(path: &std::path::Path) -> (&std::path::Path, &str) {
    let parent = path.parent().expect("the fixture has a parent");
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .expect("the fixture has a name");
    (parent, name)
}

/// Writes `contents` to `path` through a capability handle.
pub(super) fn write_file(path: &std::path::Path, contents: &str) {
    let (parent, name) = parent_and_name(path);
    let directory = cap_std::fs::Dir::open_ambient_dir(parent, cap_std::ambient_authority())
        .expect("open the fixture directory");
    directory
        .write(name, contents)
        .expect("write the fixture file");
}
