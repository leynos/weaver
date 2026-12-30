//! Catalogue agreement tests for the renderer's message vocabulary.
//!
//! `INV-MESSAGE` requires that `en-US` resolves every message without a
//! fallback and that an injected localizer changes the prose while leaving a
//! protocol value untouched. Both directions are checked, so a message that
//! silently stopped resolving cannot pass.

use ortho_config::{FluentValue, LocalizationArgs, Localizer, NoOpLocalizer};

use super::*;
use crate::localizer::try_build_localizer;

/// Every message variant, in declaration order.
const ALL: &[Message] = &[
    Message::CountOne,
    Message::CountMany,
    Message::Ordinal,
    Message::FileLabel,
    Message::LineLabel,
    Message::ColumnLabel,
    Message::TargetMarker,
    Message::SourceLine,
    Message::NoneFound,
    Message::CaretLabel,
    Message::SourceUnreadable,
    Message::SourceNotUtf8,
    Message::SourceTooLarge,
    Message::SourceNotRegular,
    Message::TableNumber,
    Message::TableFile,
    Message::TableLine,
    Message::TableColumn,
    Message::NoteLabel,
    Message::SourceLineOutOfRange,
    Message::SourceEmpty,
    Message::ProgressWaiting,
    Message::PagerNotStarted,
    Message::PagerFailed,
    Message::PayloadMalformed,
];

/// A localizer that rewrites every identifier it is given.
struct PseudoLocalizer;

impl Localizer for PseudoLocalizer {
    fn lookup(&self, id: &str, _args: Option<&LocalizationArgs<'_>>) -> Option<String> {
        Some(format!("translated:{id}"))
    }
}

/// Builds arguments for `message`, substituting a sentinel per variable.
fn arguments_for(message: Message) -> LocalizationArgs<'static> {
    let mut arguments = LocalizationArgs::new();
    for name in message.argument_names() {
        arguments.insert(name, FluentValue::from(format!("sentinel-{name}")));
    }
    arguments
}

#[test]
fn every_message_resolves_in_the_source_catalogue() {
    let localizer = try_build_localizer().expect("the embedded catalogue must parse");
    for message in ALL {
        let text = localizer.message(message.id(), None, message.fallback());
        assert!(!text.is_empty(), "{} must resolve to text", message.id());
        // A catalogue value may equal its fallback: the `weaver-render-*`
        // values are prepared English in every catalogue until the locale
        // registry lands (D25), so equality is legitimate. What must hold is
        // that the catalogue defines the identifier; the ID-parity test in
        // `tests/localization_catalogues.rs` asserts that directly, and here
        // the lookup is required to succeed rather than fall back.
        // An interpolated message needs its variables supplied, because
        // Fluent cannot resolve a placeable without them; the helper supplies a
        // sentinel for each.
        let arguments = arguments_for(*message);
        let args = (!message.argument_names().is_empty()).then_some(&arguments);
        assert!(
            localizer.lookup(message.id(), args).is_some(),
            "{} must be defined by the source catalogue",
            message.id()
        );
    }
}

#[test]
fn every_interpolated_message_substitutes_its_arguments() {
    let localizer = try_build_localizer().expect("the embedded catalogue must parse");
    for message in ALL
        .iter()
        .filter(|message| !message.argument_names().is_empty())
    {
        let arguments = arguments_for(*message);
        let text = localizer.message(message.id(), Some(&arguments), message.fallback());
        for name in message.argument_names() {
            assert!(
                text.contains(&format!("sentinel-{name}")),
                "{} must substitute {name}: {text:?}",
                message.id()
            );
        }
    }
}

#[test]
fn an_injected_localizer_changes_prose_but_not_the_identifier() {
    let pseudo = PseudoLocalizer;
    for message in ALL {
        let rendered = render(&pseudo, *message);
        assert!(
            rendered.as_str().starts_with("translated:"),
            "the pseudo-locale must win: {}",
            rendered.as_str()
        );
        assert!(
            rendered.as_str().contains(message.id()),
            "the identifier is preserved for diagnosis"
        );
    }
}

#[test]
fn the_no_op_localizer_falls_back_to_english() {
    for message in ALL {
        let rendered = render(&NoOpLocalizer, *message);
        assert_eq!(
            rendered.as_str(),
            neutralize(message.fallback()).as_str(),
            "{} must fall back to its English text",
            message.id()
        );
    }
}

/// A localizer that returns `text` for every identifier.
struct FixedLocalizer(&'static str);

impl Localizer for FixedLocalizer {
    fn lookup(&self, _id: &str, _args: Option<&LocalizationArgs<'_>>) -> Option<String> {
        Some(self.0.to_owned())
    }
}

#[test]
fn a_catalogue_supplied_control_is_neutralized() {
    // A translated value can carry an escape or an isolation mark; the
    // renderer must show it as its code point rather than pass it through.
    let hostile = FixedLocalizer("Hostile \u{1b}[2J");
    let rendered = render(&hostile, Message::NoneFound);
    assert_eq!(
        rendered.as_str(),
        "Hostile <U+001B>[2J",
        "a catalogue escape must be shown as its visible spelling"
    );

    let ordinary = FixedLocalizer("No definitions found.");
    assert_eq!(
        render(&ordinary, Message::NoneFound).as_str(),
        "No definitions found.",
        "neutralization must preserve ordinary text"
    );
}

#[test]
fn message_identifiers_are_unique() {
    let mut ids: Vec<&str> = ALL.iter().map(|message| message.id()).collect();
    ids.sort_unstable();
    let count = ids.len();
    ids.dedup();
    assert_eq!(ids.len(), count, "every identifier is distinct");
}
