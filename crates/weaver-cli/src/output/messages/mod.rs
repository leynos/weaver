//! The definitions renderer's message vocabulary.
//!
//! Every human string the renderer emits lives here, paired with an English
//! fallback. Resolution goes through the injected
//! [`Localizer`](ortho_config::Localizer), so a translated catalogue changes
//! prose while protocol values — paths, line and column numbers — pass through
//! untouched and are never localized.
//!
//! Adding a message means adding one variant here, one line to
//! `crates/weaver-cli/locales/en-US/messages.ftl`, and the same identifier to
//! every prepared catalogue. `tests/localization_catalogues.rs` fails until the
//! last of those is done, which is the intended prompt to translate it or
//! record the omission.

use ortho_config::{LocalizationArgs, Localizer};

use crate::output::text::{SafeText, neutralize};

/// One renderer message with its catalogue identifier and English fallback.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Message {
    /// The summary heading, for one definition.
    CountOne,
    /// The summary heading, for several definitions.
    CountMany,
    /// A labelled block's heading.
    Ordinal,
    /// The label preceding a definition's file value.
    FileLabel,
    /// The label preceding a definition's line value.
    LineLabel,
    /// The label preceding a definition's column value.
    ColumnLabel,
    /// The marker appended to a source line that contains the definition.
    TargetMarker,
    /// The prefix of a plain-mode source line.
    SourceLine,
    /// The message shown when no definitions were reported.
    NoneFound,
    /// The caret label in a context block.
    CaretLabel,
    /// The note shown when a definition's source cannot be read.
    SourceUnreadable,
    /// The note shown when the source file is not valid UTF-8.
    SourceNotUtf8,
    /// The note shown when the source file exceeds the read cap.
    SourceTooLarge,
    /// The note shown when the source path is not a regular file.
    SourceNotRegular,
}

impl Message {
    /// Returns the Fluent identifier for this message.
    pub(crate) const fn id(self) -> &'static str {
        match self {
            Self::CountOne => "weaver-render-count-one",
            Self::CountMany => "weaver-render-count-many",
            Self::Ordinal => "weaver-render-ordinal",
            Self::FileLabel => "weaver-render-file-label",
            Self::LineLabel => "weaver-render-line-label",
            Self::ColumnLabel => "weaver-render-column-label",
            Self::TargetMarker => "weaver-render-target-marker",
            Self::SourceLine => "weaver-render-source-line",
            Self::NoneFound => "weaver-render-none-found",
            Self::CaretLabel => "weaver-render-caret-label",
            Self::SourceUnreadable => "weaver-render-source-unreadable",
            Self::SourceNotUtf8 => "weaver-render-source-not-utf8",
            Self::SourceTooLarge => "weaver-render-source-too-large",
            Self::SourceNotRegular => "weaver-render-source-not-regular",
        }
    }

    /// Returns the English fallback text for this message.
    pub(crate) const fn fallback(self) -> &'static str {
        match self {
            Self::CountOne => "1 definition",
            Self::CountMany => "{$count} definitions",
            Self::Ordinal => "Definition {$index} of {$count}",
            Self::FileLabel => "File:",
            Self::LineLabel => "Line:",
            Self::ColumnLabel => "Column:",
            Self::TargetMarker => "(definition)",
            Self::SourceLine => "Source line",
            Self::NoneFound => "No definitions found.",
            Self::CaretLabel => "definition",
            Self::SourceUnreadable => "the source file could not be read",
            Self::SourceNotUtf8 => "the source file is not valid UTF-8",
            Self::SourceTooLarge => "the source file is larger than the renderer reads",
            Self::SourceNotRegular => "the source path is not a regular file",
        }
    }

    /// Returns the argument names this message accepts, in display order.
    ///
    /// Read by the catalogue tests to assert every interpolated message
    /// substitutes its variables; the renderer passes arguments explicitly.
    #[cfg(test)]
    pub(crate) const fn argument_names(self) -> &'static [&'static str] {
        match self {
            Self::CountMany => &["count"],
            Self::Ordinal => &["index", "count"],
            _ => &[],
        }
    }
}

/// Resolves `message` through `localizer`, falling back to English.
///
/// The result is neutralized because a catalogue is a foreign input: a
/// translated string must not be able to move the terminal's cursor, and
/// Fluent may have inserted isolation marks around an interpolated value.
pub(crate) fn render(localizer: &dyn Localizer, message: Message) -> SafeText {
    let text = localizer.message(message.id(), None, message.fallback());
    neutralize(&text)
}

/// Resolves `message` with its arguments, falling back to English.
///
/// Arguments are inserted as strings, so a count or a path is rendered exactly
/// as the caller supplied it. The result is neutralized for the same reason as
/// [`render`].
pub(crate) fn render_with(
    localizer: &dyn Localizer,
    message: Message,
    arguments: &LocalizationArgs<'_>,
) -> SafeText {
    let text = localizer.message(message.id(), Some(arguments), message.fallback());
    neutralize(&text)
}

#[cfg(test)]
mod tests;
