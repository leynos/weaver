//! Catalogue integrity tests for every prepared Weaver locale.
//!
//! Checks parseability, ID and placeable parity with `en-US`, the pending
//! translation worklist, copy ratios, and the right-to-left leading-character
//! rule so `output::messages` can rely on every shipped catalogue.
//!
//! Each catalogue must parse, cover exactly the source message IDs and
//! placeable occurrence counts, differ from the English source, and satisfy
//! the right-to-left first-strong-character rule described in the
//! translator's guide.

use std::collections::BTreeSet;

use ortho_config::FluentLocalizer;

#[path = "localization_catalogues/helpers.rs"]
mod helpers;

use helpers::{
    first_non_rtl_leading,
    is_pending_translation,
    is_rtl,
    leading_chars,
    localizer_for,
    message_variables,
    render,
    resource_for,
};

/// The `en-US` source catalogue.
const SOURCE: &str = include_str!("../locales/en-US/messages.ftl");

/// Every prepared non-source catalogue, paired with its locale tag.
///
/// `en-GB` is a dialect variant of the source and may match it textually, so
/// the copy check exempts it.
const CATALOGUES: &[(&str, &str)] = &[
    ("ar", include_str!("../locales/ar/messages.ftl")),
    ("cs", include_str!("../locales/cs/messages.ftl")),
    ("cy", include_str!("../locales/cy/messages.ftl")),
    ("da", include_str!("../locales/da/messages.ftl")),
    ("de", include_str!("../locales/de/messages.ftl")),
    ("el", include_str!("../locales/el/messages.ftl")),
    ("en-GB", include_str!("../locales/en-GB/messages.ftl")),
    ("es-419", include_str!("../locales/es-419/messages.ftl")),
    ("es-ES", include_str!("../locales/es-ES/messages.ftl")),
    ("fa", include_str!("../locales/fa/messages.ftl")),
    ("fi", include_str!("../locales/fi/messages.ftl")),
    ("fr", include_str!("../locales/fr/messages.ftl")),
    ("gd", include_str!("../locales/gd/messages.ftl")),
    ("he", include_str!("../locales/he/messages.ftl")),
    ("hi", include_str!("../locales/hi/messages.ftl")),
    ("hu", include_str!("../locales/hu/messages.ftl")),
    ("id", include_str!("../locales/id/messages.ftl")),
    ("it", include_str!("../locales/it/messages.ftl")),
    ("ja", include_str!("../locales/ja/messages.ftl")),
    ("ko", include_str!("../locales/ko/messages.ftl")),
    ("nb", include_str!("../locales/nb/messages.ftl")),
    ("nl", include_str!("../locales/nl/messages.ftl")),
    ("pl", include_str!("../locales/pl/messages.ftl")),
    ("pt-BR", include_str!("../locales/pt-BR/messages.ftl")),
    ("pt-PT", include_str!("../locales/pt-PT/messages.ftl")),
    ("ro", include_str!("../locales/ro/messages.ftl")),
    ("ru", include_str!("../locales/ru/messages.ftl")),
    ("sv", include_str!("../locales/sv/messages.ftl")),
    ("th", include_str!("../locales/th/messages.ftl")),
    ("tr", include_str!("../locales/tr/messages.ftl")),
    ("uk", include_str!("../locales/uk/messages.ftl")),
    ("vi", include_str!("../locales/vi/messages.ftl")),
    ("zh-Hans", include_str!("../locales/zh-Hans/messages.ftl")),
    ("zh-Hant", include_str!("../locales/zh-Hant/messages.ftl")),
];

/// Locale tags whose values must begin with a right-to-left character.
const RTL_LOCALES: &[&str] = &["ar", "fa", "he"];

/// Prefix substituted for every variable when rendering a message.
const SENTINEL_PREFIX: &str = "sentinel-";

/// The fewest messages that must differ from `en-US` in a prepared catalogue.
///
/// Every source message translated before roadmap 13.2.1 has a translated
/// value except the three man-page headings (`weaver-doc-heading-name`,
/// `-description`, and `-options`) that some locales share with English; the
/// pre-13.2.1 source had 38 messages, so 35 is the measured floor. Messages
/// listed in [`PENDING_TRANSLATION`] are excluded from the count. Lower it
/// only with a recorded reason.
const MINIMUM_TRANSLATED_MESSAGES: usize = 35;

/// Source message IDs carried untranslated in every catalogue.
///
/// Roadmap 13.2.1 added the `weaver-render-*` renderer messages and the
/// `--plain`, `--no-pager`, `--width`, and `--color` command-help messages.
/// They are carried in English so the catalogue contract — ID and placeable
/// parity — holds, and they are excluded from the right-to-left
/// leading-character rule and from the copy-ratio ratchet until a translator
/// supplies them. Removing an ID from this list is how a translation is
/// declared complete, so the list is a worklist, not a permanent exemption.
///
/// Because the exemption covers every catalogue, translate `ar`, `fa`, and
/// `he` in the same change before removing an ID, or the right-to-left check
/// fails for any RTL catalogue that still carries the English value. Every
/// entry must name a real source message; the test below asserts that.
const PENDING_TRANSLATION: &[&str] = &[
    "weaver-render-count-one",
    "weaver-render-count-many",
    "weaver-render-ordinal",
    "weaver-render-file-label",
    "weaver-render-line-label",
    "weaver-render-column-label",
    "weaver-render-target-marker",
    "weaver-render-source-line",
    "weaver-render-none-found",
    "weaver-render-caret-label",
    "weaver-render-source-unreadable",
    "weaver-render-source-not-utf8",
    "weaver-render-source-too-large",
    "weaver-render-source-not-regular",
    "weaver-command-definitions-get-plain",
    "weaver-render-table-number",
    "weaver-render-table-file",
    "weaver-render-table-line",
    "weaver-render-table-column",
    "weaver-render-note-label",
    "weaver-render-source-line-out-of-range",
    "weaver-render-source-empty",
    "weaver-command-definitions-get-width",
    "weaver-command-definitions-get-color",
    "weaver-render-progress-waiting",
    "weaver-command-definitions-get-no-pager",
    "weaver-render-pager-not-started",
    "weaver-render-pager-failed",
    "weaver-render-payload-malformed",
];

/// Verifies parseability, ID parity, and placeable parity for every catalogue.
#[test]
fn catalogues_parse_and_cover_the_source_contract() {
    let source = message_variables(SOURCE);
    assert!(!source.is_empty(), "source catalogue has no messages");
    for &(tag, resource) in CATALOGUES {
        let localizer = localizer_for(tag, resource);
        let catalogue = message_variables(resource);
        let source_ids: BTreeSet<&String> = source.keys().collect();
        let catalogue_ids: BTreeSet<&String> = catalogue.keys().collect();
        assert_eq!(
            catalogue_ids, source_ids,
            "{tag}: message IDs differ from en-US"
        );
        for (id, variables) in &source {
            let Some(translated) = catalogue.get(id) else {
                panic!("{tag}: missing message {id}");
            };
            assert_eq!(
                translated, variables,
                "{tag}: placeable occurrences differ for {id}"
            );
            let Some(rendered) = render(&localizer, id, variables) else {
                panic!("{tag}: {id} failed to render");
            };
            for variable in variables.keys() {
                let sentinel = format!("{SENTINEL_PREFIX}{variable}");
                assert!(
                    rendered.contains(&sentinel),
                    "{tag}: {id} did not substitute {variable}"
                );
            }
        }
    }
}

/// Verifies the pending-translation worklist names only real source messages.
///
/// A worklist entry that no longer matches a source ID would silently exempt
/// nothing, so this guards the exemption from rotting.
#[test]
fn pending_translation_names_only_source_messages() {
    let source = message_variables(SOURCE);
    for id in PENDING_TRANSLATION {
        assert!(
            source.contains_key(*id),
            "{id} is listed as pending translation but is not a source message"
        );
    }
}

/// Verifies each catalogue translates at least one message.
#[test]
fn catalogues_are_not_verbatim_english_copies() {
    let source = message_variables(SOURCE);
    let english = match FluentLocalizer::with_en_us_defaults([SOURCE]) {
        Ok(localizer) => localizer,
        Err(error) => panic!("source catalogue failed to build: {error}"),
    };
    for &(tag, resource) in CATALOGUES {
        if tag == "en-GB" {
            continue;
        }
        let localizer = localizer_for(tag, resource);
        let translated = source
            .iter()
            .filter(|(id, variables)| {
                !is_pending_translation(id)
                    && render(&english, id, variables) != render(&localizer, id, variables)
            })
            .count();
        // A handful of values are legitimately shared with English, such as the
        // man-page heading `SYNOPSIS` reused in French. The threshold is a
        // ratchet: a catalogue that leaves most of its values in English fails,
        // and a reviewed change that drops below the measured count updates it
        // deliberately rather than silently.
        assert!(
            translated >= MINIMUM_TRANSLATED_MESSAGES,
            "{tag}: only {translated} messages differ from en-US"
        );
    }
}

/// Verifies the right-to-left helpers accept RTL text and refuse neutral or
/// Latin-led text.
#[test]
fn right_to_left_helpers_reject_neutral_and_latin_leads() {
    assert!(is_rtl('\u{200f}'), "U+200F must count as right to left");
    assert!(
        is_rtl('\u{0627}'),
        "an Arabic letter must count as right to left"
    );
    assert!(
        is_rtl('\u{05d0}'),
        "a Hebrew letter must count as right to left"
    );
    assert!(
        !is_rtl('\u{060c}'),
        "the Arabic comma is neutral punctuation"
    );
    assert!(!is_rtl('o'), "a Latin letter establishes left-to-right");
    assert!(!is_rtl('7'), "a digit is neutral");

    let accepted = [Some('\u{0627}'), Some('\u{200f}')];
    assert_eq!(first_non_rtl_leading(&accepted), None);

    let neutral_lead = [Some('\u{060c}'), Some('o')];
    assert_eq!(
        first_non_rtl_leading(&neutral_lead),
        Some((0, Some('\u{060c}')))
    );

    let latin_lead = [Some('\u{0627}'), Some('o')];
    assert_eq!(first_non_rtl_leading(&latin_lead), Some((1, Some('o'))));

    let placeable_lead = [Some('\u{0627}'), None];
    assert_eq!(first_non_rtl_leading(&placeable_lead), Some((1, None)));
}

/// Verifies select expressions contribute every variant's variables and
/// leading characters.
#[test]
fn select_variants_contribute_variables_and_leading_characters() {
    let source = concat!(
        "key = { $count ->\n",
        "    [one] { $a } first\n",
        "   *[other] { $a } { $b } other\n",
        "  }\n",
    );
    let variables = message_variables(source);
    let counts = variables.get("key").cloned().unwrap_or_default();
    assert_eq!(counts.get("count"), Some(&1));
    assert_eq!(counts.get("a"), Some(&2));
    assert_eq!(counts.get("b"), Some(&1));

    // A variant led by a placeable has no literal opening character, so it
    // records `None`; a variant led by text records that character.
    let select = concat!(
        "key = { $count ->\n",
        "    [one] { $a } first\n",
        "   *[other] text second\n",
        "  }\n",
    );
    assert_eq!(leading_chars(select), vec![None, Some('t')]);
}

/// Verifies the right-to-left first-strong-character rule for `ar`, `fa`, and `he`.
#[test]
fn right_to_left_catalogues_begin_with_a_right_to_left_character() {
    for tag in RTL_LOCALES {
        let chars = leading_chars(resource_for(tag));
        assert!(!chars.is_empty(), "{tag}: no message values found");
        if let Some((index, character)) = first_non_rtl_leading(&chars) {
            panic!(
                "{tag}: value {index} begins with {character:?}, not an RTL character or U+200F"
            );
        }
    }
}

/// Verifies occurrence counts accept reordering and reject dropped, repeated,
/// and nested placeables.
#[test]
fn message_variables_count_repeated_and_nested_placeables() {
    let reordered = message_variables("key = {$domain} {$hint_operation}\n");
    assert_eq!(
        message_variables("key = {$hint_operation} {$domain}\n"),
        reordered,
        "reordered placeables must keep the same counts"
    );
    assert_ne!(message_variables("key = {$domain}\n"), reordered);
    assert_ne!(
        message_variables("key = {$domain} {$domain} {$hint_operation}\n"),
        reordered
    );

    let nested = message_variables("key = { {$domain} }\n");
    let nested_count = nested
        .get("key")
        .and_then(|variables| variables.get("domain"))
        .copied();
    assert_eq!(nested_count, Some(1));
}
