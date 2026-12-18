//! Property tests and non-vacuity checks for the definitions renderer.
//!
//! The properties here are the ExecPlan invariants `INV-SAFE`, `INV-ERASE`,
//! `INV-WIDTH`, `INV-CONSERVE`, `INV-CONTEXT`, `INV-SELECT`, and `INV-CARET`.
//! Inputs are generated without `prop_assume!` so every case is rendered; the
//! checkers in [`checkers`] recompute their verdicts independently, and the
//! witness tests in [`witness`] prove each hostile class is exercised and that
//! faulty doubles are rejected.

mod checkers;
pub(super) mod fixtures;
mod strategies;
mod witness;

use proptest::prelude::*;

use self::{
    checkers::{
        check_caret_line,
        check_conserve,
        check_context,
        check_erase,
        check_safe,
        check_select,
        check_width,
        expected_caret_cell,
        strip_sgr,
    },
    fixtures::{SingleCase, decorated, render_materialised, render_one},
    strategies::{
        CasePolicy,
        caret_policy,
        caret_strategy,
        case_strategy,
        expected_plain_context,
        materialise,
    },
};
use super::{RenderRequest, render};
use crate::output::text::{neutralize, window};

/// Converts a checker verdict into a proptest failure.
fn ensure(verdict: Result<(), String>) -> Result<(), TestCaseError> {
    verdict.map_err(TestCaseError::fail)
}

/// Returns `policy` with styling off, for structural checks on visible text.
const fn case_visible(policy: CasePolicy) -> CasePolicy {
    CasePolicy {
        styled: false,
        ..policy
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, ..ProptestConfig::default() })]

    /// Output is safe, erase-invariant, and bounded under both glyph sets.
    #[test]
    fn rendered_output_is_safe_erase_invariant_and_bounded(
        (policy, case) in case_strategy(),
    ) {
        let materialised = materialise(policy, case);
        for unicode in [policy.unicode, !policy.unicode] {
            let effective = CasePolicy { unicode, ..policy };
            let styled = render_materialised(&materialised, effective);
            let unstyled = render_materialised(
                &materialised,
                CasePolicy { styled: false, ..effective },
            );
            ensure(check_safe(&styled, effective.styled))?;
            ensure(check_safe(&unstyled, false))?;
            ensure(check_erase(&styled, &unstyled))?;
            ensure(check_width(&styled, effective.width))?;
        }
    }

    /// The table is selected exactly when it fits, and values are conserved.
    #[test]
    fn table_selection_and_conserved_values_hold(
        (policy, case) in case_strategy(),
    ) {
        let materialised = materialise(policy, case);
        let output = render_materialised(&materialised, case_visible(policy));
        ensure(check_select(&output, &materialised.expected))?;
        ensure(check_conserve(&output, &materialised.expected))?;
    }

    /// Plain mode prints each definition's unclipped context window.
    #[test]
    fn plain_mode_prints_the_unclipped_context(
        (policy, case) in case_strategy(),
    ) {
        let materialised = materialise(policy, case);
        let plain_policy = CasePolicy { plain: true, width: None, ..policy };
        let output = render_materialised(&materialised, plain_policy);
        let (blocks, notes) = expected_plain_context(&materialised);
        ensure(check_context(&strip_sgr(&output), &blocks, notes))?;
        ensure(check_safe(&output, false))?;
    }

    /// The caret sits in the target unit's cell and stays in the visible window.
    #[test]
    fn caret_sits_in_the_target_cell(case in caret_strategy()) {
        let policy = caret_policy(&case);
        let source = format!("{}\n", case.line);
        let single = SingleCase::new("/work/caret.rs", Some(&source), 1, case.column);
        let output = render_one(single, policy);
        ensure(check_safe(&output, false))?;
        ensure(check_width(&output, case.width))?;

        let safe = neutralize(&case.line);
        let cell = expected_caret_cell(&safe, case.column);
        let widths: Vec<usize> = safe.pieces().iter().map(|piece| piece.width()).collect();
        let target = usize::try_from(case.column.saturating_sub(1)).unwrap_or(usize::MAX);
        let mut focus = widths.len();
        for (index, piece) in safe.pieces().iter().enumerate() {
            let units = piece.units();
            if units.start <= target && target < units.end {
                focus = index;
                break;
            }
        }
        let gutter = 4usize;
        let available = case.width.map(|width| width.saturating_sub(gutter));
        let expected_render_cell = match available {
            Some(avail)
                if !(cell.saturating_add(1) <= avail && safe.width() <= avail) =>
            {
                let range = window(&widths, focus, avail.saturating_sub(2));
                let left = usize::from(range.start > 0);
                let before: usize = widths
                    .get(range.start..focus)
                    .map_or(0, |slice| slice.iter().sum());
                left + before
            }
            _ => cell,
        };
        let caret_line = output
            .lines()
            .find(|line| line.contains('^'))
            .expect("caret line");
        ensure(check_caret_line(caret_line, gutter, expected_render_cell))?;
        if let Some(avail) = available {
            prop_assert!(expected_render_cell < avail);
        }
    }
}

#[test]
fn empty_payload_reports_none_found() {
    let localizer =
        crate::localizer::try_build_localizer().expect("the embedded catalogue must parse");
    let output = render(
        &[],
        &RenderRequest {
            policy: decorated(None, true),
            localizer: &localizer,
            sources: &fixtures::empty_sources(),
        },
    );
    assert_eq!(output, "No definitions found.\n");
}
