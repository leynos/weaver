//! Terminal states absorb later pipe and cleanup events.

/// Exactly one worker owns each of stdin, stdout and stderr.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Progress {
    /// Number of successful pipe completions still required.
    Pending(u8),
    /// All workers succeeded and the child can be polled.
    Ready,
    /// A worker failed.
    Failed,
    /// The common clock expired before observing completion.
    Expired,
}

impl Progress {
    /// Expiry wins ties. A terminal result can never be overwritten by cleanup.
    pub(super) const fn observe(self, expired: bool, failed: bool) -> Self {
        match self {
            Self::Pending(_) if expired => Self::Expired,
            Self::Pending(_) if failed => Self::Failed,
            Self::Pending(0 | 1) => Self::Ready,
            Self::Pending(n) => Self::Pending(n - 1),
            outcome => outcome,
        }
    }
}
