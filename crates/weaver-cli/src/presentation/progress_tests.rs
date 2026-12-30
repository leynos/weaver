//! Unit tests for the pure progress state machine and its writer.

use std::{
    cell::RefCell,
    io::{self, Write},
    rc::Rc,
    time::{Duration, Instant},
};

use super::{
    ProgressMode,
    progress::{APPEAR_AFTER, Clock, ProgressState, ProgressWriter},
};
use crate::output::text::SafeText;

/// A clock frozen at one instant.
#[derive(Clone, Copy)]
struct FixedClock(Instant);

impl Clock for FixedClock {
    fn now(&self) -> Instant { self.0 }
}

/// Builds a state machine with the given mode and text.
fn state(mode: ProgressMode, text: &str) -> ProgressState {
    ProgressState::new(mode, SafeText::literal(text))
}

/// Shows one progress frame and returns the text written to the stream.
fn show_frame(mode: ProgressMode, text: &str, width: u16, elapsed: Duration) -> String {
    let progress = state(mode, text);
    let mut out: Vec<u8> = Vec::new();
    {
        let mut writer = ProgressWriter::new(progress, Some(width), FixedClock(Instant::now()));
        writer
            .show(&mut out, elapsed)
            .expect("write progress frame");
    }
    String::from_utf8(out).expect("UTF-8 output")
}

#[test]
fn nothing_appears_in_the_first_three_hundred_milliseconds() {
    for mode in [ProgressMode::Static, ProgressMode::Animated] {
        let progress = state(mode, "Waiting for the daemon response...");
        assert!(progress.frame(Duration::ZERO).is_none(), "{mode:?} at zero");
        assert!(
            progress.frame(Duration::from_millis(299)).is_none(),
            "{mode:?} at 299ms"
        );
        assert!(
            progress
                .frame(APPEAR_AFTER)
                .is_some_and(|frame| !frame.is_empty()),
            "{mode:?} at 300ms"
        );
    }
}

#[test]
fn no_mode_never_produces_a_frame() {
    let progress = state(ProgressMode::None, "Waiting");
    assert!(progress.frame(Duration::from_secs(10)).is_none());
}

#[test]
fn static_line_is_the_same_text_without_animation() {
    let text = "Waiting for the daemon response...";
    let progress = state(ProgressMode::Static, text);
    let first = progress.frame(APPEAR_AFTER).expect("static frame at 300ms");
    let later = progress
        .frame(Duration::from_secs(5))
        .expect("static frame at 5s");
    assert_eq!(first.as_str(), text);
    assert_eq!(later, first);
}

#[test]
fn animated_frame_contains_the_localized_text_and_changes_over_time() {
    let text = "Waiting for the daemon response...";
    let progress = state(ProgressMode::Animated, text);
    let first = progress
        .frame(APPEAR_AFTER)
        .expect("animated frame at 300ms");
    assert!(
        first.as_str().contains(text),
        "animated frame must contain the localized text: {:?}",
        first.as_str()
    );
    let next = progress
        .frame(APPEAR_AFTER + Duration::from_millis(120))
        .expect("next frame");
    assert_ne!(first, next, "adjacent frames must differ");
    let cycled = progress
        .frame(APPEAR_AFTER + Duration::from_millis(480))
        .expect("cycled frame");
    assert_eq!(cycled, first, "four frames later the glyph repeats");
}

#[test]
fn writer_truncates_an_animated_frame_to_stderr_columns() {
    let written = show_frame(
        ProgressMode::Animated,
        "abcdefghijklmnop",
        10,
        Duration::from_millis(400),
    );
    assert!(written.starts_with("\r\u{1b}[K\\ abcdefgh"), "{written:?}");
}

#[test]
fn writer_truncates_a_static_line_to_stderr_columns() {
    let written = show_frame(
        ProgressMode::Static,
        "abcdefghijklmnop",
        5,
        Duration::from_millis(300),
    );
    assert_eq!(written, "abcde\n");
}

#[test]
fn writer_drops_a_wide_glyph_that_crosses_the_width_boundary() {
    let written = show_frame(
        ProgressMode::Static,
        "界界界",
        5,
        Duration::from_millis(300),
    );
    assert_eq!(written, "界界\n");
}

#[test]
fn finish_clears_the_animated_line_and_never_hides_the_cursor() {
    let progress = state(ProgressMode::Animated, "Waiting");
    let mut out: Vec<u8> = Vec::new();
    {
        let mut writer = ProgressWriter::new(progress, Some(80), FixedClock(Instant::now()));
        writer
            .show(&mut out, Duration::from_millis(400))
            .expect("write frame");
        writer.finish(&mut out).expect("finish progress");
    }
    let written = String::from_utf8(out).expect("UTF-8 output");
    assert!(
        written.starts_with("\r\u{1b}[K"),
        "frame erase: {written:?}"
    );
    assert!(
        written.ends_with("\r\u{1b}[K"),
        "finish must clear the line: {written:?}"
    );
    assert!(
        !written.contains("\u{1b}[?"),
        "the cursor must never be hidden: {written:?}"
    );
}

#[test]
fn writer_writes_nothing_before_the_delay() {
    let progress = state(ProgressMode::Animated, "Waiting");
    let mut out: Vec<u8> = Vec::new();
    {
        let mut writer = ProgressWriter::new(progress, Some(80), FixedClock(Instant::now()));
        writer
            .show(&mut out, Duration::from_millis(299))
            .expect("no frame yet");
    }
    assert!(out.is_empty(), "nothing may appear before 300ms: {out:?}");
}

#[test]
fn static_writer_writes_one_line_and_never_erases() {
    let progress = state(ProgressMode::Static, "Waiting");
    let mut out: Vec<u8> = Vec::new();
    {
        let mut writer = ProgressWriter::new(progress, Some(80), FixedClock(Instant::now()));
        writer
            .show(&mut out, Duration::from_millis(300))
            .expect("first static line");
        writer
            .show(&mut out, Duration::from_millis(600))
            .expect("second tick is a no-op");
    }
    let written = String::from_utf8(out).expect("UTF-8 output");
    assert_eq!(written, "Waiting\n");
    assert!(!written.contains('\u{1b}'), "static mode emits no escapes");
}

/// A writer whose buffer can be inspected while the progress writer holds it.
struct SharedBuffer {
    /// Bytes written so far.
    bytes: Rc<RefCell<Vec<u8>>>,
}

impl Write for SharedBuffer {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.bytes.borrow_mut().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> { Ok(()) }
}

#[test]
fn animated_writer_skips_an_unchanged_frame() {
    let progress = state(ProgressMode::Animated, "Waiting");
    let bytes = Rc::new(RefCell::new(Vec::new()));
    let mut sink = SharedBuffer {
        bytes: Rc::clone(&bytes),
    };
    let mut writer = ProgressWriter::new(progress, Some(80), FixedClock(Instant::now()));
    writer
        .show(&mut sink, Duration::from_millis(300))
        .expect("first frame");
    let after_first = bytes.borrow().len();
    writer
        .show(&mut sink, Duration::from_millis(310))
        .expect("same frame");
    assert_eq!(
        bytes.borrow().len(),
        after_first,
        "an identical frame is not redrawn"
    );
    writer
        .show(&mut sink, Duration::from_millis(420))
        .expect("changed frame");
    assert!(
        bytes.borrow().len() > after_first,
        "a changed glyph is redrawn"
    );
}
