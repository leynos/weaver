//! Catalogue integrity tests for every prepared Weaver locale.
//!
//! Each catalogue must parse, cover exactly the source message IDs and
//! placeable occurrence counts, differ from the English source, and satisfy
//! the right-to-left first-strong-character rule described in the
//! translator's guide.

use std::collections::{BTreeMap, BTreeSet};

use fluent_syntax::{
    ast::{Entry, Expression, InlineExpression, Pattern, PatternElement},
    parser,
};
use ortho_config::{FluentLocalizer, FluentValue, LanguageIdentifier, LocalizationArgs, Localizer};
use unicode_bidi::{BidiClass, bidi_class};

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
/// Every entry must name a real source message; the test below asserts that.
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
];

/// Reports whether `id` is awaiting translation.
fn is_pending_translation(id: &str) -> bool { PENDING_TRANSLATION.contains(&id) }

/// Returns each message ID mapped to the occurrence count of each variable.
fn message_variables(source: &str) -> BTreeMap<String, BTreeMap<String, usize>> {
    let resource = match parser::parse(source) {
        Ok(resource) => resource,
        Err(errors) => panic!("catalogue does not parse: {errors:?}"),
    };
    resource
        .body
        .iter()
        .filter_map(|entry| match entry {
            Entry::Message(message) => {
                let mut variables = BTreeMap::new();
                if let Some(pattern) = &message.value {
                    collect_pattern(pattern, &mut variables);
                }
                for attribute in &message.attributes {
                    collect_pattern(&attribute.value, &mut variables);
                }
                Some((message.id.name.to_owned(), variables))
            }
            _ => None,
        })
        .collect()
}

/// Records each variable occurrence in a pattern.
fn collect_pattern(pattern: &Pattern<&str>, variables: &mut BTreeMap<String, usize>) {
    for element in &pattern.elements {
        if let PatternElement::Placeable { expression } = element {
            collect_expression(expression, variables);
        }
    }
}

/// Records each variable occurrence in an expression, including select variants.
fn collect_expression(expression: &Expression<&str>, variables: &mut BTreeMap<String, usize>) {
    match expression {
        Expression::Select { selector, variants } => {
            collect_inline(selector, variables);
            for variant in variants {
                collect_pattern(&variant.value, variables);
            }
        }
        Expression::Inline(inline) => collect_inline(inline, variables),
    }
}

/// Records each variable occurrence in an inline expression and its arguments.
fn collect_inline(expression: &InlineExpression<&str>, variables: &mut BTreeMap<String, usize>) {
    match expression {
        InlineExpression::VariableReference { id } => {
            *variables.entry(id.name.to_owned()).or_insert(0) += 1;
        }
        InlineExpression::FunctionReference { arguments, .. } => {
            for positional in &arguments.positional {
                collect_inline(positional, variables);
            }
            for named in &arguments.named {
                collect_inline(&named.value, variables);
            }
        }
        InlineExpression::Placeable { expression: inner } => {
            collect_expression(inner, variables);
        }
        _ => {}
    }
}

/// Collects the first literal character of every message value and variant.
///
/// A value that opens with a placeable contributes `None`, because its
/// direction depends on the substituted value.
fn leading_chars(source: &str) -> Vec<Option<char>> {
    let resource = match parser::parse(source) {
        Ok(resource) => resource,
        Err(errors) => panic!("catalogue does not parse: {errors:?}"),
    };
    let mut chars = Vec::new();
    for entry in &resource.body {
        if let Entry::Message(message) = entry {
            // A pending translation is English, so its leading character is
            // Latin; the rule applies once it is translated.
            if is_pending_translation(message.id.name) {
                continue;
            }
            if let Some(pattern) = &message.value {
                collect_leading(pattern, &mut chars);
            }
            for attribute in &message.attributes {
                collect_leading(&attribute.value, &mut chars);
            }
        }
    }
    chars
}

/// Appends the first literal character of a pattern or its select variants.
fn collect_leading(pattern: &Pattern<&str>, chars: &mut Vec<Option<char>>) {
    let Some(first) = pattern.elements.first() else {
        chars.push(None);
        return;
    };
    match first {
        PatternElement::TextElement { value } => chars.push(value.chars().next()),
        PatternElement::Placeable { expression } => {
            if let Expression::Select { variants, .. } = expression {
                for variant in variants {
                    collect_leading(&variant.value, chars);
                }
            } else {
                chars.push(None);
            }
        }
    }
}

/// Reports whether `character` is strongly right-to-left or is U+200F.
///
/// The bidirectional class separates strong right-to-left letters from neutral
/// punctuation, such as the Arabic comma, that shares their code block but
/// does not establish right-to-left direction.
fn is_rtl(character: char) -> bool {
    character == '\u{200f}' || matches!(bidi_class(character), BidiClass::R | BidiClass::AL)
}

/// Finds the first value that does not begin with a strongly right-to-left
/// character.
///
/// Returns the value's index and leading character. A placeable-led value
/// contributes `None` as its leading character and therefore fails the check.
fn first_non_rtl_leading(chars: &[Option<char>]) -> Option<(usize, Option<char>)> {
    chars
        .iter()
        .copied()
        .enumerate()
        .find(|&(_, character)| !character.is_some_and(is_rtl))
}

/// Builds a consumer-only localizer for `tag` from `resource`.
fn localizer_for(tag: &str, resource: &'static str) -> FluentLocalizer {
    let locale: LanguageIdentifier = match tag.parse() {
        Ok(locale) => locale,
        Err(error) => panic!("invalid locale tag {tag}: {error}"),
    };
    match FluentLocalizer::builder(locale)
        .disable_defaults()
        .with_consumer_resources([resource])
        .try_build()
    {
        Ok(localizer) => localizer,
        Err(error) => panic!("catalogue {tag} failed to build: {error}"),
    }
}

/// Renders `id` with a sentinel value for every expected variable.
fn render(
    localizer: &FluentLocalizer,
    id: &str,
    variables: &BTreeMap<String, usize>,
) -> Option<String> {
    let mut args = LocalizationArgs::new();
    for variable in variables.keys() {
        args.insert(
            variable.as_str(),
            FluentValue::from(format!("{SENTINEL_PREFIX}{variable}")),
        );
    }
    localizer.lookup(id, Some(&args))
}

/// Finds the resource for `tag` in [`CATALOGUES`].
fn resource_for(tag: &str) -> &'static str {
    CATALOGUES
        .iter()
        .find(|(candidate, _)| *candidate == tag)
        .map_or_else(
            || panic!("missing catalogue for {tag}"),
            |(_, resource)| *resource,
        )
}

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
