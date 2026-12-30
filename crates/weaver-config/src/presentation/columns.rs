//! The validated output-width setting.
//!
//! Defines the accepted range and the `OutputColumns` newtype shared by the
//! presentation configuration layers and the `--width` command-line flag; the
//! presentation policy in `weaver-cli` consumes the resolved value.

use std::{fmt, num::NonZeroU16, str::FromStr};

use serde::{Deserialize, Serialize};

/// Smallest output width accepted from a presentation setting, in columns.
pub const MIN_OUTPUT_COLUMNS: u16 = 20;

/// Largest output width accepted from a presentation setting, in columns.
pub const MAX_OUTPUT_COLUMNS: u16 = u16::MAX;

/// Human-readable description of the widths a setting accepts.
pub(crate) const ACCEPTED_WIDTH_VALUES: &str = "an integer between 20 and 65535 columns";

/// Error returned when an output width is not an accepted column count.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum OutputColumnsError {
    /// The value was not a decimal integer.
    #[error(
        "output width must be an integer between {MIN_OUTPUT_COLUMNS} and {MAX_OUTPUT_COLUMNS} \
         columns, got '{0}'"
    )]
    NotAnInteger(String),
    /// The value parsed but fell outside the accepted range.
    #[error(
        "output width must be between {MIN_OUTPUT_COLUMNS} and {MAX_OUTPUT_COLUMNS} columns, got \
         {0}"
    )]
    OutOfRange(u64),
    /// A signed integer was outside the unsigned width range; the original
    /// signed value is preserved in the message.
    #[error(
        "output width must be between {MIN_OUTPUT_COLUMNS} and {MAX_OUTPUT_COLUMNS} columns, got \
         {0}"
    )]
    SignedOutOfRange(i64),
}

/// A validated fixed output width in terminal columns.
///
/// The accepted range is 20 to 65,535 inclusive. The lower bound keeps a
/// layout at least wide enough for a two-cell piece beside a gutter; the upper
/// bound is what a terminal can report. An explicit width overrides plain
/// mode's automatic unbounded policy.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct OutputColumns(NonZeroU16);

impl OutputColumns {
    /// Validates `columns` as an output width.
    ///
    /// # Errors
    ///
    /// Returns [`OutputColumnsError::OutOfRange`] when `columns` is below
    /// [`MIN_OUTPUT_COLUMNS`].
    pub fn new(columns: u16) -> Result<Self, OutputColumnsError> {
        if columns < MIN_OUTPUT_COLUMNS {
            return Err(OutputColumnsError::OutOfRange(u64::from(columns)));
        }
        NonZeroU16::new(columns)
            .map(Self)
            .ok_or_else(|| OutputColumnsError::OutOfRange(u64::from(columns)))
    }

    /// Returns the width in terminal columns.
    #[must_use]
    pub const fn get(self) -> u16 { self.0.get() }
}

impl fmt::Display for OutputColumns {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0.get())
    }
}

impl FromStr for OutputColumns {
    type Err = OutputColumnsError;

    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        let trimmed = raw.trim();
        let parsed = trimmed
            .parse::<u64>()
            .map_err(|_| OutputColumnsError::NotAnInteger(raw.to_owned()))?;
        let columns = u16::try_from(parsed).map_err(|_| OutputColumnsError::OutOfRange(parsed))?;
        Self::new(columns)
    }
}

impl<'de> Deserialize<'de> for OutputColumns {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        struct ColumnsVisitor;

        impl serde::de::Visitor<'_> for ColumnsVisitor {
            type Value = OutputColumns;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(
                    formatter,
                    "an output width between {MIN_OUTPUT_COLUMNS} and {MAX_OUTPUT_COLUMNS} columns"
                )
            }

            fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E>
            where
                E: serde::de::Error,
            {
                let columns = u16::try_from(value)
                    .map_err(|_| E::custom(OutputColumnsError::OutOfRange(value)))?;
                OutputColumns::new(columns).map_err(E::custom)
            }

            fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E>
            where
                E: serde::de::Error,
            {
                let non_negative = u64::try_from(value)
                    .map_err(|_| E::custom(OutputColumnsError::SignedOutOfRange(value)))?;
                self.visit_u64(non_negative)
            }

            fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
            where
                E: serde::de::Error,
            {
                value.parse().map_err(E::custom)
            }
        }

        deserializer.deserialize_any(ColumnsVisitor)
    }
}

impl clap::builder::ValueParserFactory for OutputColumns {
    type Parser = clap::builder::ValueParser;

    fn value_parser() -> Self::Parser {
        clap::builder::ValueParser::new(|raw: &str| raw.parse::<Self>())
    }
}

#[cfg(test)]
mod tests {
    //! Unit tests for the [`OutputColumns`] newtype.

    use super::*;

    #[test]
    fn width_accepts_the_boundaries() {
        assert_eq!(
            "20".parse::<OutputColumns>().map(OutputColumns::get),
            Ok(20)
        );
        assert_eq!(
            "65535".parse::<OutputColumns>().map(OutputColumns::get),
            Ok(MAX_OUTPUT_COLUMNS)
        );
    }

    #[test]
    fn width_rejects_values_below_the_floor() {
        assert!(matches!(
            "19".parse::<OutputColumns>(),
            Err(OutputColumnsError::OutOfRange(19))
        ));
        assert!(matches!(
            "0".parse::<OutputColumns>(),
            Err(OutputColumnsError::OutOfRange(0))
        ));
    }

    #[test]
    fn negative_deserialized_values_keep_their_sign_in_the_error() {
        let error = serde_json::from_str::<OutputColumns>("-20")
            .expect_err("negative widths must be rejected");
        let message = error.to_string();
        assert!(
            message.contains("-20"),
            "the original sign must be preserved: {message}"
        );
    }

    #[test]
    fn width_rejects_non_numeric_and_oversized_values() {
        assert!(matches!(
            "wide".parse::<OutputColumns>(),
            Err(OutputColumnsError::NotAnInteger(_))
        ));
        assert!(matches!(
            "70000".parse::<OutputColumns>(),
            Err(OutputColumnsError::OutOfRange(70000))
        ));
    }
}
