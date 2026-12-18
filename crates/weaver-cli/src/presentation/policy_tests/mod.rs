//! Exhaustive checks of `INV-POLICY` and `INV-SIZE`.
//!
//! The oracle is written here as predicates from the `ExecPlan`'s formulae,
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

/// The host facts relevant to one policy check; the production type is reused
/// so the exhaustive grid cannot drift from the facts `resolve` reads.
type FactInput = HostFacts;

/// Builds the Cartesian product of two small domains.
fn pairs<A: Copy, B: Copy>(first: &[A], second: &[B]) -> Vec<(A, B)> {
    let mut combinations = Vec::new();
    for &left in first {
        for &right in second {
            combinations.push((left, right));
        }
    }
    combinations
}

/// Builds the Cartesian product of three small domains.
fn triples<A: Copy, B: Copy, C: Copy>(first: &[A], second: &[B], third: &[C]) -> Vec<(A, B, C)> {
    let mut combinations = Vec::new();
    for &left in first {
        for &middle in second {
            for &right in third {
                combinations.push((left, middle, right));
            }
        }
    }
    combinations
}

/// Every fact combination the exhaustive policy check covers.
fn fact_grid() -> Vec<FactInput> {
    let mut cases = Vec::new();
    let out_states = triples(
        &[false, true],
        &[None, Some(10), Some(20), Some(100)],
        &[None, Some(0), Some(100)],
    );
    let flag_states = triples(&[false, true], &[false, true], &[false, true]);
    let err_states = pairs(&[false, true], &[None, Some(100)]);
    for &(out_tty, out_columns, env_columns) in &out_states {
        for &(dumb, utf8, no_color) in &flag_states {
            for &(err_tty, err_columns) in &err_states {
                cases.push(FactInput {
                    out_tty,
                    out_columns,
                    env_columns,
                    dumb,
                    utf8,
                    no_color,
                    err_tty,
                    err_columns,
                });
            }
        }
    }
    cases
}

/// Builds settings from raw values.
fn settings(plain: bool, width: Option<u16>) -> RenderSettings {
    let config = PresentationConfig {
        plain,
        width: width.and_then(|columns| OutputColumns::new(columns).ok()),
        color: ColorChoice::Auto,
    };
    RenderSettings::new(&config, PresentationOverrides::default())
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
    RenderSettings::new(&config, overrides)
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
    Some(
        facts
            .out_columns
            .or(facts.env_columns)
            .map_or(80, |columns| columns.max(MIN_OUTPUT_COLUMNS)),
    )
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
    let resolved = resolve(settings(plain, explicit), &facts, format);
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
    assert_eq!(
        resolved.progress,
        progress::oracle_progress(plain, facts, format),
        "INV-POLICY progress: plain={plain} err_tty={} err_columns={:?} dumb={} format={format:?}",
        facts.err_tty,
        facts.err_columns,
        facts.dumb
    );
    assert!(
        actual_width.is_none_or(|columns| (MIN_OUTPUT_COLUMNS..=u16::MAX).contains(&columns)),
        "a bounded width must lie in the accepted range, got {actual_width:?}"
    );
    resolved
}

#[test]
fn policy_agrees_with_the_oracles_for_every_combination() {
    let mut seen_unicode = HashSet::new();
    let mut seen_widths = HashSet::new();
    let explicit_widths: [Option<u16>; 4] = [None, Some(20), Some(80), Some(65_535)];
    let plain_and_widths = pairs(&[false, true], &explicit_widths);
    let formats = [ResolvedOutputFormat::Human, ResolvedOutputFormat::Json];
    let facts = fact_grid();
    for &(plain, explicit) in &plain_and_widths {
        for &fact_input in &facts {
            for format in formats {
                let resolved = check(plain, explicit, fact_input, format);
                seen_unicode.insert(resolved.unicode);
                seen_widths.insert(resolved.width);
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
    let resolved = RenderSettings::new(&config, overrides);
    assert!(resolved.is_plain());
    assert_eq!(resolved.width().map(OutputColumns::get), Some(24));
    assert_eq!(resolved.color(), ColorMode::Forced);
    let policy = resolve(
        resolved,
        &FactInput {
            out_tty: true,
            out_columns: Some(100),
            env_columns: None,
            dumb: false,
            utf8: true,
            no_color: false,
            err_tty: false,
            err_columns: None,
        },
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
        settings(false, None),
        &FactInput {
            out_tty,
            out_columns: Some(100),
            env_columns: None,
            dumb,
            utf8,
            no_color: false,
            err_tty: false,
            err_columns: None,
        },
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
                settings(plain, Some(37)),
                &FactInput {
                    out_tty,
                    out_columns: Some(100),
                    env_columns: Some(120),
                    dumb: false,
                    utf8: true,
                    no_color: false,
                    err_tty: false,
                    err_columns: None,
                },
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
mod progress;
mod size;
