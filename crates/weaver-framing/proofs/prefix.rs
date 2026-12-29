//! One reader transition. Trust the LF locator, buffer contents and consume
//! semantics. Every accepted step preserves the unsplit stream, so repeated
//! application covers arbitrary input partitions. This is a sequence model,
//! not a verification of the I/O adapter or allocator.

use vstd::prelude::*;

verus! {

/// `out` contains no LF. The scanner supplies either a whole chunk without
/// LF or its shortest prefix through LF. The rest starts at `cut`.
proof fn prefix_and_remainder(
    out: Seq<u8>, chunk: Seq<u8>, rest: Seq<u8>, cut: int, limit: nat,
)
    requires
        out.len() <= limit,
        0 < cut <= chunk.len(),
        forall|i: int| 0 <= i < out.len() ==> out[i] != 10,
        forall|i: int| 0 <= i < cut - 1 ==> chunk[i] != 10,
        cut < chunk.len() ==> chunk[cut - 1] == 10,
    ensures
        ({
            let fits = out.len() + cut <= limit;
            let taken = if fits { cut } else { 0 };
            let next = out + chunk.take(taken);
            let remaining = chunk.skip(taken) + rest;
            &&& next + remaining == out + (chunk + rest)
            &&& next.len() <= limit
            &&& !fits ==> next == out && remaining == chunk + rest
            &&& fits ==> next.len() == out.len() + cut
            &&& fits ==> (forall|i: int| 0 <= i < next.len() - 1 ==> next[i] != 10)
            &&& fits && cut < chunk.len() ==> next.last() == 10
        }),
{
    let taken = if out.len() + cut <= limit { cut } else { 0 };
    let next = out + chunk.take(taken);
    let remaining = chunk.skip(taken) + rest;
    assert(next + remaining =~= out + (chunk + rest));
    if taken == 0 {
        assert(next =~= out);
        assert(remaining =~= chunk + rest);
    } else {
        assert forall|i: int| 0 <= i < next.len() - 1 implies next[i] != 10 by {
            if i >= out.len() {
                assert(next[i] == chunk[i - out.len()]);
            }
        }
        assert(next.last() == chunk[cut - 1]);
    }
}

} // verus!

fn main() {}
