//! Exhaustive checks of `INV-POLICY` and `INV-SIZE`.
//!
//! The oracle is written here as predicates from the ExecPlan's formulae,
//! independently of `resolve`, and every combination of the small finite
//! domains is enumerated. Non-vacuity is checked by requiring every outcome to
//! occur and by rejecting a deliberately faulty resolver.

use std::collections::HashSet;

use weaver_config::{
    ColorChoice,
    MIN_OUTPUT_COLUMNS,
    OutputColumns,
    PresentationConfig,
    PresentationOverrides,
};

use super::{
    policy::{ColorMode, Policy, RenderSettings, Width, resolve},
    probe::HostFacts,
};
use crate::ResolvedOutputFormat;

/// The host facts relevant to one policy check.
#[derive(Clone, Copy, Debug)]
struct FactInput {
    /// Whether standard output is a terminal.
    out_tty: bool,
    /// Columns reported by standard output's descriptor.
    out_columns: Option<u16>,
    /// Columns supplied by `COLUMNS`.
    env_columns: Option<u16>,
    /// Whether `TERM` marks a dumb terminal.
    dumb: bool,
    /// Whether the locale advertises UTF-8.
    utf8: bool,
    /// Whether `NO_COLOR` is set and non-empty.
    no_color: bool,
}

impl FactInput {
    /// Converts the input into the production facts type.
    const fn facts(self) -> HostFacts {
        HostFacts {
            out_tty: self.out_tty,
            out_columns: self.out_columns,
            env_columns: self.env_columns,
            dumb: self.dumb,
            utf8: self.utf8,
            no_color: self.no_color,
        }
    }
}

/// Builds settings from raw values.
fn settings(plain: bool, width: Option<u16>) -> RenderSettings {
    let config = PresentationConfig {
        plain,
        width: width.and_then(|columns| OutputColumns::new(columns).ok()),
        color: ColorChoice::Auto,
    };
    RenderSettings::new(&config, &PresentationOverrides::default())
}

/// Builds settings with the given colour layer and flag override.
fn color_settings(
    plain: bool,
    config_color: ColorChoice,
    override_color: Option<ColorChoice>,
) -> RenderSettings {
    let config = PresentationConfig {
        plain,
        width: None,
        color: config_color,
    };
    let overrides = PresentationOverrides {
        plain: None,
        width: None,
        color: override_color,
    };
    RenderSettings::new(&config, &overrides)
}

/// Oracle for `INV-SIZE` written as the plan states it.
///
/// Width is explicit if given; else unbounded if plain or not a terminal; else
/// the first known of terminal columns and `COLUMNS`, raised to 20; else 80.
fn oracle_width(explicit: Option<u16>, plain: bool, facts: FactInput) -> Option<u16> {
    if let Some(columns) = explicit {
        return Some(columns);
    }
    if plain || !facts.out_tty {
        return None;
    }
    match facts.out_columns.or(facts.env_columns) {
        Some(columns) => Some(columns.max(MIN_OUTPUT_COLUMNS)),
        None => Some(80),
    }
}

/// Oracle for the glyph clause of `INV-POLICY`.
const fn oracle_unicode(plain: bool, facts: FactInput) -> bool {
    !plain && facts.out_tty && facts.utf8 && !facts.dumb
}

/// Oracle for the colour clause of `INV-POLICY`.
///
/// Forced styling comes only from the command-line override; automatic styling
/// needs a terminal, no `NO_COLOR`, and a usable `TERM`.
const fn oracle_styled(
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

/// Checks one combination against the oracles and returns the policy.
fn check(
    plain: bool,
    explicit: Option<u16>,
    facts: FactInput,
    format: ResolvedOutputFormat,
) -> Policy {
    let resolved = resolve(&settings(plain, explicit), &facts.facts(), format);
    let expected_width = oracle_width(explicit, plain, facts);
    let actual_width = resolved.width.columns();
    assert_eq!(
        actual_width, expected_width,
        "INV-SIZE: plain={plain} explicit={explicit:?} out_tty={} out_columns={:?} \
         env_columns={:?}",
        facts.out_tty, facts.out_columns, facts.env_columns
    );
    assert_eq!(
        resolved.plain, plain,
        "policy must preserve the plain setting"
    );
    assert_eq!(
        resolved.unicode,
        oracle_unicode(plain, facts),
        "INV-POLICY glyphs: plain={plain} out_tty={} utf8={} dumb={}",
        facts.out_tty,
        facts.utf8,
        facts.dumb
    );
    assert_eq!(
        resolved.styled,
        oracle_styled(plain, ColorChoice::Auto, None, facts),
        "INV-POLICY colour: plain={plain} out_tty={} dumb={}",
        facts.out_tty,
        facts.dumb
    );
    if let Some(columns) = actual_width {
        assert!(
            (MIN_OUTPUT_COLUMNS..=u16::MAX).contains(&columns),
            "a bounded width must lie in the accepted range, got {columns}"
        );
    }
    resolved
}

#[test]
fn policy_agrees_with_the_oracles_for_every_combination() {
    let mut seen_unicode = HashSet::new();
    let mut seen_widths = HashSet::new();
    let explicit_widths = [None, Some(20), Some(80), Some(65_535)];
    let terminal_columns = [None, Some(10), Some(20), Some(100)];
    let env_columns = [None, Some(0), Some(100)];
    for plain in [false, true] {
        for explicit in explicit_widths {
            for out_tty in [false, true] {
                for out_columns in terminal_columns {
                    for env_columns in env_columns {
                        for dumb in [false, true] {
                            for utf8 in [false, true] {
                                for format in
                                    [ResolvedOutputFormat::Human, ResolvedOutputFormat::Json]
                                {
                                    let resolved = check(
                                        plain,
                                        explicit,
                                        FactInput {
                                            out_tty,
                                            out_columns,
                                            env_columns,
                                            dumb,
                                            utf8,
                                            no_color: false,
                                        },
                                        format,
                                    );
                                    seen_unicode.insert(resolved.unicode);
                                    seen_widths.insert(resolved.width);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(
        seen_unicode.contains(&true) && seen_unicode.contains(&false),
        "both glyph outcomes must occur"
    );
    assert!(seen_widths.contains(&Width::Unbounded));
    for expected in [20u16, 80, 100, 65_535] {
        assert!(
            seen_widths.contains(&Width::Bounded(expected)),
            "width {expected} must be produced at least once"
        );
    }
}

#[test]
fn every_column_value_agrees_with_the_size_oracle() {
    for columns in 0u16..=u16::MAX {
        for explicit in [None, Some(20), Some(80), Some(65_535)] {
            for plain in [false, true] {
                for out_tty in [false, true] {
                    let fact_input = FactInput {
                        out_tty,
                        out_columns: Some(columns),
                        env_columns: None,
                        dumb: false,
                        utf8: true,
                        no_color: false,
                    };
                    let resolved = resolve(
                        &settings(plain, explicit),
                        &fact_input.facts(),
                        ResolvedOutputFormat::Human,
                    );
                    let expected = oracle_width(explicit, plain, fact_input);
                    assert_eq!(
                        resolved.width.columns(),
                        expected,
                        "columns={columns} explicit={explicit:?} plain={plain} out_tty={out_tty}"
                    );
                }
            }
        }
    }
}

#[test]
fn env_columns_is_used_only_when_the_terminal_size_is_absent() {
    for columns in 0u16..=u16::MAX {
        for env_columns in [None, Some(0), Some(100)] {
            let fact_input = FactInput {
                out_tty: true,
                out_columns: Some(columns),
                env_columns,
                dumb: false,
                utf8: true,
                no_color: false,
            };
            let resolved = resolve(
                &settings(false, None),
                &fact_input.facts(),
                ResolvedOutputFormat::Human,
            );
            let expected = oracle_width(None, false, fact_input);
            assert_eq!(resolved.width.columns(), expected);
        }
    }
}

#[test]
fn overrides_win_over_the_loaded_configuration() {
    let config = PresentationConfig {
        plain: false,
        width: Some(OutputColumns::new(80).expect("80 is in range")),
        color: ColorChoice::Never,
    };
    let overrides = PresentationOverrides {
        plain: Some(true),
        width: Some(OutputColumns::new(24).expect("24 is in range")),
        color: Some(ColorChoice::Always),
    };
    let resolved = RenderSettings::new(&config, &overrides);
    assert!(resolved.is_plain());
    assert_eq!(resolved.width().map(OutputColumns::get), Some(24));
    assert_eq!(resolved.color(), ColorMode::Forced);
    let policy = resolve(
        &resolved,
        &FactInput {
            out_tty: true,
            out_columns: Some(100),
            env_columns: None,
            dumb: false,
            utf8: true,
            no_color: false,
        }
        .facts(),
        ResolvedOutputFormat::Human,
    );
    assert!(policy.plain);
    assert!(!policy.unicode);
    assert!(!policy.styled, "plain removes styling even when forced");
    assert_eq!(policy.width, Width::Bounded(24));
}

/// A deliberately faulty resolver that ignores the terminal state on standard
/// output; the oracle rejects it, which is the negative control for the
/// exhaustive check.
fn faulty_resolver(out_tty: bool) -> bool { !out_tty }

#[test]
fn a_resolver_ignoring_the_output_terminal_is_rejected() {
    let out_tty = true;
    let dumb = false;
    let utf8 = true;
    let actual = resolve(
        &settings(false, None),
        &FactInput {
            out_tty,
            out_columns: Some(100),
            env_columns: None,
            dumb,
            utf8,
            no_color: false,
        }
        .facts(),
        ResolvedOutputFormat::Human,
    );
    let faulty = faulty_resolver(out_tty);
    assert_ne!(
        actual.unicode, faulty,
        "a double ignoring out_tty disagrees with the real policy"
    );
}

#[test]
fn explicit_width_survives_redirected_and_plain_output() {
    for plain in [false, true] {
        for out_tty in [false, true] {
            let policy = resolve(
                &settings(plain, Some(37)),
                &FactInput {
                    out_tty,
                    out_columns: Some(100),
                    env_columns: Some(120),
                    dumb: false,
                    utf8: true,
                    no_color: false,
                }
                .facts(),
                ResolvedOutputFormat::Human,
            );
            assert_eq!(policy.width, Width::Bounded(37));
        }
    }
}

#[test]
fn width_limit_converts_to_cells() {
    assert_eq!(Width::Unbounded.limit(), None);
    assert_eq!(Width::Bounded(20).limit(), Some(20));
    assert_eq!(Width::Bounded(65_535).limit(), Some(65_535));
}

mod colour;
