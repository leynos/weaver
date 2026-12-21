//! Paging resolution tests for `INV-POLICY` and `INV-INDEPENDENT`.

use std::collections::HashSet;

use weaver_config::ColorChoice;

use super::{FactInput, color_settings, neutral_facts, pairs, settings, triples};
use crate::{
    ResolvedOutputFormat,
    presentation::policy::{Policy, Width, resolve},
};

/// The small domain of paging terminal facts.
pub(super) fn paging_states() -> Vec<(bool, Option<u16>, bool)> {
    triples(&[false, true], &[None, Some(0), Some(24)], &[false, true])
}

/// Oracle for the paging clause of `INV-POLICY`.
pub(super) const fn oracle_may_page(
    plain: bool,
    no_pager: bool,
    facts: FactInput,
    format: ResolvedOutputFormat,
) -> bool {
    matches!(format, ResolvedOutputFormat::Human)
        && !plain
        && !no_pager
        && oracle_terminals_ready(facts)
        && oracle_pager_ready(facts)
}

/// Reports whether all streams are terminals on a capable TERM.
const fn oracle_terminals_ready(facts: FactInput) -> bool {
    facts.in_tty && facts.out_tty && facts.err_tty && !facts.dumb
}

/// Reports whether a pager and a positive terminal height are present.
const fn oracle_pager_ready(facts: FactInput) -> bool {
    facts.pager_present && matches!(facts.out_rows, Some(rows) if rows > 0)
}

/// Builds the paging-fact combinations for the exhaustive paging check.
fn paging_facts() -> Vec<FactInput> {
    let presence = triples(&[false, true], &[false, true], &[false, true]);
    let flags = paging_states();
    let mut cases = Vec::new();
    for &(in_tty, out_tty, err_tty) in &presence {
        for &(dumb, out_rows, pager_present) in &flags {
            cases.push(FactInput {
                in_tty,
                out_tty,
                out_rows,
                dumb,
                err_tty,
                pager_present,
                ..neutral_facts()
            });
        }
    }
    cases
}

#[test]
fn paging_truth_table_matches_inv_policy() {
    let settings_states = triples(
        &[false, true],
        &[false, true],
        &[ResolvedOutputFormat::Human, ResolvedOutputFormat::Json],
    );
    let facts = paging_facts();
    let mut seen = HashSet::new();
    for &(plain, no_pager, format) in &settings_states {
        let render_settings = super::settings_with(plain, no_pager, None);
        for &fact_input in &facts {
            let policy = resolve(render_settings, &fact_input, format);
            assert_eq!(
                policy.may_page,
                oracle_may_page(plain, no_pager, fact_input, format),
                "plain={plain} no_pager={no_pager} format={format:?} facts={fact_input:?}"
            );
            seen.insert(policy.may_page);
        }
    }
    assert!(
        seen.contains(&true) && seen.contains(&false),
        "both paging outcomes must occur"
    );
}

/// Facts in which every paging prerequisite holds.
const fn paging_ready() -> FactInput {
    FactInput {
        in_tty: true,
        out_tty: true,
        out_columns: Some(100),
        out_rows: Some(24),
        env_columns: None,
        dumb: false,
        utf8: true,
        no_color: false,
        err_tty: true,
        err_columns: Some(100),
        pager_present: true,
    }
}

#[test]
fn paging_and_glyphs_ignore_colour_and_no_color() {
    let layers = [
        (ColorChoice::Auto, None),
        (ColorChoice::Auto, Some(ColorChoice::Always)),
        (ColorChoice::Never, None),
        (ColorChoice::Always, None),
    ];
    let variations = pairs(&[false, true], &[false, true]);
    for &(config_color, override_color) in &layers {
        let render_settings = color_settings(false, config_color, override_color);
        for &(no_color, utf8) in &variations {
            let fact_input = FactInput {
                utf8,
                no_color,
                ..paging_ready()
            };
            let policy = resolve(render_settings, &fact_input, ResolvedOutputFormat::Human);
            assert!(
                policy.may_page,
                "paging must not depend on colour, NO_COLOR, or UTF-8"
            );
            assert_eq!(
                policy.unicode, utf8,
                "glyphs must not depend on colour or NO_COLOR"
            );
        }
    }
}

#[test]
fn styling_glyphs_and_width_ignore_input_and_error_facts() {
    let baseline_facts = paging_ready();
    let baseline = resolve(
        settings(false, None),
        &baseline_facts,
        ResolvedOutputFormat::Human,
    );
    for &(in_tty, err_tty, err_columns) in
        &triples(&[false, true], &[false, true], &[None, Some(80)])
    {
        let fact_input = FactInput {
            in_tty,
            err_tty,
            err_columns,
            ..paging_ready()
        };
        let policy = resolve(
            settings(false, None),
            &fact_input,
            ResolvedOutputFormat::Human,
        );
        assert_same_render_shape(&baseline, &policy);
    }
}

/// Asserts that the policy fields independent of progress match `baseline`.
fn assert_same_render_shape(baseline: &Policy, policy: &Policy) {
    assert_eq!(policy.styled, baseline.styled, "styling is independent");
    assert_eq!(policy.unicode, baseline.unicode, "glyphs are independent");
    assert_eq!(policy.width, baseline.width, "width is independent");
    assert_ne!(baseline.width, Width::Unbounded, "baseline is bounded");
}
