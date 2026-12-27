//! Terminal status policy independent of serialization and transport.

/// A response accepts records until the first exit or refusal.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Decision {
    /// Preserve the stream.
    Continue,
    /// Forward the given terminal status.
    Exit(i32),
    /// Replace the rejected record with a diagnostic and failing exit.
    Refuse,
    /// Ignore further records once terminal.
    Ignore,
}

/// Decide how to publish a staged record, e.g. a rejected stream ends in refusal.
pub(super) const fn decide(finished: bool, accepted: bool, status: Option<i32>) -> Decision {
    if finished {
        Decision::Ignore
    } else if !accepted {
        Decision::Refuse
    } else if let Some(code) = status {
        Decision::Exit(code)
    } else {
        Decision::Continue
    }
}
