//! The source port the definitions renderer reads through.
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
            Err(reason) => Err(classify(&reason)),
        }
    }
}

/// Maps a `read_bounded` reason to its [`Unavailable`] outcome.
///
/// `read_bounded` returns a fixed set of phrases; anything unexpected is
/// treated as unreadable rather than guessed at.
fn classify(reason: &str) -> Unavailable {
    match reason {
        "the source file is not valid UTF-8" => Unavailable::NotUtf8,
        "the source file is too large" => Unavailable::TooLarge,
        "the source path is not a regular file" => Unavailable::NotRegular,
        _ => Unavailable::Unreadable,
    }
}
