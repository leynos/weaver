//! Independent wire examples and bounded admission checks.

use std::io::{BufReader, Read};

use proptest::prelude::*;

use super::{limits::LINE, *};

proptest! {
    #[test]
    fn two_frames_survive_partitioning(
        first in any::<String>(),
        second in proptest::collection::vec(any::<u8>(), 0..256),
        split in 0usize..512,
        capacity in 1usize..64,
    ) {
        let mut wire = Vec::new();
        write_frame(&mut wire, first.as_bytes())?;
        write_frame(&mut wire, &second)?;
        let mut expected = format!("Content-Length: {}\r\n\r\n{first}Content-Length: {}\r\n\r\n", first.len(), second.len()).into_bytes();
        expected.extend_from_slice(&second);
        prop_assert_eq!(&wire, &expected);
        let (left, right) = wire.split_at(split.min(wire.len()));
        let mut reader = BufReader::with_capacity(capacity, left.chain(right));
        prop_assert_eq!(read_frame(&mut reader)?, first.as_bytes());
        prop_assert_eq!(read_frame(&mut reader)?, second);
    }

    #[test]
    fn decimal_agrees_with_wide_oracle(digits in "[0-9]{0,30}") {
        let oracle = digits.parse::<u128>().ok().and_then(|n| usize::try_from(n).ok()).filter(|n| *n <= BODY);
        prop_assert_eq!(parse_length(digits.as_bytes()), oracle);
    }
}

#[test]
fn refusal_leaves_body_unread() {
    for value in [
        usize::MAX.to_string(),
        (BODY + 1).to_string(),
        "+1".to_owned(),
        " 1".to_owned(),
    ] {
        let wire = format!("Content-Length: {value}\r\n\r\nbody");
        let mut input = wire.as_bytes();
        assert!(
            matches!(read_frame(&mut input), Err(FrameError::InvalidHeader)),
            "rejected {value}"
        );
        assert_eq!(input, b"\r\nbody", "should stop at refused line");
    }
}

#[test]
fn aggregate_includes_separator_and_ignored_lines() {
    let line = format!("{}\n", "x".repeat(LINE - 1));
    for excess in [0, 1] {
        let prefix = format!("{}Content-Length: 0\n", line.repeat(3));
        let padding = "x".repeat(HEADERS - prefix.len() - 2 + excess);
        let wire = format!("{prefix}{padding}\n\nbody");
        let mut input = wire.as_bytes();
        assert_eq!(
            read_frame(&mut input).is_ok(),
            excess == 0,
            "aggregate excess {excess}"
        );
        assert!(input.ends_with(b"body"), "body untouched");
    }
    let long = format!("x{line}Content-Length: 0\n\n");
    assert!(
        matches!(
            read_frame(&mut long.as_bytes()),
            Err(FrameError::InvalidHeader)
        ),
        "line over limit"
    );
}

#[test]
fn last_valid_length_wins_and_eof_never_finishes_a_frame() {
    let mut input = &b"Content-Length: 2\nContent-Length: 0\n\n"[..];
    assert_eq!(
        read_frame(&mut input).expect("empty frame"),
        Vec::<u8>::new(),
        "last length"
    );
    for mut bytes in [&b"Content-Length: 0\n"[..], b"Content-Length: 2\n\na"] {
        assert!(
            matches!(read_frame(&mut bytes), Err(FrameError::Io(error)) if error.kind() == io::ErrorKind::UnexpectedEof),
            "premature EOF"
        );
    }
    assert_eq!(
        parse_length(BODY.to_string().as_bytes()),
        Some(BODY),
        "inclusive maximum"
    );
}

/// Observability reports one bounded category without consuming body bytes.
#[test]
fn refusal_diagnostics_are_static_and_body_is_unread() {
    let cases = [
        (b"\r\nbody".to_vec(), "missing_length", HEADERS),
        (
            b"Content-Length: no\r\n\r\nbody".to_vec(),
            "malformed_length",
            BODY,
        ),
        (
            b"Content-Length: 67108865\r\n\r\nbody".to_vec(),
            "body_limit",
            BODY,
        ),
        (
            [vec![b'x'; LINE], b"\nbody".to_vec()].concat(),
            "line_limit",
            LINE,
        ),
        (
            [vec![b'x'; LINE - 1], b"\n".to_vec()].concat().repeat(4),
            "header_limit",
            HEADERS,
        ),
    ];
    for (wire, category, ceiling) in cases {
        let mut input = wire.as_slice();
        let mut events = Vec::new();
        assert!(
            read_frame_with_diagnostics(&mut input, |name, limit| events.push((name, limit)))
                .is_err()
        );
        assert_eq!(events, vec![(category, ceiling)]);
        if wire.ends_with(b"body") {
            assert!(input.ends_with(b"body"), "refusal must not read the body");
        }
    }
}
