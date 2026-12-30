//! Final delivery of collected definitions output.
//!
//! `Deliverer` is the single sink boundary for rendered definitions: it writes
//! any deferred payload notice on standard error, flushes it before writing or
//! paging the document, and returns `AppError::ForwardResponse` only when a
//! stream write or flush fails. A failed pager writes a notice instead and
//! still returns success if that notice is written.
//!
//! Human definitions output is collected until the daemon's exit message and
//! then handed to exactly one sink: a pager when every paging condition holds,
//! or standard output directly otherwise. A second sink is used only when the
//! pager reports [`PagerOutcome::NotStarted`] (D6, `INV-DELIVER`).
//!
//! ```text
//! let mut deliverer = Deliverer::new(&mut pager, &mut stdout, &mut stderr, &localizer);
//! deliverer.deliver(&document, status_is_zero)?;
//! ```

use std::io::Write;

use ortho_config::Localizer;

use crate::{
    AppError,
    output::messages::{self, Message},
};

/// Outcome reported by a pager after being handed a document.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PagerOutcome {
    /// The pager showed the document; standard output must not repeat it.
    Delivered,
    /// The pager did not start; the caller writes the document directly.
    NotStarted,
    /// The pager exited abnormally; the caller must not write the document.
    Failed,
}

/// The port through which collected output can be shown by a pager.
#[cfg_attr(test, mockall::automock)]
pub(crate) trait Pager {
    /// Hands `text` to the pager and reports what happened.
    fn page(&mut self, text: &str) -> PagerOutcome;

    /// Reports whether [`PagerOutcome::NotStarted`] should stay silent.
    ///
    /// The implicit `less` default is not a program the operator chose, so its
    /// absence falls back to standard output without a notice (D6). A pager
    /// configured through `PAGER` does warrant one.
    fn stays_silent_when_not_started(&self) -> bool;
}

/// A rendered definitions document awaiting its single delivery sink.
#[derive(Debug)]
pub(crate) struct CollectedDocument {
    /// The finished, neutralized and styled document text.
    pub(crate) text: String,
    /// Whether the presentation policy permits paging.
    pub(crate) may_page: bool,
    /// Terminal rows reported by standard output, when known.
    pub(crate) rows: Option<u16>,
    /// A localized notice to write to standard error before delivery, when the
    /// definitions payload was malformed.
    pub(crate) payload_notice: Option<Message>,
}

/// Delivers one collected document to a pager or standard output.
pub(crate) struct Deliverer<'a, W: Write, E: Write> {
    /// Pager invoked when paging applies.
    pager: &'a mut dyn Pager,
    /// Standard output for direct delivery and final flushing.
    stdout: &'a mut W,
    /// Standard error for localized pager notices.
    stderr: &'a mut E,
    /// Resolves the notice prose.
    localizer: &'a dyn Localizer,
}

impl<'a, W: Write, E: Write> Deliverer<'a, W, E> {
    /// Builds a deliverer over the streams, pager, and localizer.
    pub(crate) const fn new(
        pager: &'a mut dyn Pager,
        stdout: &'a mut W,
        stderr: &'a mut E,
        localizer: &'a dyn Localizer,
    ) -> Self {
        Self {
            pager,
            stdout,
            stderr,
            localizer,
        }
    }

    /// Delivers `document` and flushes the streams.
    ///
    /// A deferred payload notice is written to standard error before the
    /// document is delivered, and standard error is flushed immediately so a
    /// buffered writer cannot reorder the notice behind the document.
    /// Standard output is flushed before the pager starts. The pager is called
    /// only when the response completed with status zero, `may_page` holds, and
    /// the document has more lines than the terminal rows.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::ForwardResponse`] when flushing or writing a direct
    /// stream fails.
    pub(crate) fn deliver(
        &mut self,
        document: &CollectedDocument,
        status_is_zero: bool,
    ) -> Result<(), AppError> {
        if let Some(notice) = document.payload_notice {
            write_payload_notice(&mut *self.stderr, self.localizer, notice)?;
            self.stderr.flush().map_err(AppError::ForwardResponse)?;
        }
        self.stdout.flush().map_err(AppError::ForwardResponse)?;
        if should_page(document, status_is_zero) {
            self.deliver_paged(document)?;
        } else {
            self.write_document(&document.text)?;
        }
        self.stdout.flush().map_err(AppError::ForwardResponse)?;
        self.stderr.flush().map_err(AppError::ForwardResponse)?;
        Ok(())
    }

    /// Hands `document` to the pager and handles its reported outcome.
    fn deliver_paged(&mut self, document: &CollectedDocument) -> Result<(), AppError> {
        match self.pager.page(&document.text) {
            PagerOutcome::Delivered => Ok(()),
            PagerOutcome::NotStarted => {
                tracing::warn!(
                    pager_outcome = "not_started",
                    "pager did not start; writing collected output directly"
                );
                self.write_document(&document.text)?;
                if self.pager.stays_silent_when_not_started() {
                    Ok(())
                } else {
                    self.write_notice(Message::PagerNotStarted)
                }
            }
            PagerOutcome::Failed => {
                tracing::warn!(
                    pager_outcome = "failed",
                    "pager exited abnormally; output not written again"
                );
                self.write_notice(Message::PagerFailed)
            }
        }
    }

    /// Writes already-neutralized document text to standard output.
    fn write_document(&mut self, text: &str) -> Result<(), AppError> {
        self.stdout
            .write_all(text.as_bytes())
            .map_err(AppError::ForwardResponse)
    }

    /// Writes one neutralized, localized notice line to standard error.
    fn write_notice(&mut self, message: Message) -> Result<(), AppError> {
        write_notice_line(&mut *self.stderr, self.localizer, message)
    }
}

/// Writes one neutralized, localized notice line to `stderr`.
fn write_notice_line<E: Write>(
    stderr: &mut E,
    localizer: &dyn Localizer,
    message: Message,
) -> Result<(), AppError> {
    let notice = messages::render(localizer, message);
    stderr
        .write_all(notice.as_str().as_bytes())
        .map_err(AppError::ForwardResponse)?;
    stderr.write_all(b"\n").map_err(AppError::ForwardResponse)
}

/// Writes a deferred payload notice to standard error before delivery.
///
/// The malformed-payload condition is carried as a value from reading and
/// rendering; writing it here keeps the reader and renderer free of stream
/// side effects while the notice still precedes the delivered document.
pub(crate) fn write_payload_notice<E: Write>(
    stderr: &mut E,
    localizer: &dyn Localizer,
    notice: Message,
) -> Result<(), AppError> {
    if notice == Message::PayloadMalformed {
        tracing::warn!(
            fallback = "malformed_definitions_payload",
            "definitions payload could not be parsed; writing neutralized text"
        );
    }
    write_notice_line(stderr, localizer, notice)
}

/// Decides whether `document` should be handed to the pager.
fn should_page(document: &CollectedDocument, status_is_zero: bool) -> bool {
    status_is_zero
        && document.may_page
        && document
            .rows
            .is_some_and(|rows| document.text.lines().count() > usize::from(rows))
}

/// Test pager that fails loudly if a test reaches delivery unexpectedly.
#[cfg(test)]
pub(crate) struct NoPager;

#[cfg(test)]
impl Pager for NoPager {
    fn page(&mut self, _text: &str) -> PagerOutcome {
        panic!("the test double pager must not be called")
    }

    fn stays_silent_when_not_started(&self) -> bool { false }
}

#[cfg(test)]
mod tests;
