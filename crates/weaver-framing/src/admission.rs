//! Overflow-safe byte admission for records and staged writes.

/// Returns the new length only if the entire addition fits.
///
/// ```
/// assert_eq!(weaver_framing::admitted_size(2, 1, 3), Some(3));
/// assert_eq!(
///     weaver_framing::admitted_size(usize::MAX, 1, usize::MAX),
///     None
/// );
/// ```
#[must_use]
pub const fn admitted_size(current: usize, added: usize, limit: usize) -> Option<usize> {
    match current.checked_add(added) {
        Some(size) if size <= limit => Some(size),
        _ => None,
    }
}
