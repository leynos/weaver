//! Progress resolution tests for `INV-POLICY` and `INV-INDEPENDENT`.

use std::collections::HashSet;

use weaver_config::ColorChoice;

use super::{FactInput, color_settings, neutral_facts, pairs, settings, triples};
use crate::{
    ResolvedOutputFormat,
    presentation::policy::{ProgressMode, resolve},
};

/// Oracle for the progress clause of `INV-POLICY`.
///
/// Progress needs a terminal on standard error and is absent in machine mode.
/// Animation additionally needs a capable terminal, non-plain output, and a
/// known width; anything else is one static line.
pub(super) const fn oracle_progress(
    plain: bool,
    facts: FactInput,
    format: ResolvedOutputFormat,
) -> ProgressMode {
    if matches!(format, ResolvedOutputFormat::Json) || !facts.err_tty {
        return ProgressMode::None;
    }
    if oracle_can_animate(plain, &facts) {
        ProgressMode::Animated
    } else {
        ProgressMode::Static
    }
}

/// Reports whether the oracle expects an animated progress line.
const fn oracle_can_animate(plain: bool, facts: &FactInput) -> bool {
    !plain && !facts.dumb && facts.err_columns.is_some()
}

/// Builds facts with the given stderr state and otherwise neutral values.
const fn facts(err_tty: bool, err_columns: Option<u16>, dumb: bool) -> FactInput {
    FactInput {
        in_tty: false,
        out_tty: false,
        out_columns: None,
        out_rows: None,
        env_columns: None,
        dumb,
        utf8: false,
        no_color: false,
        err_tty,
        err_columns,
        pager_present: false,
    }
}

#[test]
fn progress_truth_table_matches_inv_policy() {
    let plain_states = pairs(
        &[false, true],
        &[ResolvedOutputFormat::Human, ResolvedOutputFormat::Json],
    );
    let terminal_states = triples(&[false, true], &[None, Some(80)], &[false, true]);
    let mut seen = HashSet::new();
    for &(plain, format) in &plain_states {
        for &(err_tty, err_columns, dumb) in &terminal_states {
            let fact_input = facts(err_tty, err_columns, dumb);
            let resolved = resolve(settings(plain, None), &fact_input, format);
            let expected = oracle_progress(plain, fact_input, format);
            assert_eq!(
                resolved.progress, expected,
                "plain={plain} err_tty={err_tty} err_columns={err_columns:?} dumb={dumb} \
                 format={format:?}"
            );
            seen.insert(resolved.progress);
        }
    }
    for mode in [
        ProgressMode::None,
        ProgressMode::Static,
        ProgressMode::Animated,
    ] {
        assert!(seen.contains(&mode), "{mode:?} must occur at least once");
    }
}

#[test]
fn progress_ignores_colour_and_standard_output_facts() {
    let layers = [
        (ColorChoice::Auto, None),
        (ColorChoice::Always, None),
        (ColorChoice::Auto, Some(ColorChoice::Always)),
        (ColorChoice::Never, None),
    ];
    let colour_states = pairs(&[false, true], &[false, true]);
    for &(config_color, override_color) in &layers {
        let render_settings = color_settings(false, config_color, override_color);
        for &(out_tty, no_color) in &colour_states {
            let fact_input = FactInput {
                out_tty,
                out_columns: out_tty.then_some(100),
                dumb: false,
                utf8: true,
                no_color,
                err_tty: true,
                err_columns: Some(80),
                ..neutral_facts()
            };
            let resolved = resolve(render_settings, &fact_input, ResolvedOutputFormat::Human);
            assert_eq!(
                resolved.progress,
                ProgressMode::Animated,
                "progress must not depend on colour or stdout facts"
            );
        }
    }
}
