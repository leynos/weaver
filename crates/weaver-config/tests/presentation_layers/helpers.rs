//! Shared fixtures for the presentation-layer tests.

use std::sync::Arc;

use ortho_config::MapEnv;
use weaver_config::{PresentationConfig, PresentationOverrides};

/// Writes an ambient automatic candidate that enables plain output.
///
/// # Errors
///
/// Returns an I/O error when the ambient directory tree or the candidate file
/// cannot be created.
pub(super) fn write_ambient_candidate(root: &std::path::Path) -> std::io::Result<()> {
    let directory = cap_std::fs::Dir::open_ambient_dir(root, cap_std::ambient_authority())?;
    directory.create_dir_all("weaver")?;
    let weaver_dir = directory.open_dir("weaver")?;
    weaver_dir.write("config.toml", b"plain = true\n")?;
    Ok(())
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
///
/// # Errors
///
/// Returns an I/O error when the parent cannot be opened or the directory
/// cannot be created.
pub(super) fn create_dir(path: &std::path::Path) -> std::io::Result<()> {
    let (parent, name) = parent_and_name(path)?;
    let directory = cap_std::fs::Dir::open_ambient_dir(parent, cap_std::ambient_authority())?;
    directory.create_dir(name)
}

/// Splits a fixture path into its parent directory and final component.
///
/// # Errors
///
/// Returns an invalid-input error when the path has no parent or no UTF-8 file
/// name.
pub(super) fn parent_and_name(path: &std::path::Path) -> std::io::Result<(&std::path::Path, &str)> {
    let parent = path.parent().ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "fixture path has no parent",
        )
    })?;
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "fixture path has no UTF-8 file name",
            )
        })?;
    Ok((parent, name))
}

/// Writes `contents` to `path` through a capability handle.
///
/// # Errors
///
/// Returns an I/O error when the parent directory cannot be opened or the file
/// cannot be written.
pub(super) fn write_file(path: &std::path::Path, contents: &str) -> std::io::Result<()> {
    let (parent, name) = parent_and_name(path)?;
    let directory = cap_std::fs::Dir::open_ambient_dir(parent, cap_std::ambient_authority())?;
    directory.write(name, contents)
}
