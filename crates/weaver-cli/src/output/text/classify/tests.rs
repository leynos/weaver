//! Exhaustive checks that classification matches Unicode 15.0 categories.
//!
//! The oracle is the checked-in range table below, transcribed from Python's
//! `unicodedata` 15.0.0 rather than read from the production matcher. Each
//! test enumerates every Unicode scalar, so a production range that drifts,
//! or a newly reached category, fails here instead of silently admitting a
//! control.

use rstest::rstest;

use super::*;

/// Every `Cc` scalar in Unicode 15.0, as inclusive ranges.
const CC_RANGES: &[(u32, u32)] = &[(0x0000, 0x001f), (0x007f, 0x009f)];

/// Every `Cf` scalar in Unicode 15.0, as inclusive ranges.
const CF_RANGES: &[(u32, u32)] = &[
    (0x00ad, 0x00ad),
    (0x0600, 0x0605),
    (0x061c, 0x061c),
    (0x06dd, 0x06dd),
    (0x070f, 0x070f),
    (0x0890, 0x0891),
    (0x08e2, 0x08e2),
    (0x180e, 0x180e),
    (0x200b, 0x200f),
    (0x202a, 0x202e),
    (0x2060, 0x2064),
    (0x2066, 0x206f),
    (0xfeff, 0xfeff),
    (0xfff9, 0xfffb),
    (0x110bd, 0x110bd),
    (0x110cd, 0x110cd),
    (0x13430, 0x1343f),
    (0x1bca0, 0x1bca3),
    (0x1d173, 0x1d17a),
    (0xe0001, 0xe0001),
    (0xe0020, 0xe007f),
];

/// The `Cf` scalars retained because a script needs them.
const KEPT_CF: &[u32] = &[
    0x200c, 0x200d, 0x0600, 0x0601, 0x0602, 0x0603, 0x0604, 0x0605, 0x06dd, 0x070f, 0x0890, 0x0891,
    0x08e2, 0x110bd, 0x110cd,
];

/// Reports whether `scalar` falls inside any range.
fn in_ranges(scalar: u32, ranges: &[(u32, u32)]) -> bool {
    ranges
        .iter()
        .any(|(start, end)| (*start..=*end).contains(&scalar))
}

/// Counts the scalars inside `ranges`.
fn count(ranges: &[(u32, u32)]) -> usize {
    ranges
        .iter()
        .map(|(start, end)| usize::try_from(end - start + 1).unwrap_or(0))
        .sum()
}

/// Expected classification at a fresh zero-width run from the oracle tables.
fn oracle_neutralizes(character: char) -> bool {
    let scalar = u32::from(character);
    let is_control = in_ranges(scalar, CC_RANGES);
    let is_format = in_ranges(scalar, CF_RANGES) && !KEPT_CF.contains(&scalar);
    let is_separator = matches!(scalar, 0x2028 | 0x2029);
    let is_over_wide = measure_char(character) > 2;
    is_control || is_format || is_separator || is_over_wide
}

/// Returns the first scalar where `matcher` disagrees with the oracle, as
/// `(scalar, expected, actual)`.
fn first_disagreement(matcher: impl Fn(char, usize) -> bool) -> Option<(char, bool, bool)> {
    every_scalar().find_map(|character| {
        let expected = oracle_neutralizes(character);
        let actual = matcher(character, 0);
        (actual != expected).then_some((character, expected, actual))
    })
}

/// Iterates every Unicode scalar value.
fn every_scalar() -> impl Iterator<Item = char> { (0u32..=0x10_ffff).filter_map(char::from_u32) }

#[test]
fn oracle_counts_match_unicode_15() {
    assert_eq!(count(CC_RANGES), 65, "Cc scalar count");
    assert_eq!(count(CF_RANGES), 170, "Cf scalar count");
    assert_eq!(KEPT_CF.len(), 15, "kept Cf scalar count");
    assert_eq!(count(CF_RANGES) - KEPT_CF.len(), 155, "neutralized Cf");
}

/// Every `Cc` scalar is neutralized whatever the surrounding zero-width run.
#[test]
fn every_control_is_neutralized() {
    let mut checked = 0usize;
    for character in every_scalar() {
        if in_ranges(u32::from(character), CC_RANGES) {
            assert!(
                must_neutralize(character, 0),
                "U+{:04X} is Cc and must be neutralized",
                u32::from(character)
            );
            checked += 1;
        }
    }
    assert_eq!(checked, 65, "every Cc scalar was examined");
}

/// Every `Cf` scalar except the retained fifteen is neutralized.
#[test]
fn every_unretained_format_is_neutralized() {
    let mut checked = 0usize;
    for character in every_scalar() {
        let scalar = u32::from(character);
        if in_ranges(scalar, CF_RANGES) && !KEPT_CF.contains(&scalar) {
            assert!(
                must_neutralize(character, 0),
                "U+{scalar:04X} is Cf and must be neutralized"
            );
            checked += 1;
        }
    }
    assert_eq!(checked, 155, "every neutralized Cf scalar was examined");
}

/// The retained format scalars are kept as text.
#[test]
fn retained_format_scalars_are_kept() {
    for scalar in KEPT_CF {
        let character = char::from_u32(*scalar).expect("kept Cf scalar is a valid char");
        assert!(
            !must_neutralize(character, 0),
            "U+{scalar:04X} must be kept"
        );
    }
}

/// No scalar outside `Cc` and the neutralized `Cf` set is neutralized, except
/// the separators, the over-wide scalars, and the over-long zero-width run.
#[test]
fn nothing_else_is_neutralized_at_a_fresh_run() {
    for character in every_scalar() {
        let expected = oracle_neutralizes(character);
        assert_eq!(
            must_neutralize(character, 0),
            expected,
            "U+{:04X} classification",
            u32::from(character)
        );
    }
}

/// The zero-width run limit counts kept scalars and resets on any visible one.
#[test]
fn zero_width_run_limit_is_five() {
    let combining = '\u{0301}';
    assert_eq!(measure_char(combining), 0, "U+0301 is zero width");
    for run in 0..MAX_ZERO_WIDTH_RUN {
        assert!(
            !must_neutralize(combining, run),
            "a run of {run} keeps one more"
        );
    }
    assert!(
        must_neutralize(combining, MAX_ZERO_WIDTH_RUN),
        "the fifth zero-width scalar in a run is neutralized"
    );
}

/// Widths the crate reports for the boundary scalars, measured once rather
/// than assumed.
#[rstest]
#[case::two_cell_emoji('\u{1F600}', 2, false)]
#[case::three_cell_burmese('\u{17D8}', 3, true)]
#[case::one_cell_math('\u{2E3B}', 1, false)]
#[case::latin('a', 1, false)]
#[case::combining('\u{301}', 0, false)]
fn width_boundary(#[case] character: char, #[case] expected_width: usize, #[case] neutral: bool) {
    assert_eq!(measure_char(character), expected_width, "measured width");
    assert_eq!(must_neutralize(character, 0), neutral, "neutralization");
}

/// The widest scalar in Unicode 15.0 is U+17D8 at three cells, which is
/// exactly the class the width rule exists to remove.
#[test]
fn the_only_over_wide_scalar_is_the_burmese_abbreviation() {
    let over_wide: Vec<char> = every_scalar()
        .filter(|character| measure_char(*character) > 2)
        .collect();
    assert_eq!(over_wide, vec!['\u{17D8}'], "only U+17D8 exceeds two cells");
    assert!(must_neutralize('\u{17D8}', 0));
}

/// A negative control: a matcher that omits the bidirectional override is
/// rejected by this suite's oracle checker.
#[test]
fn an_incomplete_matcher_is_rejected() {
    let matcher = |character: char, zero_run: usize| {
        // Deliberately forget the U+202E override that `is_format` covers.
        if character == '\u{202E}' {
            return false;
        }
        must_neutralize(character, zero_run)
    };
    assert_eq!(
        first_disagreement(matcher),
        Some(('\u{202E}', true, false)),
        "the oracle must reject a matcher omitting the bidi override"
    );
    assert_eq!(
        first_disagreement(must_neutralize),
        None,
        "the production matcher must pass the oracle"
    );
}

/// A tab is a control scalar, so classification rejects it.
///
/// The builder expands a tab into spaces before classification runs, and this
/// test pins the reason: without that expansion the tab would be neutralized
/// as U+0009 rather than rendered as indentation.
#[test]
fn tab_is_classified_unsafe() {
    assert!(
        must_neutralize('\t', 0),
        "a tab is a control scalar and must be expanded before classification"
    );
}
