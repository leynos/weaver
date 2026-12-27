//! Compare fragmented input with an unbounded whole-stream oracle.

use std::io::{self, BufReader, Read, Write};

use proptest::prelude::*;
use weaver_framing::{BoundedWriter, EofPolicy, RecordError, read_record};

/// Vary successful read sizes and interrupt each refill once.
struct Fragments<'a> {
    /// Bytes not yet returned.
    remaining: &'a [u8],
    /// Successive partition widths.
    widths: std::vec::IntoIter<usize>,
    /// Whether this call should simulate a signal.
    interrupt: bool,
}

impl Read for Fragments<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.interrupt = !self.interrupt;
        if self.interrupt {
            return Err(io::ErrorKind::Interrupted.into());
        }
        let count = self.widths.next().unwrap_or(buf.len()).min(buf.len());
        self.remaining
            .read(buf.get_mut(..count).unwrap_or_default())
    }
}

proptest! {
    #[test]
    fn partitions_preserve_records(
        data in prop::collection::vec(any::<u8>(), 0..512),
        widths in prop::collection::vec(1usize..65, 0..128),
        limit in 0usize..513,
        strict in any::<bool>(),
    ) {
        let source = Fragments {
            remaining: &data,
            widths: widths.into_iter(),
            interrupt: false,
        };
        let mut reader = BufReader::new(source);
        let policy = if strict { EofPolicy::RequireLf } else { EofPolicy::AllowPartial };
        for expected in data.split_inclusive(|byte| *byte == b'\n') {
            let actual = read_record(&mut reader, limit, policy);
            if expected.len() > limit {
                let Err(RecordError::TooLarge { size, limit: ceiling }) = actual else {
                    return Err(TestCaseError::fail("expected an oversized record refusal"));
                };
                prop_assert_eq!(ceiling, limit);
                prop_assert!(size > limit && size <= expected.len());
                return Ok(());
            }
            if strict && !expected.ends_with(b"\n") {
                prop_assert!(matches!(actual, Err(RecordError::Unterminated)));
                return Ok(());
            }
            let received = actual?;
            prop_assert_eq!(received.as_deref(), Some(expected));
        }
        prop_assert_eq!(read_record(&mut reader, limit, policy)?, None);
    }

    #[test]
    fn writer_never_publishes_a_refused_prefix(
        chunks in prop::collection::vec(prop::collection::vec(any::<u8>(), 0..64), 0..32),
        limit in 0usize..512,
    ) {
        let mut writer = BoundedWriter::new(limit);
        for chunk in &chunks {
            writer.write_all(chunk)?;
        }
        let expected = chunks.concat();
        prop_assert_eq!(writer.rejected_size(), (expected.len() > limit).then_some(expected.len()));
        if expected.len() > limit {
            prop_assert!(writer.into_inner().is_empty());
        } else {
            prop_assert_eq!(writer.into_inner(), expected);
        }
    }
}

#[test]
fn coalesced_crlf_empty_and_partial_records() {
    let mut input = &b"\r\n\nx"[..];
    for expected in [b"\r\n".as_slice(), b"\n", b"x"] {
        let record =
            read_record(&mut input, expected.len(), EofPolicy::AllowPartial).expect("record fits");
        assert_eq!(record.as_deref(), Some(expected), "read exactly one record");
    }
}

#[test]
fn refused_chunk_is_not_consumed() {
    let mut input = &b"abc\nnext"[..];
    let result = read_record(&mut input, 3, EofPolicy::RequireLf);
    assert!(
        matches!(result, Err(RecordError::TooLarge { size: 4, limit: 3 })),
        "LF exceeds limit"
    );
    assert_eq!(input, b"abc\nnext", "refused chunk remains untouched");
}
