//! Shared admission and byte-range arithmetic for the Sempai YAML adapter.

/// Maximum UTF-8 bytes accepted before any YAML processing.
pub(super) const SOURCE_LIMIT: usize = 4 * 1024 * 1024;
/// Keep both block and flow recursion within the same depth.
pub(super) const DEPTH_LIMIT: usize = 64;

/// Returns the representable length only for admitted documents.
pub(super) fn admitted_size(bytes: usize) -> Option<u32> {
    if bytes <= SOURCE_LIMIT {
        <u32 as std::convert::TryFrom<usize>>::try_from(bytes).ok()
    } else {
        None
    }
}

/// The parser supplies arbitrary positions. Validate both endpoints before use.
pub(crate) fn checked_end(start: u32, length: u32, source_len: u32) -> Option<u32> {
    let width = if length == 0 && start < source_len {
        1
    } else {
        length
    };
    start.checked_add(width).filter(|end| *end <= source_len)
}

/// Structural events relevant to advancing a rule ordinal.
#[derive(Clone, Copy)]
pub(super) enum Step {
    /// Enter a sequence or mapping.
    Open,
    /// Leave a sequence or mapping.
    Close,
    /// A standalone value, including a reference to an anchored mapping.
    Leaf,
}

/// Track nesting and report completion of exactly one top-level rule.
pub(super) fn advance(depth: usize, step: Step) -> Option<(usize, bool)> {
    match step {
        Step::Open => depth
            .checked_add(1)
            .filter(|next| *next <= DEPTH_LIMIT)
            .map(|next| (next, false)),
        Step::Close => depth.checked_sub(1).map(|next| (next, next == 2)),
        Step::Leaf => Some((depth, depth == 2)),
    }
}
