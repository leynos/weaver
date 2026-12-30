//! The one boolean-settings parser shared by layers and command-line flags.
//!
//! D21 requires booleans to accept `true`, `false`, `1`, and `0` in every
//! layer, through a parser shared with the flags. Keeping the accepted
//! spellings in this module means a value accepted in `weaver.toml` is
//! accepted on the command line and in the environment, and vice versa.

use ortho_config::serde_json::Value;
use serde::Deserializer;

/// Human-readable description of the values a boolean setting accepts.
pub(crate) const ACCEPTED_BOOL_VALUES: &str = "true, false, 1, or 0";

/// Error returned when a boolean presentation setting has another spelling.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
#[error("expected true, false, 1, or 0, got '{0}'")]
pub struct BooleanSettingError(String);

/// Parses a textual boolean presentation setting.
///
/// The accepted spellings are `true`, `false`, `1`, and `0`, ignoring
/// surrounding whitespace. Every configuration layer and the CLI flags call
/// this function, so the accepted set cannot drift between them.
///
/// # Errors
///
/// Returns [`BooleanSettingError`] for any other spelling.
///
/// # Examples
///
/// ```text
/// assert_eq!(parse_boolean_setting("true"), Ok(true));
/// assert_eq!(parse_boolean_setting("0"), Ok(false));
/// assert!(parse_boolean_setting("maybe").is_err());
/// ```
pub fn parse_boolean_setting(raw: &str) -> Result<bool, BooleanSettingError> {
    match raw.trim() {
        "true" | "1" => Ok(true),
        "false" | "0" => Ok(false),
        _ => Err(BooleanSettingError(raw.to_owned())),
    }
}

/// Deserializes a boolean presentation setting from its documented spellings.
///
/// Serde's own `bool` visitor accepts only JSON booleans and the strings
/// `true` and `false`. A file layer may write `plain = 1`, however, and D21
/// requires every layer to accept the same four spellings, so this visitor
/// routes every scalar through [`parse_boolean_setting`].
pub(crate) fn deserialize_boolean_setting<'de, D>(deserializer: D) -> Result<bool, D::Error>
where
    D: Deserializer<'de>,
{
    struct BooleanVisitor;

    impl serde::de::Visitor<'_> for BooleanVisitor {
        type Value = bool;

        fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(formatter, "{ACCEPTED_BOOL_VALUES}")
        }

        fn visit_bool<E>(self, value: bool) -> Result<Self::Value, E> { Ok(value) }

        fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E>
        where
            E: serde::de::Error,
        {
            match value {
                0 => Ok(false),
                1 => Ok(true),
                _ => Err(E::custom(format!(
                    "expected {ACCEPTED_BOOL_VALUES}, got {value}"
                ))),
            }
        }

        fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E>
        where
            E: serde::de::Error,
        {
            match value {
                0 => Ok(false),
                1 => Ok(true),
                _ => Err(E::custom(format!(
                    "expected {ACCEPTED_BOOL_VALUES}, got {value}"
                ))),
            }
        }

        fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
        where
            E: serde::de::Error,
        {
            parse_boolean_setting(value).map_err(E::custom)
        }
    }

    deserializer.deserialize_any(BooleanVisitor)
}

/// Parses a JSON layer value as a boolean presentation setting.
///
/// Layers reach this crate as JSON: a TOML boolean arrives as `true`, a TOML
/// integer as a number, and the environment layer's scalars are parsed by
/// figment, so `WEAVER_PLAIN=1` arrives as the number `1`. All of them go
/// through [`parse_boolean_setting`].
pub(crate) fn parse_boolean_value(value: &Value) -> Option<bool> {
    match value {
        Value::Bool(flag) => Some(*flag),
        Value::Number(number) => {
            let raw = number.to_string();
            parse_boolean_setting(&raw).ok()
        }
        Value::String(text) => parse_boolean_setting(text).ok(),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    //! Unit tests for the shared boolean parser.

    use super::*;

    #[test]
    fn accepts_every_documented_spelling() {
        assert_eq!(parse_boolean_setting("true"), Ok(true));
        assert_eq!(parse_boolean_setting("1"), Ok(true));
        assert_eq!(parse_boolean_setting("false"), Ok(false));
        assert_eq!(parse_boolean_setting("0"), Ok(false));
        assert_eq!(parse_boolean_setting(" true "), Ok(true));
    }

    #[test]
    fn rejects_other_spellings() {
        for raw in ["maybe", "yes", "on", "2", ""] {
            assert!(
                parse_boolean_setting(raw).is_err(),
                "{raw:?} must be rejected"
            );
        }
    }

    #[test]
    fn json_values_use_the_shared_parser() {
        assert_eq!(parse_boolean_value(&Value::Bool(true)), Some(true));
        assert_eq!(parse_boolean_value(&Value::from(0)), Some(false));
        assert_eq!(parse_boolean_value(&Value::from(1)), Some(true));
        assert_eq!(parse_boolean_value(&Value::from("1")), Some(true));
        assert_eq!(parse_boolean_value(&Value::from("maybe")), None);
        assert_eq!(parse_boolean_value(&Value::from(2)), None);
        assert_eq!(parse_boolean_value(&Value::Null), None);
    }
}
