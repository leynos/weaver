//! Run with `kani crates/weaver-plugins/verification/progress.rs`.
//! Three workers report exactly once. Two extra events model late cleanup.
#[path = "../src/process/progress.rs"]
mod progress;

use progress::Progress;

#[kani::proof]
#[kani::unwind(6)]
fn first_terminal_event_is_final() {
    let events: [(bool, bool); 5] = kani::any();
    let mut actual = Progress::Pending(3);
    let mut terminal = None;
    for (index, (expired, failed)) in events.iter().copied().enumerate() {
        actual = actual.observe(expired, failed);
        if terminal.is_none() {
            if expired {
                terminal = Some(Progress::Expired);
            } else if failed {
                terminal = Some(Progress::Failed);
            } else if index == 2 {
                terminal = Some(Progress::Ready);
            }
        }
        if let Some(expected) = terminal {
            assert!(actual == expected);
        } else {
            assert!(matches!(actual, Progress::Pending(_)));
        }
    }
    assert!(terminal.is_some());
}
