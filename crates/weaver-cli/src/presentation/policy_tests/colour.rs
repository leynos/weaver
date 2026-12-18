//! Colour resolution tests for every layer and terminal state (D4).

use std::collections::HashSet;

use weaver_config::ColorChoice;

use super::{FactInput, color_settings, oracle_styled, pairs, triples};
use crate::{
    ResolvedOutputFormat,
    presentation::policy::{ColorMode, resolve},
};

#[test]
fn colour_truth_table_matches_d4_for_every_layer_and_terminal_state() {
    let layers = [
        (ColorChoice::Auto, None),
        (ColorChoice::Auto, Some(ColorChoice::Auto)),
        (ColorChoice::Auto, Some(ColorChoice::Always)),
        (ColorChoice::Auto, Some(ColorChoice::Never)),
        (ColorChoice::Always, None),
        (ColorChoice::Always, Some(ColorChoice::Always)),
        (ColorChoice::Always, Some(ColorChoice::Never)),
        (ColorChoice::Never, None),
        (ColorChoice::Never, Some(ColorChoice::Auto)),
        (ColorChoice::Never, Some(ColorChoice::Always)),
    ];
    let plain_layers = pairs(&[false, true], &layers);
    let terminal_states = triples(&[false, true], &[false, true], &[false, true]);
    let mut seen = HashSet::new();
    for &(plain, (config_color, override_color)) in &plain_layers {
        for &(out_tty, dumb, no_color) in &terminal_states {
            let settings = color_settings(plain, config_color, override_color);
            let fact_input = FactInput {
                out_tty,
                out_columns: Some(100),
                env_columns: None,
                dumb,
                utf8: true,
                no_color,
                err_tty: false,
                err_columns: None,
            };
            let policy = resolve(settings, &fact_input, ResolvedOutputFormat::Human);
            let expected = oracle_styled(plain, config_color, override_color, fact_input);
            assert_eq!(
                policy.styled, expected,
                "plain={plain} config={config_color:?} override={override_color:?} \
                 out_tty={out_tty} dumb={dumb} no_color={no_color}"
            );
            assert_eq!(
                settings.color(),
                expected_color_mode(config_color, override_color),
                "colour mode"
            );
            seen.insert(policy.styled);
        }
    }
    assert!(
        seen.contains(&true) && seen.contains(&false),
        "both styling outcomes must occur"
    );
}

/// Oracle for the layered colour mode before terminal facts apply.
const fn expected_color_mode(
    config_color: ColorChoice,
    override_color: Option<ColorChoice>,
) -> ColorMode {
    match override_color {
        Some(ColorChoice::Always) => ColorMode::Forced,
        Some(ColorChoice::Never) => ColorMode::Never,
        None if matches!(config_color, ColorChoice::Never) => ColorMode::Never,
        Some(ColorChoice::Auto) | None => ColorMode::Auto,
    }
}

#[test]
fn lower_layer_always_behaves_as_auto_on_a_piped_standard_output() {
    let settings = color_settings(false, ColorChoice::Always, None);
    assert_eq!(settings.color(), ColorMode::Auto);
    let policy = resolve(
        settings,
        &FactInput {
            out_tty: false,
            out_columns: None,
            env_columns: None,
            dumb: false,
            utf8: true,
            no_color: false,
            err_tty: false,
            err_columns: None,
        },
        ResolvedOutputFormat::Human,
    );
    assert!(!policy.styled, "a lower-layer always must not force colour");

    let forced = resolve(
        color_settings(false, ColorChoice::Auto, Some(ColorChoice::Always)),
        &FactInput {
            out_tty: false,
            out_columns: None,
            env_columns: None,
            dumb: true,
            utf8: false,
            no_color: false,
            err_tty: false,
            err_columns: None,
        },
        ResolvedOutputFormat::Human,
    );
    assert!(
        forced.styled,
        "a command-line always forces colour over a pipe and dumb TERM"
    );
}
