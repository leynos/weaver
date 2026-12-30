//! Colour oracle for the presentation policy contract tests.
//!
//! The oracle spells out `INV-POLICY`'s colour clause independently of the
//! production resolver, so a resolver regression cannot rewrite its own test.
//! Consumed by `policy_tests/mod.rs` and `policy_tests/colour.rs`.

use super::{ColorChoice, ColorMode, FactInput};

/// Oracle for the colour clause of `INV-POLICY`.
///
/// Forced styling comes only from the command-line override; automatic styling
/// needs a terminal, no `NO_COLOR`, and a usable `TERM`.
pub(crate) const fn oracle_styled(
    plain: bool,
    config_color: ColorChoice,
    override_color: Option<ColorChoice>,
    facts: FactInput,
) -> bool {
    let color = match override_color {
        Some(ColorChoice::Always) => ColorMode::Forced,
        Some(ColorChoice::Never) => ColorMode::Never,
        Some(ColorChoice::Auto) => ColorMode::Auto,
        None => match config_color {
            ColorChoice::Never => ColorMode::Never,
            ColorChoice::Auto | ColorChoice::Always => ColorMode::Auto,
        },
    };
    !plain
        && match color {
            ColorMode::Forced => true,
            ColorMode::Never => false,
            ColorMode::Auto => facts.out_tty && !facts.no_color && !facts.dumb,
        }
}
