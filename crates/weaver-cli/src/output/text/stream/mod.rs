//! Stateful terminal neutralization for streamed output.
//!
//! Carries neutralizer state across streamed chunks (`output/delivery` and
//! `daemon_output`), deferring a trailing carriage return until the next
//! chunk proves whether it starts a line break.
//!
//! Streamed payloads arrive in arbitrary chunks, but neutralization depends on
//! state carried across those chunks: the current column (for tab expansion),
//! the current zero-width run (for the four-scalar limit), and a trailing
//! carriage return waiting to learn whether a line feed completes a CRLF
//! separator. [`StreamNeutralizer`] keeps that state and writes bounded chunks
//! straight to a sink without building a per-character piece table, so a large
//! payload can be neutralized while it streams.
//!
//! ```text
//! let mut state = StreamNeutralizer::new();
//! let mut output = String::new();
//! state.push_into("a", &mut output);
//! state.push_into("\tb", &mut output);
//! assert_eq!(output, "a   b");
//! ```

use std::io::{self, Write};

use super::{
    TAB_STOP,
    classify::{measure_char, must_neutralize},
};

/// Maximum neutralized text buffered before writing to a stream.
const WRITE_BUFFER_BYTES: usize = 8 * 1024;

/// Neutralization state carried across streaming chunks.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct StreamNeutralizer {
    /// Display column reached on the current line.
    column: usize,
    /// Consecutive zero-width scalars kept on the current line.
    zero_run: usize,
    /// Whether a carriage return is waiting for the next scalar or end of stream.
    pending_cr: bool,
}

impl StreamNeutralizer {
    /// Creates neutralization state at the start of an empty line.
    pub(crate) const fn new() -> Self {
        Self {
            column: 0,
            zero_run: 0,
            pending_cr: false,
        }
    }

    /// Resets the state to the start of an empty line.
    pub(crate) const fn reset(&mut self) { *self = Self::new(); }

    /// Neutralizes `input`, writing bounded pieces to `writer`.
    ///
    /// A trailing carriage return is retained in the state until the next
    /// call or [`Self::finish_to`], so a CRLF split across chunks stays a line
    /// break rather than becoming a visible escape.
    pub(crate) fn write_to<W: Write>(&mut self, input: &str, writer: &mut W) -> io::Result<()> {
        let mut buffer = String::with_capacity(WRITE_BUFFER_BYTES);
        for character in input.chars() {
            self.push_char(character, &mut buffer);
            if buffer.len() >= WRITE_BUFFER_BYTES {
                writer.write_all(buffer.as_bytes())?;
                buffer.clear();
            }
        }
        if buffer.is_empty() {
            Ok(())
        } else {
            writer.write_all(buffer.as_bytes())
        }
    }

    /// Writes a pending carriage return as a visible escape at end of stream.
    pub(crate) fn finish_to<W: Write>(&mut self, writer: &mut W) -> io::Result<()> {
        if !self.pending_cr {
            return Ok(());
        }
        let mut buffer = String::new();
        self.flush_pending_cr(&mut buffer);
        writer.write_all(buffer.as_bytes())
    }

    /// Neutralizes `input` into `output` without flushing a pending carriage
    /// return.
    pub(crate) fn push_into(&mut self, input: &str, output: &mut String) {
        for character in input.chars() {
            self.push_char(character, output);
        }
    }

    /// Flushes a pending carriage return into `output`.
    pub(crate) fn finish_into(&mut self, output: &mut String) { self.flush_pending_cr(output); }

    /// Neutralizes `input` as a complete stream.
    pub(crate) fn neutralize(input: &str) -> String {
        let mut state = Self::new();
        let mut output = String::with_capacity(input.len());
        state.push_into(input, &mut output);
        state.finish_into(&mut output);
        output
    }

    /// Processes one scalar, resolving a pending carriage return first.
    fn push_char(&mut self, character: char, output: &mut String) {
        if self.pending_cr {
            self.pending_cr = false;
            if character == '\n' {
                self.finish_line(output);
                return;
            }
            self.emit_character('\r', output);
        }
        match character {
            '\r' => self.pending_cr = true,
            '\n' => self.finish_line(output),
            other => self.emit_character(other, output),
        }
    }

    /// Emits a line break and resets the line-local state.
    fn finish_line(&mut self, output: &mut String) {
        output.push('\n');
        self.column = 0;
        self.zero_run = 0;
    }

    /// Emits a pending carriage return as a neutralized escape, if any.
    fn flush_pending_cr(&mut self, output: &mut String) {
        if self.pending_cr {
            self.pending_cr = false;
            self.emit_character('\r', output);
        }
    }

    /// Emits one scalar that is not a line break or pending carriage return.
    fn emit_character(&mut self, character: char, output: &mut String) {
        if character == '\t' {
            self.zero_run = 0;
            let offset = self.column.checked_rem(TAB_STOP).unwrap_or(0);
            let advance = TAB_STOP.saturating_sub(offset);
            for _ in 0..advance {
                output.push(' ');
            }
            self.column += advance;
            return;
        }
        if must_neutralize(character, self.zero_run) {
            self.zero_run = 0;
            let escaped = format!("<U+{:04X}>", u32::from(character));
            output.push_str(&escaped);
            self.column += escaped.len();
            return;
        }
        let width = measure_char(character);
        self.zero_run = if width == 0 { self.zero_run + 1 } else { 0 };
        output.push(character);
        self.column += width;
    }
}

/// Neutralizes `input` from `state`, returning the emitted text.
///
/// The state is updated, including any pending carriage return, so callers
/// can apply the state-carrying concatenation lemma across chunks.
#[cfg(test)]
pub(crate) fn neutralize_from(state: &mut StreamNeutralizer, input: &str) -> String {
    let mut output = String::new();
    state.push_into(input, &mut output);
    output
}

#[cfg(test)]
mod tests;
