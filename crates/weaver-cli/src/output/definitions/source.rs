//! The source port the definitions renderer reads through.
//!
//! The renderer needs the lines around each definition, but a source path is
//! foreign input. [`FileSourceProvider`] therefore reuses
//! [`read_bounded`](crate::output::source::read_bounded), which opens without
//! blocking, refuses anything but a regular file, and caps the read, so a
//! hostile or accidental path cannot stall the CLI. The trait lets tests
//! inject reads and failures without touching the filesystem.
//!
//! The renderer needs the lines around each definition, but a source path is
//! foreign input. [`FileSourceProvider`] therefore reuses
//! [`read_bounded`](crate::output::source::read_bounded), which opens without
//! blocking, refuses anything but a regular file, and caps the read, so a
//! hostile or accidental path cannot stall the CLI.
//!
//! A trait rather than a free function so a test can count reads and inject
//! each failure without touching the filesystem.

use std::path::Path;

use ortho_config::Localizer;

use crate::output::{
    messages::{self, Message},
    text::SafeText,
};

/// Why a definition's source could not be shown.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Unavailable {
    /// The file could not be opened or read.
    Unreadable,
    /// The file is not valid UTF-8.
    NotUtf8,
    /// The file exceeds the read cap.
    TooLarge,
    /// The path is not a regular file.
    NotRegular,
}

impl Unavailable {
    /// Returns the localized note explaining this outcome.
    ///
    /// The note names no path of its own: the path is already in the block, and
    /// repeating it would double a long value on a narrow terminal.
    pub(crate) fn describe(self, localizer: &dyn Localizer) -> SafeText {
        let message = match self {
            Self::Unreadable => Message::SourceUnreadable,
            Self::NotUtf8 => Message::SourceNotUtf8,
            Self::TooLarge => Message::SourceTooLarge,
            Self::NotRegular => Message::SourceNotRegular,
        };
        messages::render(localizer, message)
    }
}

/// Reads a source file by path.
pub(crate) trait SourceProvider {
    /// Returns the file's text, or why it is unavailable.
    ///
    /// # Errors
    ///
    /// Returns [`Unavailable`] for every read failure, so the caller can render
    /// a localized note rather than propagate an error.
    fn read(&self, path: &Path) -> Result<String, Unavailable>;
}

/// Reads source files from the local filesystem.
pub(crate) struct FileSourceProvider;

impl SourceProvider for FileSourceProvider {
    fn read(&self, path: &Path) -> Result<String, Unavailable> {
        match crate::output::source::read_bounded(path) {
            Ok(text) => Ok(text),
            Err(crate::output::source::SourceReadError::Unreadable) => Err(Unavailable::Unreadable),
            Err(crate::output::source::SourceReadError::NotUtf8) => Err(Unavailable::NotUtf8),
            Err(crate::output::source::SourceReadError::TooLarge) => Err(Unavailable::TooLarge),
            Err(crate::output::source::SourceReadError::NotRegular) => Err(Unavailable::NotRegular),
        }
    }
}

#[cfg(test)]
mod tests {
    //! Mapping tests for filesystem source-read failures.

    use cap_std::{ambient_authority, fs::Dir};
    use rstest::fixture;
    use tempfile::TempDir;

    use super::{FileSourceProvider, SourceProvider, Unavailable};
    use crate::output::source::MAX_SOURCE_BYTES;

    /// A throwaway directory with a capability handle and its ambient path.
    struct Fixture {
        /// Keeps the temporary directory alive for the test.
        temp: TempDir,
        /// Capability handle for writing fixture files.
        dir: Dir,
    }

    impl Fixture {
        /// Returns the ambient filesystem path for `name`.
        fn path(&self, name: &str) -> std::path::PathBuf { self.temp.path().join(name) }
    }

    /// Builds the shared source fixture.
    #[fixture]
    fn fixture() -> Fixture {
        let temp = tempfile::tempdir().expect("create a source fixture directory");
        let dir = Dir::open_ambient_dir(temp.path(), ambient_authority())
            .expect("open the source fixture directory");
        Fixture { temp, dir }
    }

    #[rstest::rstest]
    fn a_missing_path_is_unreadable(fixture: Fixture) {
        let path = fixture.path("missing.rs");
        assert_eq!(FileSourceProvider.read(&path), Err(Unavailable::Unreadable));
    }

    #[rstest::rstest]
    fn a_directory_is_not_a_regular_file(fixture: Fixture) {
        fixture
            .dir
            .create_dir("folder")
            .expect("create a fixture directory");
        let path = fixture.path("folder");
        assert_eq!(FileSourceProvider.read(&path), Err(Unavailable::NotRegular));
    }

    #[rstest::rstest]
    fn a_file_over_the_cap_is_too_large(fixture: Fixture) {
        fixture
            .dir
            .write("huge.rs", b"")
            .expect("create a fixture file");
        let mut options = cap_std::fs::OpenOptions::new();
        options.write(true);
        let file = fixture
            .dir
            .open_with("huge.rs", &options)
            .expect("open the fixture file");
        file.set_len(MAX_SOURCE_BYTES.saturating_add(1))
            .expect("extend the fixture file");
        let path = fixture.path("huge.rs");
        assert_eq!(FileSourceProvider.read(&path), Err(Unavailable::TooLarge));
    }

    #[rstest::rstest]
    fn invalid_utf8_is_reported_as_not_utf8(fixture: Fixture) {
        fixture
            .dir
            .write("invalid.rs", [0xffu8, 0xfe])
            .expect("write invalid UTF-8");
        let path = fixture.path("invalid.rs");
        assert_eq!(FileSourceProvider.read(&path), Err(Unavailable::NotUtf8));
    }
}
