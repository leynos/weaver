//! Check four records with `kani --harness first_terminal_wins --unwind 5
//! crates/weaver-daemon-types/proofs/response.rs`.

#[path = "../src/records/decision.rs"]
mod decision;

use decision::{Decision, decide};

/// The first rejected record or explicit exit determines the sole final status.
#[kani::proof]
fn first_terminal_wins() {
    let mut expected = None;
    let mut actual = None;
    for _ in 0..4 {
        let accepted: bool = kani::any();
        let status: Option<i32> = kani::any();
        let action = decide(actual.is_some(), accepted, status);
        assert_eq!(action == Decision::Ignore, expected.is_some());
        assert_eq!(action == Decision::Refuse, expected.is_none() && !accepted);
        expected = expected.or(if accepted { status } else { Some(1) });
        match action {
            Decision::Continue | Decision::Ignore => {}
            Decision::Exit(code) => actual = Some(code),
            Decision::Refuse => actual = Some(1),
        }
        assert_eq!(actual, expected);
    }
}
