//! Insta snapshots of the definitions layouts across widths and glyph sets.
//!
//! Snapshots pin the whole rendered text, including wrapping boundaries,
//! paddings, and glyph choices, so a change in any one column is reviewed as a
//! deliberate diff rather than slipping through targeted assertions.

use super::tests::{plan_definitions, plan_sources, policy, render_with};

/// Asserts a named layout snapshot.
fn assert_layout(suffix: &str, output: &str) {
    insta::with_settings!({ snapshot_suffix => suffix }, {
        insta::assert_snapshot!("layout", output);
    });
}

#[test]
fn decorated_layouts_snapshot_at_each_width_and_glyph_set() {
    for width in [20u16, 24, 60, 100] {
        for (glyphs, unicode) in [("ascii", false), ("unicode", true)] {
            let output = render_with(
                &plan_definitions(),
                policy(false, unicode, Some(width)),
                &plan_sources(),
            );
            assert_layout(&format!("{glyphs}_{width}"), &output);
        }
    }
}

#[test]
fn plain_layout_snapshots_once() {
    let output = render_with(
        &plan_definitions(),
        policy(true, false, None),
        &plan_sources(),
    );
    assert_layout("plain", &output);
}
