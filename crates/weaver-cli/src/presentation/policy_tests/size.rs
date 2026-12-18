//! Width resolution tests for `INV-SIZE`.

use super::{FactInput, oracle_width, pairs, settings};
use crate::{ResolvedOutputFormat, presentation::policy::resolve};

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
        out_tty,
        out_columns,
        env_columns,
        dumb: false,
        utf8: true,
        no_color: false,
        err_tty: false,
        err_columns: None,
    }
}
