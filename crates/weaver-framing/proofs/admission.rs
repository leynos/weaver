//! Run with `kani --harness admission_preserves_prefix --unwind 2 crates/weaver-framing/proofs/admission.rs`.

#[path = "../src/admission.rs"]
mod admission;

/// The length transition is transactional over the full machine-word domain.
/// The wider oracle avoids sharing production overflow behaviour.
#[kani::proof]
fn admission_preserves_prefix() {
    let current: usize = kani::any();
    let added: usize = kani::any();
    let limit: usize = kani::any();
    let exact = current as u128 + added as u128;
    let next = admission::admitted_size(current, added, limit);
    assert_eq!(next.is_some(), exact <= limit as u128);
    let retained = next.unwrap_or(current);
    if exact > limit as u128 {
        assert_eq!(retained, current);
    } else {
        assert_eq!(retained as u128, exact);
        assert_eq!(retained - current, added);
    }
}
