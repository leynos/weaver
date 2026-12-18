//! Terminal-sensitive progress while waiting for the daemon response.
//!
//! [`ProgressState::frame`] is a pure function of elapsed time: nothing appears
//! in the first 300 milliseconds, then either one static line or an animated
//! spinner. [`ProgressWriter`] is the adapter that redraws that frame on
//! standard error, erasing with `CR ESC[K`, truncating to the terminal width,
//! never hiding the cursor, and clearing its line when dropped.
//!
//! ```text
//! let state = ProgressState::new(ProgressMode::Animated, SafeText::literal("waiting"));
//! assert!(state.frame(Duration::from_millis(299)).is_none());
//! assert!(state.frame(Duration::from_millis(300)).is_some());
//! ```
//!
//! The state machine is pure: no clock, writer, or environment access. The
//! writer receives elapsed time or reads its own start instant at a tick.

use std::{
    io::{self, Write},
    time::{Duration, Instant},
};

use super::policy::ProgressMode;
use crate::output::text::SafeText;

/// Time before any progress may appear, so fast responses stay quiet.
pub(crate) const APPEAR_AFTER: Duration = Duration::from_millis(300);
/// Read timeout set when progress may appear, so a blocked read becomes a tick
/// (D19).
pub(crate) const READ_TIMEOUT: Duration = Duration::from_millis(120);
/// How long one spinner glyph is shown.
const FRAME_INTERVAL: Duration = Duration::from_millis(120);
/// Spinner glyphs cycled on a capable terminal.
const SPINNER: [&str; 4] = ["|", "/", "-", "\\"];
/// Erases the current line and returns the cursor to its first column.
const ERASE_LINE: &str = "\r\u{1b}[K";

/// The pure progress state machine: mode and localized text.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ProgressState {
    /// Whether progress is shown, and how.
    mode: ProgressMode,
    /// Localized progress text.
    text: SafeText,
}

impl ProgressState {
    /// Builds a state machine for `mode` showing `text`.
    pub(crate) const fn new(mode: ProgressMode, text: SafeText) -> Self { Self { mode, text } }

    /// Returns the frame to show after `elapsed`, or `None` while nothing
    /// should appear.
    ///
    /// Nothing appears before [`APPEAR_AFTER`]. A static state shows its text
    /// unchanged; an animated state prefixes the same text with a spinner
    /// glyph that changes every [`FRAME_INTERVAL`].
    pub(crate) fn frame(&self, elapsed: Duration) -> Option<SafeText> {
        if self.mode == ProgressMode::None || elapsed < APPEAR_AFTER {
            return None;
        }
        match self.mode {
            ProgressMode::None => None,
            ProgressMode::Static => Some(self.text.clone()),
            ProgressMode::Animated => {
                let glyph = spinner_glyph(elapsed);
                let prefix = SafeText::literal(format!("{glyph} "));
                Some(SafeText::concat(&[&prefix, &self.text]))
            }
        }
    }
}

/// Returns the spinner glyph for `elapsed`.
fn spinner_glyph(elapsed: Duration) -> &'static str {
    let step = elapsed
        .as_millis()
        .checked_div(FRAME_INTERVAL.as_millis())
        .unwrap_or(0);
    let slot = step.checked_rem(SPINNER.len() as u128).unwrap_or(0);
    let slot_index = usize::try_from(slot).unwrap_or(0);
    SPINNER.get(slot_index).copied().unwrap_or("|")
}

/// Truncates `text` to at most `columns` cells.
///
/// Pieces are kept whole, so a two-cell glyph that would cross the boundary is
/// dropped rather than split.
fn truncate(text: &SafeText, columns: Option<u16>) -> SafeText {
    let Some(limit) = columns.map(usize::from) else {
        return text.clone();
    };
    let mut used = 0usize;
    let mut end = 0usize;
    for (index, piece) in text.pieces().iter().enumerate() {
        let next = used + piece.width();
        if next > limit {
            break;
        }
        used = next;
        end = index + 1;
    }
    text.slice(0..end)
}

/// Writes progress frames to standard error and clears the line on drop.
pub(crate) struct ProgressWriter<'a, W: Write> {
    /// Standard error writer.
    out: &'a mut W,
    /// The pure state machine producing frames.
    state: ProgressState,
    /// Standard error's width, when known.
    columns: Option<u16>,
    /// When waiting for the response began.
    started: Instant,
    /// Whether an animated line is currently drawn.
    visible: bool,
    /// Whether the single static line has been written.
    static_shown: bool,
    /// The last animated frame written, to skip identical redraws.
    last: Option<SafeText>,
}

impl<'a, W: Write> ProgressWriter<'a, W> {
    /// Builds a writer for `state` with the given standard error width.
    pub(crate) fn new(out: &'a mut W, state: ProgressState, columns: Option<u16>) -> Self {
        Self {
            out,
            state,
            columns,
            started: Instant::now(),
            visible: false,
            static_shown: false,
            last: None,
        }
    }

    /// Draws the current frame for the time elapsed since construction.
    ///
    /// # Errors
    ///
    /// Returns the writer's error when writing or flushing the frame fails.
    pub(crate) fn tick(&mut self) -> io::Result<()> { self.show(self.started.elapsed()) }

    /// Draws the frame for an explicit `elapsed` time.
    ///
    /// # Errors
    ///
    /// Returns the writer's error when writing or flushing the frame fails.
    pub(crate) fn show(&mut self, elapsed: Duration) -> io::Result<()> {
        let Some(frame) = self.state.frame(elapsed) else {
            return Ok(());
        };
        let fitted = truncate(&frame, self.columns);
        match self.state.mode {
            ProgressMode::None => Ok(()),
            ProgressMode::Static => self.show_static(&fitted),
            ProgressMode::Animated => self.show_animated(&fitted),
        }
    }

    /// Writes the static line once, ending it so no cursor control is needed.
    fn show_static(&mut self, frame: &SafeText) -> io::Result<()> {
        if self.static_shown {
            return Ok(());
        }
        self.static_shown = true;
        self.out.write_all(frame.as_str().as_bytes())?;
        self.out.write_all(b"\n")?;
        self.out.flush()
    }

    /// Redraws the animated line with an erasing prefix.
    fn show_animated(&mut self, frame: &SafeText) -> io::Result<()> {
        if self.last.as_ref() == Some(frame) {
            return Ok(());
        }
        self.visible = true;
        self.last = Some(frame.clone());
        self.out.write_all(ERASE_LINE.as_bytes())?;
        self.out.write_all(frame.as_str().as_bytes())?;
        self.out.flush()
    }

    /// Erases an animated progress line, if one is drawn.
    ///
    /// # Errors
    ///
    /// Returns the writer's error when erasing or flushing fails.
    pub(crate) fn finish(&mut self) -> io::Result<()> {
        if !self.visible {
            return Ok(());
        }
        self.visible = false;
        self.last = None;
        self.out.write_all(ERASE_LINE.as_bytes())?;
        self.out.flush()
    }
}

impl<W: Write> Drop for ProgressWriter<'_, W> {
    fn drop(&mut self) {
        // Drop cannot report a broken standard error; the response itself will
        // surface one when it writes.
        if let Err(error) = self.finish() {
            tracing::debug!(%error, "failed to clear the progress line on drop");
        }
    }
}

/// Reports whether `error` is a read-timeout tick rather than a failure (D19).
///
/// A socket with a read timeout reports a timeout as `WouldBlock` on some
/// platforms and `TimedOut` on others; `Interrupted` is also retried so a
/// signal never breaks a response.
pub(crate) fn is_retryable(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut | io::ErrorKind::Interrupted
    )
}
