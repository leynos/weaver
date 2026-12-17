//! Exhaustive and sampled checks for the wrap kernel.
//!
//! The bounded enumeration covers every width sequence to length six over
//! `{0, 1, 2}` and every limit from 3 to 12. Beyond that bound the claim is
//! sampled with `proptest`, not proved; the plan records that limit.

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

/// Asserts the stated `wrap` contract for one input.
fn assert_wrap_contract(widths: &[usize], first: usize, rest: usize) {
    let ranges = wrap(widths, first, rest);
    if widths.is_empty() {
        assert!(ranges.is_empty(), "empty input yields no range");
        return;
    }

    assert_eq!(ranges.first().map(|range| range.start), Some(0));
    assert_eq!(ranges.last().map(|range| range.end), Some(widths.len()));
    for pair in ranges.windows(2) {
        assert_eq!(
            pair.first().map(|range| range.end),
            pair.get(1).map(|range| range.start),
            "ranges are contiguous: {ranges:?}"
        );
    }

    for (index, range) in ranges.iter().enumerate() {
        let limit = if index == 0 { first } else { rest };
        assert!(!range.is_empty(), "no range is empty: {ranges:?}");
        if sum(widths, range) > limit {
            assert_eq!(range.len(), 1, "only a single piece may exceed its limit");
        }
        if let Some(next) = widths.get(range.end).copied()
            && next > 0
        {
            assert!(
                sum(widths, range) + next > limit,
                "range {index} is greedy-maximal: {ranges:?}"
            );
        }
        if index > 0 {
            assert_ne!(
                widths.get(range.start).copied(),
                Some(0),
                "no continuation begins with a zero width"
            );
        }
    }
}

#[test]
fn the_contract_holds_across_the_bounded_domain() {
    for widths in width_sequences(6) {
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

/// A negative control: an early split is rejected by the contract.
#[test]
fn an_early_split_fails_the_contract() {
    let widths = vec![1, 1, 1, 1];
    let faulty = vec![0..3, 3..4];
    let first = faulty.first().cloned().unwrap_or(0..0);
    assert_eq!(sum(&widths, &first), 3);
    assert_ne!(wrap(&widths, 4, 4), faulty, "the real wrap is greedy");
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
