//! The colour-choice setting shared by every layer and the `--color` flag.
//!
//! D21 requires one parser for the values a setting accepts, so a value that
//! works in `weaver.toml` also works in `WEAVER_COLOR` and on the command line.
//! The three spellings are `auto`, `always`, and `never`, matched without
//! regard to ASCII case and surrounding whitespace.
//!
//! `always` is only a forcing choice when it comes from the command line; the
//! presentation policy treats a file or environment layer's `always` as
//! `auto`, because a file may come from an untrusted repository (D4).
//!
//! The command-line flag uses [`ColorChoiceParser`], whose accepted values and
//! parsing rules are this type's `FromStr`, so `--color NEVER` and a padded
//! value work on the command line exactly as they do in a file or the
//! environment.

use std::{fmt, str::FromStr};

use clap::{ValueEnum, builder::TypedValueParser};
use serde::{Deserialize, Deserializer, Serialize};

/// Human-readable description of the values the colour setting accepts.
pub(crate) const ACCEPTED_COLOR_VALUES: &str = "auto, always, or never";

/// Error returned when a colour setting has another spelling.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
#[error("expected auto, always, or never, got '{0}'")]
pub struct ColorChoiceError(String);

/// When colour is used for human output.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum ColorChoice {
    /// Colour follows the terminal, `NO_COLOR`, and `TERM`.
    #[default]
    Auto,
    /// Colour is used unless `plain` removes all styling.
    ///
    /// Only the command-line flag forces colour this way (D4); from a file or
    /// the environment it behaves as [`ColorChoice::Auto`].
    Always,
    /// Colour is never used.
    Never,
}

impl ColorChoice {
    /// Returns the canonical spelling of this choice.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Always => "always",
            Self::Never => "never",
        }
    }
}

impl fmt::Display for ColorChoice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl FromStr for ColorChoice {
    type Err = ColorChoiceError;

    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        let trimmed = raw.trim();
        if trimmed.eq_ignore_ascii_case("auto") {
            Ok(Self::Auto)
        } else if trimmed.eq_ignore_ascii_case("always") {
            Ok(Self::Always)
        } else if trimmed.eq_ignore_ascii_case("never") {
            Ok(Self::Never)
        } else {
            Err(ColorChoiceError(raw.to_owned()))
        }
    }
}

/// Command-line value parser that reuses [`ColorChoice`]'s `FromStr`.
///
/// Clap's `ValueEnum` parser matches exactly and case-sensitively, which would
/// reject `--color NEVER` and `--color " always "` even though every other
/// layer accepts them (D21). The possible values remain the canonical
/// spellings for help and error output.
#[derive(Clone, Copy, Debug, Default)]
pub struct ColorChoiceParser;

impl TypedValueParser for ColorChoiceParser {
    type Value = ColorChoice;

    fn parse_ref(
        &self,
        cmd: &clap::Command,
        _arg: Option<&clap::Arg>,
        value: &std::ffi::OsStr,
    ) -> Result<Self::Value, clap::Error> {
        let Some(raw) = value.to_str() else {
            return Err(clap::Error::raw(
                clap::error::ErrorKind::InvalidUtf8,
                "colour choice is not valid UTF-8",
            )
            .with_cmd(cmd));
        };
        raw.parse().map_err(|error: ColorChoiceError| {
            clap::Error::raw(
                clap::error::ErrorKind::InvalidValue,
                format!(
                    "invalid value '{raw}' for --color: {error}; expected \
                     {ACCEPTED_COLOR_VALUES}\nFor more information, try '--help'."
                ),
            )
            .with_cmd(cmd)
        })
    }

    fn possible_values(
        &self,
    ) -> Option<Box<dyn Iterator<Item = clap::builder::PossibleValue> + '_>> {
        Some(Box::new(
            [Self::Value::Auto, Self::Value::Always, Self::Value::Never]
                .into_iter()
                .map(|choice| clap::builder::PossibleValue::new(choice.as_str())),
        ))
    }
}

impl<'de> Deserialize<'de> for ColorChoice {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct ColorVisitor;

        impl serde::de::Visitor<'_> for ColorVisitor {
            type Value = ColorChoice;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(formatter, "{ACCEPTED_COLOR_VALUES}")
            }

            fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
            where
                E: serde::de::Error,
            {
                value.parse().map_err(E::custom)
            }
        }

        deserializer.deserialize_str(ColorVisitor)
    }
}

/// Parses a JSON layer value as a colour choice.
///
/// Layers reach this crate as JSON, so the environment layer's `WEAVER_COLOR`
/// and a file's `color` both arrive here as strings. A non-string value is
/// rejected rather than coerced.
pub(crate) fn parse_color_value(value: &ortho_config::serde_json::Value) -> Option<ColorChoice> {
    match value {
        ortho_config::serde_json::Value::String(text) => text.parse().ok(),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    //! Unit tests for the shared colour-choice parser.

    use ortho_config::serde_json::json;

    use super::*;

    #[test]
    fn accepts_every_documented_spelling_in_any_ascii_case() {
        assert_eq!("auto".parse::<ColorChoice>(), Ok(ColorChoice::Auto));
        assert_eq!(" always ".parse::<ColorChoice>(), Ok(ColorChoice::Always));
        assert_eq!("NEVER".parse::<ColorChoice>(), Ok(ColorChoice::Never));
    }

    #[test]
    fn rejects_other_spellings() {
        for raw in ["yes", "on", "force", "1", "", "neve", "always!"] {
            assert!(
                raw.parse::<ColorChoice>().is_err(),
                "{raw:?} must be rejected"
            );
        }
    }

    #[test]
    fn json_values_use_the_shared_parser() {
        assert_eq!(
            parse_color_value(&json!("always")),
            Some(ColorChoice::Always)
        );
        assert_eq!(parse_color_value(&json!("AUTO")), Some(ColorChoice::Auto));
        assert_eq!(parse_color_value(&json!("maybe")), None);
        assert_eq!(parse_color_value(&json!(1)), None);
        assert_eq!(parse_color_value(&json!(null)), None);
    }

    #[test]
    fn display_matches_the_canonical_spelling() {
        assert_eq!(ColorChoice::Auto.to_string(), "auto");
        assert_eq!(ColorChoice::Always.to_string(), "always");
        assert_eq!(ColorChoice::Never.to_string(), "never");
    }
}
