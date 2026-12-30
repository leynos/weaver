//! The process probe for terminal facts.
//!
//! Implements `StreamProbe` against the process's real standard streams and
//! terminal descriptors, feeding `HostFacts::probe`; `terminal/pager.rs`
//! adapts the process pager.
//!
//! The presentation policy is pure: it receives a
//! [`HostFacts`](crate::HostFacts) value and decides styling, glyphs, and width
//! without touching the operating system. This module is the adapter that
//! answers the descriptor questions the policy needs, so tests can substitute
//! a double through [`StreamProbe`] instead of opening a terminal.
//!
//! Only standard output's own descriptor supplies the output size. Standard
//! input and standard error are probed separately because later milestones read
//! their terminal state without asking another stream to stand in for them.
//!
//! ```text
//! let facts = HostFacts::probe(&environment, &streams);
//! ```

use std::io::IsTerminal;

pub(crate) mod pager;

/// One of the process's standard streams.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StandardStream {
    /// Standard input.
    Input,
    /// Standard output.
    Output,
    /// Standard error.
    Error,
}

/// Facts read from the process's standard streams.
///
/// The presentation module depends on this port rather than on the standard
/// library so every branch of the policy can be exercised without a real
/// terminal.
pub trait StreamProbe {
    /// Reports whether `stream` is attached to a terminal.
    fn is_terminal(&self, stream: StandardStream) -> bool;

    /// Reports the cell size of `stream`'s terminal as `(columns, rows)`.
    fn size(&self, stream: StandardStream) -> Option<(u16, u16)>;
}

/// The real process streams.
///
/// Probing asks the operating system about the current process's standard
/// descriptors, so the type carries no state and is cheap to construct.
#[derive(Clone, Copy, Debug, Default)]
pub struct ProcessStreams;

impl StreamProbe for ProcessStreams {
    fn is_terminal(&self, stream: StandardStream) -> bool {
        match stream {
            StandardStream::Input => std::io::stdin().is_terminal(),
            StandardStream::Output => std::io::stdout().is_terminal(),
            StandardStream::Error => std::io::stderr().is_terminal(),
        }
    }

    fn size(&self, stream: StandardStream) -> Option<(u16, u16)> {
        let size = match stream {
            StandardStream::Input => terminal_size::terminal_size_of(std::io::stdin()),
            StandardStream::Output => terminal_size::terminal_size_of(std::io::stdout()),
            StandardStream::Error => terminal_size::terminal_size_of(std::io::stderr()),
        };
        size.map(|(width, height)| (width.0, height.0))
    }
}
