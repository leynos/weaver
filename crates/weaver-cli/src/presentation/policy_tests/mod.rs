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

/// Facts with every terminal-dependent field neutral.
pub(super) const fn neutral_facts() -> FactInput {
    FactInput {
        in_tty: false,
        out_tty: false,
        out_columns: None,
        out_rows: None,
        env_columns: None,
        dumb: false,
        utf8: false,
        no_color: false,
        err_tty: false,
        err_columns: None,
        pager_present: false,
    }
}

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

/// One settings combination in the exhaustive grid.
#[derive(Clone, Copy)]
struct SettingsCase {
    /// Plain layout selected.
    plain: bool,
    /// Paging disabled by the setting.
    no_pager: bool,
    /// Explicit output width, when supplied.
    explicit: Option<u16>,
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
    let paging_states = pager::paging_states();
    for &(out_tty, out_columns, env_columns) in &out_states {
        for &(dumb, utf8, no_color) in &flag_states {
            for &(err_tty, err_columns) in &err_states {
                let base = FactInput {
                    out_tty,
                    out_columns,
                    env_columns,
                    dumb,
                    utf8,
                    no_color,
                    err_tty,
                    err_columns,
                    ..neutral_facts()
                };
                push_paging_cases(&mut cases, base, &paging_states);
            }
        }
    }
    cases
}

/// Expands one partial fact set over the paging fact domain.
fn push_paging_cases(
    cases: &mut Vec<FactInput>,
    base: FactInput,
    states: &[(bool, Option<u16>, bool)],
) {
    for &(in_tty, out_rows, pager_present) in states {
        cases.push(FactInput {
            in_tty,
            out_rows,
            pager_present,
            ..base
        });
    }
}

/// Builds settings from raw values.
fn settings_with(plain: bool, no_pager: bool, width: Option<u16>) -> RenderSettings {
    let config = PresentationConfig {
        plain,
        no_pager,
        width: width.and_then(|columns| OutputColumns::new(columns).ok()),
        color: ColorChoice::Auto,
    };
    RenderSettings::new(&config, PresentationOverrides::default())
}

/// Builds settings with paging enabled from raw values.
fn settings(plain: bool, width: Option<u16>) -> RenderSettings {
    settings_with(plain, false, width)
}

/// Builds settings with the given colour layer and flag override.
fn color_settings(
    plain: bool,
    config_color: ColorChoice,
    override_color: Option<ColorChoice>,
) -> RenderSettings {
    let config = PresentationConfig {
        plain,
        no_pager: false,
        width: None,
        color: config_color,
    };
    let overrides = PresentationOverrides {
        plain: None,
        no_pager: None,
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

/// Reports the first `INV-POLICY` or `INV-SIZE` violation in `resolved`.
fn policy_contract_error(
    case: SettingsCase,
    facts: FactInput,
    format: ResolvedOutputFormat,
    resolved: &Policy,
) -> Option<String> {
    let SettingsCase {
        plain,
        no_pager,
        explicit,
    } = case;
    let expected_width = oracle_width(explicit, plain, facts);
    let actual_width = resolved.width.columns();
    if actual_width != expected_width {
        return Some(format!(
            concat!(
                "INV-SIZE: plain={} explicit={:?} out_tty={} ",
                "out_columns={:?} env_columns={:?}"
            ),
            plain, explicit, facts.out_tty, facts.out_columns, facts.env_columns
        ));
    }
    if resolved.plain != plain {
        return Some("policy must preserve the plain setting".to_owned());
    }
    if resolved.unicode != oracle_unicode(plain, facts) {
        return Some(format!(
            "INV-POLICY glyphs: plain={plain} out_tty={} utf8={} dumb={}",
            facts.out_tty, facts.utf8, facts.dumb
        ));
    }
    if resolved.styled != oracle_styled(plain, ColorChoice::Auto, None, facts) {
        return Some(format!(
            "INV-POLICY colour: plain={plain} out_tty={} dumb={}",
            facts.out_tty, facts.dumb
        ));
    }
    if resolved.progress != progress::oracle_progress(plain, facts, format) {
        return Some(format!(
            concat!(
                "INV-POLICY progress: plain={} err_tty={} err_columns={:?} ",
                "dumb={} format={:?}"
            ),
            plain, facts.err_tty, facts.err_columns, facts.dumb, format
        ));
    }
    if resolved.may_page != pager::oracle_may_page(plain, no_pager, facts, format) {
        return Some(format!(
            concat!(
                "INV-POLICY paging: plain={} no_pager={} in_tty={} ",
                "out_tty={} err_tty={} rows={:?} pager={} dumb={} format={:?}"
            ),
            plain,
            no_pager,
            facts.in_tty,
            facts.out_tty,
            facts.err_tty,
            facts.out_rows,
            facts.pager_present,
            facts.dumb,
            format
        ));
    }
    if !actual_width.is_none_or(|columns| (MIN_OUTPUT_COLUMNS..=u16::MAX).contains(&columns)) {
        return Some(format!(
            "a bounded width must lie in the accepted range, got {actual_width:?}"
        ));
    }
    None
}

/// Checks one combination against the oracles and returns the policy.
fn check(case: SettingsCase, facts: FactInput, format: ResolvedOutputFormat) -> Policy {
    let resolved = resolve(
        settings_with(case.plain, case.no_pager, case.explicit),
        &facts,
        format,
    );
    if let Some(reason) = policy_contract_error(case, facts, format, &resolved) {
        panic!("{reason}");
    }
    resolved
}

#[test]
fn policy_agrees_with_the_oracles_for_every_combination() {
    let mut seen_unicode = HashSet::new();
    let mut seen_widths = HashSet::new();
    let mut seen_paging = HashSet::new();
    let explicit_widths: [Option<u16>; 4] = [None, Some(20), Some(80), Some(65_535)];
    let cases = triples(&[false, true], &[false, true], &explicit_widths)
        .into_iter()
        .map(|(plain, no_pager, explicit)| SettingsCase {
            plain,
            no_pager,
            explicit,
        });
    let formats = [ResolvedOutputFormat::Human, ResolvedOutputFormat::Json];
    let formats_and_facts = pairs(&formats, &fact_grid());
    for case in cases {
        for &(format, fact_input) in &formats_and_facts {
            let resolved = check(case, fact_input, format);
            seen_unicode.insert(resolved.unicode);
            seen_widths.insert(resolved.width);
            seen_paging.insert(resolved.may_page);
        }
    }
    assert!(
        seen_unicode.contains(&true) && seen_unicode.contains(&false),
        "both glyph outcomes must occur"
    );
    assert!(
        seen_paging.contains(&true) && seen_paging.contains(&false),
        "both paging outcomes must occur"
    );
    assert!(seen_widths.contains(&Width::Unbounded));
    for expected in [20u16, 80, 100, 65_535] {
        assert!(
            seen_widths.contains(&Width::Bounded(expected)),
            "width {expected} must be produced at least once"
        );
    }
}

/// A deliberately faulty resolver that ignores the output terminal state.
fn faulty_resolver(case: SettingsCase, facts: FactInput, format: ResolvedOutputFormat) -> Policy {
    let mut policy = resolve(
        settings_with(case.plain, case.no_pager, case.explicit),
        &facts,
        format,
    );
    policy.unicode = !case.plain && facts.utf8 && !facts.dumb;
    policy
}

#[test]
fn a_resolver_ignoring_the_output_terminal_is_rejected() {
    let case = SettingsCase {
        plain: false,
        no_pager: false,
        explicit: None,
    };
    let facts = FactInput {
        out_tty: false,
        out_columns: Some(100),
        dumb: false,
        utf8: true,
        ..neutral_facts()
    };
    let actual = resolve(
        settings_with(case.plain, case.no_pager, case.explicit),
        &facts,
        ResolvedOutputFormat::Human,
    );
    assert!(
        policy_contract_error(case, facts, ResolvedOutputFormat::Human, &actual).is_none(),
        "the production resolver must pass the oracles"
    );
    let faulty = faulty_resolver(case, facts, ResolvedOutputFormat::Human);
    assert!(
        policy_contract_error(case, facts, ResolvedOutputFormat::Human, &faulty).is_some(),
        "a resolver ignoring out_tty must be rejected"
    );
}

mod colour;
mod pager;
mod progress;
mod size;
