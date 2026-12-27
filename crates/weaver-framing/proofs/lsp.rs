//! Run `kani --harness <name> --unwind 11 crates/weaver-framing/proofs/lsp.rs` per proof.

#[path = "../src/admission.rs"]
mod admission;
use admission::admitted_size;
#[path = "../src/lsp/limits.rs"]
mod limits;

/// Model a decimal numeral up to nine bytes, including malformed input.
#[kani::proof]
fn decimal_admission() {
    let bytes: [u8; 9] = kani::any();
    let size: usize = kani::any();
    kani::assume(size <= bytes.len());
    let digits = &bytes[..size];
    let mut exact = 0u32;
    let mut valid = size > 0;
    for byte in digits {
        if byte.is_ascii_digit() {
            exact = exact * 10 + u32::from(*byte - b'0');
        } else {
            valid = false;
        }
    }
    let accepted = limits::parse_length(digits);
    assert_eq!(accepted.is_some(), valid && exact <= 67_108_864);
    if let Some(length) = accepted {
        assert_eq!(length as u64, u64::from(exact));
    }
}

/// Check the line ceiling and aggregate admission for any prior usage.
#[kani::proof]
fn header_admission() {
    let used: usize = kani::any();
    let next: usize = kani::any();
    let Some(allowed) = limits::line_budget(used) else {
        assert!(used >= 32768);
        return;
    };
    assert!(used < 32768);
    let admitted = admitted_size(used, next, limits::HEADERS);
    assert_eq!(next <= allowed, next <= 8192 && admitted.is_some());
    if next <= allowed {
        assert_eq!(admitted, Some(used + next));
    }
}
