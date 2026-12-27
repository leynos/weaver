//! Check invocation counts for both outcomes of plugin request admission.

#[path = "../crates/weaver-plugins/src/protocol/codec/decision.rs"]
mod decision;

#[kani::proof]
#[kani::unwind(2)]
fn admission_controls_invocation() {
    let admitted: bool = kani::any();
    let mut executed = 0_u8;
    let mut rejected = 0_u8;
    decision::select(
        admitted.then_some(()).ok_or(()),
        |()| executed += 1,
        |()| rejected += 1,
    );
    assert_eq!(executed, u8::from(admitted));
    assert_eq!(rejected, u8::from(!admitted));
}
