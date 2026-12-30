//! Bounded window selection around a focus piece.
//!
//! The window keeps the focus visible within a cell limit, expanding left and
//! right in piece order and absorbing zero-width pieces as it goes.

use std::{iter::Peekable, ops::Range};

use super::widths::{Backward, Forward};
use crate::output::text::safe::SafeText;

/// Mutable state of the bounded window around a focus piece.
struct Window {
    /// First included piece index.
    start: usize,
    /// Exclusive end piece index.
    end: usize,
    /// Total display width currently included.
    total: usize,
    /// Display width included to the left of the focus.
    before: usize,
}

impl Window {
    /// Builds the initial window containing the focus piece when it exists.
    fn around_focus(text: &SafeText, focus_index: usize, len: usize) -> Self {
        if focus_index < len {
            let width = Forward::new(text, focus_index).next().unwrap_or(0);
            Self {
                start: focus_index,
                end: focus_index.saturating_add(1),
                total: width,
                before: 0,
            }
        } else {
            Self {
                start: focus_index,
                end: focus_index,
                total: 0,
                before: 0,
            }
        }
    }

    /// Expands left while the next pieces fit the limit.
    fn expand_left(&mut self, text: &SafeText, limit: usize) {
        let left = LeftPieces::new(text, self.start);
        left.expand(self, limit);
    }

    /// Expands right while the next pieces fit the limit.
    fn expand_right(&mut self, text: &SafeText, limit: usize) {
        let mut right = Forward::new(text, self.end).peekable();
        while let Some(&next_width) = right.peek() {
            if next_width != 0 && self.total.saturating_add(next_width) > limit {
                break;
            }
            if right.next().is_none() {
                break;
            }
            self.total = self.total.saturating_add(next_width);
            self.end = self.end.saturating_add(1);
        }
    }

    /// Reports whether a left piece of width `cost` fits the limit.
    const fn fits_left(&self, cost: usize, limit: usize) -> bool {
        self.before.saturating_add(cost).saturating_add(1) <= limit
            && self.total.saturating_add(cost) <= limit
    }

    /// Reports whether the window may extend all the way to piece zero.
    const fn can_reach_start(&self, limit: usize) -> bool {
        self.before.saturating_add(1) <= limit && self.total <= limit
    }

    /// Extends the window to piece zero when the remaining left pieces fit.
    const fn close_left(&mut self, limit: usize) {
        if self.can_reach_start(limit) {
            self.start = 0;
        }
    }

    /// Records one accepted piece and any absorbed zero-width pieces.
    const fn extend_left(&mut self, zeros: usize, cost: usize) {
        self.start = self.start.saturating_sub(zeros).saturating_sub(1);
        self.before = self.before.saturating_add(cost);
        self.total = self.total.saturating_add(cost);
    }
}

/// Leftward stream of pieces with zero-width absorption.
struct LeftPieces<'a> {
    /// Remaining pieces to the left of the window.
    pieces: Peekable<Backward<'a>>,
}

impl<'a> LeftPieces<'a> {
    /// Starts consuming pieces immediately before `start`.
    fn new(text: &'a SafeText, start: usize) -> Self {
        Self {
            pieces: Backward::new(text, start).peekable(),
        }
    }

    /// Consumes consecutive zero-width pieces and returns how many were taken.
    fn take_zeros(&mut self) -> usize {
        let mut zeros = 0usize;
        while self.pieces.peek() == Some(&0) {
            if self.pieces.next().is_none() {
                break;
            }
            zeros = zeros.saturating_add(1);
        }
        zeros
    }

    /// Extends `window` leftward while pieces fit.
    fn expand(mut self, window: &mut Window, limit: usize) {
        while window.start > 0 {
            let zeros = self.take_zeros();
            let Some(cost) = self.pieces.peek().copied() else {
                window.close_left(limit);
                break;
            };
            if !window.fits_left(cost, limit) || self.pieces.next().is_none() {
                break;
            }
            window.extend_left(zeros, cost);
        }
    }
}

impl SafeText {
    /// Selects the visible piece range around `focus` within `limit` cells.
    pub(crate) fn window_around(&self, focus: usize, limit: usize) -> Range<usize> {
        let len = self.piece_count();
        let focus_index = focus.min(len);
        if self.fits_window(focus_index, limit) {
            return 0..len;
        }
        let mut window = Window::around_focus(self, focus_index, len);
        window.expand_left(self, limit);
        window.expand_right(self, limit);
        window.start..window.end
    }

    /// Reports whether the whole text and the focus marker fit the limit.
    fn fits_window(&self, focus_index: usize, limit: usize) -> bool {
        let total = self.width();
        let before = self.width_between(0..focus_index);
        total <= limit && before.saturating_add(1) <= limit
    }
}
