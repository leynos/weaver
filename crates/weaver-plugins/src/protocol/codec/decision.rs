//! Single invocation boundary for plugin requests.

/// Select one callback. The actuator is unreachable for a refused record.
pub(super) fn select<T, E, U>(
    record: Result<T, E>,
    accepted: impl FnOnce(T) -> U,
    refused: impl FnOnce(E) -> U,
) -> U {
    match record {
        Ok(request) => accepted(request),
        Err(error) => refused(error),
    }
}
