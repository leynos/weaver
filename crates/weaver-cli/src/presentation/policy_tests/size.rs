//! Width resolution tests for `INV-SIZE`.

use weaver_config::{ColorChoice, OutputColumns, PresentationConfig, PresentationOverrides};

use super::{FactInput, neutral_facts, oracle_width, pairs, settings};
use crate::{
    ResolvedOutputFormat,
    presentation::policy::{ColorMode, RenderSettings, Width, resolve},
};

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
                    ..neutral_facts()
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

#[test]
fn overrides_win_over_the_loaded_configuration() {
    let config = PresentationConfig {
        plain: false,
        no_pager: false,
        width: Some(OutputColumns::new(80).expect("80 is in range")),
        color: ColorChoice::Never,
    };
    let overrides = PresentationOverrides {
        plain: Some(true),
        no_pager: Some(true),
        width: Some(OutputColumns::new(24).expect("24 is in range")),
        color: Some(ColorChoice::Always),
    };
    let resolved = RenderSettings::new(&config, overrides);
    assert!(resolved.is_plain());
    assert!(resolved.is_no_pager());
    assert_eq!(resolved.width().map(OutputColumns::get), Some(24));
    assert_eq!(resolved.color(), ColorMode::Forced);
    let policy = resolve(
        resolved,
        &FactInput {
            out_tty: true,
            out_columns: Some(100),
            out_rows: Some(30),
            dumb: false,
            utf8: true,
            err_tty: true,
            err_columns: Some(100),
            pager_present: true,
            ..neutral_facts()
        },
        ResolvedOutputFormat::Human,
    );
    assert!(policy.plain);
    assert!(!policy.unicode);
    assert!(!policy.styled, "plain removes styling even when forced");
    assert!(!policy.may_page, "plain and --no-pager remove paging");
    assert_eq!(policy.width, Width::Bounded(24));
}

#[test]
fn every_column_value_agrees_with_the_size_oracle() {
    for columns in 0u16..=u16::MAX {
        for &(plain, explicit) in &pairs(&[false, true], &[None, Some(20), Some(80), Some(65_535)])
        {
            for &out_tty in &[false, true] {
                let fact_input = sized_facts(out_tty, Some(columns), None);
                let resolved = resolve(
                    settings(plain, explicit),
                    &fact_input,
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

#[test]
fn env_columns_is_used_only_when_the_terminal_size_is_absent() {
    for columns in 0u16..=u16::MAX {
        for &env_columns in &[None, Some(0), Some(100)] {
            let fact_input = sized_facts(true, Some(columns), env_columns);
            let resolved = resolve(
                settings(false, None),
                &fact_input,
                ResolvedOutputFormat::Human,
            );
            let expected = oracle_width(None, false, fact_input);
            assert_eq!(resolved.width.columns(), expected);
        }
    }
}

/// Builds neutral facts with the given width inputs.
const fn sized_facts(
    out_tty: bool,
    out_columns: Option<u16>,
    env_columns: Option<u16>,
) -> FactInput {
    FactInput {
        in_tty: false,
        out_tty,
        out_columns,
        out_rows: None,
        env_columns,
        dumb: false,
        utf8: true,
        no_color: false,
        err_tty: false,
        err_columns: None,
        pager_present: false,
    }
}
