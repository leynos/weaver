//! Independent checkers for the definitions renderer invariants.
//!
//! Each checker re-derives its verdict from the rendered text alone, using
//! only public text operations and `unicode-width`, so a renderer bug cannot
//! also fool its own oracle. Every checker returns `Err(reason)` describing the
//! first violated clause, and is exercised against a faulty double in the
//! non-vacuity tests.
//!
//! Each checker re-derives its verdict from the rendered text alone, using
//! only public text operations and `unicode-width`, so a renderer bug cannot
//! also fool its own oracle. Every checker returns `Err(reason)` describing the
//! first violated clause, and is exercised against a faulty double in the
//! non-vacuity tests.

/// The independent expectations of one generated case.
#[derive(Debug)]
pub(super) struct Expected {
    /// Whether plain output was selected.
    pub(super) plain: bool,
    /// The column bound, or `None` for unbounded output.
    pub(super) width: Option<usize>,
    /// The neutralized display text and location of each definition.
    pub(super) entries: Vec<ExpectedEntry>,
}

/// Independent expectation for one definition.
#[derive(Debug)]
pub(super) struct ExpectedEntry {
    /// Neutralized path or unresolved URI text, as it must appear.
    pub(super) display: String,
    /// The line number.
    pub(super) line: u32,
    /// The column number.
    pub(super) column: u32,
}

/// The SGR sequences Table 4 permits in styled output.
pub(super) const TABLE_4_SEQUENCES: [&str; 5] = [
    "\u{1b}[1m",
    "\u{1b}[1;36m",
    "\u{1b}[1;32m",
    "\u{1b}[33m",
    "\u{1b}[0m",
];

/// What one invariant check saw, for tests and diagnostics.
pub(super) type Verdict = Result<(), String>;

mod caret;
mod conserve;
mod context;
mod safety;
mod select;

pub(super) use self::{
    caret::{check_caret_line, expected_caret_cell},
    conserve::check_conserve,
    context::{ContextBlock, check_context},
    safety::{check_erase, check_safe, check_width, display_width, strip_sgr},
    select::check_select,
};
