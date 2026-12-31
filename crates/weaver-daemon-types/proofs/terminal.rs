//! Verus model of response termination over arbitrary finite streams.
//!
//! Run `verus --crate-type lib crates/weaver-daemon-types/proofs/terminal.rs`.
//! Kani separately checks the Rust decision. This model trusts byte admission,
//! JSON serialization, successful publication, and the decision-to-action map.

use vstd::prelude::*;

verus! {

/// Each input models one staged message and the framing admission result.
pub struct Input {
    pub admitted: bool,
    pub status: Option<i32>,
}

/// Model the writer as a left fold with an absorbing terminal state.
pub open spec fn written(records: Seq<Input>) -> Option<i32>
    decreases records.len(),
{
    if records.len() == 0 {
        None
    } else {
        let previous = written(records.drop_last());
        match previous {
            Some(code) => Some(code),
            None => if records.last().admitted { records.last().status } else { Some(1) },
        }
    }
}

/// A prefix containing only accepted stream data leaves the writer open.
pub proof fn open_prefix(records: Seq<Input>)
    requires
        forall|i: int| 0 <= i < records.len() ==>
            (#[trigger] records[i]).admitted && records[i].status == None,
    ensures written(records) == None,
    decreases records.len(),
{
    if records.len() > 0 {
        assert(records[records.len() - 1].admitted);
        open_prefix(records.drop_last());
    }
}

/// Any suffix, including a nominal success after refusal, leaves the first
/// terminal status unchanged.
pub proof fn first_terminal(records: Seq<Input>, index: int)
    requires
        0 <= index < records.len(),
        forall|i: int| 0 <= i < index ==>
            (#[trigger] records[i]).admitted && records[i].status == None,
        !records[index].admitted || records[index].status != None,
    ensures
        written(records) == if records[index].admitted { records[index].status } else { Some(1) },
    decreases records.len(),
{
    if index == records.len() - 1 {
        open_prefix(records.drop_last());
    } else {
        first_terminal(records.drop_last(), index);
    }
}

}
