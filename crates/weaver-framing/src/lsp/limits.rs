//! LSP byte limits and decimal admission used by the codec and Kani.

use crate::admitted_size;

/// Physical line limit including LF.
pub(super) const LINE: usize = 8192;
/// Entire header section including the blank line.
pub(super) const HEADERS: usize = 32768;
/// Maximum wire bytes per payload in either direction.
pub(super) const BODY: usize = 64 * 1024 * 1024;

/// Check the cap at every prefix, before allocation or body I/O.
pub(super) fn parse_length(value: &[u8]) -> Option<usize> {
    if value.is_empty() {
        return None;
    }
    value.iter().try_fold(0usize, |n, byte| {
        let digit = byte.checked_sub(b'0').filter(|digit| *digit < 10)?;
        admitted_size(n.checked_mul(10)?, usize::from(digit), BODY)
    })
}

/// Refuse an exhausted header budget before polling for another line.
pub(super) fn line_budget(used: usize) -> Option<usize> {
    HEADERS
        .checked_sub(used)
        .filter(|n| *n > 0)
        .map(|n| LINE.min(n))
}
