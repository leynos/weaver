//! Exhaustive and sampled checks for the wrap and window kernels.
//!
//! The bounded enumeration covers every width sequence to length eight over
//! `{0, 1, 2}` and every limit from 3 to 12 for both kernels. Beyond that
//! bound the claim is sampled with `proptest`, not proved; the plan records
//! that limit.

use proptest::prelude::*;
use rstest::rstest;

use super::*;

/// Every width sequence of length at most `max_len` over `{0, 1, 2}`.
fn width_sequences(max_len: usize) -> impl Iterator<Item = Vec<usize>> {
    (0..=max_len).flat_map(sequences_of_length)
}

/// Every width sequence of exactly `len` over `{0, 1, 2}`.
fn sequences_of_length(len: usize) -> Vec<Vec<usize>> {
    let mut sequences = vec![Vec::new()];
    for _ in 0..len {
        sequences = sequences
            .into_iter()
            .flat_map(|prefix: Vec<usize>| {
                [0, 1, 2].into_iter().map(move |width| {
                    let mut next = prefix.clone();
                    next.push(width);
                    next
                })
            })
            .collect();
    }
    sequences
}

/// Sums the widths in `range`.
fn sum(widths: &[usize], range: &Range<usize>) -> usize {
    widths
        .get(range.clone())
        .map_or(0, |slice| slice.iter().sum())
}

/// One `wrap` input paired with the ranges under inspection.
struct WrapContract<'a> {
    /// Piece widths of the input.
    widths: &'a [usize],
    /// Ranges returned or proposed for the input.
    ranges: &'a [Range<usize>],
}

/// Reports a missing or non-contiguous coverage of the contract's input.
fn coverage_error(contract: &WrapContract<'_>) -> Option<String> {
    let WrapContract { widths, ranges } = *contract;
    let starts_at_zero = ranges.first().is_some_and(|range| range.start == 0);
    let ends_at_len = ranges.last().is_some_and(|range| range.end == widths.len());
    if !starts_at_zero || !ends_at_len {
        return Some(format!("ranges do not cover the input: {ranges:?}"));
    }
    let is_contiguous = ranges.windows(2).all(|pair| {
        matches!(
            (pair.first(), pair.get(1)),
            (Some(left), Some(right)) if left.end == right.start
        )
    });
    if is_contiguous {
        None
    } else {
        Some(format!("ranges are not contiguous: {ranges:?}"))
    }
}

/// Reports whether a multi-piece range exceeds its limit.
fn exceeds_limit(total: usize, range: &Range<usize>, limit: usize) -> bool {
    if total <= limit {
        return false;
    }
    range.len() != 1
}

/// Reports whether the piece after `range` would still fit within `limit`.
fn has_fitting_successor(
    widths: &[usize],
    range: &Range<usize>,
    total: usize,
    limit: usize,
) -> bool {
    let Some(next) = widths.get(range.end).copied() else {
        return false;
    };
    if next == 0 {
        return false;
    }
    total.saturating_add(next) <= limit
}

/// Reports whether a non-first range starts on a detached zero-width piece.
fn begins_with_zero(widths: &[usize], index: usize, range: &Range<usize>) -> bool {
    if index == 0 {
        return false;
    }
    widths.get(range.start).copied() == Some(0)
}

/// Reports the first contract violation in one `wrap` range.
fn range_error(
    contract: &WrapContract<'_>,
    index: usize,
    range: &Range<usize>,
    limit: usize,
) -> Option<String> {
    let WrapContract { widths, ranges } = *contract;
    if range.is_empty() {
        return Some(format!("range {index} is empty: {ranges:?}"));
    }
    let total = sum(widths, range);
    if exceeds_limit(total, range, limit) {
        return Some(format!(
            "only a single piece may exceed its limit: {ranges:?}"
        ));
    }
    if has_fitting_successor(widths, range, total, limit) {
        return Some(format!("range {index} is not greedy-maximal: {ranges:?}"));
    }
    if begins_with_zero(widths, index, range) {
        return Some(format!(
            "range {index} begins with a zero width: {ranges:?}"
        ));
    }
    None
}

/// Reports the first `wrap` contract violation for `ranges`, if any.
fn wrap_contract_error(
    widths: &[usize],
    first: usize,
    rest: usize,
    ranges: &[Range<usize>],
) -> Option<String> {
    if widths.is_empty() {
        return if ranges.is_empty() {
            None
        } else {
            Some("empty input yields no range".to_owned())
        };
    }
    let contract = WrapContract { widths, ranges };
    if let Some(reason) = coverage_error(&contract) {
        return Some(reason);
    }
    ranges.iter().enumerate().find_map(|(index, range)| {
        let limit = if index == 0 { first } else { rest };
        range_error(&contract, index, range, limit)
    })
}

/// Asserts the stated `wrap` contract for one input.
fn assert_wrap_contract(widths: &[usize], first: usize, rest: usize) {
    let ranges = wrap(widths, first, rest);
    if let Some(reason) = wrap_contract_error(widths, first, rest, &ranges) {
        panic!("{reason}");
    }
}

#[test]
fn the_contract_holds_across_the_bounded_domain() {
    for widths in width_sequences(8) {
        for first in 3..=12 {
            for rest in 3..=12 {
                assert_wrap_contract(&widths, first, rest);
            }
        }
    }
}

#[rstest]
#[case::empty(vec![], 10, 10, vec![])]
#[case::whole(vec![1, 1, 1], 10, 10, vec![0..3])]
#[case::split(vec![2, 2, 2], 4, 4, vec![0..2, 2..3])]
#[case::first_tighter(vec![2, 2, 2], 2, 4, vec![0..1, 1..3])]
#[case::absorbs_trailing_zero(vec![1, 1, 0, 1], 2, 2, vec![0..3, 3..4])]
#[case::oversized_piece(vec![2, 5, 1], 4, 4, vec![0..1, 1..2, 2..3])]
fn wrap_cases(
    #[case] widths: Vec<usize>,
    #[case] first: usize,
    #[case] rest: usize,
    #[case] expected: Vec<Range<usize>>,
) {
    assert_eq!(wrap(&widths, first, rest), expected);
}

/// A negative control: an early split is rejected by the contract checker.
#[test]
fn an_early_split_fails_the_contract() {
    let widths = vec![1, 1, 1, 1];
    let faulty = vec![0..3, 3..4];
    let first = faulty.first().cloned().unwrap_or(0..0);
    assert_eq!(sum(&widths, &first), 3);
    assert!(
        wrap_contract_error(&widths, 4, 4, &faulty).is_some(),
        "an early split must fail the wrap contract"
    );
}

proptest! {
    /// The contract holds for long inputs too.
    #[test]
    fn the_contract_holds_beyond_the_bound(
        widths in prop::collection::vec(0usize..3, 0..2000),
        first in 3usize..40,
        rest in 3usize..40,
    ) {
        assert_wrap_contract(&widths, first, rest);
    }
}

/// Reports whether `range` places or omits the focus incorrectly.
fn focus_error(widths: &[usize], focus: usize, range: &Range<usize>) -> Option<String> {
    if range.start > focus {
        return Some(format!(
            "window {range:?} starts after focus {focus} for widths {widths:?}"
        ));
    }
    if focus > range.end || range.end > widths.len() {
        return Some(format!(
            "window {range:?} must contain focus {focus} and stay inside {widths:?}"
        ));
    }
    if focus < widths.len() && focus >= range.end {
        return Some(format!("focus {focus} must be visible in {range:?}"));
    }
    None
}

/// Reports whether `range` exceeds the limit or misuses a zero-width piece.
fn width_error(
    widths: &[usize],
    focus: usize,
    limit: usize,
    range: &Range<usize>,
) -> Option<String> {
    if sum(widths, &(range.start..focus)) >= limit {
        return Some(format!(
            "pieces before focus plus the caret must fit {limit}: {range:?}"
        ));
    }
    if sum(widths, range) > limit {
        return Some(format!("window must fit {limit}: {range:?}"));
    }
    if range.start > 0 && widths.get(range.start).copied() == Some(0) {
        return Some(format!(
            "window must not start on a zero-width piece: {range:?}"
        ));
    }
    None
}

/// Reports whether the whole input fits with the caret but `range` is shorter.
fn whole_input_error(
    widths: &[usize],
    focus: usize,
    limit: usize,
    range: &Range<usize>,
) -> Option<String> {
    let total_all: usize = widths.iter().sum();
    let before_all: usize = widths.get(..focus).map_or(0, |slice| slice.iter().sum());
    let fits_with_caret = total_all <= limit && before_all < limit;
    if fits_with_caret && *range != (0..widths.len()) {
        return Some(format!(
            "the whole input fits with the caret: {widths:?}, focus {focus}, limit {limit}"
        ));
    }
    None
}

/// Reports the first `window` contract violation for `range`, if any.
fn window_contract_error(
    widths: &[usize],
    focus: usize,
    limit: usize,
    range: &Range<usize>,
) -> Option<String> {
    if let Some(reason) = focus_error(widths, focus, range) {
        return Some(reason);
    }
    if let Some(reason) = width_error(widths, focus, limit, range) {
        return Some(reason);
    }
    if let Some(reason) = whole_input_error(widths, focus, limit, range) {
        return Some(reason);
    }
    wider_window_exists(widths, focus, limit, range).then(|| {
        format!(
            concat!(
                "a strict superset satisfies every clause for {:?}, focus {}, limit {}, ",
                "widths {:?}"
            ),
            range, focus, limit, widths
        )
    })
}

/// Reports whether a range wider than `range` still satisfies every clause.
fn wider_window_exists(widths: &[usize], focus: usize, limit: usize, range: &Range<usize>) -> bool {
    for start in 0..=range.start {
        for end in range.end..=widths.len() {
            if start == range.start && end == range.end {
                continue;
            }
            if candidate_satisfies_contract(widths, focus, limit, start..end) {
                return true;
            }
        }
    }
    false
}

/// Asserts the stated `window` contract for one input.
fn assert_window_contract(widths: &[usize], focus: usize, limit: usize) {
    let range = window(widths, focus, limit);
    if let Some(reason) = window_contract_error(widths, focus, limit, &range) {
        panic!("{reason}");
    }
}

/// Reports whether a candidate range satisfies every window clause except
/// maximality.
fn candidate_satisfies_contract(
    widths: &[usize],
    focus: usize,
    limit: usize,
    candidate: Range<usize>,
) -> bool {
    if candidate.start > 0 && widths.get(candidate.start).copied() == Some(0) {
        return false;
    }
    if focus < widths.len() && candidate.end <= focus {
        return false;
    }
    sum(widths, &(candidate.start..focus)) < limit && sum(widths, &candidate) <= limit
}

#[test]
fn the_window_contract_holds_across_the_bounded_domain() {
    for widths in width_sequences(8) {
        for focus in 0..=widths.len() {
            for limit in 3..=12 {
                assert_window_contract(&widths, focus, limit);
            }
        }
    }
}

#[rstest]
#[case::whole_when_it_fits(vec![1, 1, 1], 1, 5, 0..3)]
#[case::clips_left_to_keep_caret_cell(vec![1, 1, 1], 3, 3, 1..3)]
#[case::keeps_target_visible_at_start(vec![1, 1, 1, 1], 0, 3, 0..3)]
#[case::does_not_start_on_zero_width(vec![2, 0, 2], 2, 3, 2..3)]
#[case::includes_free_zero_width_pieces(vec![1, 0, 1], 0, 3, 0..3)]
fn window_cases(
    #[case] widths: Vec<usize>,
    #[case] focus: usize,
    #[case] limit: usize,
    #[case] expected: Range<usize>,
) {
    assert_eq!(window(&widths, focus, limit), expected);
}

/// A negative control: a window that starts on a detached combining mark is
/// rejected by the contract checker.
#[test]
fn a_detached_combining_mark_fails_the_contract() {
    let widths = vec![2, 0, 2];
    let faulty = 1..3;
    assert!(
        window_contract_error(&widths, 2, 3, &faulty).is_some(),
        "a window starting on a zero-width piece must fail the checker"
    );
    let valid = window(&widths, 2, 3);
    assert!(
        window_contract_error(&widths, 2, 3, &valid).is_none(),
        "the production window must satisfy the checker"
    );
}

proptest! {
    /// The window contract holds for long inputs too.
    #[test]
    fn the_window_contract_holds_beyond_the_bound(
        limit in 3usize..40,
        raw in prop::collection::vec(0usize..3, 0..2000),
        focus_index in any::<proptest::sample::Index>(),
    ) {
        let cap = limit - 1;
        let widths: Vec<usize> = raw.into_iter().map(|width| width.min(cap)).collect();
        let focus = focus_index.index(widths.len() + 1);
        assert_window_contract(&widths, focus, limit);
    }
}
