//! Parser, localizer, and right-to-left helpers for the catalogue tests.
//!
//! Kept beside the integration-test root so every Rust source file stays
//! within the repository's 400-line limit.

use std::collections::BTreeMap;

use fluent_syntax::{
    ast::{Entry, Expression, InlineExpression, Pattern, PatternElement},
    parser,
};
use ortho_config::{FluentLocalizer, FluentValue, LanguageIdentifier, LocalizationArgs, Localizer};
use unicode_bidi::{BidiClass, bidi_class};

use super::{CATALOGUES, PENDING_TRANSLATION, SENTINEL_PREFIX};

/// Reports whether `id` is awaiting translation.
pub(super) fn is_pending_translation(id: &str) -> bool { PENDING_TRANSLATION.contains(&id) }

/// Returns each message ID mapped to the occurrence count of each variable.
pub(super) fn message_variables(source: &str) -> BTreeMap<String, BTreeMap<String, usize>> {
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
pub(super) fn leading_chars(source: &str) -> Vec<Option<char>> {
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
pub(super) fn is_rtl(character: char) -> bool {
    character == '\u{200f}' || matches!(bidi_class(character), BidiClass::R | BidiClass::AL)
}

/// Finds the first value that does not begin with a strongly right-to-left
/// character.
///
/// Returns the value's index and leading character. A placeable-led value
/// contributes `None` as its leading character and therefore fails the check.
pub(super) fn first_non_rtl_leading(chars: &[Option<char>]) -> Option<(usize, Option<char>)> {
    chars
        .iter()
        .copied()
        .enumerate()
        .find(|&(_, character)| !character.is_some_and(is_rtl))
}

/// Builds a consumer-only localizer for `tag` from `resource`.
pub(super) fn localizer_for(tag: &str, resource: &'static str) -> FluentLocalizer {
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
pub(super) fn render(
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
pub(super) fn resource_for(tag: &str) -> &'static str {
    CATALOGUES
        .iter()
        .find(|(candidate, _)| *candidate == tag)
        .map_or_else(
            || panic!("missing catalogue for {tag}"),
            |(_, resource)| *resource,
        )
}
