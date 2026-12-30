//! Terminal-sensitive progress while waiting for the daemon response.
//!
//! [`ProgressState::frame`] is a pure function of elapsed time: nothing appears
//! in the first 300 milliseconds, then either one static line or an animated
//! spinner. [`ProgressWriter`] is the adapter that redraws that frame on
//! standard error, erasing with `CR ESC[K`, truncating to the terminal width,
//! never hiding the cursor, and clearing its line when finished.
//!
//! ```text
//! let state = ProgressState::new(ProgressMode::Animated, SafeText::literal("waiting"));
//! assert!(state.frame(Duration::from_millis(299)).is_none());
//! assert!(state.frame(Duration::from_millis(300)).is_some());
//! ```
//!
//! The state machine is pure: no clock, writer, or environment access.
//! [`ProgressWriter`] draws frames into a supplied sink and receives elapsed
//! time from an injected [`Clock`], so wall-clock reads stay at the boundary
//! (D19).

use std::{
    io::{self, Write},
    time::{Duration, Instant},
};

use super::policy::ProgressMode;
use crate::output::text::SafeText;

/// Monotonic clock used to time progress frames.
pub(crate) trait Clock {
    /// Returns the current instant.
    fn now(&self) -> Instant;
}

/// The process's monotonic clock.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Instant { Instant::now() }
}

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
    for (index, piece) in text.pieces().enumerate() {
        let next = used + piece.width();
        if next > limit {
            break;
        }
        used = next;
        end = index + 1;
    }
    text.slice(0..end)
}

/// Draws progress frames into a supplied sink, tracking what is displayed.
///
/// The writer owns no output stream, so it can be constructed by the caller
/// and passed into the response-forwarding path. Timing comes from the
/// injected [`Clock`]; the caller supplies the sink for each frame.
pub(crate) struct ProgressWriter<C: Clock> {
    /// The pure state machine producing frames.
    state: ProgressState,
    /// Standard error's width, when known.
    columns: Option<u16>,
    /// Clock used to measure elapsed time.
    clock: C,
    /// When waiting for the response began, read from `clock`.
    started: Instant,
    /// Whether an animated line is currently drawn.
    visible: bool,
    /// Whether the single static line has been written.
    static_shown: bool,
    /// The last animated frame written, to skip identical redraws.
    last: Option<SafeText>,
}

impl<C: Clock> ProgressWriter<C> {
    /// Builds a writer for `state` with the given standard error width and
    /// clock, recording its start instant from `clock`.
    pub(crate) fn new(state: ProgressState, columns: Option<u16>, clock: C) -> Self {
        let started = clock.now();
        Self {
            state,
            columns,
            clock,
            started,
            visible: false,
            static_shown: false,
            last: None,
        }
    }

    /// Draws the current frame for the time elapsed since construction.
    ///
    /// # Errors
    ///
    /// Returns the sink's error when writing or flushing the frame fails.
    pub(crate) fn tick<W: Write + ?Sized>(&mut self, out: &mut W) -> io::Result<()> {
        let elapsed = self.clock.now().saturating_duration_since(self.started);
        self.show(out, elapsed)
    }

    /// Draws the frame for an explicit `elapsed` time.
    ///
    /// # Errors
    ///
    /// Returns the sink's error when writing or flushing the frame fails.
    pub(crate) fn show<W: Write + ?Sized>(
        &mut self,
        out: &mut W,
        elapsed: Duration,
    ) -> io::Result<()> {
        let Some(frame) = self.state.frame(elapsed) else {
            return Ok(());
        };
        let fitted = truncate(&frame, self.columns);
        match self.state.mode {
            ProgressMode::None => Ok(()),
            ProgressMode::Static => self.show_static(out, &fitted),
            ProgressMode::Animated => self.show_animated(out, &fitted),
        }
    }

    /// Writes the static line once, ending it so no cursor control is needed.
    fn show_static<W: Write + ?Sized>(&mut self, out: &mut W, frame: &SafeText) -> io::Result<()> {
        if self.static_shown {
            return Ok(());
        }
        self.static_shown = true;
        out.write_all(frame.as_str().as_bytes())?;
        out.write_all(b"\n")?;
        out.flush()
    }

    /// Redraws the animated line with an erasing prefix.
    fn show_animated<W: Write + ?Sized>(
        &mut self,
        out: &mut W,
        frame: &SafeText,
    ) -> io::Result<()> {
        if self.last.as_ref() == Some(frame) {
            return Ok(());
        }
        self.visible = true;
        self.last = Some(frame.clone());
        out.write_all(ERASE_LINE.as_bytes())?;
        out.write_all(frame.as_str().as_bytes())?;
        out.flush()
    }

    /// Erases an animated progress line, if one is drawn.
    ///
    /// # Errors
    ///
    /// Returns the sink's error when erasing or flushing fails.
    pub(crate) fn finish<W: Write + ?Sized>(&mut self, out: &mut W) -> io::Result<()> {
        if !self.visible {
            return Ok(());
        }
        self.visible = false;
        self.last = None;
        out.write_all(ERASE_LINE.as_bytes())?;
        out.flush()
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
