//! Drain to EOF even when the retained prefix has filled.

use std::io::{self, Read};

/// Raw prefix retained per invocation.
const RETAINED: usize = 4096;
/// UTF-8 bytes after lossy conversion and escaping, excluding log framing.
const EMITTED: usize = 1024;

/// Keep the first bytes, then discard through a fixed-size copy buffer.
fn prefix(mut source: impl Read) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::with_capacity(RETAINED);
    source
        .by_ref()
        .take(RETAINED as u64)
        .read_to_end(&mut bytes)?;
    io::copy(&mut source, &mut io::sink())?;
    Ok(bytes)
}

/// Omit the first character whose complete escape exceeds the remaining budget.
fn preview(bytes: &[u8]) -> String {
    let mut output = String::new();
    for scalar in String::from_utf8_lossy(bytes).chars() {
        let escape = scalar.escape_debug();
        if output.len() + escape.clone().map(char::len_utf8).sum::<usize>() > EMITTED {
            break;
        }
        output.extend(escape);
    }
    output
}

/// Render only after draining, keeping log backpressure off the pipe.
pub(super) fn drain(name: &str, source: impl Read) -> io::Result<()> {
    let bytes = prefix(source)?;
    if !bytes.is_empty() {
        tracing::debug!(target: super::PLUGIN_TARGET, plugin = name, stderr = %preview(&bytes), "plugin stderr output");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    //! A full allocation oracle is acceptable for bounded test inputs.
    use proptest::prelude::*;

    use super::*;

    proptest! {
        #[test]
        fn prefix_is_drained_and_escapes_are_atomic(bytes in prop::collection::vec(any::<u8>(), 0..8192)) {
            let mut input = bytes.as_slice();
            let kept = prefix(&mut input)?;
            prop_assert!(input.is_empty());
            prop_assert_eq!(&kept, &bytes.iter().take(RETAINED).copied().collect::<Vec<_>>());
            let mut expected = String::new();
            for c in String::from_utf8_lossy(&kept).chars() {
                let unit = c.escape_debug().to_string();
                if expected.len() + unit.len() > EMITTED { break; }
                expected.push_str(&unit);
            }
            prop_assert_eq!(preview(&kept), expected);
        }
    }
}
